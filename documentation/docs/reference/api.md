# OpenRouter API Reference

`imagine` communicates with the [OpenRouter](https://openrouter.ai/) API. This page documents the endpoints and authentication used by the CLI.

## Authentication

All API requests require a Bearer token:

```
Authorization: Bearer sk-or-v1-...
```

Additional headers sent by `imagine`:

| Header | Value |
|--------|-------|
| `Content-Type` | `application/json` |
| `HTTP-Referer` | `https://github.com/dipankar/imagine-cli` |
| `X-Title` | `imagine-cli` |

## Base URL

```
https://openrouter.ai/api/v1
```

## Endpoints Used

### GET /models

Fetch available models. `imagine` uses query parameters to filter:

- `?output_modalities=image` -- for image generation models
- No filter -- for all models (VLMs are filtered client-side)

### GET /models/{slug}/endpoints

Fetch live endpoint performance data for a specific model (latency, uptime, throughput).

### POST /chat/completions

Generate images and run vision analysis. This is the standard OpenAI-compatible chat completions endpoint. `imagine` sends:

- `modalities: ["image", "text"]` for image generation (Gemini, GPT-5)
- `modalities: ["image"]` for image-only models (FLUX)
- `image_config` with `aspect_ratio` and `image_size`
- Multimodal content parts for edit and describe operations

### GET /generation?id={id}

Fetch actual cost and usage stats for a completed generation.

### GET /credits

Check remaining API credits (total, usage, remaining).

## Available Image Models

These models generate images. Query live data with `imagine models list`.

| Model ID | Provider | Editing | Pricing Model |
|----------|----------|---------|---------------|
| `google/gemini-3.1-flash-image-preview` | Google | Yes | Token-based |
| `google/gemini-3-pro-image-preview` | Google | Yes | Token-based |
| `google/gemini-2.5-flash-image-preview` | Google | Yes | Token-based |
| `openai/gpt-5-image` | OpenAI | Yes | Token-based |
| `openai/gpt-5-image-mini` | OpenAI | Yes | Token-based |
| `black-forest-labs/flux.2-pro` | Black Forest Labs | No | Per-image |
| `black-forest-labs/flux.2-max` | Black Forest Labs | No | Per-image |
| `black-forest-labs/flux.2-flex` | Black Forest Labs | No | Per-image |
| `black-forest-labs/flux.2-klein-4b` | Black Forest Labs | No | Per-image |
| `bytedance-seed/seedream-4.5` | ByteDance | No | Per-image |
| `sourceful/riverflow-v2-pro` | Sourceful | No | Per-image |
| `sourceful/riverflow-v2-fast` | Sourceful | No | Per-image |
| `sourceful/riverflow-v2-fast-preview` | Sourceful | No | Per-image |
| `sourceful/riverflow-v2-max-preview` | Sourceful | No | Per-image |
| `sourceful/riverflow-v2-standard-preview` | Sourceful | No | Per-image |

!!! note
    Model availability changes over time. Use `imagine models list --refresh` for the latest data from OpenRouter.

## Available VLM Models

Vision language models accept image input and produce text output. OpenRouter lists over a hundred of them (at the time of writing). Use `imagine models list --type vlm` to query the full list.

Notable VLMs:

| Model ID | Provider | Notes |
|----------|----------|-------|
| `google/gemini-2.5-flash` | Google | Default VLM, fast and cheap |
| `google/gemini-3.1-flash-lite-preview` | Google | High quality |
| `openai/gpt-5.4` | OpenAI | Premium quality |
| `anthropic/claude-sonnet-4` | Anthropic | Strong reasoning |
| `meta-llama/llama-4-maverick` | Meta | Open weights |

## Request Timeout

`imagine` sets a 120-second timeout for all API requests. Image generation typically takes 3-15 seconds depending on the model and size.
