![imagine](../assets/header.png)

# imagine

**Give your AI agent the ability to see and create.**

`imagine` is an image generation, editing, and vision analysis CLI designed for AI agents. Powered by [OpenRouter](https://openrouter.ai/), it provides structured JSON output, cost estimation, and access to a wide range of image and vision models.

---

## Feature Highlights

- **Agent-first** -- All output is JSON by default, designed for machine consumption. Use `--human` for formatted tables where supported.
- **Cost-aware** -- Estimate costs before generating with `imagine cost`. Track spend with `imagine history stats` and `imagine credits`.
- **Model-rich** -- Use the image generation models (Gemini, FLUX, GPT-5 Image, Seedream, Riverflow) and vision language models in OpenRouter's live catalogue through a single CLI.
- **Integration-ready** -- Built-in MCP server for Claude Desktop and Claude Code. One-command skill installation for Claude Code agents.

---

## Quick Install

```bash
# Clone and build
git clone https://github.com/dipankar/imagine-cli.git
cd imagine-cli
cargo build --release

# Set your API key
export OPENROUTER_API_KEY="sk-or-..."
```

---

## Quick Example

**Generate an image:**

```bash
imagine generate \
  --model google/gemini-3.1-flash-image-preview \
  --prompt "A serene mountain landscape at dawn" \
  --aspect-ratio 16:9 --size 2K \
  --output mountain.png
```

**Describe an image:**

```bash
imagine describe --input mountain.png --prompt "What is in this image?"
```

Both commands return structured JSON with status, cost, and metadata.

---

## Next Steps

- [Getting Started](getting-started.md) -- Build, configure, and run your first generation
- [Commands](commands/generate.md) -- Full command reference
- [Integration](integration/mcp.md) -- Set up MCP or Claude skill
