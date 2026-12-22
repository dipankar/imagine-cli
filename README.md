![imagine](assets/header.png)

# imagine

**Give your AI agent the ability to see and create.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

A CLI, MCP server and Claude Code skill that let AI agents generate, edit, and analyze images through [OpenRouter](https://openrouter.ai/), and analyze images locally with [Ollama](https://ollama.com/). Model lists are fetched live, so you can use any of OpenRouter's image generation models (Gemini, FLUX, GPT-5 Image, Seedream, Riverflow) and vision-capable models, or any vision model installed in Ollama.

Unofficial. Not affiliated with or endorsed by OpenRouter or Ollama. Hosted models need your own OpenRouter API key.

---

## Why imagine?

- **Agent-first** -- JSON output by default, structured errors, deterministic exit codes
- **Cost-aware** -- Estimate costs before generating; record the billed cost of every call in a local ledger
- **See and create** -- Generate images, edit photos, *and* analyze images with VLMs
- **Integration-ready** -- MCP server, Claude Code skill, or plain CLI

## Install

Requires a Rust toolchain ([rustup.rs](https://rustup.rs)). There are no prebuilt release binaries yet, so every method builds from source.

```bash
# With cargo
cargo install --git https://github.com/dipankar/imagine-cli

# Or with the install script (clones, builds, and copies `imagine` to ~/.local/bin)
curl -fsSL https://raw.githubusercontent.com/dipankar/imagine-cli/main/install.sh | bash

# Or manually
git clone https://github.com/dipankar/imagine-cli.git && cd imagine-cli
cargo build --release && cp target/release/imagine ~/.local/bin/
```

## Quick Start

```bash
# Set your API key
export OPENROUTER_API_KEY="sk-or-..."

# Generate an image
imagine generate --model google/gemini-3.1-flash-image-preview \
  --prompt "A watercolor painting of Tokyo at night" \
  --aspect-ratio 16:9 --size 2K --output tokyo.png

# Analyze an image with a VLM
imagine describe --input tokyo.png --prompt "What style is this painting?"

# Edit an image
imagine edit --model google/gemini-3.1-flash-image-preview \
  --input tokyo.png --prompt "Add cherry blossoms in the foreground" \
  --output tokyo_spring.png
```

## Providers

| Provider | Use it for | Notes |
|----------|-----------|-------|
| `openrouter` (default) | Generation, editing and analysis with hosted models | Billed; supports fallback models and provider routing (`--fallback-model`, `--data-collection deny`, `--provider-sort price`, ...) |
| `ollama` | Private, local image analysis | Free; needs a running Ollama and a vision model (e.g. `ollama pull qwen2.5vl`). Ollama's API cannot generate images, so `generate`/`edit` report `UNSUPPORTED_BY_PROVIDER` |

```bash
imagine analyze --provider ollama --input photo.jpg --fields subject,setting
```

Select with `--provider`, `IMAGINE_PROVIDER`, or `imagine config set provider ollama`. See [Providers](documentation/docs/providers.md).

## Integration

### MCP Server

Run `imagine` as an MCP tool provider for Claude Desktop, Claude Code, or any MCP client:

```json
{
  "mcpServers": {
    "imagine": {
      "command": "/path/to/imagine",
      "args": ["mcp"],
      "env": { "OPENROUTER_API_KEY": "sk-or-..." }
    }
  }
}
```

Exposes 11 tools: `imagine_models_list`, `imagine_models_search`, `imagine_models_info`, `imagine_cost`, `imagine_generate`, `imagine_edit`, `imagine_describe`, `imagine_account`, `imagine_examples`, `imagine_credits`, `imagine_history`. Most take an optional `provider`.

### Claude Code Skill

```bash
imagine install-skill
```

Installs a skill to `~/.claude/skills/imagine/SKILL.md` that teaches Claude Code how to use imagine for image tasks -- model discovery, cost estimation, generation, editing, and vision analysis.

### Direct CLI

All commands output JSON by default. Use `--human` for formatted tables.

## Commands

| Command | Description |
|---------|-------------|
| **See** | |
| `imagine describe` (or `analyze`) | Analyze/describe an image with a VLM; `--fields` for JSON output |
| `imagine models list --type vlm` | List vision language models available on OpenRouter |
| **Create** | |
| `imagine generate` | Generate an image from a text prompt |
| `imagine edit` | Edit an existing image with AI |
| `imagine models list` | List image generation models available on OpenRouter |
| **Plan** | |
| `imagine cost <model>` | Estimate generation cost before committing |
| `imagine account` | Key limits, usage and credits (OpenRouter) or Ollama status |
| `imagine credits` | Check remaining OpenRouter credits |
| `imagine models info <model>` | Model details, pricing, strengths, search keywords |
| `imagine examples [family]` | Browse 58 curated prompts by model family |
| **Track** | |
| `imagine history` | Spend ledger: generations, edits and analyses |
| `imagine history stats` | Cost and usage by model and provider |
| **Configure** | |
| `imagine config show` | Show current configuration |
| `imagine config set <key> <value>` | Set a config value |
| `imagine mcp` | Run as MCP server over stdio |
| `imagine install-skill` | Install Claude Code skill |
| `imagine completions <shell>` | Print a shell completion script |

Errors are a JSON object on stderr (`{"error": {"code", "message", "hint"}}`) with exit codes 0 ok, 1 general, 2 auth, 3 API, 4 invalid arguments, 5 rate limited, 6 network/timeout. `generate`, `edit` and `describe` accept `--dry-run` to print the request and a cost estimate without calling the API. See [agent usage](documentation/docs/integration/agent-usage.md).

## Prompt Examples

58 curated prompts across 5 model families, sourced from official docs, Reddit, PromptHero, and community galleries — each with a source URL.

```bash
# Browse all families with prompting style guides
imagine examples

# Get examples for a specific model family
imagine examples flux
imagine examples gemini

# Filter by category or tag
imagine examples --category portrait
imagine examples --tag photorealistic

# Random inspiration
imagine examples flux --random
```

Families: **FLUX** (12), **Gemini** (12), **GPT** (12), **Seedream** (11), **Riverflow** (11). Categories include photography, illustration, portrait, landscape, product, typography, abstract, and concept art.

## Model Discovery

```bash
# Image generation models sorted by price
imagine models list --sort price

# Vision/analysis models (VLMs)
imagine models list --type vlm

# Models that support image editing
imagine models list --capability edit

# Detailed model info with search keywords for benchmarks
imagine models info google/gemini-3.1-flash-image-preview

# Search by name
imagine models search flux
```

## Configuration

Config file: `~/.imagine/config.toml`

```toml
[api]
api_key = "sk-or-..."    # or OPENROUTER_API_KEY env var

[defaults]
model = "google/gemini-3.1-flash-image-preview"
vlm_model = "google/gemini-2.5-flash"
aspect_ratio = "1:1"
image_size = "1K"
output_directory = "."

[cache]
models_ttl_hours = 24
max_history_entries = 1000

[openrouter]                # optional routing preferences
data_collection = "deny"
sort = "price"

[ollama]
host = "http://localhost:11434"   # or OLLAMA_HOST
```

## Supported Models

Models come from OpenRouter's live catalogue, so the set changes over time. At the time of writing these included:

### Image Generation

| Provider | Models |
|----------|--------|
| Google Gemini | 3.1 Flash, 3 Pro, 2.5 Flash -- generation + editing |
| FLUX (Black Forest Labs) | 2-pro, 2-max, 2-flex, 2-klein -- high quality generation |
| OpenAI | GPT-5 Image, GPT-5 Image Mini -- generation + editing |
| ByteDance | Seedream 4.5 -- portraits, character consistency |
| Sourceful | Riverflow V2 (pro, fast, standard) -- text rendering |

### Vision/Analysis

Over a hundred vision-capable models at the time of writing, including Google Gemini, OpenAI GPT-5.4, xAI Grok, Mistral, Qwen, NVIDIA Nemotron, and many more. Run `imagine models list --type vlm` for the full list.

## Documentation

More detail lives in [`documentation/docs/`](documentation/docs/index.md) (command reference, MCP and skill integration, data types) and [`docs/`](docs/) (architecture and spec).

## Releasing

Move the `[Unreleased]` entries in `CHANGELOG.md` under a new `## [X.Y.Z] - YYYY-MM-DD` heading, bump the version in `Cargo.toml`, and merge that to `main`.
Then tag the merge commit and push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.
The release workflow creates the GitHub Release with that `CHANGELOG.md` section as its notes, and fails if the section is missing.

## License

MIT. See [LICENSE](LICENSE).
