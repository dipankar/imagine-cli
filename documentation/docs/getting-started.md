# Getting Started

This guide walks you through building `imagine`, setting up your API key, and running your first image generation and description.

## Build from Source

`imagine` is written in Rust. You need [Rust](https://rustup.rs/) installed.

```bash
git clone https://github.com/dipankar/imagine-cli.git
cd imagine-cli
cargo build --release
```

The binary is at `target/release/imagine`. Add it to your PATH or use it directly.

## Set Your API Key

`imagine` uses the [OpenRouter](https://openrouter.ai/) API. Get an API key from [openrouter.ai/keys](https://openrouter.ai/keys).

=== "Environment Variable (recommended)"

    ```bash
    export OPENROUTER_API_KEY="sk-or-v1-..."
    ```

=== "Config File"

    ```bash
    imagine config set api_key "sk-or-v1-..."
    ```

!!! tip
    The environment variable `OPENROUTER_API_KEY` always takes precedence over the config file value.

## Verify Setup

Check that your API key works and you have credits:

```bash
imagine credits
```

Expected output:

```json
{
  "total_credits": 10.0,
  "total_usage": 0.123456,
  "remaining": 9.876544
}
```

## First Generation

Generate an image using the default model:

```bash
imagine generate \
  --model google/gemini-3.1-flash-image-preview \
  --prompt "A red fox sitting in a field of wildflowers, golden hour lighting" \
  --output fox.png
```

Output:

```json
{
  "status": "success",
  "model": "google/gemini-3.1-flash-image-preview",
  "prompt": "A red fox sitting in a field of wildflowers, golden hour lighting",
  "output_path": "fox.png",
  "file_size_bytes": 524288,
  "aspect_ratio": "1:1",
  "image_size": "1K",
  "generation_id": "gen-abc123...",
  "usage": {
    "prompt_tokens": 25,
    "completion_tokens": 1000,
    "total_tokens": 1025
  },
  "actual_cost_usd": 0.003200,
  "generation_time_ms": 8500,
  "was_edit": false
}
```

## First Describe

Analyze an image using a vision language model:

```bash
imagine describe --input fox.png --prompt "What animal is in this image?"
```

Output:

```json
{
  "status": "success",
  "model": "google/gemini-2.5-flash",
  "input_image": "/absolute/path/to/fox.png",
  "prompt": "What animal is in this image?",
  "response": "The image shows a red fox sitting in a field of colorful wildflowers...",
  "actual_cost_usd": 0.000150,
  "generation_time_ms": 2100
}
```

!!! note
    If you omit `--model`, the describe command defaults to `google/gemini-2.5-flash`.

## Understanding JSON Output

All `imagine` commands output JSON to stdout by default. This design is intentional -- agents parse JSON reliably.

Key conventions:

- **`status`**: Always `"success"` on success. Errors go to stderr as JSON with an `error` object.
- **`output_path`**: Absolute path to the saved file (generate/edit commands).
- **`actual_cost_usd`**: The real cost charged by OpenRouter, fetched after generation.
- **`--human` flag**: Some commands accept `--human` for formatted table output instead of JSON.

!!! warning
    Errors are printed to **stderr** as JSON and the process exits with a non-zero code. See the [Data Types](reference/data-types.md#error-format) reference for the error schema.
