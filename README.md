![imagine - AI Image Generation CLI](assets/header.png)

# imagine

Image generation CLI for AI agents, powered by [OpenRouter](https://openrouter.ai/).

`imagine` is designed to be used by AI agents (Claude Code, Codex, etc.) as a tool for image generation and editing. It outputs JSON by default, provides rich model metadata and cost estimates, and supports the full range of OpenRouter image models.

## Quick Start

```bash
# Build
cargo build --release

# Set your API key
export OPENROUTER_API_KEY="sk-or-..."

# List available image models
imagine models list

# Get cost estimate before generating
imagine cost google/gemini-3.1-flash-image-preview --size 2K --aspect-ratio 16:9

# Generate an image
imagine generate --model google/gemini-3.1-flash-image-preview \
  --prompt "A serene mountain landscape at dawn" \
  --aspect-ratio 16:9 --size 2K --output mountain.png

# Edit an existing image
imagine edit --model google/gemini-3.1-flash-image-preview \
  --input mountain.png --prompt "Add northern lights to the sky" \
  --output mountain_aurora.png
```

## Commands

| Command | Description |
|---------|-------------|
| `imagine models list` | List all image generation models with pricing |
| `imagine models search <query>` | Search models by name/description |
| `imagine models info <model_id>` | Detailed info about a specific model |
| `imagine cost <model_id>` | Estimate generation cost |
| `imagine generate` | Generate an image from a text prompt |
| `imagine edit` | Edit an existing image with AI |
| `imagine history` | View past generations |
| `imagine history last` | Show the last generation |
| `imagine history stats` | Cost and usage statistics |
| `imagine config show` | Show current configuration |
| `imagine config set <key> <value>` | Set a config value |
| `imagine config init` | Create default config file |

## Output Format

All commands output JSON by default for machine consumption. Use `--human` for formatted output where supported.

```bash
# JSON (default, for agents)
imagine models list

# Human-readable table
imagine models list --human
```

## Configuration

Config file: `~/.imagine/config.toml`

```toml
[api]
api_key = "sk-or-..."    # or use OPENROUTER_API_KEY env var

[defaults]
model = "google/gemini-3.1-flash-image-preview"
aspect_ratio = "1:1"
image_size = "1K"
output_directory = "."

[cache]
models_ttl_hours = 24
max_history_entries = 1000
```

Config keys for `imagine config set`: `api_key`, `default_model`, `aspect_ratio`, `image_size`, `output_directory`, `models_ttl_hours`, `max_history_entries`.

## Supported Models

Query live models with `imagine models list`. Current image generation models on OpenRouter include:

- **Google Gemini** (3.1 Flash, 2.5 Flash) - text+image generation and editing
- **FLUX** (2-pro, 2-flex, 2-klein, 2-max) - image generation
- **OpenAI GPT-5 Image** - text+image generation
- **ByteDance Seedream** - image generation
- **Sourceful Riverflow** - image generation with text rendering

## Aspect Ratios & Sizes

**Aspect ratios**: `1:1`, `16:9`, `9:16`, `2:3`, `3:2`, `4:3`, `3:4`, `21:9`, `9:21`
Extended (Gemini 3.1 only): `1:4`, `4:1`, `1:8`, `8:1`

**Image sizes**: `0.5K`, `1K` (default), `2K`, `4K`

## Error Handling

Errors output as JSON to stderr with specific exit codes:

| Exit Code | Meaning |
|-----------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Authentication error |
| 3 | API/HTTP error |
| 4 | Invalid arguments |

## Data Storage

- Config: `~/.imagine/config.toml`
- Model cache: `~/.imagine/cache/models.json` (auto-refreshes after TTL)
- History: `~/.imagine/history.json`
- Generated images get a `.json` sidecar with full metadata

## License

MIT
