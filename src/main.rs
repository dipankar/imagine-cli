mod api;
mod cache;
mod commands;
mod config;
mod errors;
mod mcp;
mod output;

use clap::{CommandFactory, Parser};
use commands::{Commands, ConfigAction, HistoryAction, ModelsAction};
use errors::{exit, print_error_and_exit};

#[derive(Parser)]
#[command(
    name = "imagine",
    about = "Give your AI agent the ability to see and create. Powered by OpenRouter."
)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[tokio::main]
async fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => handle_parse_error(e),
    };

    if let Err(e) = run(cli).await {
        print_error_and_exit(e);
    }
}

/// `--help`/`--version` print normally (exit 0). Usage errors become the JSON
/// error envelope on stderr with exit code 4 (INVALID_ARGUMENT), consistent
/// with every other error, instead of clap's plain text and exit code 2
/// (which is this CLI's auth-error code).
fn handle_parse_error(e: clap::Error) -> ! {
    use clap::error::ErrorKind;
    match e.kind() {
        ErrorKind::DisplayHelp
        | ErrorKind::DisplayVersion
        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            let _ = e.print();
            std::process::exit(
                if e.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
                    exit::INVALID_ARGUMENT
                } else {
                    exit::OK
                },
            );
        }
        _ => {
            let message = e.kind().as_str().map(str::to_string).unwrap_or_default();
            let detail = e.render().to_string();
            let detail = detail
                .lines()
                .next()
                .unwrap_or_default()
                .trim_start_matches("error: ")
                .to_string();
            let msg = if detail.is_empty() { message } else { detail };
            eprintln!(
                "{}",
                errors::error_json(
                    "INVALID_ARGUMENT",
                    msg,
                    Some("Run 'imagine --help' or 'imagine <command> --help' for usage")
                )
            );
            std::process::exit(exit::INVALID_ARGUMENT);
        }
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
                    commands::models::search(&client, &config, &query, &r#type, human).await?;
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
            dry_run,
        } => {
            let client = openrouter_client(&config, dry_run)?;
            let job = commands::generate::ImageJob {
                prompt: &prompt,
                model: model.as_deref(),
                aspect_ratio: aspect_ratio.as_deref(),
                image_size: size.as_deref(),
                output_path: output.as_deref(),
                seed,
                input: None,
                dry_run,
            };
            commands::generate::run(&client, &config, job).await?;
        }
        Commands::Edit {
            input,
            prompt,
            model,
            aspect_ratio,
            size,
            output,
            dry_run,
        } => {
            let client = openrouter_client(&config, dry_run)?;
            let job = commands::generate::ImageJob {
                prompt: &prompt,
                model: model.as_deref(),
                aspect_ratio: aspect_ratio.as_deref(),
                image_size: size.as_deref(),
                output_path: output.as_deref(),
                seed: None,
                input: Some(&input),
                dry_run,
            };
            commands::generate::run(&client, &config, job).await?;
        }
        Commands::Describe {
            input,
            prompt,
            model,
            dry_run,
        } => {
            let client = openrouter_client(&config, dry_run)?;
            commands::describe::run(
                &client,
                &config,
                &input,
                prompt.as_deref(),
                model.as_deref(),
                dry_run,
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
            ConfigAction::Init { force } => commands::config_cmd::init(force)?,
        },
        Commands::Mcp => {
            mcp::run_server().await?;
        }
        Commands::InstallSkill => {
            commands::install_skill::run()?;
        }
        Commands::Completions { shell } => {
            clap_complete::generate(
                shell,
                &mut Cli::command(),
                "imagine",
                &mut std::io::stdout(),
            );
        }
    }

    Ok(())
}

/// A dry run never sends a billed request, so it doesn't require an API key
/// (the cost estimate is then best-effort).
fn openrouter_client(
    config: &config::Config,
    dry_run: bool,
) -> errors::Result<api::client::OpenRouterClient> {
    let key = match config.api_key() {
        Ok(k) => k,
        Err(_) if dry_run => "",
        Err(e) => return Err(e),
    };
    api::client::OpenRouterClient::new(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("imagine").chain(args.iter().copied()))
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_generate_with_dry_run() {
        let cli = parse(&[
            "generate",
            "--prompt",
            "a cat",
            "--model",
            "m",
            "--seed",
            "3",
            "--dry-run",
        ])
        .unwrap();
        match cli.command {
            Commands::Generate {
                prompt,
                seed,
                dry_run,
                ..
            } => {
                assert_eq!(prompt, "a cat");
                assert_eq!(seed, Some(3));
                assert!(dry_run);
            }
            _ => panic!("wrong command"),
        }
    }

    #[test]
    fn existing_flags_still_parse() {
        assert!(parse(&["edit", "-i", "x.png", "--prompt", "p", "-o", "y.png"]).is_ok());
        assert!(parse(&["models", "list", "--type", "vlm", "--sort", "price", "--human"]).is_ok());
        assert!(parse(&["cost", "m/x", "--aspect-ratio", "16:9", "--size", "2K"]).is_ok());
        assert!(parse(&["history", "stats"]).is_ok());
        assert!(parse(&["config", "init"]).is_ok());
        assert!(parse(&["completions", "zsh"]).is_ok());
    }

    #[test]
    fn usage_errors_are_reported() {
        assert!(parse(&["generate"]).is_err());
        assert!(parse(&["generate", "--prompt", "x", "--seed", "abc"]).is_err());
        assert!(parse(&["completions", "tcsh"]).is_err());
    }
}
