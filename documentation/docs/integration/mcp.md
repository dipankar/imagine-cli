# MCP Server

`imagine` includes a built-in [Model Context Protocol (MCP)](https://modelcontextprotocol.io/) server that exposes all functionality as tools for AI assistants.

```bash
imagine mcp
```

This starts the MCP server over stdio, designed to be launched by a host application (Claude Desktop, Claude Code, etc.).

## Claude Desktop Configuration

Add to `~/Library/Application Support/Claude/claude_desktop_config.json` (macOS) or the equivalent on your platform:

```json
{
  "mcpServers": {
    "imagine": {
      "command": "/path/to/imagine",
      "args": ["mcp"],
      "env": {
        "OPENROUTER_API_KEY": "sk-or-v1-..."
      }
    }
  }
}
```

## Claude Code Configuration

Add to `.mcp.json` in your project root:

```json
{
  "mcpServers": {
    "imagine": {
      "command": "/path/to/imagine",
      "args": ["mcp"],
      "env": {
        "OPENROUTER_API_KEY": "sk-or-v1-..."
      }
    }
  }
}
```

!!! tip
    Replace `/path/to/imagine` with the actual path to the `imagine` binary (e.g., the result of `which imagine` or the path to `target/release/imagine`).

## Available Tools

The MCP server exposes 11 tools:

| Tool | Description |
|------|-------------|
| `imagine_models_list` | List available AI models by type (image, vlm, all) |
| `imagine_models_search` | Search models by name, ID, or description |
| `imagine_models_info` | Get detailed model info with pricing, strengths, and live performance |
| `imagine_cost` | Estimate image generation cost before committing |
| `imagine_generate` | Generate an image from a text prompt |
| `imagine_edit` | Edit an existing image using AI instructions |
| `imagine_describe` | Analyze/describe an image using a VLM; `fields`/`schema` for structured output |
| `imagine_account` | Key limits, usage and credits (OpenRouter) or Ollama reachability |
| `imagine_credits` | Check remaining OpenRouter API credits |
| `imagine_history` | View the spend ledger, last generation, or statistics |
| `imagine_examples` | Browse curated prompt examples |

Model, cost, generate, edit and describe tools take an optional `provider` (`openrouter` or `ollama`). Generate, edit and describe also take `dry_run` and the OpenRouter routing options `fallback_models`, `provider_order`, `allow_fallbacks`, `data_collection` and `provider_sort` (see [Providers](../providers.md)).

## Example Tool Calls

### List image generation models

```json
{
  "name": "imagine_models_list",
  "arguments": {
    "type": "image",
    "sort": "price"
  }
}
```

### Estimate cost

```json
{
  "name": "imagine_cost",
  "arguments": {
    "model_id": "google/gemini-3.1-flash-image-preview",
    "aspect_ratio": "16:9",
    "size": "2K"
  }
}
```

### Generate an image

```json
{
  "name": "imagine_generate",
  "arguments": {
    "prompt": "A futuristic city with flying cars",
    "model": "google/gemini-3.1-flash-image-preview",
    "aspect_ratio": "16:9",
    "size": "2K",
    "output": "/tmp/city.png"
  }
}
```

### Describe an image

```json
{
  "name": "imagine_describe",
  "arguments": {
    "input": "/path/to/image.png",
    "prompt": "What objects are in this image?"
  }
}
```

### Edit an image

```json
{
  "name": "imagine_edit",
  "arguments": {
    "input": "/path/to/photo.png",
    "prompt": "Make the sky more dramatic with storm clouds",
    "model": "google/gemini-3.1-flash-image-preview",
    "output": "/path/to/photo_edited.png"
  }
}
```

## Architecture

The MCP server works by re-invoking the `imagine` binary as a subprocess for each tool call. This means:

- The same `OPENROUTER_API_KEY` environment variable is passed through
- All JSON output is captured and returned as tool results
- Errors are returned as tool error results with the stderr output
