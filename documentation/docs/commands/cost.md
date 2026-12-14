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

Cost is estimated from input tokens (about 4 characters per token) plus an assumed 1,000 output tokens per image, at the model's per-token prices. A small `image` price, if listed, is added as a surcharge.

### Per-image (Seedream, some others)

A fixed cost per image generated, regardless of resolution or prompt length.

### Per-megapixel (FLUX)

Used when a model lists no usable pricing. Cost scales with the output resolution, estimated at approximately $0.03/megapixel. Resolution scales linearly with the size class: 1K is about 1024px on the long side, 2K about 2048px, 4K about 4096px.

Any flat per-request fee is added to every estimate (`cost_breakdown.request_fee`). Models with variable pricing (OpenRouter reports `-1`, e.g. `openrouter/auto`) return a `PRICING_UNAVAILABLE` error rather than an estimate.

Estimates are approximate. After a generation, `actual_cost_usd` (and `imagine history`) holds the cost OpenRouter actually billed.

## Example

Values below are illustrative; prices come from OpenRouter's live catalogue.

```bash
imagine cost google/gemini-3.1-flash-image-preview --aspect-ratio 16:9 --size 2K
```

```json
{
  "model_id": "google/gemini-3.1-flash-image-preview",
  "aspect_ratio": "16:9",
  "image_size": "2K",
  "estimated_resolution": [2688, 1536],
  "estimated_megapixels": 4.13,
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
Size:        2688x1536 (16:9, 2K)
Megapixels:  4.13 MP
Pricing:     token_based

Input cost:  $0.000000
Output cost: $0.000600
─────────────
Total:       ~$0.000602

Actual cost may vary. Use 'imagine history last' after generation to see actual cost.
```

!!! tip
    Always estimate cost before generating, especially with large sizes or premium models. Use `imagine credits` to check your remaining balance.
