# Agent Usage Patterns

This guide describes recommended patterns for AI agents using `imagine` programmatically.

## Recommended Workflow

Follow this sequence for reliable, cost-aware image generation:

```
1. credits  -->  Check balance
2. models   -->  Find the right model
3. cost     -->  Estimate before spending
4. generate -->  Create the image
5. verify   -->  Check the result
```

### Step 1: Check Credits

```bash
imagine credits
```

Parse the `remaining` field. If it is below a threshold, warn the user.

### Step 2: Select a Model

```bash
imagine models list --sort price
```

Choose a model based on requirements:

- **Editing needed?** Use `--capability edit`
- **Budget-constrained?** Sort by `price`
- **Quality-first?** Use Gemini 3.1, GPT-5 Image, or FLUX.2 Pro
- **Speed-first?** Use FLUX.2 Klein or Riverflow Fast

### Step 3: Estimate Cost

```bash
imagine cost <model_id> --aspect-ratio 16:9 --size 2K --prompt "the prompt text"
```

Parse `estimated_cost_usd` and compare against budget/remaining credits.

### Step 4: Generate

```bash
imagine generate \
  --model <model_id> \
  --prompt "detailed prompt" \
  --aspect-ratio 16:9 --size 2K \
  --output /path/to/output.png
```

### Step 5: Verify

Check the JSON output for `"status": "success"` and confirm the `output_path` exists.

## JSON Parsing Patterns

All `imagine` commands output JSON to stdout. Errors go to stderr as JSON.

### Parsing success output

```bash
result=$(imagine generate --model google/gemini-3.1-flash-image-preview --prompt "A cat" --output cat.png)
status=$(echo "$result" | jq -r '.status')
output_path=$(echo "$result" | jq -r '.output_path')
cost=$(echo "$result" | jq -r '.actual_cost_usd')
```

### Parsing error output

Errors are written to stderr with a non-zero exit code:

```bash
if ! result=$(imagine generate --prompt "A cat" 2>error.json); then
  error_code=$(cat error.json | jq -r '.error.code')
  error_message=$(cat error.json | jq -r '.error.message')
fi
```

## Error Handling

| Error Code | Meaning | Recovery |
|------------|---------|----------|
| `AUTH_ERROR` | Missing or invalid API key | Set `OPENROUTER_API_KEY` |
| `API_ERROR` | OpenRouter API returned an error | Check credits, try different model |
| `HTTP_ERROR` | Network request failed | Retry after a delay |
| `MODEL_NOT_FOUND` | Invalid model ID | Use `imagine models list` for valid IDs |
| `NO_IMAGE` | Model did not return an image | Try a different model or prompt |
| `INVALID_ARGUMENT` | Bad flag or missing required argument | Check command syntax |
| `CONFIG_ERROR` | Config file issue | Run `imagine config init` |
| `INSUFFICIENT_CREDITS` | Out of OpenRouter credits | Top up, or pick a cheaper model |
| `RATE_LIMITED` | Still rate limited after automatic retries | Wait, then retry |
| `TIMEOUT` / `NETWORK_ERROR` | Request timed out / could not connect | Retry; raise `IMAGINE_TIMEOUT_SECS` for slow models |

Every error object also has an optional `hint` field with a suggested fix.

Exit codes:

| Code | Category |
|------|----------|
| `0` | Success |
| `1` | General error |
| `2` | Authentication error |
| `3` | API/HTTP error |
| `4` | Invalid arguments (including command-line usage errors) |
| `5` | Rate limited (HTTP 429 after retries) |
| `6` | Network error or timeout |

Transient failures are retried automatically with exponential backoff (honouring `Retry-After`): read requests on 429/502/503/504, timeouts and connection errors; billed generation requests only on 429 and connection failures, so a request is never charged twice. Use `--dry-run` on `generate`, `edit` and `describe` to see the exact request and a cost estimate without calling the API.

## Cost-Aware Generation

Agents should always estimate and track costs:

```bash
# 1. Get estimate
estimate=$(imagine cost google/gemini-3.1-flash-image-preview --size 2K --aspect-ratio 16:9)
est_cost=$(echo "$estimate" | jq -r '.estimated_cost_usd')

# 2. Check against budget
credits=$(imagine credits)
remaining=$(echo "$credits" | jq -r '.remaining')

# 3. Only generate if affordable
if (( $(echo "$remaining > $est_cost" | bc -l) )); then
  imagine generate --model google/gemini-3.1-flash-image-preview \
    --prompt "..." --size 2K --aspect-ratio 16:9 --output result.png
fi

# 4. Check actual cost
imagine history last | jq '.cost_usd'
```

## Batch Generation

When generating multiple images, use the cheapest viable model and check credits between generations:

```bash
# List models sorted by price, pick the cheapest
model=$(imagine models list --sort price | jq -r '.[0].id')

# Generate multiple images
for prompt in "prompt 1" "prompt 2" "prompt 3"; do
  imagine generate --model "$model" --prompt "$prompt" --output "${prompt// /_}.png"
done

# Check total spend
imagine history stats | jq '.total_cost_usd'
```

## Describing Images in a Pipeline

```bash
# Generate, then describe the result
imagine generate --model google/gemini-3.1-flash-image-preview \
  --prompt "A futuristic cityscape" --output city.png

imagine describe --input city.png \
  --prompt "Rate this image on a scale of 1-10 for visual quality and explain your rating"
```

!!! tip
    Use `imagine describe` to validate generated images programmatically. If the description does not match the intent, regenerate with a refined prompt.
