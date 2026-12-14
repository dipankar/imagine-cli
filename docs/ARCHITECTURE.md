# Architecture

## Design Principles

1. **Machine-first output** — JSON by default, human-readable as opt-in
2. **Information-rich** — provide everything an AI agent needs to make decisions
3. **Cost-aware** — cost estimation is a first-class feature, not an afterthought
4. **Offline-friendly** — local caching reduces API calls
5. **Simple** — no interactive prompts, no embedded LLM, pure CLI

## Module Structure

```
src/
├── main.rs           Entrypoint. Parses CLI args (JSON usage errors), resolves the provider, dispatches.
├── errors.rs         ImagineError: stable error codes, hints, exit codes, JSON error envelope.
├── config.rs         Config ([api], [defaults], [cache], [openrouter], [ollama]); env overrides; 0600 atomic writes.
├── output.rs         JSON and human-readable table printing utilities.
├── providers/
│   ├── mod.rs        Provider trait + AnyProvider (static dispatch), request/outcome types, structured-output helpers.
│   ├── openrouter.rs Catalogue, generation/editing/analysis via chat completions, routing, billed cost, account.
│   └── ollama.rs     /api/tags + /api/show capabilities, vision analysis via /api/chat; no generation.
├── api/
│   ├── client.rs     OpenRouterClient: auth headers, timeouts, retries with backoff/Retry-After,
│   │                 models, chat completions, generation stats, key, credits.
│   ├── types.rs      API request/response types and output types. RawModel -> ImageModel.
│   └── image.rs      Base64 encode/decode, image extraction from responses, MIME/extension detection.
├── commands/
│   ├── models.rs     Models list/search/info; OpenRouter catalogue with TTL cache.
│   ├── cost.rs       Cost estimation (token, per-image, per-megapixel; request fees; variable pricing).
│   ├── generate.rs   Generation and editing: dry run, save image + sidecar, ledger entry.
│   ├── describe.rs   Analysis (alias analyze), structured output, ledger entry.
│   ├── history.rs    Ledger list/last/stats (by model and provider).
│   └── config_cmd.rs Config show (redacted)/set/init.
├── mcp/              MCP server; each tool runs the CLI as a subprocess.
└── cache/
    ├── models.rs     ModelCache. TTL-based cache in ~/.imagine/cache/.
    └── history.rs    HistoryStore. Locked, atomically written JSON ledger with pruning.
```

## Data Flow

### Model Discovery
```
imagine models list [--provider ollama]
  -> Config::load(); resolve provider (flag > IMAGINE_PROVIDER > config > openrouter)
  -> OpenRouter: ModelCache (TTL) or GET /models -> RawModel::to_image_model()
     Ollama: GET /api/tags, POST /api/show per model (capabilities)
  -> filter/sort
  -> print_json() or print_human_table()
```

### Image Generation
```
imagine generate --model X --prompt Y
  -> Build ChatCompletionRequest (model, messages, modalities, image_config,
     models fallbacks, provider routing preferences)
  -> [--dry-run] print request + cost estimate, stop
  -> POST /chat/completions (retries only on 429/connect failures)
  -> Extract image from choices[0].message.images (data URL or URL)
  -> save_image(); GET /generation?id= for billed cost (fallback: usage.cost)
  -> Save .json sidecar; HistoryStore::record()
  -> print_json(GenerationResult)
```

### Image Editing
```
imagine edit --input photo.jpg --prompt "edit instructions"
  -> encode_image_to_base64(input)
  -> Build multimodal message [ImageUrl, Text]
  -> Same flow as generation
```

## Pricing Models

Three pricing categories handled in `cost.rs`:

1. **Token-based** (Gemini, GPT-5): `input_tokens * prompt_price + output_tokens * completion_price`
2. **Per-image** (Seedream): fixed `pricing.image` per generation
3. **Per-megapixel** (FLUX): cost scales with output resolution

## Caching Strategy

- **Models list**: `~/.imagine/cache/models.json` with configurable TTL (default 24h)
- Cache stores enriched `ImageModel` objects, not raw API responses
- `--refresh` flag bypasses cache
- Cache miss triggers API call + save

## Image Output

- Generated images saved as PNG files
- Each image gets a `.json` sidecar with full metadata (model, prompt, cost, timing)
- All generations logged to `~/.imagine/history.json`
- History is append-only with configurable max entries (oldest pruned)

## Error Handling

- All errors map to `ImagineError` enum
- Each variant has a string error code and exit code
- Errors print as structured JSON to stderr
- API errors include upstream status code and message
