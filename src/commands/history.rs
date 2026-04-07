use crate::cache::history::HistoryStore;
use crate::errors::Result;
use crate::output;
use serde::Serialize;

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
    if let Some(entry) = store.entries.last() {
        output::print_json(entry);
    } else {
        output::print_json(&serde_json::json!({"message": "No history entries found."}));
    }
    Ok(())
}

pub fn stats() -> Result<()> {
    let store = HistoryStore::load()?;

    let total_generations = store.entries.len();
    let total_edits = store.entries.iter().filter(|e| e.was_edit).count();
    let total_cost: f64 = store
        .entries
        .iter()
        .filter_map(|e| e.cost_usd)
        .sum();

    // Model usage breakdown
    let mut model_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut model_costs: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for entry in &store.entries {
        *model_counts.entry(entry.model.clone()).or_default() += 1;
        if let Some(cost) = entry.cost_usd {
            *model_costs.entry(entry.model.clone()).or_default() += cost;
        }
    }

    let model_breakdown: Vec<ModelUsage> = model_counts
        .into_iter()
        .map(|(model, count)| ModelUsage {
            model: model.clone(),
            count,
            total_cost: model_costs.get(&model).copied(),
        })
        .collect();

    let stats = HistoryStats {
        total_generations,
        total_edits,
        total_cost_usd: total_cost,
        model_breakdown,
    };

    output::print_json(&stats);
    Ok(())
}

#[derive(Serialize)]
struct HistoryStats {
    total_generations: usize,
    total_edits: usize,
    total_cost_usd: f64,
    model_breakdown: Vec<ModelUsage>,
}

#[derive(Serialize)]
struct ModelUsage {
    model: String,
    count: usize,
    total_cost: Option<f64>,
}
