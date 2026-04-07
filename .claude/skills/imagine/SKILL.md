---
name: imagine
description: Generate, edit, and analyze images using AI models via the imagine CLI. Use when the user wants to create images, edit photos, describe/analyze images, or work with AI image models.
allowed-tools: Bash(imagine *)
---

# Imagine - AI Image Generation & Vision CLI

You have access to `imagine`, a CLI for AI image generation, editing, and vision analysis via OpenRouter.

## Setup Check

Before using imagine, verify it's configured:
```bash
imagine credits
```
If AUTH_ERROR, the user needs: `export OPENROUTER_API_KEY="sk-or-..."` or `imagine config set api_key "sk-or-..."`

## Available Commands

| Command | Purpose |
|---------|---------|
| `imagine models list` | List image generation models |
| `imagine models list --type vlm` | List vision/analysis models |
| `imagine models info <id>` | Detailed model info with search keywords |
| `imagine cost <model_id>` | Estimate generation cost |
| `imagine generate` | Generate an image from text |
| `imagine edit` | Edit an existing image |
| `imagine describe` | Analyze/describe an image with a VLM |
| `imagine credits` | Check remaining API credits |
| `imagine history` | View past generations |

## Workflow: Generate an Image

Always follow this sequence:

1. **Check credits**: `imagine credits`
2. **Find a model**: `imagine models list --sort price`
3. **Estimate cost**: `imagine cost <model_id> --aspect-ratio 16:9 --size 2K`
4. **Generate**:
   ```bash
   imagine generate \
     --model <model_id> \
     --prompt "detailed description" \
     --aspect-ratio 16:9 \
     --size 2K \
     --output path/to/output.png
   ```
5. **Verify**: Check JSON output for `"status": "success"` and `output_path`

## Workflow: Describe/Analyze an Image

1. **Find a VLM**: `imagine models list --type vlm --sort price`
2. **Analyze**:
   ```bash
   imagine describe \
     --input path/to/image.png \
     --prompt "What objects are in this image?" \
     --model google/gemini-2.5-flash
   ```

Default VLM model is `google/gemini-2.5-flash` if `--model` is omitted.

## Workflow: Edit an Image

1. **Use a model that supports editing**: `imagine models list --capability edit`
2. **Edit**:
   ```bash
   imagine edit \
     --model google/gemini-3.1-flash-image-preview \
     --input source.png \
     --prompt "Remove the background" \
     --output edited.png
   ```

## Model Selection Guide

### Image Generation
- **Best quality**: `google/gemini-3.1-flash-image-preview`, `openai/gpt-5-image`, `black-forest-labs/flux.2-pro`
- **Cheapest**: `imagine models list --sort price` and pick lowest
- **Fastest**: `black-forest-labs/flux.2-klein-4b`, `sourceful/riverflow-v2-fast`
- **Text in images**: `black-forest-labs/flux.2-flex`, `sourceful/riverflow-v2-pro`
- **Image editing**: `imagine models list --capability edit`

### Vision/Analysis (VLM)
- **General**: `google/gemini-2.5-flash` (cheap, fast, good quality)
- **Best quality**: `openai/gpt-5.4`, `google/gemini-3.1-flash-lite-preview`
- **Free**: `imagine models list --type vlm --sort price` (look for $0 models)

## Aspect Ratios

`1:1` (square), `16:9` (widescreen), `9:16` (portrait/mobile), `2:3`/`3:2` (photo), `4:3`/`3:4` (traditional), `21:9` (cinematic)

## Image Sizes

`0.5K` (thumbnail), `1K` (default/web), `2K` (high quality), `4K` (print/large)

## Prompt Examples

Before writing a prompt from scratch, check curated examples with proven results and source URLs:

```bash
# Browse all model families and their example counts
imagine examples

# Get examples for a specific model family
imagine examples flux
imagine examples gemini

# Filter by category or tag
imagine examples --category portrait
imagine examples --tag photorealistic

# Get a random example for inspiration
imagine examples flux --random
```

Each example includes the prompt text, recommended model and settings, and the source URL where it was validated.

## Prompt Tips

- Be specific: style, composition, lighting, colors, mood
- Specify medium: "photorealistic", "watercolor", "3D render", "flat illustration"
- Include lighting: "dramatic side lighting", "golden hour", "soft diffused"
- Mention composition: "close-up", "wide shot", "bird's eye view"

## Output Format

All commands return JSON. Key fields:
- `status`: "success" or "error"
- `output_path`: absolute path to saved image (generate/edit)
- `response`: text analysis (describe)
- `actual_cost_usd`: cost charged
- `generation_time_ms`: duration

## Error Handling

- `AUTH_ERROR`: Set OPENROUTER_API_KEY
- `API_ERROR`: Check credits, rate limits
- `MODEL_NOT_FOUND`: Use `imagine models list` for valid IDs
- `NO_IMAGE`: Model didn't return an image, try different model
