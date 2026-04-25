## 1. Extract ToolOutput type (Phase 1 — prep)

- [x] 1.1 Define `ToolOutput` enum in `src/lib.rs` with `Text(String)` and `TextWithImages { text: String, images: Vec<Vec<u8>> }` variants. Add `pub mod cli;` to lib.rs (empty module for now)
- [x] 1.2 Add conversion method `ToolOutput::into_call_tool_result(self) -> CallToolResult` for MCP wrapper use (base64-encodes images into `Content::image`)

## 2. Refactor image-returning tools to return ToolOutput (Phase 1 — prep)

- [x] 2.1 Extract `render_pdf` core logic to return `ToolOutput`; MCP-facing method wraps via `into_call_tool_result`. Verify existing tests pass
- [x] 2.2 Extract `begin_invoice_upload_impl` core logic to return `(Uuid, Vec<u8>, ToolOutput)` (uuid, pdf_bytes, output); MCP wrapper stores session in HashMap and converts output. Verify existing tests pass
- [x] 2.3 Extract `begin_recreate_impl` core logic to return `(Uuid, String, String, Vec<u8>, String, ToolOutput)` (uuid, doc_type, document_id, pdf_bytes, filename, output); MCP wrapper stores session in HashMap and converts output. Verify existing tests pass
- [x] 2.4 Refactor `get_document_impl` to return `ToolOutput::Text` when `include_pdf=false` and `ToolOutput::TextWithImages` when `include_pdf=true`; MCP wrapper converts. Verify existing tests pass

## 3. Refactor finish_* methods to accept session data (Phase 1 — prep)

- [x] 3.1 Change `finish_invoice_upload_impl` signature to accept `pdf_bytes: Vec<u8>` and `filename: String` as parameters instead of reading from `self.pending_uploads`
- [x] 3.2 MCP wrapper for `finish_invoice_upload`: remove session from HashMap (getting owned data), call `_impl` with owned session data, only on failure re-insert session into HashMap for retry. Verify existing tests pass
- [x] 3.3 Change `finish_recreate_impl` signature to accept `pdf_bytes: Vec<u8>`, `filename: String`, `session_doc_type: String`, `session_document_id: String` as parameters instead of reading from `self.pending_recreates`. The doc_type mismatch validation (`params.doc_type != session_doc_type`) stays inside `_impl`
- [x] 3.4 MCP wrapper for `finish_recreate`: remove session from HashMap (getting owned data), call `_impl` with owned session data, only on failure re-insert session into HashMap for retry. This normalizes from current eager-remove behavior to remove-with-retry. Verify existing tests pass

## 4. Extract prompt resolution and shared setup (Phase 1 — prep)

- [x] 4.1 Extract `resolve_prompt(name: &str, arguments: &HashMap<String, String>) -> Result<PromptOutput, String>` as a standalone function (not method on HoldedMcp). Move the conditional logic for review_loop (interactive/non-interactive mode) into this function. MCP `get_prompt` handler calls this and wraps result
- [x] 4.2 Extract `list_prompts_metadata() -> Vec<PromptInfo>` returning name + description + argument info for each prompt
- [x] 4.3 Extract shared runtime setup from `main.rs` into `pub fn build_runtime(api_key: String) -> HoldedMcp` in `lib.rs`. This function reads `CURRENCYLAYER_API_KEY` from env internally, creates HoldedClient, ExchangeRateClient, verifies pdfium. Tracing init remains in `main.rs` (called before the --mcp / CLI branch point). Verify existing tests pass after extraction

## 5. CLI argument parsing (Phase 2 — add CLI)

- [x] 5.1 Update `Cli` struct in `main.rs`: add `--mcp` flag, add `Option<Command>` subcommand field with `subcommand_required = false`
- [x] 5.2 Define `Command` enum in `src/cli.rs` with exactly 23 tool variants (one per MCP tool, kebab-case names) + `Instructions` variant = 24 total. Each tool variant carries `#[arg(long)] params: Option<String>`. `Instructions` carries `name: Option<String>` + `#[arg(long)] params: Option<String>`
- [x] 5.3 Implement `deserialize_params<T: DeserializeOwned>(params: Option<String>) -> Result<T, CliError>` helper — parses JSON or returns `T::default()` when None. Deserialization errors produce `CliError::Startup` (stderr, not JSON)
- [x] 5.4 Update `main.rs` entrypoint: tracing init first (always), then `build_runtime`. If `--mcp` → call `server.spawn_cleanup_task()` then MCP server path. If subcommand → CLI dispatch (NO spawn_cleanup_task). If neither → print help. Startup errors (missing API key) → stderr + exit 1

## 6. CLI dispatch and output formatting (Phase 2 — add CLI)

- [x] 6.1 Implement dispatch for text-only tools (19 tools): `list_contacts`, `get_contact`, `create_contact`, `update_contact`, `delete_contact`, `list_taxes`, `list_expenses_accounts`, `create_expenses_account`, `list_documents`, `send_document`, `update_document`, `list_numbering_series`, `list_treasuries`, `pay_document`, `calculate`, `get_exchange_rate`, `find_or_create_supplier`, `finish_invoice_upload`, `finish_recreate`. Each arm: deserialize params → call method → wrap in `ToolOutput::Text`
- [x] 6.2 Implement dispatch for image-returning tools (4 tools): `render_pdf`, `begin_invoice_upload`, `begin_recreate`, `get_document`. Each arm: deserialize params → call core method → get `ToolOutput`
- [x] 6.3 Implement text output path: for `ToolOutput::Text`, print compact JSON to stdout, exit 0
- [x] 6.4 Implement image output path: for `ToolOutput::TextWithImages`, create fresh temp dir (`/tmp/holded-mcp-XXXXXX/`), write PNGs as `page-N.png`, parse text as JSON, merge `"images"` array with absolute paths, print compact JSON to stdout, exit 0
- [x] 6.5 Implement tool error output: `{"error":"..."}` to stdout with exit code 1
- [x] 6.6 Implement startup error output: human-readable message to stderr with exit code 1, no JSON to stdout. This covers: missing API key, malformed `--params` JSON, missing required params fields

## 7. CLI session persistence (Phase 2 — add CLI)

- [x] 7.1 Implement `create_session_dir(uuid, pdf_bytes, filename, pages, extra_meta) -> Result<PathBuf>` — writes meta.json (with `created_at` as Unix timestamp via `SystemTime::now()`), source.pdf, page-N.png files to `/tmp/holded-mcp-sessions/<uuid>/`
- [x] 7.2 Implement `read_session(uuid) -> Result<SessionData>` — reads meta.json and source.pdf from session dir. `SessionData` includes pdf_bytes, filename, created_at, and optional doc_type/document_id for recreate sessions
- [x] 7.3 Implement `cleanup_session(uuid) -> Result<()>` — removes session directory
- [x] 7.4 Implement `cleanup_stale_sessions(ttl_secs: u64)` — scans `/tmp/holded-mcp-sessions/`, removes dirs with `created_at` older than TTL, logs errors to stderr via tracing (non-fatal)
- [x] 7.5 Wire `begin-invoice-upload` CLI path: call core logic, create session dir, call `cleanup_stale_sessions`, output JSON with uuid + sessionDir + images
- [x] 7.6 Wire `begin-recreate` CLI path: call core logic, create session dir (with doc_type/document_id in meta), call `cleanup_stale_sessions`, output JSON
- [x] 7.7 Wire `finish-invoice-upload` CLI path: read session, call `finish_invoice_upload_impl` with session data, cleanup session dir on success only (preserve on failure for retry)
- [x] 7.8 Wire `finish-recreate` CLI path: read session, call `finish_recreate_impl` with session data (doc_type validation happens inside _impl), cleanup session dir on success only

## 8. CLI instructions subcommand (Phase 2 — add CLI)

- [x] 8.1 Implement `instructions` list mode: no name argument → call `list_prompts_metadata`, output as compact JSON array
- [x] 8.2 Implement `instructions` render mode: name argument → normalize hyphens to underscores, deserialize `--params` into `HashMap<String, String>`, call `resolve_prompt`, output as compact JSON with `description` and `text` fields
- [x] 8.3 Handle errors: unknown prompt name → `{"error":"..."}` with exit 1; missing required argument → `{"error":"..."}` including argument name with exit 1
