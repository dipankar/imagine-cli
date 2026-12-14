# Config Command

Manage the `imagine` configuration file.

```bash
imagine config <show|set|init>
```

## Config File Location

```
~/.imagine/config.toml
```

## Subcommands

### config show

Display the current configuration as JSON. The API key is redacted, and `api_key_source` says whether it came from `env`, `config` or `none`.

```bash
imagine config show
```

```json
{
  "api": {
    "api_key": "sk-or-...3f9a",
    "api_key_source": "env"
  },
  "defaults": {
    "model": "google/gemini-3.1-flash-image-preview",
    "vlm_model": null,
    "aspect_ratio": "1:1",
    "image_size": "1K",
    "output_directory": "."
  },
  "cache": {
    "models_ttl_hours": 24,
    "max_history_entries": 1000
  }
}
```

### config set

Set a configuration value.

```bash
imagine config set <key> <value>
```

**Available keys:**

| Key | Aliases | Description | Default |
|-----|---------|-------------|---------|
| `api_key` | -- | OpenRouter API key | -- |
| `default_model` | `model` | Default image generation model | -- |
| `vlm_model` | `default_vlm_model` | Default vision language model | `google/gemini-2.5-flash` |
| `aspect_ratio` | `default_aspect_ratio` | Default aspect ratio | `1:1` |
| `image_size` | `default_image_size` | Default image size | `1K` |
| `output_directory` | -- | Default output directory for generated images | `.` |
| `models_ttl_hours` | -- | Hours before cached model list expires | `24` |
| `max_history_entries` | -- | Maximum history entries kept | `1000` |

**Examples:**

```bash
# Set default model
imagine config set default_model google/gemini-3.1-flash-image-preview

# Set default aspect ratio
imagine config set aspect_ratio 16:9

# Set default output directory
imagine config set output_directory ~/Pictures/imagine

# Set API key (prefer env var instead)
imagine config set api_key sk-or-v1-...
```

### config init

Create the default configuration file at `~/.imagine/config.toml`. If the file already exists it is left unchanged (`"status": "exists"`); pass `--force` to overwrite it.

```bash
imagine config init [--force]
```

```json
{
  "status": "ok",
  "path": "/home/user/.imagine/config.toml"
}
```

## Config File Format

The configuration file is TOML:

```toml
[api]
api_key = "sk-or-..."

[defaults]
model = "google/gemini-3.1-flash-image-preview"
aspect_ratio = "1:1"
image_size = "1K"
output_directory = "."

[cache]
models_ttl_hours = 24
max_history_entries = 1000
```

## Environment Variable Override

A non-empty `OPENROUTER_API_KEY` environment variable takes precedence over the `api_key` value in the config file.

```bash
export OPENROUTER_API_KEY="sk-or-v1-..."
```

!!! warning
    Storing your API key in the config file means it is saved in plaintext at `~/.imagine/config.toml` (written with owner-only `0600` permissions). Using the environment variable is the recommended approach.

## Other Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `IMAGINE_HOME` | `~/.imagine` | Directory for config, cache and history |
| `IMAGINE_TIMEOUT_SECS` | `180` | Per-request timeout |
| `IMAGINE_MAX_RETRIES` | `3` | Retries for transient failures |
| `OPENROUTER_BASE_URL` | `https://openrouter.ai/api/v1` | API base URL (for proxies and testing) |
| `IMAGINE_PROVIDER` | `openrouter` | Provider: `openrouter` or `ollama` |
| `OLLAMA_HOST` | `http://localhost:11434` | Ollama server address |

## Provider Settings

```toml
[defaults]
provider = "openrouter"        # or "ollama"

[openrouter]
fallback_models = ["black-forest-labs/flux.2-pro"]
provider_order = ["google-ai-studio"]
allow_fallbacks = true
data_collection = "deny"       # only providers that don't store or train on data
sort = "price"                 # or "throughput", "latency"

[ollama]
host = "http://localhost:11434"
vlm_model = "qwen2.5vl:7b"
```

Set them with `imagine config set <key> <value>`: `provider`, `openrouter.fallback_models` and `openrouter.provider_order` (comma-separated), `openrouter.allow_fallbacks`, `openrouter.data_collection`, `openrouter.sort`, `ollama.host`, `ollama.vlm_model`. See [Providers](../providers.md).

## Data Storage Locations

| File | Path | Description |
|------|------|-------------|
| Config | `~/.imagine/config.toml` | Configuration file |
| Model cache | `~/.imagine/cache/models.json` | Cached model list (auto-refreshes) |
| History | `~/.imagine/history.json` | Generation history |
