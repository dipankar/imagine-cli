use crate::api::client::OpenRouterClient;
use crate::api::types::{CostBreakdown, CostEstimate, ImageModel, ModelPricing};
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;

/// Assumed output tokens for one generated image on token-priced models.
const EST_OUTPUT_TOKENS: f64 = 1000.0;
/// Assumed price per megapixel when a model publishes no usable pricing.
const FALLBACK_USD_PER_MEGAPIXEL: f64 = 0.03;
/// `image` prices above this are treated as a flat per-image price; at or
/// below it, as a small surcharge on top of token pricing.
const PER_IMAGE_THRESHOLD: f64 = 0.001;

pub async fn estimate(
    client: &OpenRouterClient,
    config: &Config,
    model_id: &str,
    aspect_ratio: Option<&str>,
    image_size: Option<&str>,
    prompt: Option<&str>,
    human: bool,
) -> Result<()> {
    let models = crate::commands::models::list_models_raw(client, config).await?;
    let model = models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| ImagineError::ModelNotFound(model_id.to_string()))?;

    let ar = aspect_ratio.unwrap_or(config.default_aspect_ratio());
    let size = image_size.unwrap_or(config.default_image_size());
    let prompt_chars = prompt.map(|p| p.chars().count()).unwrap_or(50);

    let estimate = compute_cost_estimate(model, ar, size, prompt_chars)?;

    if human {
        println!("Cost Estimate");
        println!("─────────────");
        println!("Model:       {} ({})", model.name, model.id);
        println!(
            "Size:        {}x{} ({}, {})",
            estimate.estimated_resolution.0, estimate.estimated_resolution.1, ar, size
        );
        println!("Megapixels:  {:.2} MP", estimate.estimated_megapixels);
        println!("Pricing:     {}", estimate.pricing_model);
        println!();
        if let Some(input_cost) = estimate.cost_breakdown.input_cost {
            println!("Input cost:  ${:.6}", input_cost);
        }
        if let Some(output_cost) = estimate.cost_breakdown.output_cost {
            println!("Output cost: ${:.6}", output_cost);
        }
        if let Some(surcharge) = estimate.cost_breakdown.image_surcharge {
            println!("Image fee:   ${:.6}", surcharge);
        }
        if let Some(fee) = estimate.cost_breakdown.request_fee {
            println!("Request fee: ${:.6}", fee);
        }
        println!("─────────────");
        println!("Total:       ~${:.6}", estimate.estimated_cost_usd);
        println!();
        println!("{}", estimate.note);
    } else {
        output::print_json(&estimate);
    }

    Ok(())
}

/// Estimates the cost of one image. Pricing values are USD per token / per
/// image as reported by OpenRouter (see [`ModelPricing`]).
///
/// Returns `PricingUnavailable` when OpenRouter reports a negative (variable)
/// price, e.g. for `openrouter/auto`, rather than producing a negative total.
pub fn compute_cost_estimate(
    model: &ImageModel,
    aspect_ratio: &str,
    image_size: &str,
    prompt_chars: usize,
) -> Result<CostEstimate> {
    let p: &ModelPricing = &model.pricing;
    let has_variable_price = [
        p.prompt_per_mtok,
        p.completion_per_mtok,
        p.image_per_image,
        p.request_flat,
    ]
    .iter()
    .flatten()
    .any(|v| *v < 0.0 || !v.is_finite());
    if has_variable_price {
        return Err(ImagineError::PricingUnavailable(model.id.clone()));
    }

    let (width, height) = resolution_for(aspect_ratio, image_size);
    let megapixels = (width as f64 * height as f64) / 1_000_000.0;
    let estimated_input_tokens = (prompt_chars as u64) / 4 + 10; // ~4 chars per token
    let input_token_cost = p.prompt_per_mtok.unwrap_or(0.0) * estimated_input_tokens as f64;
    let output_token_cost = p.completion_per_mtok.unwrap_or(0.0) * EST_OUTPUT_TOKENS;
    let request_fee = p.request_flat.filter(|f| *f > 0.0);

    let (pricing_model, mut breakdown) = match p.image_per_image {
        // Flat per-image pricing (e.g. Seedream)
        Some(img) if img > PER_IMAGE_THRESHOLD => (
            "per_image",
            CostBreakdown {
                input_tokens_estimated: Some(estimated_input_tokens),
                input_cost: Some(0.0),
                output_cost: Some(img),
                image_surcharge: None,
                request_fee: None,
            },
        ),
        // Small image surcharge on top of token pricing
        Some(img) => (
            "token_based",
            CostBreakdown {
                input_tokens_estimated: Some(estimated_input_tokens),
                input_cost: Some(input_token_cost),
                output_cost: Some(output_token_cost),
                image_surcharge: Some(img),
                request_fee: None,
            },
        ),
        // Token-based pricing (e.g. Gemini, GPT-5 Image)
        None if p.completion_per_mtok.is_some() => (
            "token_based",
            CostBreakdown {
                input_tokens_estimated: Some(estimated_input_tokens),
                input_cost: Some(input_token_cost),
                output_cost: Some(output_token_cost),
                image_surcharge: None,
                request_fee: None,
            },
        ),
        // No usable pricing: rough per-megapixel estimate
        None => (
            "per_megapixel",
            CostBreakdown {
                input_tokens_estimated: Some(estimated_input_tokens),
                input_cost: Some(0.0),
                output_cost: Some(megapixels * FALLBACK_USD_PER_MEGAPIXEL),
                image_surcharge: None,
                request_fee: None,
            },
        ),
    };
    breakdown.request_fee = request_fee;

    let total = breakdown.input_cost.unwrap_or(0.0)
        + breakdown.output_cost.unwrap_or(0.0)
        + breakdown.image_surcharge.unwrap_or(0.0)
        + breakdown.request_fee.unwrap_or(0.0);

    Ok(CostEstimate {
        model_id: model.id.clone(),
        aspect_ratio: aspect_ratio.to_string(),
        image_size: image_size.to_string(),
        estimated_resolution: (width, height),
        estimated_megapixels: megapixels,
        estimated_cost_usd: total,
        cost_breakdown: breakdown,
        pricing_model: pricing_model.to_string(),
        note:
            "Actual cost may vary. Use 'imagine history last' after generation to see actual cost."
                .to_string(),
    })
}

/// Approximate output resolution. `image_size` is the long-edge class
/// (0.5K/1K/2K/4K), so dimensions scale linearly with it.
pub fn resolution_for(aspect_ratio: &str, image_size: &str) -> (u32, u32) {
    let base = match aspect_ratio {
        "1:1" => (1024, 1024),
        "16:9" => (1344, 768),
        "9:16" => (768, 1344),
        "2:3" => (816, 1224),
        "3:2" => (1224, 816),
        "4:3" => (1104, 828),
        "3:4" => (828, 1104),
        "4:5" => (896, 1120),
        "5:4" => (1120, 896),
        "21:9" => (1568, 672),
        "9:21" => (672, 1568),
        "1:4" => (512, 2048),
        "4:1" => (2048, 512),
        "1:8" => (384, 3072),
        "8:1" => (3072, 384),
        _ => (1024, 1024),
    };

    let scale: f64 = match image_size {
        "0.5K" => 0.5,
        "2K" => 2.0,
        "4K" => 4.0,
        _ => 1.0,
    };

    (
        (base.0 as f64 * scale).round() as u32,
        (base.1 as f64 * scale).round() as u32,
    )
}

/// Estimated cost of a default (1:1, 1K) image, for sorting by price.
/// Models with unknown/variable pricing sort last.
pub fn reference_cost(model: &ImageModel) -> f64 {
    compute_cost_estimate(model, "1:1", "1K", 50)
        .map(|e| e.estimated_cost_usd)
        .unwrap_or(f64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::RawModel;

    fn model(
        prompt: Option<&str>,
        completion: Option<&str>,
        image: Option<&str>,
        request: Option<&str>,
    ) -> ImageModel {
        let raw: RawModel = serde_json::from_value(serde_json::json!({
            "id": "test/model",
            "name": "Test",
            "pricing": {"prompt": prompt, "completion": completion, "image": image, "request": request}
        }))
        .unwrap();
        raw.to_image_model()
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn token_based_uses_per_token_prices() {
        // $0.30/M input, $30/M output, as OpenRouter reports them (per token).
        let m = model(Some("0.0000003"), Some("0.00003"), None, None);
        let e = compute_cost_estimate(&m, "1:1", "1K", 40).unwrap();
        assert_eq!(e.pricing_model, "token_based");
        assert_eq!(e.cost_breakdown.input_tokens_estimated, Some(20));
        assert!(approx(
            e.cost_breakdown.input_cost.unwrap(),
            20.0 * 0.0000003
        ));
        assert!(approx(e.cost_breakdown.output_cost.unwrap(), 0.03));
        assert!(approx(e.estimated_cost_usd, 0.03 + 0.000006));
    }

    #[test]
    fn small_image_price_is_a_surcharge_on_tokens() {
        let m = model(Some("0.0000003"), Some("0.0000025"), Some("0.001"), None);
        let e = compute_cost_estimate(&m, "1:1", "1K", 0).unwrap();
        assert_eq!(e.pricing_model, "token_based");
        assert_eq!(e.cost_breakdown.image_surcharge, Some(0.001));
        assert!(approx(
            e.estimated_cost_usd,
            10.0 * 0.0000003 + 1000.0 * 0.0000025 + 0.001
        ));
    }

    #[test]
    fn large_image_price_is_flat_per_image() {
        let m = model(Some("0"), Some("0"), Some("0.04"), None);
        let e = compute_cost_estimate(&m, "16:9", "4K", 500).unwrap();
        assert_eq!(e.pricing_model, "per_image");
        assert!(approx(e.estimated_cost_usd, 0.04));
    }

    #[test]
    fn no_pricing_falls_back_to_per_megapixel_and_scales_with_size() {
        let m = model(None, None, None, None);
        let e1 = compute_cost_estimate(&m, "1:1", "1K", 0).unwrap();
        let e4 = compute_cost_estimate(&m, "1:1", "4K", 0).unwrap();
        assert_eq!(e1.pricing_model, "per_megapixel");
        assert!(approx(e1.estimated_cost_usd, 1.048576 * 0.03));
        // 4K has 16x the pixels of 1K.
        assert!(approx(e4.estimated_cost_usd, 16.0 * e1.estimated_cost_usd));
    }

    #[test]
    fn request_fee_is_added_to_total() {
        let m = model(Some("0"), Some("0"), Some("0.04"), Some("0.005"));
        let e = compute_cost_estimate(&m, "1:1", "1K", 0).unwrap();
        assert_eq!(e.cost_breakdown.request_fee, Some(0.005));
        assert!(approx(e.estimated_cost_usd, 0.045));
    }

    #[test]
    fn free_model_costs_zero() {
        let m = model(Some("0"), Some("0"), None, Some("0"));
        let e = compute_cost_estimate(&m, "1:1", "1K", 100).unwrap();
        assert_eq!(e.estimated_cost_usd, 0.0);
        assert_eq!(e.cost_breakdown.request_fee, None);
    }

    #[test]
    fn variable_pricing_is_an_error_not_a_negative_cost() {
        let m = model(Some("-1"), Some("-1"), None, None);
        let err = compute_cost_estimate(&m, "1:1", "1K", 10).unwrap_err();
        assert_eq!(err.code(), "PRICING_UNAVAILABLE");
        assert_eq!(reference_cost(&m), f64::MAX);
    }

    #[test]
    fn resolution_scales_linearly_with_size_class() {
        assert_eq!(resolution_for("1:1", "0.5K"), (512, 512));
        assert_eq!(resolution_for("1:1", "1K"), (1024, 1024));
        assert_eq!(resolution_for("1:1", "2K"), (2048, 2048));
        assert_eq!(resolution_for("1:1", "4K"), (4096, 4096));
        assert_eq!(resolution_for("16:9", "2K"), (2688, 1536));
        assert_eq!(resolution_for("weird", "huge"), (1024, 1024));
    }
}
