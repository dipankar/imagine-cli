# Models Commands

The `models` subcommand lets you discover, search, and inspect image generation and vision language models available on OpenRouter.

## models list

List available models with pricing and capability info.

```bash
imagine models list [--type image|vlm|all] [--sort price|name|newest] [--capability edit] [--human] [--refresh]
```

| Flag | Default | Description |
|------|---------|-------------|
| `--type` | `image` | Model type: `image` (generation), `vlm` (vision analysis), `all` |
| `--sort` | `name` | Sort by: `price`, `name`, `newest` |
| `--capability` | -- | Filter: `edit` (models supporting image input + output) |
| `--human` | off | Show a formatted table instead of JSON |
| `--refresh` | off | Force refresh from API, ignoring the local cache |

**Example -- list image models sorted by price:**

```bash
imagine models list --sort price
```

```json
[
  {
    "id": "black-forest-labs/flux.2-klein-4b",
    "name": "FLUX.2 Klein 4B",
    "pricing": {
      "image_per_image": 0.0020
    },
    "supports_image_input": false,
    "supports_image_output": true,
    "supported_aspect_ratios": ["1:1", "16:9", "9:16", "2:3", "3:2", "4:3", "3:4", "21:9", "9:21"],
    "supported_image_sizes": ["1K", "2K", "4K"]
  }
]
```

**Example -- list models that support editing:**

```bash
imagine models list --capability edit
```

**Example -- list VLMs:**

```bash
imagine models list --type vlm --sort price
```

## models search

Search models by name, ID, or description.

```bash
imagine models search <query> [--type image|vlm|all] [--human]
```

| Argument | Description |
|----------|-------------|
| `query` | Search string (matched against ID, name, and description) |
| `--type` | Model type filter (default: `image`) |
| `--human` | Formatted table output |

**Example:**

```bash
imagine models search gemini
```

```json
[
  {
    "id": "google/gemini-3.1-flash-image-preview",
    "name": "Gemini 3.1 Flash (Image Generation Preview)",
    "supports_image_input": true,
    "supports_image_output": true
  },
  {
    "id": "google/gemini-2.5-flash-image-preview",
    "name": "Gemini 2.5 Flash Nano Banana (Image)",
    "supports_image_input": true,
    "supports_image_output": true
  }
]
```

## models info

Get detailed information about a specific model, including capabilities, pricing, strengths, search keywords, and live endpoint performance.

```bash
imagine models info <model_id> [--human]
```

| Argument | Description |
|----------|-------------|
| `model_id` | Full model ID (e.g., `google/gemini-3.1-flash-image-preview`) |
| `--human` | Formatted output |

**Example:**

```bash
imagine models info google/gemini-3.1-flash-image-preview
```

```json
{
  "id": "google/gemini-3.1-flash-image-preview",
  "name": "Gemini 3.1 Flash (Image Generation Preview)",
  "provider": "google",
  "model_family": "Gemini 3.1 Flash",
  "model_variant": "Image Preview",
  "input_modalities": ["text", "image"],
  "output_modalities": ["text", "image"],
  "supports_image_input": true,
  "supports_image_output": true,
  "supports_editing": true,
  "supports_text_output": true,
  "supported_aspect_ratios": ["1:1", "16:9", "9:16", "2:3", "3:2", "4:3", "3:4", "21:9", "9:21", "1:4", "4:1", "1:8", "8:1"],
  "supported_image_sizes": ["0.5K", "1K", "2K", "4K"],
  "pricing": {
    "prompt_per_mtok": 0.00000015,
    "completion_per_mtok": 0.0000006
  },
  "strengths": ["image editing", "multimodal reasoning"],
  "best_for": ["conversational image generation", "iterative editing workflows", "images with text context"],
  "search_keywords": [
    "Gemini 3.1 Flash image generation benchmark",
    "Gemini 3.1 Flash image generation review",
    "Gemini 3.1 Flash image generation vs comparison"
  ],
  "endpoints": [
    {
      "provider": "Google AI Studio",
      "uptime_24h": 99.8,
      "latency_p50_ms": 3200.0,
      "latency_p90_ms": 8500.0,
      "throughput_p50_tps": 45.0
    }
  ]
}
```

!!! tip
    The `search_keywords` field provides ready-made queries for looking up benchmarks and reviews of the model online.

## Model Cache

Model lists are cached locally at `~/.imagine/cache/models.json` and auto-refresh based on the configured TTL (default: 24 hours). Use `--refresh` to force a fresh fetch.
