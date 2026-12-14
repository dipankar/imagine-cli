use crate::api::client::OpenRouterClient;
use crate::api::types::{EndpointSummary, ImageModel, ModelDetail};
use crate::cache::models::ModelCache;
use crate::commands::cost::reference_cost;
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
use crate::providers::{AnyProvider, ModelKind, Provider, ProviderKind};

/// Default `--type` per provider: generation models on OpenRouter, vision
/// models on Ollama (which has no image-generation models).
pub fn default_kind(provider: ProviderKind, model_type: Option<&str>) -> ModelKind {
    match (model_type, provider) {
        (Some(t), _) => ModelKind::parse(t),
        (None, ProviderKind::Ollama) => ModelKind::Vision,
        (None, ProviderKind::Openrouter) => ModelKind::Image,
    }
}

pub async fn list(
    provider: &AnyProvider,
    config: &Config,
    kind: ModelKind,
    sort: &str,
    capability: Option<&str>,
    human: bool,
    refresh: bool,
) -> Result<()> {
    let models = provider.list_models(config, kind, refresh).await?;

    let mut filtered: Vec<ImageModel> = match capability {
        Some("edit") => models
            .into_iter()
            .filter(|m| m.supports_image_input && m.supports_image_output)
            .collect(),
        _ => models,
    };

    match sort {
        // Sort by the estimated cost of a default 1:1 1K image, so per-image
        // and per-token priced models are compared on the same basis.
        "price" => filtered.sort_by(|a, b| {
            reference_cost(a)
                .total_cmp(&reference_cost(b))
                .then_with(|| a.id.cmp(&b.id))
        }),
        "newest" => filtered.sort_by_key(|m| std::cmp::Reverse(m.created)),
        _ => filtered.sort_by(|a, b| a.name.cmp(&b.name)),
    }

    if human {
        print_models_table(&filtered);
    } else {
        output::print_json(&filtered);
    }

    Ok(())
}

pub async fn search(
    provider: &AnyProvider,
    config: &Config,
    query: &str,
    kind: ModelKind,
    human: bool,
) -> Result<()> {
    let models = provider.list_models(config, kind, false).await?;
    let query_lower = query.to_lowercase();

    let results: Vec<ImageModel> = models
        .into_iter()
        .filter(|m| {
            m.id.to_lowercase().contains(&query_lower)
                || m.name.to_lowercase().contains(&query_lower)
                || m.description
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query_lower)
        })
        .collect();

    if human {
        print_models_table(&results);
    } else {
        output::print_json(&results);
    }

    Ok(())
}

pub async fn info(
    provider: &AnyProvider,
    config: &Config,
    model_id: &str,
    human: bool,
) -> Result<()> {
    let model = provider
        .list_models(config, ModelKind::All, false)
        .await?
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| ImagineError::ModelNotFound(model_id.to_string()))?;

    let Some(openrouter) = provider.openrouter() else {
        // Local models: the catalogue entry is all there is.
        if human {
            print_models_table(std::slice::from_ref(&model));
        } else {
            output::print_json(&model);
        }
        return Ok(());
    };

    // Fetch endpoint data for live performance metrics
    let slug = model.canonical_slug.as_deref().unwrap_or(&model.id);
    let endpoints_data = openrouter.client.fetch_model_endpoints(slug).await.ok();

    let detail = build_model_detail(&model, endpoints_data.as_ref());

    if human {
        print_model_detail_human(&detail);
    } else {
        output::print_json(&detail);
    }

    Ok(())
}

/// OpenRouter catalogue from `GET /models`, cached for `models_ttl_hours`.
/// Image models: `output_modalities=image`. Vision models: image input and
/// text output, without image output.
pub async fn catalogue(
    client: &OpenRouterClient,
    config: &Config,
    kind: ModelKind,
    refresh: bool,
) -> Result<Vec<ImageModel>> {
    match kind {
        ModelKind::Vision => get_vlm_models(client, config, refresh).await,
        ModelKind::All => {
            let mut image = get_image_models(client, config, refresh).await?;
            let vlm = get_vlm_models(client, config, refresh).await?;
            image.extend(vlm);
            Ok(image)
        }
        ModelKind::Image => get_image_models(client, config, refresh).await,
    }
}

async fn get_image_models(
    client: &OpenRouterClient,
    config: &Config,
    refresh: bool,
) -> Result<Vec<ImageModel>> {
    if !refresh {
        // A missing or unreadable cache is just a cache miss.
        if let Ok(Some(cache)) = ModelCache::load() {
            if cache.is_valid() {
                return Ok(cache.models);
            }
        }
    }

    let raw_models = client.fetch_models().await?;
    let models = ModelCache::save(&raw_models, config.cache.models_ttl_hours)?;
    Ok(models)
}

async fn get_vlm_models(
    client: &OpenRouterClient,
    config: &Config,
    refresh: bool,
) -> Result<Vec<ImageModel>> {
    if !refresh {
        if let Ok(Some(cache)) = ModelCache::load_vlm() {
            if cache.is_valid() {
                return Ok(cache.models);
            }
        }
    }

    let raw_models = client.fetch_vlm_models().await?;
    let models = ModelCache::save_vlm(&raw_models, config.cache.models_ttl_hours)?;
    Ok(models)
}

fn build_model_detail(
    model: &ImageModel,
    endpoints_resp: Option<&crate::api::types::EndpointsResponse>,
) -> ModelDetail {
    let (provider, model_family, model_variant) = parse_model_identity(&model.id, &model.name);
    let description = model.description.as_deref().unwrap_or("");
    let strengths = extract_strengths(&model.id, description);
    let best_for = extract_best_for(&model.id, description, model);
    let search_keywords = build_search_keywords(
        &model.id,
        &provider,
        &model_family,
        &model_variant,
        description,
    );

    // Extract endpoint summaries with live perf data
    let mut endpoint_summaries = Vec::new();
    let mut image_output_cost = None;

    if let Some(resp) = endpoints_resp {
        if let Some(eps) = &resp.data.endpoints {
            for ep in eps {
                let ep_image_cost = ep
                    .pricing
                    .as_ref()
                    .and_then(|p| p.image_output.as_ref())
                    .and_then(|s| s.parse::<f64>().ok());

                if image_output_cost.is_none() {
                    image_output_cost = ep_image_cost;
                }

                endpoint_summaries.push(EndpointSummary {
                    provider: ep.provider_name.clone().unwrap_or_default(),
                    uptime_24h: ep.uptime_last_1d,
                    latency_p50_ms: ep.latency_last_30m.as_ref().and_then(|l| l.p50),
                    latency_p90_ms: ep.latency_last_30m.as_ref().and_then(|l| l.p90),
                    throughput_p50_tps: ep.throughput_last_30m.as_ref().and_then(|t| t.p50),
                    image_output_cost: ep_image_cost,
                });
            }
        }
    }

    let supports_text_output = model.output_modalities.iter().any(|m| m == "text");

    ModelDetail {
        id: model.id.clone(),
        name: model.name.clone(),
        description: model.description.clone(),
        provider,
        model_family,
        model_variant,
        input_modalities: model.input_modalities.clone(),
        output_modalities: model.output_modalities.clone(),
        supports_image_input: model.supports_image_input,
        supports_image_output: model.supports_image_output,
        supports_editing: model.supports_image_input && model.supports_image_output,
        supports_text_output,
        supported_parameters: model.supported_parameters.clone(),
        supported_aspect_ratios: model.supported_aspect_ratios.clone(),
        supported_image_sizes: model.supported_image_sizes.clone(),
        context_length: model.context_length,
        max_completion_tokens: model.max_completion_tokens,
        pricing: model.pricing.clone(),
        image_output_cost,
        strengths,
        best_for,
        search_keywords,
        endpoints: endpoint_summaries,
        created: model.created,
    }
}

fn parse_model_identity(id: &str, name: &str) -> (String, String, String) {
    let provider = id.split('/').next().unwrap_or("unknown").to_string();

    let (family, variant) = match id {
        s if s.contains("gemini-3.1") => ("Gemini 3.1 Flash".into(), "Image Preview".into()),
        s if s.contains("gemini-3-pro") => ("Gemini 3 Pro".into(), "Image Preview".into()),
        s if s.contains("gemini-2.5") => ("Gemini 2.5 Flash".into(), "Image".into()),
        s if s.contains("flux.2-pro") => ("FLUX.2".into(), "Pro".into()),
        s if s.contains("flux.2-max") => ("FLUX.2".into(), "Max".into()),
        s if s.contains("flux.2-flex") => ("FLUX.2".into(), "Flex".into()),
        s if s.contains("flux.2-klein") => ("FLUX.2".into(), "Klein 4B".into()),
        s if s.contains("gpt-5-image-mini") => ("GPT-5 Image".into(), "Mini".into()),
        s if s.contains("gpt-5-image") => ("GPT-5 Image".into(), "Full".into()),
        s if s.contains("seedream") => ("Seedream".into(), "4.5".into()),
        s if s.contains("riverflow-v2-pro") => ("Riverflow V2".into(), "Pro".into()),
        s if s.contains("riverflow-v2-fast-preview") => {
            ("Riverflow V2".into(), "Fast Preview".into())
        }
        s if s.contains("riverflow-v2-fast") => ("Riverflow V2".into(), "Fast".into()),
        s if s.contains("riverflow-v2-max") => ("Riverflow V2".into(), "Max Preview".into()),
        s if s.contains("riverflow-v2-standard") => {
            ("Riverflow V2".into(), "Standard Preview".into())
        }
        s if s.contains("auto") => ("Auto Router".into(), "Auto".into()),
        _ => {
            let variant = name
                .split(':')
                .next_back()
                .unwrap_or(name)
                .trim()
                .to_string();
            (variant.clone(), "default".into())
        }
    };

    (provider, family, variant)
}

fn extract_strengths(id: &str, description: &str) -> Vec<String> {
    let desc_lower = description.to_lowercase();
    let mut strengths = Vec::new();

    // Scan description for known strength indicators
    let strength_patterns = [
        ("text rendering", "text rendering"),
        ("typography", "typography"),
        ("prompt adherence", "prompt adherence"),
        ("prompt following", "prompt following"),
        ("instruction following", "instruction following"),
        ("editing", "image editing"),
        ("multi-reference", "multi-reference editing"),
        ("photorealistic", "photorealism"),
        ("photo-realistic", "photorealism"),
        ("portrait", "portrait generation"),
        ("lighting", "lighting consistency"),
        ("texture", "texture detail"),
        ("fast", "fast generation"),
        ("speed", "fast generation"),
        ("cost-effective", "cost-effective"),
        ("high-throughput", "high-throughput"),
        ("multimodal reasoning", "multimodal reasoning"),
        ("real-world grounding", "real-world grounding"),
        ("character", "character consistency"),
        ("style reproduction", "style reproduction"),
    ];

    for (pattern, label) in &strength_patterns {
        if desc_lower.contains(pattern) && !strengths.contains(&label.to_string()) {
            strengths.push(label.to_string());
        }
    }

    // Add model-specific known strengths
    let extra: &[&str] = match id {
        s if s.contains("gemini") => &["image editing", "multimodal reasoning"],
        s if s.contains("flux") => &["prompt adherence"],
        s if s.contains("gpt-5") => &["instruction following"],
        _ => &[],
    };
    for label in extra {
        if !strengths.iter().any(|s| s == label) {
            strengths.push(label.to_string());
        }
    }

    strengths
}

fn extract_best_for(id: &str, _description: &str, model: &ImageModel) -> Vec<String> {
    let mut uses = Vec::new();

    if model.supports_image_input && model.supports_image_output {
        uses.push("image editing".to_string());
    }

    match id {
        s if s.contains("flux.2-klein") => {
            uses.push("high-volume batch generation".to_string());
            uses.push("quick prototyping".to_string());
        }
        s if s.contains("flux.2-pro") || s.contains("flux.2-max") => {
            uses.push("high-quality art generation".to_string());
            uses.push("commercial/print work".to_string());
        }
        s if s.contains("flux.2-flex") => {
            uses.push("text-heavy images".to_string());
            uses.push("typography and logos".to_string());
        }
        s if s.contains("gemini-3.1") || s.contains("gemini-3-pro") => {
            uses.push("conversational image generation".to_string());
            uses.push("iterative editing workflows".to_string());
            uses.push("images with text context".to_string());
        }
        s if s.contains("gemini-2.5") => {
            uses.push("general purpose generation".to_string());
            uses.push("contextual image creation".to_string());
        }
        s if s.contains("gpt-5-image-mini") => {
            uses.push("cost-efficient generation".to_string());
            uses.push("quick drafts and concepts".to_string());
        }
        s if s.contains("gpt-5-image") => {
            uses.push("complex scene composition".to_string());
            uses.push("images requiring reasoning".to_string());
        }
        s if s.contains("seedream") => {
            uses.push("portrait photography".to_string());
            uses.push("character consistency".to_string());
        }
        s if s.contains("riverflow") && s.contains("pro") => {
            uses.push("text rendering in images".to_string());
            uses.push("detailed illustrations".to_string());
        }
        s if s.contains("riverflow") && s.contains("fast") => {
            uses.push("production deployments".to_string());
            uses.push("latency-critical workflows".to_string());
        }
        s if s.contains("riverflow") => {
            uses.push("general image generation".to_string());
        }
        _ => {
            uses.push("general image generation".to_string());
        }
    }

    uses
}

fn build_search_keywords(
    id: &str,
    provider: &str,
    family: &str,
    variant: &str,
    description: &str,
) -> Vec<String> {
    let mut keywords = Vec::new();

    // Base search terms for finding benchmarks/reviews
    let base_name = match id {
        s if s.contains("gemini-3.1-flash-image") => "Gemini 3.1 Flash image generation",
        s if s.contains("gemini-3-pro-image") => "Gemini 3 Pro image generation",
        s if s.contains("gemini-2.5-flash-image") => {
            "Gemini 2.5 Flash Nano Banana image generation"
        }
        s if s.contains("flux.2-pro") => "FLUX.2 Pro Black Forest Labs",
        s if s.contains("flux.2-max") => "FLUX.2 Max Black Forest Labs",
        s if s.contains("flux.2-flex") => "FLUX.2 Flex Black Forest Labs",
        s if s.contains("flux.2-klein") => "FLUX.2 Klein Black Forest Labs",
        s if s.contains("gpt-5-image-mini") => "GPT-5 Image Mini OpenAI",
        s if s.contains("gpt-5-image") => "GPT-5 Image OpenAI GPT Image 1",
        s if s.contains("seedream") => "Seedream 4.5 ByteDance",
        s if s.contains("riverflow") => "Riverflow V2 Sourceful",
        _ => id,
    };

    // Primary search: "{model} benchmark review"
    keywords.push(format!("{base_name} benchmark"));
    keywords.push(format!("{base_name} review"));
    keywords.push(format!("{base_name} vs comparison"));
    keywords.push(format!("{base_name} quality samples"));
    keywords.push(format!("{base_name} image quality examples"));

    // Provider-specific
    match provider {
        "google" => {
            keywords.push(format!("{family} {variant} image generation quality"));
            keywords.push("Google Gemini image generation benchmark 2025 2026".to_string());
        }
        "black-forest-labs" => {
            keywords.push(format!("FLUX.2 {variant} image quality comparison"));
            keywords.push("FLUX.2 vs Midjourney vs DALL-E comparison".to_string());
            keywords.push("Black Forest Labs FLUX image benchmark".to_string());
        }
        "openai" => {
            keywords.push("GPT Image 1 quality benchmark".to_string());
            keywords.push("OpenAI image generation vs Midjourney FLUX".to_string());
        }
        "bytedance-seed" => {
            keywords.push("Seedream ByteDance image generation benchmark".to_string());
            keywords.push("Seedream vs FLUX vs Midjourney".to_string());
        }
        "sourceful" => {
            keywords.push("Sourceful Riverflow image generation".to_string());
            keywords.push("Riverflow V2 text rendering quality".to_string());
        }
        _ => {}
    }

    // Capability-specific searches
    if description.to_lowercase().contains("editing") {
        keywords.push(format!("{base_name} image editing examples"));
    }
    if description.to_lowercase().contains("text rendering")
        || description.to_lowercase().contains("typography")
    {
        keywords.push(format!("{base_name} text rendering quality"));
    }

    // General comparison
    keywords.push("best AI image generation model 2026 comparison".to_string());
    keywords.push("OpenRouter image generation models ranking".to_string());

    keywords
}

/// OpenRouter reports token prices in USD per token; show USD per million.
fn per_mtok(per_token: f64) -> f64 {
    per_token * 1_000_000.0
}

fn print_models_table(models: &[ImageModel]) {
    let headers = &["ID", "Name", "Price", "Input", "Output", "Edit?"];
    let rows: Vec<Vec<String>> = models
        .iter()
        .map(|m| {
            let price = match (m.pricing.image_per_image, m.pricing.completion_per_mtok) {
                (Some(img), _) if img > 0.001 => format!("${:.4}/img", img),
                (_, Some(comp)) if comp >= 0.0 => format!("${:.2}/Mtok out", per_mtok(comp)),
                (_, Some(_)) => "variable".to_string(),
                _ => "N/A".to_string(),
            };

            vec![
                m.id.clone(),
                m.name.clone(),
                price,
                m.input_modalities.join(","),
                m.output_modalities.join(","),
                if m.supports_image_input { "yes" } else { "no" }.to_string(),
            ]
        })
        .collect();

    output::print_human_table(headers, &rows);
}

fn print_model_detail_human(d: &ModelDetail) {
    println!("Model:    {} ({})", d.name, d.id);
    println!("Provider: {}", d.provider);
    println!("Family:   {} / {}", d.model_family, d.model_variant);
    if let Some(desc) = &d.description {
        println!("Desc:     {}", desc);
    }
    println!();

    println!("Capabilities:");
    println!("  Input:          {}", d.input_modalities.join(", "));
    println!("  Output:         {}", d.output_modalities.join(", "));
    println!(
        "  Editing:        {}",
        if d.supports_editing { "yes" } else { "no" }
    );
    println!(
        "  Text output:    {}",
        if d.supports_text_output { "yes" } else { "no" }
    );
    println!("  Aspect ratios:  {}", d.supported_aspect_ratios.join(", "));
    println!("  Image sizes:    {}", d.supported_image_sizes.join(", "));
    if let Some(ctx) = d.context_length {
        println!("  Context:        {} tokens", ctx);
    }
    println!("  Parameters:     {}", d.supported_parameters.join(", "));
    println!();

    println!("Pricing:");
    if let Some(p) = d.pricing.prompt_per_mtok {
        println!("  Prompt:         ${}/Mtok", per_mtok(p));
    }
    if let Some(c) = d.pricing.completion_per_mtok {
        println!("  Completion:     ${}/Mtok", per_mtok(c));
    }
    if let Some(i) = d.pricing.image_per_image {
        println!("  Image:          ${}/image", i);
    }
    if let Some(io) = d.image_output_cost {
        println!("  Image output:   {} (provider endpoint price)", io);
    }
    println!();

    if !d.strengths.is_empty() {
        println!("Strengths: {}", d.strengths.join(", "));
    }
    if !d.best_for.is_empty() {
        println!("Best for:  {}", d.best_for.join(", "));
    }
    println!();

    if !d.endpoints.is_empty() {
        println!("Live Performance:");
        for ep in &d.endpoints {
            println!(
                "  {} (uptime {:.1}%)",
                ep.provider,
                ep.uptime_24h.unwrap_or(0.0)
            );
            if let Some(l) = ep.latency_p50_ms {
                println!(
                    "    Latency:    p50={:.0}ms  p90={:.0}ms",
                    l,
                    ep.latency_p90_ms.unwrap_or(0.0)
                );
            }
            if let Some(t) = ep.throughput_p50_tps {
                println!("    Throughput: p50={:.0} tok/s", t);
            }
        }
        println!();
    }

    println!("Search keywords (for benchmarks/reviews):");
    for (i, kw) in d.search_keywords.iter().take(5).enumerate() {
        println!("  {}. {}", i + 1, kw);
    }
}
