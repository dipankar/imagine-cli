# Credits Command

Check your remaining OpenRouter API credits.

```bash
imagine credits [--human]
```

## Flags

| Flag | Default | Description |
|------|---------|-------------|
| `--human` | off | Human-readable formatted output |

## Example

```bash
imagine credits
```

```json
{
  "total_credits": 10.000000,
  "total_usage": 0.284500,
  "remaining": 9.715500
}
```

**Human-readable output:**

```bash
imagine credits --human
```

```
Credits
───────
Total:     $10.000000
Used:      $0.284500
Remaining: $9.715500
```

!!! tip
    Check credits before starting a batch of generations to make sure you have enough balance. Agents should call `imagine credits` as the first step in any image workflow.
