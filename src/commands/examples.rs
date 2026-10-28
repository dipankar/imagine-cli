use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const BUNDLED_EXAMPLES: &str = include_str!("../../data/examples.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamplesDb {
    pub version: String,
    pub updated: String,
    pub families: HashMap<String, ModelFamily>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelFamily {
    pub display_name: String,
    pub models: Vec<String>,
    pub prompting_style: String,
    pub official_guide: String,
    pub examples: Vec<PromptExample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptExample {
    pub prompt: String,
    pub category: String,
    pub tags: Vec<String>,
    pub recommended_model: String,
    pub recommended_settings: ExampleSettings,
    pub source_url: String,
    pub source_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExampleSettings {
    pub aspect_ratio: String,
    pub size: String,
}

#[derive(Debug, Serialize)]
struct FamilySummary {
    family: String,
    display_name: String,
    example_count: usize,
    models: Vec<String>,
    prompting_style: String,
    official_guide: String,
    categories: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ExampleOutput {
    family: String,
    prompt: String,
    category: String,
    tags: Vec<String>,
    recommended_model: String,
    recommended_settings: ExampleSettings,
    source_url: String,
    source_type: String,
}

pub fn run(
    family: Option<&str>,
    tag: Option<&str>,
    category: Option<&str>,
    random: bool,
) -> Result<()> {
    let db = load_examples()?;

    match family {
        None if tag.is_none() && category.is_none() => {
            // List all families with counts
            list_families(&db);
        }
        _ => {
            // Filter and show examples
            let examples = filter_examples(&db, family, tag, category);

            if examples.is_empty() {
                output::print_json(&serde_json::json!({
                    "message": "No examples found matching the criteria.",
                    "available_families": db.families.keys().collect::<Vec<_>>()
                }));
                return Ok(());
            }

            if random {
                // Pick one random example
                let idx = simple_random(examples.len());
                output::print_json(&examples[idx]);
            } else {
                output::print_json(&examples);
            }
        }
    }

    Ok(())
}

pub fn refresh() -> Result<()> {
    // Copy bundled examples to cache for manual editing
    let cache_path = Config::cache_dir().join("examples.json");
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cache_path, BUNDLED_EXAMPLES)?;
    output::print_json(&serde_json::json!({
        "status": "ok",
        "path": cache_path.to_string_lossy(),
        "message": "Examples refreshed from bundled data. Edit the file to customize."
    }));
    Ok(())
}

fn load_examples() -> Result<ExamplesDb> {
    // Check for cached/custom version first
    let cache_path = Config::cache_dir().join("examples.json");
    if cache_path.exists() {
        let contents = std::fs::read_to_string(&cache_path)?;
        let db: ExamplesDb = serde_json::from_str(&contents)
            .map_err(|e| ImagineError::Json(e))?;
        return Ok(db);
    }

    // Fall back to bundled
    let db: ExamplesDb = serde_json::from_str(BUNDLED_EXAMPLES)
        .map_err(|e| ImagineError::Json(e))?;
    Ok(db)
}

fn list_families(db: &ExamplesDb) {
    let mut summaries: Vec<FamilySummary> = db
        .families
        .iter()
        .map(|(key, family)| {
            let mut categories: Vec<String> = family
                .examples
                .iter()
                .map(|e| e.category.clone())
                .collect();
            categories.sort();
            categories.dedup();

            FamilySummary {
                family: key.clone(),
                display_name: family.display_name.clone(),
                example_count: family.examples.len(),
                models: family.models.clone(),
                prompting_style: family.prompting_style.clone(),
                official_guide: family.official_guide.clone(),
                categories,
            }
        })
        .collect();

    summaries.sort_by(|a, b| a.family.cmp(&b.family));
    output::print_json(&summaries);
}

fn filter_examples(
    db: &ExamplesDb,
    family: Option<&str>,
    tag: Option<&str>,
    category: Option<&str>,
) -> Vec<ExampleOutput> {
    let tag_lower = tag.map(|t| t.to_lowercase());
    let cat_lower = category.map(|c| c.to_lowercase());

    let mut results = Vec::new();

    for (key, fam) in &db.families {
        if let Some(f) = family {
            if key != f && !fam.display_name.to_lowercase().contains(&f.to_lowercase()) {
                continue;
            }
        }

        for ex in &fam.examples {
            if let Some(ref cat) = cat_lower {
                if !ex.category.to_lowercase().contains(cat) {
                    continue;
                }
            }
            if let Some(ref tag) = tag_lower {
                if !ex.tags.iter().any(|t| t.to_lowercase().contains(tag.as_str())) {
                    continue;
                }
            }

            results.push(ExampleOutput {
                family: key.clone(),
                prompt: ex.prompt.clone(),
                category: ex.category.clone(),
                tags: ex.tags.clone(),
                recommended_model: ex.recommended_model.clone(),
                recommended_settings: ex.recommended_settings.clone(),
                source_url: ex.source_url.clone(),
                source_type: ex.source_type.clone(),
            });
        }
    }

    results
}

fn simple_random(max: usize) -> usize {
    // Simple random using timestamp nanos - no extra dependency needed
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as usize;
    nanos % max
}
