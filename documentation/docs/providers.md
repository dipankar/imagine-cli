# Providers

`imagine` talks to one of two providers. Choose with `--provider openrouter|ollama`, the `IMAGINE_PROVIDER` environment variable, or `imagine config set provider <name>`. The default is `openrouter`.

| | OpenRouter | Ollama |
|---|---|---|
| Where models run | Hosted, many vendors | Your machine |
| Generate / edit images | Yes | No (Ollama's API takes images as input only) |
| Describe / analyze images | Yes | Yes, with models that report the `vision` capability |
| Structured output (`--fields`, `--schema`) | `response_format` JSON schema | `format` JSON schema |
| Cost | Billed; recorded in the history ledger | Free; recorded with cost 0 |
| Needs | `OPENROUTER_API_KEY` | A running Ollama server |

Operations a provider cannot do fail with `UNSUPPORTED_BY_PROVIDER` (exit code 4) rather than falling back silently.

## OpenRouter

Unofficial; not affiliated with OpenRouter.

- **Catalogue**: `imagine models list` reads `GET /api/v1/models` (image-output models via `output_modalities=image`; vision models are those with image input and text output), cached for `models_ttl_hours` (default 24). `--refresh` bypasses the cache.
- **Generation and editing** use chat completions with `modalities` and `image_config` (`aspect_ratio`, `image_size`). Images are read from `choices[0].message.images`.
- **Routing**: on `generate`, `edit` and `describe`:

    | Flag | Request field | Config key |
    |---|---|---|
    | `--fallback-model <id>` (repeatable) | `models` | `openrouter.fallback_models` |
    | `--provider-order a,b` | `provider.order` | `openrouter.provider_order` |
    | `--no-provider-fallbacks` | `provider.allow_fallbacks: false` | `openrouter.allow_fallbacks` |
    | `--data-collection allow\|deny` | `provider.data_collection` | `openrouter.data_collection` |
    | `--provider-sort price\|throughput\|latency` | `provider.sort` | `openrouter.sort` |

    Flags override config. When a fallback model serves the request, the output's `served_model` names it and the ledger records it.

- **Billed cost**: after each call, `imagine` reads `GET /api/v1/generation?id=...` (`total_cost`, and the upstream `provider_name` as `served_by`), falling back to `usage.cost` from the response. `cost_source` in the output says which was used. `imagine cost` and `--dry-run` give a pre-call estimate.
- **Account**: `imagine account` shows the key's limit, remaining limit and usage (`GET /api/v1/key`) and, where the key may read it, total credits (`GET /api/v1/credits`).
- Requests carry the attribution headers `HTTP-Referer: https://github.com/dipankar/imagine-cli` and `X-Title: imagine-cli`.

OpenRouter also offers a dedicated Images API (`POST /api/v1/images`) that some image-only models require; `imagine` does not use it yet, so such models may return an error through chat completions.

## Ollama

Unofficial; not affiliated with Ollama.

- **Host**: `OLLAMA_HOST` (forms like `localhost`, `127.0.0.1:11434` or `http://host:port` are accepted), else `ollama.host` in config, else `http://localhost:11434`.
- **Models**: `imagine models list --provider ollama` lists installed models from `/api/tags` whose `/api/show` capabilities include `vision` (use `--type all` for every installed model).
- **Analysis**: `imagine describe --provider ollama -i photo.jpg` sends the image base64-encoded to `/api/chat`. Without `--model`, the configured `ollama.vlm_model` or the first installed vision model is used. Pull one first, for example `ollama pull qwen2.5vl` or `ollama pull gemma3`.
- **Not running**: errors are `PROVIDER_UNAVAILABLE` (exit code 6) with the hint to start `ollama serve`.
- `imagine account --provider ollama` checks the server is reachable and reports its version.

```bash
imagine analyze --provider ollama -i receipt.jpg --fields merchant,total,date
```

```json
{
  "status": "success",
  "provider": "ollama",
  "model": "qwen2.5vl:7b",
  "response": "{\"merchant\": \"...\", \"total\": \"...\", \"date\": \"...\"}",
  "structured": {"merchant": "...", "total": "...", "date": "..."},
  "actual_cost_usd": 0.0,
  "cost_source": "local"
}
```
