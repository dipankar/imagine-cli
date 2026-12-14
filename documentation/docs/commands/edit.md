# Edit Command

Edit an existing image using AI with text instructions.

```bash
imagine edit --input <path> --prompt <text> [--model <id>] [--aspect-ratio <ratio>] [--size <size>] [--output <path>]
```

## Flags

| Flag | Required | Default | Description |
|------|----------|---------|-------------|
| `--input`, `-i` | Yes | -- | Path to the input image |
| `--prompt` | Yes | -- | Instructions for how to edit the image |
| `--model` | No | Config default | Model ID (must support image input) |
| `--aspect-ratio` | No | `1:1` | Aspect ratio for the output image |
| `--size` | No | `1K` | Image size for the output |
| `--output`, `-o` | No | Auto-generated | Output file path |
| `--dry-run` | No | off | Print the request that would be sent (image data elided) and a cost estimate; no API call |

The OpenRouter routing flags from [generate](generate.md) apply here too. Editing needs the OpenRouter provider.

!!! warning
    The model must support image input and image output (editing). Use `imagine models list --capability edit` to find compatible models.

## Supported Input Formats

- PNG
- JPEG / JPG
- WebP
- GIF

The input image is base64-encoded and sent to the model alongside the text prompt.

## Examples

**Remove background:**

```bash
imagine edit \
  --model google/gemini-3.1-flash-image-preview \
  --input photo.png \
  --prompt "Remove the background, keep only the subject" \
  --output photo_nobg.png
```

**Add elements to an image:**

```bash
imagine edit \
  --model google/gemini-3.1-flash-image-preview \
  --input landscape.png \
  --prompt "Add northern lights to the sky" \
  --output landscape_aurora.png
```

**Style transfer:**

```bash
imagine edit \
  --model google/gemini-3.1-flash-image-preview \
  --input portrait.jpg \
  --prompt "Convert to watercolor painting style" \
  --aspect-ratio 3:4 --size 2K \
  --output portrait_watercolor.png
```

## Output JSON Schema

The output is the same `GenerationResult` schema as the generate command, with `was_edit` set to `true` and `source_image` containing the absolute path to the input image:

```json
{
  "status": "success",
  "model": "google/gemini-3.1-flash-image-preview",
  "prompt": "Remove the background, keep only the subject",
  "output_path": "/path/to/photo_nobg.png",
  "file_size_bytes": 524288,
  "aspect_ratio": "1:1",
  "image_size": "1K",
  "generation_id": "gen-xyz789",
  "actual_cost_usd": 0.004100,
  "generation_time_ms": 9200,
  "was_edit": true,
  "source_image": "/absolute/path/to/photo.png"
}
```

!!! tip
    When `--output` is omitted, the edited file is saved as `<original_name>_edited_<timestamp>.png` in the configured output directory.

## Compatible Models

Find models that support editing:

```bash
imagine models list --capability edit
```

Currently, models from the Gemini and GPT-5 families support image editing (image input + image output). FLUX models are generation-only.
