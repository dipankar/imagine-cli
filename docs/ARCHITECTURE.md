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
├── main.rs           Entrypoint. Parses CLI args, loads config, dispatches to commands.
├── errors.rs         ImagineError enum. Structured JSON error output to stderr.
├── config.rs         Config struct. Loads from ~/.imagine/config.toml + OPENROUTER_API_KEY env.
├── output.rs         JSON and human-readable table printing utilities.
├── api/
│   ├── client.rs     OpenRouterClient. Single HTTP client with auth headers.
│   │                 Three methods: fetch_models, generate_image, get_generation_stats.
│   ├── types.rs      All data structures: API request/response types, enriched output types.
│   │                 RawModel -> ImageModel conversion with derived capabilities.
│   └── image.rs      Base64 encode/decode. Image file save. MIME detection.
├── commands/
│   ├── models.rs     Models list/search/info. Uses cache, formats output.
│   ├── cost.rs       Cost estimation with 3 pricing models (token, per-image, per-MP).
│   ├── generate.rs   Image generation. Builds request, saves image + sidecar + history.
│   ├── edit.rs       Image editing. Encodes input image, builds multimodal request.
│   ├── history.rs    History list/last/stats from local JSON store.
│   └── config_cmd.rs Config show/set/init operations.
└── cache/
    ├── models.rs     ModelCache. TTL-based cache in ~/.imagine/cache/models.json.
    └── history.rs    HistoryStore. Append-only JSON log with max entry pruning.
```

## Data Flow

### Model Discovery
```
imagine models list
  -> Config::load() (get API key)
  -> ModelCache::load() (check TTL)
  -> [if expired] OpenRouterClient::fetch_models() -> ModelCache::save()
  -> RawModel::to_image_model() (enrich with derived fields)
  -> filter/sort
  -> print_json() or print_human_table()
```

### Image Generation
```
imagine generate --model X --prompt Y
  -> Config::load()
  -> OpenRouterClient::new()
  -> Build ChatCompletionRequest (model, messages, modalities, image_config)
  -> OpenRouterClient::generate_image()
  -> Extract base64 from response.choices[0].message.images[0]
  -> decode_base64_image() -> save_image()
  -> get_generation_stats() (actual cost)
  -> Save .json sidecar
  -> HistoryStore::append()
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
