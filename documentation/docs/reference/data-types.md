# Data Types

All `imagine` commands output JSON. This page documents the complete JSON schemas for each data type.

## ImageModel

Returned by `imagine models list` and `imagine models search`. An array of these objects is returned.

```json
{
  "id": "string",
  "canonical_slug": "string | null",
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

**Pricing fields:**

| Field | Unit | Description |
|-------|------|-------------|
| `prompt_per_mtok` | USD per token | Input token cost, as reported by OpenRouter |
| `completion_per_mtok` | USD per token | Output token cost, as reported by OpenRouter |
| `image_per_image` | USD per image | Fixed per-image cost |
| `request_flat` | USD per request | Flat fee per request |

Despite the `_per_mtok` suffix (kept for compatibility), token prices are USD **per token**; multiply by 1,000,000 for USD per million tokens. The `--human` views show per-million prices. A negative value means OpenRouter reports variable pricing.

## ModelDetail

Returned by `imagine models info <model_id>`. Extended model information with provider, strengths, and live performance data.

```json
{
  "id": "string",
  "name": "string",
  "description": "string | null",
  "provider": "string",
  "model_family": "string",
  "model_variant": "string",
  "input_modalities": ["string"],
  "output_modalities": ["string"],
  "supports_image_input": "boolean",
  "supports_image_output": "boolean",
  "supports_editing": "boolean",
  "supports_text_output": "boolean",
  "supported_parameters": ["string"],
  "supported_aspect_ratios": ["string"],
  "supported_image_sizes": ["string"],
  "context_length": "number | null",
  "max_completion_tokens": "number | null",
  "pricing": {
    "prompt_per_mtok": "number | null",
    "completion_per_mtok": "number | null",
    "image_per_image": "number | null",
    "request_flat": "number | null"
  },
  "image_output_cost": "number | null",
  "strengths": ["string"],
  "best_for": ["string"],
  "search_keywords": ["string"],
  "endpoints": [
    {
      "provider": "string",
      "uptime_24h": "number | null",
      "latency_p50_ms": "number | null",
      "latency_p90_ms": "number | null",
      "throughput_p50_tps": "number | null",
      "image_output_cost": "number | null"
    }
  ],
  "created": "number | null"
}
```

## CostEstimate

Returned by `imagine cost <model_id>`.

```json
{
  "model_id": "string",
  "aspect_ratio": "string",
  "image_size": "string",
  "estimated_resolution": [1024, 1024],
  "estimated_megapixels": 1.048576,
  "estimated_cost_usd": 0.003200,
  "cost_breakdown": {
    "input_tokens_estimated": 22,
    "input_cost": 0.0000033,
    "output_cost": 0.0006,
    "image_surcharge": null
  },
  "pricing_model": "string",
  "note": "string"
}
```

**`pricing_model` values:**

| Value | Description |
|-------|-------------|
| `token_based` | Cost from input + output tokens (Gemini, GPT-5) |
| `per_image` | Fixed cost per image (Seedream, some providers) |
| `per_megapixel` | Cost scales with resolution (FLUX) |

**`cost_breakdown` fields:**

| Field | Description |
|-------|-------------|
| `input_tokens_estimated` | Estimated number of input tokens from the prompt |
| `input_cost` | Estimated cost for input tokens in USD |
| `output_cost` | Estimated cost for output tokens/image in USD |
| `image_surcharge` | Additional per-image fee, if applicable |

## GenerationResult

Returned by `imagine generate` and `imagine edit`.

```json
{
  "status": "success",
  "provider": "openrouter",
  "model": "string",
  "served_model": "string (only when a fallback model served the request)",
  "served_by": "string | absent (upstream provider)",
  "prompt": "string",
  "output_path": "string | null",
  "file_size_bytes": 1048576,
  "aspect_ratio": "string",
  "image_size": "string",
  "generation_id": "string | null",
  "usage": {
    "prompt_tokens": 25,
    "completion_tokens": 1000,
    "total_tokens": 1025
  },
  "actual_cost_usd": 0.003200,
  "cost_source": "generation_stats | usage",
  "generation_time_ms": 8500,
  "text_response": "string | null",
  "was_edit": false,
  "source_image": "string | null",
  "error": "string | null"
}
```

| Field | Description |
|-------|-------------|
| `status` | `"success"` on success |
| `output_path` | Absolute path to the saved image file |
| `file_size_bytes` | Size of the output image file |
| `generation_id` | OpenRouter generation ID (used to fetch actual cost) |
| `usage` | Token usage breakdown |
| `actual_cost_usd` | Real cost charged by OpenRouter |
| `cost_source` | `generation_stats` (from `GET /generation`) or `usage` (from the response) |
| `generation_time_ms` | Wall-clock time for the generation |
| `text_response` | Optional text returned alongside the image (Gemini, GPT-5) |
| `was_edit` | `true` for edit operations, `false` for generation |
| `source_image` | Absolute path to the source image (edit only) |

## DescribeResult

Returned by `imagine describe`.

```json
{
  "status": "success",
  "provider": "openrouter | ollama",
  "model": "string",
  "input_image": "string",
  "prompt": "string",
  "response": "string",
  "structured": "object (only with --fields or --schema)",
  "generation_id": "string | absent",
  "usage": {
    "prompt_tokens": 258,
    "completion_tokens": 150,
    "total_tokens": 408
  },
  "actual_cost_usd": 0.000150,
  "cost_source": "generation_stats | usage | local",
  "generation_time_ms": 2100
}
```

| Field | Description |
|-------|-------------|
| `response` | The model's text analysis of the image |
| `input_image` | Absolute path to the analyzed image |
| `structured` | Parsed JSON object when structured output was requested |

## HistoryEntry

Returned by `imagine history` (as an array) and `imagine history last` (single object).

```json
{
  "id": "string",
  "timestamp": "2026-04-06T10:30:00Z",
  "model": "string",
  "prompt": "string",
  "aspect_ratio": "string",
  "image_size": "string",
  "output_path": "string | null",
  "cost_usd": 0.003200,
  "was_edit": false,
  "source_image": "string | null",
  "status": "success",
  "provider": "openrouter | ollama (absent on older entries)",
  "kind": "generate | edit | analyze (absent on older entries)"
}
```

## Error Format

Errors are output to **stderr** as JSON. The process exits with a non-zero exit code.

```json
{
  "error": {
    "code": "string",
    "message": "string",
    "hint": "string (optional)"
  }
}
```

**Error codes:**

| Code | Exit Code | Description |
|------|-----------|-------------|
| `AUTH_ERROR` | 2 | Missing or invalid API key (also HTTP 401/403) |
| `INSUFFICIENT_CREDITS` | 3 | OpenRouter returned 402 |
| `API_ERROR` | 3 | OpenRouter API returned another error |
| `HTTP_ERROR` | 3 | Request failed or the response could not be read |
| `RATE_LIMITED` | 5 | Still rate limited (HTTP 429) after retries |
| `TIMEOUT` | 6 | Request timed out |
| `NETWORK_ERROR` | 6 | Could not connect |
| `CONFIG_ERROR` | 1 | Configuration or history file issue |
| `IO_ERROR` | 1 | File I/O error |
| `NO_IMAGE` | 1 | Model response did not contain an image (message includes any text the model returned) |
| `MODEL_NOT_FOUND` | 1 | Specified model ID not found |
| `PRICING_UNAVAILABLE` | 1 | Model has variable pricing (e.g. a router), so no estimate is possible |
| `INVALID_ARGUMENT` | 4 | Invalid flag value or missing required argument (including command-line usage errors) |
| `JSON_ERROR` | 1 | Failed to parse JSON response |
| `BASE64_ERROR` | 1 | Failed to decode base64 image data |
| `TOML_ERROR` | 1 | Failed to parse config file |
| `UNSUPPORTED_BY_PROVIDER` | 4 | The selected provider cannot do this (e.g. image generation on Ollama) |
| `PROVIDER_UNAVAILABLE` | 6 | Ollama is not reachable |
