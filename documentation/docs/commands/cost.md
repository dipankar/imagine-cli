# Cost Command

Estimate the cost of generating an image before committing.

```bash
imagine cost <model_id> [--aspect-ratio <ratio>] [--size <size>] [--prompt <text>] [--human]
```

## Flags

| Argument | Required | Default | Description |
|----------|----------|---------|-------------|
| `model_id` | Yes | -- | Model ID to estimate cost for |
| `--aspect-ratio` | No | `1:1` | Aspect ratio for the estimate |
| `--size` | No | `1K` | Image size for the estimate |
| `--prompt` | No | -- | Prompt text (used to estimate input token count) |
| `--human` | No | off | Human-readable formatted output |

## Pricing Models

`imagine` handles three different pricing models depending on the provider:

### Token-based (Gemini, GPT-5)

Cost is calculated from input tokens (prompt) + output tokens (image data). These models charge per million tokens.

### Per-image (Seedream, some others)

A fixed cost per image generated, regardless of resolution or prompt length.

### Per-megapixel (FLUX)

Cost scales with the output image resolution in megapixels. Estimated at approximately $0.03/megapixel.

## Example

```bash
imagine cost google/gemini-3.1-flash-image-preview --aspect-ratio 16:9 --size 2K
```

```json
{
  "model_id": "google/gemini-3.1-flash-image-preview",
  "aspect_ratio": "16:9",
  "image_size": "2K",
  "estimated_resolution": [1900, 1086],
  "estimated_megapixels": 2.06,
  "estimated_cost_usd": 0.000602,
  "cost_breakdown": {
    "input_tokens_estimated": 22,
    "input_cost": 0.0000000033,
    "output_cost": 0.0006,
    "image_surcharge": null
  },
  "pricing_model": "token_based",
  "note": "Actual cost may vary. Use 'imagine history last' after generation to see actual cost."
}
```

**Human-readable output:**

```bash
imagine cost google/gemini-3.1-flash-image-preview --aspect-ratio 16:9 --size 2K --human
```

```
Cost Estimate
─────────────
Model:       Gemini 3.1 Flash (Image Generation Preview) (google/gemini-3.1-flash-image-preview)
Size:        1900x1086 (16:9, 2K)
Megapixels:  2.06 MP
Pricing:     token_based

Input cost:  $0.000000
Output cost: $0.000600
─────────────
Total:       ~$0.000602

Actual cost may vary. Use 'imagine history last' after generation to see actual cost.
```

!!! tip
    Always estimate cost before generating, especially with large sizes or premium models. Use `imagine credits` to check your remaining balance.
