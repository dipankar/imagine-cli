use crate::api::types::HistoryEntry;
use crate::cache::history::HistoryStore;
use crate::errors::Result;
use crate::output;
use serde::Serialize;
use std::collections::BTreeMap;

pub fn list(limit: usize, model_filter: Option<&str>) -> Result<()> {
    let store = HistoryStore::load()?;
    let mut entries = store.entries;

    if let Some(filter) = model_filter {
        let filter_lower = filter.to_lowercase();
        entries.retain(|e| e.model.to_lowercase().contains(&filter_lower));
    }

    // Show most recent first
    entries.reverse();
    entries.truncate(limit);

    output::print_json(&entries);
    Ok(())
}

pub fn last() -> Result<()> {
    let store = HistoryStore::load()?;
    // The most recent generation or edit (analyses are listed by `history`).
    if let Some(entry) = store.entries.iter().rev().find(|e| !e.is_analysis()) {
        output::print_json(entry);
    } else {
        output::print_json(&serde_json::json!({"message": "No history entries found."}));
    }
    Ok(())
}

pub fn stats() -> Result<()> {
    let store = HistoryStore::load()?;
    output::print_json(&compute_stats(&store.entries));
    Ok(())
}

/// Aggregates spend. `total_cost_usd` only sums entries whose billed cost is
/// known; `entries_without_cost` says how many are missing, so callers can
/// tell when the total is a lower bound.
fn compute_stats(entries: &[HistoryEntry]) -> HistoryStats {
    let mut by_model: BTreeMap<&str, (usize, Option<f64>)> = BTreeMap::new();
    let mut by_provider: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    for e in entries {
        let p = by_provider
            .entry(e.provider.as_deref().unwrap_or("openrouter"))
            .or_insert((0, 0.0));
        p.0 += 1;
        p.1 += e.cost_usd.unwrap_or(0.0);
        let slot = by_model.entry(e.model.as_str()).or_insert((0, None));
        slot.0 += 1;
        if let Some(c) = e.cost_usd {
            slot.1 = Some(slot.1.unwrap_or(0.0) + c);
        }
    }
    let mut model_breakdown: Vec<ModelUsage> = by_model
        .into_iter()
        .map(|(model, (count, total_cost))| ModelUsage {
            model: model.to_string(),
            count,
            total_cost,
        })
        .collect();
    // Most used first; ties broken by name for stable output.
    model_breakdown.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.model.cmp(&b.model)));

    HistoryStats {
        total_generations: entries.iter().filter(|e| !e.is_analysis()).count(),
        total_analyses: entries.iter().filter(|e| e.is_analysis()).count(),
        total_edits: entries.iter().filter(|e| e.was_edit).count(),
        // fold from +0.0: `f64::sum` of an empty iterator yields -0.0.
        total_cost_usd: entries
            .iter()
            .filter_map(|e| e.cost_usd)
            .fold(0.0, |acc, c| acc + c),
        entries_without_cost: entries.iter().filter(|e| e.cost_usd.is_none()).count(),
        model_breakdown,
        provider_breakdown: by_provider
            .into_iter()
            .map(|(provider, (count, total_cost))| ProviderUsage {
                provider: provider.to_string(),
                count,
                total_cost,
            })
            .collect(),
    }
}

#[derive(Serialize)]
struct HistoryStats {
    /// Generations and edits (not analyses).
    total_generations: usize,
    total_analyses: usize,
    total_edits: usize,
    total_cost_usd: f64,
    entries_without_cost: usize,
    model_breakdown: Vec<ModelUsage>,
    provider_breakdown: Vec<ProviderUsage>,
}

#[derive(Serialize)]
struct ProviderUsage {
    provider: String,
    count: usize,
    /// Sum of known costs (entries without a cost count as 0).
    total_cost: f64,
}

#[derive(Serialize)]
struct ModelUsage {
    model: String,
    count: usize,
    total_cost: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(model: &str, cost: Option<f64>, was_edit: bool) -> HistoryEntry {
        HistoryEntry {
            id: "x".into(),
            timestamp: "t".into(),
            model: model.into(),
            prompt: "p".into(),
            aspect_ratio: "1:1".into(),
            image_size: "1K".into(),
            output_path: None,
            cost_usd: cost,
            was_edit,
            source_image: None,
            status: "success".into(),
            provider: None,
            kind: None,
        }
    }

    #[test]
    fn stats_sum_known_costs_and_count_unknown() {
        let entries = vec![
            entry("b/model", Some(0.04), false),
            entry("a/model", Some(0.01), true),
            entry("b/model", None, false),
            entry("a/model", Some(0.02), false),
            entry("c/model", None, false),
        ];
        let s = compute_stats(&entries);
        assert_eq!(s.total_generations, 5);
        assert_eq!(s.total_edits, 1);
        assert!((s.total_cost_usd - 0.07).abs() < 1e-12);
        assert_eq!(s.entries_without_cost, 2);
        let order: Vec<_> = s.model_breakdown.iter().map(|m| m.model.as_str()).collect();
        assert_eq!(order, ["a/model", "b/model", "c/model"]);
        assert!((s.model_breakdown[0].total_cost.unwrap() - 0.03).abs() < 1e-12);
        assert_eq!(s.model_breakdown[1].total_cost, Some(0.04));
        assert_eq!(s.model_breakdown[2].total_cost, None);
    }

    #[test]
    fn analyses_and_providers_are_counted_separately() {
        let mut local = entry("qwen2.5vl:7b", Some(0.0), false);
        local.provider = Some("ollama".into());
        local.kind = Some("analyze".into());
        let mut remote = entry("google/gemini-2.5-flash", Some(0.001), false);
        remote.provider = Some("openrouter".into());
        remote.kind = Some("analyze".into());
        let entries = vec![entry("a/img", Some(0.04), false), local, remote];
        let s = compute_stats(&entries);
        assert_eq!((s.total_generations, s.total_analyses), (1, 2));
        assert!((s.total_cost_usd - 0.041).abs() < 1e-12);
        let providers: Vec<_> = s
            .provider_breakdown
            .iter()
            .map(|p| (p.provider.as_str(), p.count))
            .collect();
        assert_eq!(providers, [("ollama", 1), ("openrouter", 2)]);
        assert_eq!(s.provider_breakdown[0].total_cost, 0.0);
    }

    #[test]
    fn empty_history_has_zero_spend() {
        let s = compute_stats(&[]);
        assert_eq!((s.total_generations, s.total_cost_usd), (0, 0.0));
        assert!(
            s.total_cost_usd.is_sign_positive(),
            "serializes as 0.0, not -0.0"
        );
    }
}
