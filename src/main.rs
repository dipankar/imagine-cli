mod api;
mod cache;
mod commands;
mod config;
mod errors;
mod mcp;
mod output;
mod providers;

use clap::{CommandFactory, Parser};
use commands::{Commands, ConfigAction, HistoryAction, ModelsAction};
use errors::{exit, print_error_and_exit};

#[derive(Parser)]
#[command(
    name = "imagine",
    about = "Give your AI agent the ability to see and create. Hosted models via OpenRouter, local vision via Ollama."
)]
#[command(version)]
struct Cli {
    /// Provider: openrouter (default; hosted catalogue) or ollama (local vision models)
    #[arg(long, global = true, env = "IMAGINE_PROVIDER", value_enum)]
    provider: Option<providers::ProviderKind>,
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
    let kind = providers::ProviderKind::resolve(cli.provider, &config)?;

    match cli.command {
        Commands::Models { action } => {
            let provider = providers::AnyProvider::build(kind, &config, false)?;
            match action {
                ModelsAction::List {
                    r#type,
                    sort,
                    capability,
                    human,
                    refresh,
                } => {
                    let model_kind = commands::models::default_kind(kind, r#type.as_deref());
                    commands::models::list(
                        &provider,
                        &config,
                        model_kind,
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
                    let model_kind = commands::models::default_kind(kind, r#type.as_deref());
                    commands::models::search(&provider, &config, &query, model_kind, human).await?;
                }
                ModelsAction::Info { model_id, human } => {
                    commands::models::info(&provider, &config, &model_id, human).await?;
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
            let provider = providers::AnyProvider::build(kind, &config, false)?;
            commands::cost::estimate(
                &provider,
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
            routing,
        } => {
            let provider = providers::AnyProvider::build(kind, &config, dry_run)?;
            let job = commands::generate::ImageJob {
                prompt: &prompt,
                model: model.as_deref(),
                aspect_ratio: aspect_ratio.as_deref(),
                image_size: size.as_deref(),
                output_path: output.as_deref(),
                seed,
                input: None,
                dry_run,
                routing: routing.resolve(&config),
            };
            commands::generate::run(&provider, &config, job).await?;
        }
        Commands::Edit {
            input,
            prompt,
            model,
            aspect_ratio,
            size,
            output,
            dry_run,
            routing,
        } => {
            let provider = providers::AnyProvider::build(kind, &config, dry_run)?;
            let job = commands::generate::ImageJob {
                prompt: &prompt,
                model: model.as_deref(),
                aspect_ratio: aspect_ratio.as_deref(),
                image_size: size.as_deref(),
                output_path: output.as_deref(),
                seed: None,
                input: Some(&input),
                dry_run,
                routing: routing.resolve(&config),
            };
            commands::generate::run(&provider, &config, job).await?;
        }
        Commands::Describe {
            input,
            prompt,
            model,
            fields,
            schema,
            dry_run,
            routing,
        } => {
            let provider = providers::AnyProvider::build(kind, &config, dry_run)?;
            let job = commands::describe::DescribeJob {
                input: &input,
                prompt: prompt.as_deref(),
                model: model.as_deref(),
                fields,
                schema: schema.as_deref(),
                dry_run,
                routing: routing.resolve(&config),
            };
            commands::describe::run(&provider, &config, job).await?;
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
        Commands::Account => {
            use providers::Provider;
            let provider = providers::AnyProvider::build(kind, &config, false)?;
            output::print_json(&provider.account().await?);
        }
        Commands::Credits { human } => {
            let provider = providers::AnyProvider::build(kind, &config, false)?;
            let openrouter = provider.openrouter().ok_or_else(|| {
                errors::ImagineError::Unsupported(
                    "Credits are an OpenRouter feature; Ollama runs locally at no cost. \
                     Use 'imagine account' to check Ollama."
                        .to_string(),
                )
            })?;
            commands::credits::run(&openrouter.client, human).await?;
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

    #[test]
    fn provider_and_routing_flags_parse() {
        let cli = parse(&[
            "analyze",
            "-i",
            "x.png",
            "--provider",
            "ollama",
            "--fields",
            "subject,mood",
        ])
        .unwrap();
        assert_eq!(cli.provider, Some(providers::ProviderKind::Ollama));
        match cli.command {
            Commands::Describe { fields, .. } => assert_eq!(fields, ["subject", "mood"]),
            _ => panic!("analyze should alias describe"),
        }

        let cli = parse(&[
            "generate",
            "--prompt",
            "p",
            "--fallback-model",
            "a/b",
            "--fallback-model",
            "c/d",
            "--provider-order",
            "x,y",
            "--no-provider-fallbacks",
            "--data-collection",
            "deny",
            "--provider-sort",
            "price",
        ])
        .unwrap();
        let Commands::Generate { routing, .. } = cli.command else {
            panic!("wrong command")
        };
        let r = routing.resolve(&config::Config::default());
        assert_eq!(r.fallback_models, ["a/b", "c/d"]);
        assert_eq!(r.preferences.order, Some(vec!["x".into(), "y".into()]));
        assert_eq!(r.preferences.allow_fallbacks, Some(false));
        assert_eq!(r.preferences.data_collection.as_deref(), Some("deny"));
        assert_eq!(r.preferences.sort.as_deref(), Some("price"));

        assert!(parse(&["generate", "--prompt", "p", "--data-collection", "maybe"]).is_err());
        assert!(parse(&["models", "list", "--provider", "dalle"]).is_err());
    }

    #[test]
    fn config_routing_applies_when_flags_absent() {
        let mut cfg = config::Config::default();
        cfg.openrouter.data_collection = Some("deny".into());
        cfg.openrouter.fallback_models = vec!["z/z".into()];
        let r = commands::RoutingArgs::default().resolve(&cfg);
        assert_eq!(r.preferences.data_collection.as_deref(), Some("deny"));
        assert_eq!(r.fallback_models, ["z/z"]);
        assert_eq!(r.preferences.allow_fallbacks, None);
    }
}
