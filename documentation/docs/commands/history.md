# History Command

View past image generations, check the most recent generation, or see usage statistics.

```bash
imagine history [last|stats] [--limit <n>] [--model <filter>]
```

## Subcommands

### history (default)

List recent generations, most recent first.

```bash
imagine history [--limit <n>] [--model <filter>]
```

| Flag | Default | Description |
|------|---------|-------------|
| `--limit` | `20` | Number of entries to show |
| `--model` | -- | Filter by model name substring |

**Example:**

```bash
imagine history --limit 5
```

```json
[
  {
    "id": "gen-abc123",
    "timestamp": "2026-04-06T10:30:00Z",
    "model": "google/gemini-3.1-flash-image-preview",
    "prompt": "A serene mountain landscape at dawn",
    "aspect_ratio": "16:9",
    "image_size": "2K",
    "output_path": "/path/to/mountain.png",
    "cost_usd": 0.003200,
    "was_edit": false,
    "status": "success"
  }
]
```

**Filter by model:**

```bash
imagine history --model flux
```

### history last

Show the most recent generation entry.

```bash
imagine history last
```

```json
{
  "id": "gen-abc123",
  "timestamp": "2026-04-06T10:30:00Z",
  "model": "google/gemini-3.1-flash-image-preview",
  "prompt": "A serene mountain landscape at dawn",
  "aspect_ratio": "16:9",
  "image_size": "2K",
  "output_path": "/path/to/mountain.png",
  "cost_usd": 0.003200,
  "was_edit": false,
  "status": "success"
}
```

!!! tip
    Use `imagine history last` right after a generation to see the actual cost charged by OpenRouter.

### history stats

Show aggregate cost and usage statistics.

```bash
imagine history stats
```

```json
{
  "total_generations": 47,
  "total_edits": 12,
  "total_cost_usd": 0.284500,
  "total_analyses": 5,
  "entries_without_cost": 0,
  "model_breakdown": [
    {
      "model": "google/gemini-3.1-flash-image-preview",
      "count": 30,
      "total_cost": 0.096000
    },
    {
      "model": "black-forest-labs/flux.2-pro",
      "count": 10,
      "total_cost": 0.150000
    },
    {
      "model": "black-forest-labs/flux.2-klein-4b",
      "count": 7,
      "total_cost": 0.038500
    }
  ]
}
```

## Storage

`history` is the spend ledger: generations, edits and analyses (`describe`), each with `provider` and `kind` (`generate`, `edit` or `analyze`; entries written by older versions have neither). `total_generations` counts generations and edits, `total_analyses` counts analyses, and `provider_breakdown` gives count and cost per provider (Ollama entries cost 0). `history last` shows the most recent generation or edit.

`total_cost_usd` sums the billed cost of entries where it is known; `entries_without_cost` counts entries whose cost could not be retrieved, so when it is non-zero the total is a lower bound. `model_breakdown` is sorted by count (descending), then model ID.

History is stored at `~/.imagine/history.json` (or `$IMAGINE_HOME/history.json`). Writes are atomic and locked, so parallel invocations don't lose entries. The maximum number of entries is controlled by the `max_history_entries` config key (default: 1000). Oldest entries are pruned when the limit is reached.
