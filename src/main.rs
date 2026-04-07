mod api;
mod cache;
mod commands;
mod config;
mod errors;
mod mcp;
mod output;

use clap::Parser;
use commands::{Commands, ConfigAction, HistoryAction, ModelsAction};
use errors::print_error_and_exit;

#[derive(Parser)]
#[command(name = "imagine", about = "Give your AI agent the ability to see and create. Powered by OpenRouter.")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli).await {
        print_error_and_exit(e);
    }
}

async fn run(cli: Cli) -> errors::Result<()> {
    let mut config = config::Config::load()?;

    match cli.command {
        Commands::Models { action } => {
            let client = api::client::OpenRouterClient::new(config.api_key()?)?;
            match action {
                ModelsAction::List {
                    r#type,
                    sort,
                    capability,
                    human,
                    refresh,
                } => {
                    commands::models::list(
                        &client,
                        &config,
                        &r#type,
                        &sort,
                        capability.as_deref(),
                        human,
                        refresh,
                    )
                    .await?;
                }
                ModelsAction::Search {
                    query,
                    r#type,
                    human,
                } => {
                    commands::models::search(&client, &config, &query, &r#type, human)
                        .await?;
                }
                ModelsAction::Info { model_id, human } => {
                    commands::models::info(&client, &config, &model_id, human).await?;
                }
            }
        }
        Commands::Cost {
            model_id,
            aspect_ratio,
            size,
            prompt,
            human,
        } => {
            let client = api::client::OpenRouterClient::new(config.api_key()?)?;
            commands::cost::estimate(
                &client,
                &config,
                &model_id,
                aspect_ratio.as_deref(),
                size.as_deref(),
                prompt.as_deref(),
                human,
            )
            .await?;
        }
        Commands::Generate {
            prompt,
            model,
            aspect_ratio,
            size,
            output,
            seed,
        } => {
            let client = api::client::OpenRouterClient::new(config.api_key()?)?;
            commands::generate::run(
                &client,
                &config,
                &prompt,
                model.as_deref(),
                aspect_ratio.as_deref(),
                size.as_deref(),
                output.as_deref(),
                seed,
            )
            .await?;
        }
        Commands::Edit {
            input,
            prompt,
            model,
            aspect_ratio,
            size,
            output,
        } => {
            let client = api::client::OpenRouterClient::new(config.api_key()?)?;
            commands::edit::run(
                &client,
                &config,
                &input,
                &prompt,
                model.as_deref(),
                aspect_ratio.as_deref(),
                size.as_deref(),
                output.as_deref(),
            )
            .await?;
        }
        Commands::Describe {
            input,
            prompt,
            model,
        } => {
            let client = api::client::OpenRouterClient::new(config.api_key()?)?;
            commands::describe::run(
                &client,
                &config,
                &input,
                prompt.as_deref(),
                model.as_deref(),
            )
            .await?;
        }
        Commands::Examples {
            family,
            tag,
            category,
            random,
            refresh,
        } => {
            if refresh {
                commands::examples::refresh()?;
            } else {
                commands::examples::run(
                    family.as_deref(),
                    tag.as_deref(),
                    category.as_deref(),
                    random,
                )?;
            }
        }
        Commands::History {
            action,
            limit,
            model,
        } => match action {
            Some(HistoryAction::Last) => commands::history::last()?,
            Some(HistoryAction::Stats) => commands::history::stats()?,
            None => commands::history::list(limit, model.as_deref())?,
        },
        Commands::Credits { human } => {
            let client = api::client::OpenRouterClient::new(config.api_key()?)?;
            commands::credits::run(&client, human).await?;
        }
        Commands::Config { action } => match action {
            ConfigAction::Show => commands::config_cmd::show(&config)?,
            ConfigAction::Set { key, value } => {
                commands::config_cmd::set(&mut config, &key, &value)?
            }
            ConfigAction::Init => commands::config_cmd::init()?,
        },
        Commands::Mcp => {
            mcp::run_server().await?;
        }
        Commands::InstallSkill => {
            commands::install_skill::run()?;
        }
    }

    Ok(())
}
