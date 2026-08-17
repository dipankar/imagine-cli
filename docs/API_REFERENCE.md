# OpenRouter API Reference

How `imagine` maps to OpenRouter API endpoints.

## Authentication

All requests include:
```
Authorization: Bearer <OPENROUTER_API_KEY>
Content-Type: application/json
HTTP-Referer: https://github.com/dipankar/imagine-api
X-Title: imagine-cli
```

## Endpoints

### List Image Models

```
GET https://openrouter.ai/api/v1/models?output_modalities=image
```

Returns all models capable of image output. Response:
```json
{
  "data": [
    {
      "id": "google/gemini-3.1-flash-image-preview",
      "name": "Nano Banana 2",
      "description": "...",
      "architecture": {
        "input_modalities": ["text", "image"],
        "output_modalities": ["text", "image"]
      },
      "pricing": {
        "prompt": "0.00000075",
        "completion": "0.003",
        "image": "0.00003"
      },
      "top_provider": {
        "max_completion_tokens": 8192
      },
      "supported_parameters": ["temperature", "modalities", "image_config"]
    }
  ]
}
```

### Generate Image

```
POST https://openrouter.ai/api/v1/chat/completions
```

Request:
```json
{
  "model": "google/gemini-3.1-flash-image-preview",
  "messages": [
    {"role": "user", "content": "A cat in space"}
  ],
  "modalities": ["image", "text"],
  "image_config": {
    "aspect_ratio": "16:9",
    "image_size": "2K"
  }
}
```

The `modalities` field:
- `["image", "text"]` for Gemini, GPT-5 (dual output)
- `["image"]` for FLUX, Seedream, Sourceful (image only)

Response:
```json
{
  "id": "gen-abc123",
  "choices": [{
    "message": {
      "role": "assistant",
      "content": "Description text...",
      "images": [{
        "type": "image_url",
        "image_url": {"url": "data:image/png;base64,..."}
      }]
    }
  }],
  "usage": {
    "prompt_tokens": 15,
    "completion_tokens": 1200,
    "total_tokens": 1215
  }
}
```

### Edit Image (same endpoint)

Send the input image as a multimodal message:
```json
{
  "model": "google/gemini-3.1-flash-image-preview",
  "messages": [{
    "role": "user",
    "content": [
      {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,..."}},
      {"type": "text", "text": "Remove the background"}
    ]
  }],
  "modalities": ["image", "text"],
  "image_config": {"aspect_ratio": "1:1", "image_size": "1K"}
}
```

### Get Generation Stats

```
GET https://openrouter.ai/api/v1/generation?id=<generation_id>
```

Returns actual cost and token usage after generation completes.

## Image Config Options

**Aspect ratios** (standard): `1:1`, `16:9`, `9:16`, `2:3`, `3:2`, `4:3`, `3:4`, `21:9`, `9:21`

**Extended** (Gemini 3.1 Flash only): `1:4`, `4:1`, `1:8`, `8:1`

**Image sizes**: `0.5K` (Gemini only), `1K` (default), `2K`, `4K`

## Available Image Models

| Model ID | Supports Input | Supports Output | Pricing Type |
|----------|---------------|-----------------|-------------|
| `google/gemini-3.1-flash-image-preview` | text, image | text, image | token-based |
| `google/gemini-2.5-flash-image` | text, image | text, image | token-based |
| `black-forest-labs/flux.2-pro` | text | image | per-MP |
| `black-forest-labs/flux.2-flex` | text | image | per-MP |
| `black-forest-labs/flux.2-klein` | text | image | per-MP |
| `black-forest-labs/flux.2-max` | text | image | per-MP |
| `openai/gpt-5-image` | text, image | text, image | token-based |
| `openai/gpt-5-image-mini` | text, image | text, image | token-based |
| `bytedance-seed/seedream-4.5` | text | image | per-image |
| `sourceful/riverflow-v2-pro` | text | image | per-image |

Use `imagine models list` for the current live list with pricing.

## Error Codes

| HTTP Status | Meaning |
|------------|---------|
| 400 | Invalid parameters |
| 401 | Invalid API key |
| 402 | Insufficient credits |
| 403 | Content flagged by moderation |
| 408 | Request timeout |
| 429 | Rate limited |
| 502 | Provider unavailable |
| 503 | No provider available |
