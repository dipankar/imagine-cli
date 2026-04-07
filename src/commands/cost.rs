use crate::api::client::OpenRouterClient;
use crate::api::types::{CostBreakdown, CostEstimate, ImageModel};
use crate::config::Config;
use crate::errors::Result;
use crate::output;

pub async fn estimate(
    client: &OpenRouterClient,
    config: &Config,
    model_id: &str,
    aspect_ratio: Option<&str>,
    image_size: Option<&str>,
    prompt: Option<&str>,
    human: bool,
) -> Result<()> {
    // Load model info
    let models = crate::commands::models::list_models_raw(client, config).await?;
    let model = models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| crate::errors::ImagineError::ModelNotFound(model_id.to_string()))?;

    let ar = aspect_ratio.unwrap_or(config.default_aspect_ratio());
    let size = image_size.unwrap_or(config.default_image_size());
    let prompt_len = prompt.map(|p| p.len()).unwrap_or(50);

    let estimate = compute_cost_estimate(model, ar, size, prompt_len);

    if human {
        println!("Cost Estimate");
        println!("─────────────");
        println!("Model:       {} ({})", model.name, model.id);
        println!("Size:        {}x{} ({}, {})", estimate.estimated_resolution.0, estimate.estimated_resolution.1, ar, size);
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
        println!("─────────────");
        println!("Total:       ~${:.6}", estimate.estimated_cost_usd);
        println!();
        println!("{}", estimate.note);
    } else {
        output::print_json(&estimate);
    }

    Ok(())
}

pub fn compute_cost_estimate(
    model: &ImageModel,
    aspect_ratio: &str,
    image_size: &str,
    prompt_chars: usize,
) -> CostEstimate {
    let (width, height) = resolution_for(aspect_ratio, image_size);
    let megapixels = (width as f64 * height as f64) / 1_000_000.0;
    let estimated_input_tokens = (prompt_chars as u64) / 4 + 10; // rough approximation

    let (pricing_model, cost, breakdown) = if let Some(img_cost) = model.pricing.image_per_image {
        // Fixed per-image pricing (Seedream, some others)
        if img_cost > 0.001 {
            (
                "per_image".to_string(),
                img_cost,
                CostBreakdown {
                    input_tokens_estimated: Some(estimated_input_tokens),
                    input_cost: Some(0.0),
                    output_cost: Some(img_cost),
                    image_surcharge: None,
                },
            )
        } else {
            // Small image surcharge on top of token pricing
            let input_cost = model
                .pricing
                .prompt_per_mtok
                .map(|p| estimated_input_tokens as f64 * p)
                .unwrap_or(0.0);
            let output_cost = model
                .pricing
                .completion_per_mtok
                .map(|c| {
                    // Estimate ~1000 output tokens for image generation
                    1000.0 * c
                })
                .unwrap_or(0.0);
            let total = input_cost + output_cost + img_cost;
            (
                "token_based".to_string(),
                total,
                CostBreakdown {
                    input_tokens_estimated: Some(estimated_input_tokens),
                    input_cost: Some(input_cost),
                    output_cost: Some(output_cost),
                    image_surcharge: Some(img_cost),
                },
            )
        }
    } else if model.pricing.completion_per_mtok.is_some() {
        // Token-based pricing (Gemini, GPT-5)
        let input_cost = model
            .pricing
            .prompt_per_mtok
            .map(|p| estimated_input_tokens as f64 * p)
            .unwrap_or(0.0);
        let output_cost = model
            .pricing
            .completion_per_mtok
            .map(|c| 1000.0 * c)
            .unwrap_or(0.0);
        let total = input_cost + output_cost;
        (
            "token_based".to_string(),
            total,
            CostBreakdown {
                input_tokens_estimated: Some(estimated_input_tokens),
                input_cost: Some(input_cost),
                output_cost: Some(output_cost),
                image_surcharge: None,
            },
        )
    } else {
        // Fallback: per-megapixel estimate (FLUX)
        let mp_cost = megapixels * 0.03; // rough estimate
        (
            "per_megapixel".to_string(),
            mp_cost,
            CostBreakdown {
                input_tokens_estimated: Some(estimated_input_tokens),
                input_cost: Some(0.0),
                output_cost: Some(mp_cost),
                image_surcharge: None,
            },
        )
    };

    CostEstimate {
        model_id: model.id.clone(),
        aspect_ratio: aspect_ratio.to_string(),
        image_size: image_size.to_string(),
        estimated_resolution: (width, height),
        estimated_megapixels: megapixels,
        estimated_cost_usd: cost,
        cost_breakdown: breakdown,
        pricing_model,
        note: "Actual cost may vary. Use 'imagine history last' after generation to see actual cost.".to_string(),
    }
}

fn resolution_for(aspect_ratio: &str, image_size: &str) -> (u32, u32) {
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
        "1K" => 1.0,
        "2K" => 2.0,
        "4K" => 4.0,
        _ => 1.0,
    };

    (
        (base.0 as f64 * scale.sqrt()) as u32,
        (base.1 as f64 * scale.sqrt()) as u32,
    )
}
