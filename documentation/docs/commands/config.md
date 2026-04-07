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

Display the current configuration as JSON.

```bash
imagine config show
```

```json
{
  "api": {
    "api_key": "sk-or-v1-..."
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

Create the default configuration file at `~/.imagine/config.toml`.

```bash
imagine config init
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

The `OPENROUTER_API_KEY` environment variable always takes precedence over the `api_key` value in the config file.

```bash
export OPENROUTER_API_KEY="sk-or-v1-..."
```

!!! warning
    Storing your API key in the config file means it is saved in plaintext at `~/.imagine/config.toml`. Using the environment variable is the recommended approach.

## Data Storage Locations

| File | Path | Description |
|------|------|-------------|
| Config | `~/.imagine/config.toml` | Configuration file |
| Model cache | `~/.imagine/cache/models.json` | Cached model list (auto-refreshes) |
| History | `~/.imagine/history.json` | Generation history |
