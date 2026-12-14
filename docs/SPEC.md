# imagine CLI Specification

## Overview

`imagine` is a command-line tool for AI image generation and editing via the OpenRouter API. It is designed as a tool for AI agents, outputting structured JSON for machine consumption.

## Global Behavior

- All commands output JSON to stdout by default
- Errors output as JSON to stderr
- `--human` flag enables human-readable output (where supported)
- Exit codes: 0 (success), 1 (general), 2 (auth), 3 (API), 4 (invalid args), 5 (rate limited), 6 (network/timeout)
- Config resolution: CLI flag > env var > config file

## Commands

### `imagine models list`

List all available image generation models.

**Flags:**
- `--sort <price|name|newest>` (default: `name`)
- `--capability <edit>` — filter to models supporting image input
- `--human` — formatted table output
- `--refresh` — bypass cache, fetch fresh from API

**Output:** JSON array of `ImageModel` objects.

### `imagine models search <query>`

Search models by name, ID, or description substring.

**Flags:**
- `--human` — formatted table output

**Output:** JSON array of matching `ImageModel` objects.

### `imagine models info <model_id>`

Get detailed information about a specific model.

**Flags:**
- `--human` — formatted output

**Output:** Single `ImageModel` object.

### `imagine cost <model_id>`

Estimate the cost of generating an image.

**Flags:**
- `--aspect-ratio <ratio>` — default from config
- `--size <0.5K|1K|2K|4K>` — default from config
- `--prompt <text>` — used to estimate input token cost
- `--human` — formatted output

**Output:** `CostEstimate` object with breakdown.

### `imagine generate`

Generate an image from a text prompt.

**Flags (required):**
- `--prompt <text>` — image description

**Flags (optional):**
- `--model <model_id>` — defaults to config `default_model`
- `--aspect-ratio <ratio>` — defaults to config
- `--size <0.5K|1K|2K|4K>` — defaults to config
- `-o, --output <path>` — output file path (auto-generated if omitted)
- `--seed <int>` — for reproducibility

**Output:** `GenerationResult` object with file path, cost, timing.

**Side effects:**
- Saves image to disk
- Saves `.json` metadata sidecar alongside image
- Appends to history

### `imagine edit`

Edit an existing image using AI.

**Flags (required):**
- `-i, --input <path>` — path to source image (PNG, JPEG, WebP, GIF)
- `--prompt <text>` — editing instructions

**Flags (optional):**
- `--model <model_id>` — must support image input
- `--aspect-ratio <ratio>`
- `--size <0.5K|1K|2K|4K>`
- `-o, --output <path>`

**Output:** `GenerationResult` object with `was_edit: true`.

### `imagine history`

List recent generations.

**Flags:**
- `--limit <n>` — number of entries (default: 20)
- `--model <filter>` — filter by model name substring

**Output:** JSON array of `HistoryEntry` objects (newest first).

### `imagine history last`

Show the most recent generation.

**Output:** Single `HistoryEntry` object.

### `imagine history stats`

Show cost and usage statistics.

**Output:** `HistoryStats` object with totals and per-model breakdown.

### `imagine config show`

Dump current configuration.

**Output:** Full `Config` object as JSON.

### `imagine config set <key> <value>`

Set a configuration value and save to disk.

**Valid keys:** `api_key`, `default_model`, `aspect_ratio`, `image_size`, `output_directory`, `models_ttl_hours`, `max_history_entries`

**Output:** Confirmation JSON with key and value.

### `imagine config init`

Create a default configuration file at `~/.imagine/config.toml`.

**Output:** Confirmation JSON with file path.

## Data Types

### ImageModel
```json
{
  "id": "string",
  "name": "string",
  "description": "string | null",
  "pricing": {
    "prompt_per_mtok": "number | null",
    "completion_per_mtok": "number | null",
    "image_per_image": "number | null",
    "request_flat": "number | null"
  },
  "input_modalities": ["string"],
  "output_modalities": ["string"],
  "supported_parameters": ["string"],
  "supported_aspect_ratios": ["string"],
  "supported_image_sizes": ["string"],
  "context_length": "number | null",
  "max_completion_tokens": "number | null",
  "supports_image_input": "boolean",
  "supports_image_output": "boolean",
  "created": "number | null"
}
```

### CostEstimate
```json
{
  "model_id": "string",
  "aspect_ratio": "string",
  "image_size": "string",
  "estimated_resolution": [width, height],
  "estimated_megapixels": "number",
  "estimated_cost_usd": "number",
  "cost_breakdown": {
    "input_tokens_estimated": "number | null",
    "input_cost": "number | null",
    "output_cost": "number | null",
    "image_surcharge": "number | null"
  },
  "pricing_model": "token_based | per_megapixel | per_image",
  "note": "string"
}
```

### GenerationResult
```json
{
  "status": "success | error",
  "model": "string",
  "prompt": "string",
  "output_path": "string | null",
  "file_size_bytes": "number | null",
  "aspect_ratio": "string",
  "image_size": "string",
  "generation_id": "string | null",
  "usage": {
    "prompt_tokens": "number | null",
    "completion_tokens": "number | null",
    "total_tokens": "number | null"
  },
  "actual_cost_usd": "number | null",
  "generation_time_ms": "number",
  "text_response": "string | null",
  "was_edit": "boolean",
  "source_image": "string | null",
  "error": "string | null"
}
```

### HistoryEntry
```json
{
  "id": "string",
  "timestamp": "ISO 8601 string",
  "model": "string",
  "prompt": "string",
  "aspect_ratio": "string",
  "image_size": "string",
  "output_path": "string | null",
  "cost_usd": "number | null",
  "was_edit": "boolean",
  "source_image": "string | null",
  "status": "string"
}
```

### Error
```json
{
  "error": {
    "code": "AUTH_ERROR | INSUFFICIENT_CREDITS | API_ERROR | HTTP_ERROR | RATE_LIMITED | TIMEOUT | NETWORK_ERROR | CONFIG_ERROR | IO_ERROR | NO_IMAGE | MODEL_NOT_FOUND | PRICING_UNAVAILABLE | INVALID_ARGUMENT | JSON_ERROR | BASE64_ERROR | TOML_ERROR",
    "hint": "string (optional)",
    "message": "string"
  }
}
```
