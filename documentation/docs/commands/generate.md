# Generate Command

Generate an image from a text prompt.

```bash
imagine generate --prompt <text> [--model <id>] [--aspect-ratio <ratio>] [--size <size>] [--output <path>] [--seed <n>]
```

## Flags

| Flag | Required | Default | Description |
|------|----------|---------|-------------|
| `--prompt` | Yes | -- | Text prompt describing the image to generate |
| `--model` | No | Config default | Model ID (e.g., `google/gemini-3.1-flash-image-preview`) |
| `--aspect-ratio` | No | `1:1` | Aspect ratio for the generated image |
| `--size` | No | `1K` | Image size preset |
| `--output`, `-o` | No | Auto-generated | Output file path |
| `--seed` | No | -- | Random seed for reproducible results |
| `--dry-run` | No | off | Print the request that would be sent and a cost estimate; no API call, nothing billed |
| `--fallback-model` | No | config | Fallback model, repeatable (OpenRouter `models`) |
| `--provider-order` | No | config | Comma-separated upstream provider slugs to try in order |
| `--no-provider-fallbacks` | No | off | Use only the providers in `--provider-order` |
| `--data-collection` | No | config | `deny` restricts to providers that don't store or train on data |
| `--provider-sort` | No | config | `price`, `throughput` or `latency` |

Image generation needs the OpenRouter provider; with `--provider ollama` it fails with `UNSUPPORTED_BY_PROVIDER`. The output's `actual_cost_usd` is the billed cost (`cost_source` says whether it came from OpenRouter's generation stats or the response's usage), `served_model` appears when a fallback model was used, and `served_by` names the upstream provider.

!!! note
    If `--model` is not provided, the default model from `~/.imagine/config.toml` is used. If no default is configured, the command returns an error.

## Examples

**Basic generation:**

```bash
imagine generate \
  --model google/gemini-3.1-flash-image-preview \
  --prompt "A cyberpunk cityscape at night, neon signs reflecting in rain puddles"
```

**Widescreen with custom output path:**

```bash
imagine generate \
  --model black-forest-labs/flux.2-pro \
  --prompt "Mountain panorama at sunrise, dramatic clouds" \
  --aspect-ratio 16:9 --size 2K \
  --output panorama.png
```

**Reproducible generation with seed:**

```bash
imagine generate \
  --model google/gemini-3.1-flash-image-preview \
  --prompt "A white cat on a windowsill" \
  --seed 42 --output cat.png
```

## Output JSON Schema

```json
{
  "status": "success",
  "model": "google/gemini-3.1-flash-image-preview",
  "prompt": "A cyberpunk cityscape at night",
  "output_path": "/path/to/imagine_20260401_120000_a1b2c3d4.png",
  "file_size_bytes": 1048576,
  "aspect_ratio": "1:1",
  "image_size": "1K",
  "generation_id": "gen-abc123",
  "usage": {
    "prompt_tokens": 20,
    "completion_tokens": 1000,
    "total_tokens": 1020
  },
  "actual_cost_usd": 0.003200,
  "generation_time_ms": 8500,
  "text_response": "Here is your cyberpunk cityscape...",
  "was_edit": false
}
```

!!! info
    When `--output` is omitted, the file is saved as `imagine_<timestamp>_<id>.png` in the configured output directory (default: current directory).

## Aspect Ratios

| Ratio | Description | Base Resolution (1K) |
|-------|-------------|---------------------|
| `1:1` | Square | 1024 x 1024 |
| `16:9` | Widescreen / landscape | 1344 x 768 |
| `9:16` | Portrait / mobile | 768 x 1344 |
| `2:3` | Photo portrait | 816 x 1224 |
| `3:2` | Photo landscape | 1224 x 816 |
| `4:3` | Traditional | 1104 x 828 |
| `3:4` | Traditional portrait | 828 x 1104 |
| `21:9` | Ultrawide / cinematic | 1568 x 672 |
| `9:21` | Ultrawide portrait | 672 x 1568 |
| `1:4` | Tall banner (Gemini 3.1 only) | 512 x 2048 |
| `4:1` | Wide banner (Gemini 3.1 only) | 2048 x 512 |
| `1:8` | Extreme tall (Gemini 3.1 only) | 384 x 3072 |
| `8:1` | Extreme wide (Gemini 3.1 only) | 3072 x 384 |

## Image Sizes

| Size | Scale Factor (per side) | Approx. Resolution (1:1) |
|------|-------------|-------------------------|
| `0.5K` | 0.5x | ~512 x 512 |
| `1K` | 1.0x (default) | 1024 x 1024 |
| `2K` | 2.0x | ~2048 x 2048 |
| `4K` | 4.0x | ~4096 x 4096 |

!!! warning
    Not all models support all sizes. Use `imagine models info <model_id>` to check supported sizes for a specific model. The `0.5K` size is only available on Gemini models.

## Sidecar Metadata

Each generated image also produces a `.json` sidecar file alongside it (e.g., `mountain.json` next to `mountain.png`) containing the full `GenerationResult` for later reference.
