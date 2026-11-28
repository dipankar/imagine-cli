![imagine](assets/header.png)

# imagine

**Give your AI agent the ability to see and create.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Powered by OpenRouter](https://img.shields.io/badge/Powered%20by-OpenRouter-8B5CF6.svg)](https://openrouter.ai/)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![MCP Compatible](https://img.shields.io/badge/MCP-Compatible-green.svg)](https://modelcontextprotocol.io/)

A CLI toolkit for AI agents to generate, edit, and analyze images. Supports 15+ image generation models and 138+ vision models through [OpenRouter](https://openrouter.ai/).

---

## Why imagine?

- **Agent-first** -- JSON output by default, structured errors, deterministic exit codes
- **Cost-aware** -- Estimate costs before generating, track spending over time
- **See and create** -- Generate images, edit photos, *and* analyze images with VLMs
- **Integration-ready** -- MCP server, Claude Code skill, or plain CLI

## Install

```bash
# One-line install (tries release binary, falls back to source build)
curl -fsSL https://raw.githubusercontent.com/dipankar/imagine-cli/main/install.sh | bash

# Or manually from source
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

Exposes 10 tools: `imagine_models_list`, `imagine_models_search`, `imagine_models_info`, `imagine_cost`, `imagine_generate`, `imagine_edit`, `imagine_describe`, `imagine_examples`, `imagine_credits`, `imagine_history`.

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
| `imagine describe` | Analyze/describe an image with a VLM |
| `imagine models list --type vlm` | List 138+ vision language models |
| **Create** | |
| `imagine generate` | Generate an image from a text prompt |
| `imagine edit` | Edit an existing image with AI |
| `imagine models list` | List 15+ image generation models |
| **Plan** | |
| `imagine cost <model>` | Estimate generation cost before committing |
| `imagine credits` | Check remaining API credits |
| `imagine models info <model>` | Model details, pricing, strengths, search keywords |
| `imagine examples [family]` | Browse 58 curated prompts by model family |
| **Track** | |
| `imagine history` | View past generations |
| `imagine history stats` | Cost and usage statistics |
| **Configure** | |
| `imagine config show` | Show current configuration |
| `imagine config set <key> <value>` | Set a config value |
| `imagine mcp` | Run as MCP server over stdio |
| `imagine install-skill` | Install Claude Code skill |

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
```

## Supported Models

### Image Generation (15+)

| Provider | Models |
|----------|--------|
| Google Gemini | 3.1 Flash, 3 Pro, 2.5 Flash -- generation + editing |
| FLUX (Black Forest Labs) | 2-pro, 2-max, 2-flex, 2-klein -- high quality generation |
| OpenAI | GPT-5 Image, GPT-5 Image Mini -- generation + editing |
| ByteDance | Seedream 4.5 -- portraits, character consistency |
| Sourceful | Riverflow V2 (pro, fast, standard) -- text rendering |

### Vision/Analysis (138+)

Google Gemini, OpenAI GPT-5.4, xAI Grok, Mistral, Qwen, NVIDIA Nemotron, and many more. Run `imagine models list --type vlm` for the full list.

## License

MIT
