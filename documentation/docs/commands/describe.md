# Describe Command

Analyze or describe an image using a vision language model (VLM). `imagine analyze` is an alias.

```bash
imagine describe --input <path> [--prompt <text>] [--model <id>] [--fields a,b | --schema <json|file>] [--provider openrouter|ollama]
```

## Flags

| Flag | Required | Default | Description |
|------|----------|---------|-------------|
| `--input`, `-i` | Yes | -- | Path to the input image |
| `--prompt` | No | `"Describe this image in detail."` | Question or instruction about the image |
| `--model` | No | `google/gemini-2.5-flash` (OpenRouter); first local vision model (Ollama) | VLM model ID |
| `--fields` | No | -- | Comma-separated field names; the reply is requested as a JSON object with these string fields and returned parsed in `structured` |
| `--schema` | No | -- | JSON Schema (inline JSON or a file path) for structured output; alternative to `--fields` |
| `--provider` | No | `openrouter` | `ollama` runs the analysis locally at no cost (see [Providers](../providers.md)) |
| `--dry-run` | No | off | Print the request that would be sent (image data elided); no API call |

OpenRouter routing flags (`--fallback-model`, `--provider-order`, `--no-provider-fallbacks`, `--data-collection`, `--provider-sort`) are accepted too; see [Providers](../providers.md).

Each analysis is recorded in the history ledger (`kind: "analyze"`) with its cost.

## Examples

**Structured output:**

```bash
imagine analyze --input product.jpg --fields name,color,material
```

The parsed object is in `structured`; the raw reply stays in `response`.

**Describe an image:**

```bash
imagine describe --input photo.png
```

**Ask a specific question:**

```bash
imagine describe \
  --input dashboard.png \
  --prompt "What metrics are shown in this dashboard?"
```

**Extract text from an image (OCR):**

```bash
imagine describe \
  --input document.png \
  --prompt "Extract all text from this image verbatim."
```

**Use a specific model:**

```bash
imagine describe \
  --input chart.png \
  --prompt "Explain the trends shown in this chart" \
  --model openai/gpt-5.4
```

## Output JSON Schema

```json
{
  "status": "success",
  "model": "google/gemini-2.5-flash",
  "input_image": "/absolute/path/to/photo.png",
  "prompt": "Describe this image in detail.",
  "response": "The image shows a red fox sitting in a field of wildflowers. The lighting suggests golden hour, with warm tones...",
  "usage": {
    "prompt_tokens": 258,
    "completion_tokens": 150,
    "total_tokens": 408
  },
  "actual_cost_usd": 0.000150,
  "generation_time_ms": 2100
}
```

The `response` field contains the model's text analysis.

## Finding VLM Models

List available vision language models:

```bash
imagine models list --type vlm --sort price
```

!!! tip
    The default model `google/gemini-2.5-flash` is a good balance of cost and quality. For higher quality analysis, try `openai/gpt-5.4` or `google/gemini-3.1-flash-lite-preview`. For free options, sort VLMs by price and look for $0 models.
