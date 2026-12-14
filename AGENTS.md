# AGENTS.md

Guidance for coding agents (and humans) working on imagine-cli: a CLI and MCP server that lets AI agents generate, edit and analyse images via OpenRouter or a local Ollama. The crate is `imagine-api`; the binary is `imagine`.

## Commands

There is no CI workflow yet (see the open CI issue). Run these from the repository root before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release        # binary at target/release/imagine
```

Tests never call OpenRouter or Ollama. `tests/cli.rs` runs the binary against a `wiremock` server by setting `OPENROUTER_BASE_URL`, a fake `OPENROUTER_API_KEY`, `IMAGINE_MAX_RETRIES=0` and a temporary `IMAGINE_HOME`; unit tests live next to the code. Always use a temporary `IMAGINE_HOME` in tests so nothing touches `~/.imagine`.

User docs: `documentation/` (MkDocs). Design notes: `docs/ARCHITECTURE.md`, `docs/SPEC.md`, `docs/API_REFERENCE.md`.

## Layout

- `src/main.rs`: entry point, command dispatch, clap parse-error handling
- `src/commands/mod.rs`: clap definitions; one file per command (`generate`, `describe`, `models`, `cost`, `credits`, `history`, `examples`, `config_cmd`, `install_skill`)
- `src/providers/`: provider routing (`mod.rs`), OpenRouter (`openrouter.rs`) and Ollama (`ollama.rs`)
- `src/api/`: OpenRouter HTTP client with retries (`client.rs`), request/response types (`types.rs`), image file handling (`image.rs`)
- `src/cache/`: model catalogue cache and generation history (`history.rs`, with a lock file for concurrent writers)
- `src/mcp/`: MCP server over stdio (`mod.rs`, built with rmcp), tool argument types (`tools.rs`), error wrapping (`runner.rs`)
- `src/errors.rs`: error types, error codes, exit codes and the JSON error envelope
- `src/config.rs`: config file and `IMAGINE_*` environment variables
- `data/examples.json`: bundled prompt examples (embedded with `include_str!`)
- `.claude/skills/imagine/SKILL.md`: the agent skill installed by `imagine install-skill` (embedded with `include_str!`)

## Conventions

The CLIs in this family share a contract: JSON results on stdout; errors on stderr as `{"error": {"code", "message", "hint"}}`; exit codes `0` ok, `1` general, `2` usage, `3` auth, `4` not found, `5` rate limited, `6` network; retries with backoff; `--dry-run` for writes.

imagine-cli follows the output and error-shape parts: JSON is the default output (`--human` gives tables on some commands), every error, including clap usage errors, is the JSON envelope on stderr, and `generate`, `edit` and `describe` have `--dry-run`. Its **exit codes differ**: `2` = auth, `3` = API error, `4` = invalid argument (`exit` in `src/errors.rs`). Don't change them in passing: that's issue #12, decided across all the CLIs in https://github.com/dipankar/.github/discussions/3.

Other rules:

- stdout carries only the JSON result; it is also the MCP stdio stream in `imagine mcp`.
- Billed calls (`POST /chat/completions`) are not retried on ambiguous failures; keep it that way so users aren't charged twice.
- Never print a full API key; use the redaction helpers in `src/config.rs`.
- Add a test with each change.

## Don't touch

- `README.md`, the crate name and the version in `Cargo.toml` (renaming and releases are the maintainer's call, see issue #11).
- `install.sh` release logic, unless the issue is about it.
- Real credentials: never commit API keys and never call the real OpenRouter API from tests.

## Picking work

Open issues labelled `agent-ready` name the files involved and say what "done" means. Find them on the roadmap board: https://github.com/users/dipankar/projects/4 (or filter this repository's issues by the `agent-ready` label). Comment on the issue to claim it, keep the pull request to one issue, and say in the PR how you tested it.

Contributing guide: https://github.com/dipankar/.github/blob/main/CONTRIBUTING.md
