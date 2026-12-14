use crate::api::types::{DescribeResult, HistoryEntry};
use crate::cache::history::HistoryStore;
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
use crate::providers::{
    parse_structured, schema_for_fields, AnalyzeRequest, AnyProvider, Provider, Routing,
};
use std::path::PathBuf;
use std::time::Instant;

const DEFAULT_DESCRIBE_PROMPT: &str = "Describe this image in detail.";

pub struct DescribeJob<'a> {
    pub input: &'a str,
    pub prompt: Option<&'a str>,
    pub model: Option<&'a str>,
    /// Return these fields as JSON (structured output).
    pub fields: Vec<String>,
    /// JSON Schema (inline JSON or a file path) for structured output.
    pub schema: Option<&'a str>,
    pub dry_run: bool,
    pub routing: Routing,
}

pub async fn run(provider: &AnyProvider, config: &Config, job: DescribeJob<'_>) -> Result<()> {
    let input_path = PathBuf::from(job.input);
    if !input_path.exists() {
        return Err(ImagineError::InvalidArgument(format!(
            "Input image not found: {}",
            job.input
        )));
    }

    let schema = match (job.schema, job.fields.is_empty()) {
        (Some(_), false) => {
            return Err(ImagineError::InvalidArgument(
                "Use either --schema or --fields, not both".to_string(),
            ))
        }
        (Some(s), true) => Some(load_schema(s)?),
        (None, false) => Some(schema_for_fields(&job.fields)),
        (None, true) => None,
    };

    let model_id = match job.model {
        Some(m) => m.to_string(),
        None => provider.default_vision_model(config).await?,
    };
    let prompt_text = job.prompt.unwrap_or(DEFAULT_DESCRIBE_PROMPT);

    let request = AnalyzeRequest {
        model: model_id.clone(),
        prompt: prompt_text.to_string(),
        image: input_path.clone(),
        schema: schema.clone(),
        routing: job.routing,
    };

    if job.dry_run {
        let preview = provider.preview_analyze(&request)?;
        output::print_json(&crate::commands::generate::dry_run_output(
            provider.kind(),
            preview,
            None,
        ));
        return Ok(());
    }

    let start = Instant::now();
    let outcome = provider.analyze(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    let structured = if schema.is_some() {
        let parsed = parse_structured(&outcome.text);
        if parsed.is_none() {
            eprintln!("warning: model reply was not valid JSON; see 'response'");
        }
        parsed
    } else {
        None
    };

    let abs_input = std::fs::canonicalize(&input_path)
        .unwrap_or_else(|_| input_path.clone())
        .to_string_lossy()
        .to_string();
    let provider_name = provider.kind().as_str().to_string();

    // Record the analysis in the spend ledger (best effort).
    let entry = HistoryEntry {
        id: outcome
            .generation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        timestamp: chrono::Utc::now().to_rfc3339(),
        model: outcome
            .served_model
            .clone()
            .unwrap_or_else(|| model_id.clone()),
        prompt: prompt_text.to_string(),
        aspect_ratio: String::new(),
        image_size: String::new(),
        output_path: None,
        cost_usd: outcome.cost.cost_usd,
        was_edit: false,
        source_image: Some(abs_input.clone()),
        status: "success".to_string(),
        provider: Some(provider_name.clone()),
        kind: Some("analyze".to_string()),
    };
    if let Err(e) = HistoryStore::record(entry, config.cache.max_history_entries) {
        eprintln!("warning: could not update history: {e}");
    }

    let result = DescribeResult {
        status: "success".to_string(),
        provider: provider_name,
        model: model_id,
        input_image: abs_input,
        prompt: prompt_text.to_string(),
        response: outcome.text,
        structured,
        generation_id: outcome.generation_id,
        usage: outcome.usage,
        actual_cost_usd: outcome.cost.cost_usd,
        cost_source: outcome.cost.source.map(str::to_string),
        generation_time_ms: elapsed,
    };

    output::print_json(&result);
    Ok(())
}

/// `--schema` takes inline JSON or a path to a JSON file.
fn load_schema(value: &str) -> Result<serde_json::Value> {
    let text = if value.trim_start().starts_with('{') {
        value.to_string()
    } else {
        std::fs::read_to_string(value).map_err(|e| {
            ImagineError::InvalidArgument(format!("Cannot read schema file {value}: {e}"))
        })?
    };
    let schema: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| ImagineError::InvalidArgument(format!("Invalid JSON schema: {e}")))?;
    if !schema.is_object() {
        return Err(ImagineError::InvalidArgument(
            "JSON schema must be an object".to_string(),
        ));
    }
    Ok(schema)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_from_inline_json_or_file() {
        assert_eq!(
            load_schema(r#"{"type":"object"}"#).unwrap()["type"],
            "object"
        );
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.json");
        std::fs::write(&p, r#"{"type":"object","properties":{}}"#).unwrap();
        assert!(load_schema(p.to_str().unwrap()).unwrap()["properties"].is_object());
        assert_eq!(load_schema("[1]").unwrap_err().exit_code(), 4);
        assert_eq!(load_schema("/nonexistent.json").unwrap_err().exit_code(), 4);
    }
}
