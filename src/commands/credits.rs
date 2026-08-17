use crate::api::client::OpenRouterClient;
use crate::errors::Result;
use crate::output;
use serde::Serialize;

pub async fn run(client: &OpenRouterClient, human: bool) -> Result<()> {
    let credits = client.get_credits().await?;
    let remaining = credits.data.total_credits - credits.data.total_usage;

    let output_data = CreditsOutput {
        total_credits: credits.data.total_credits,
        total_usage: credits.data.total_usage,
        remaining,
    };

    if human {
        println!("Credits");
        println!("───────");
        println!("Total:     ${:.6}", output_data.total_credits);
        println!("Used:      ${:.6}", output_data.total_usage);
        println!("Remaining: ${:.6}", remaining);
    } else {
        output::print_json(&output_data);
    }

    Ok(())
}

#[derive(Serialize)]
struct CreditsOutput {
    total_credits: f64,
    total_usage: f64,
    remaining: f64,
}
