## Context

The `holded-mcp` binary is currently a single-purpose MCP server that communicates over stdio. All 23 tools and 3 prompts are accessible only through the MCP protocol. The business logic lives in `HoldedMcp` methods on `server.rs`, with tool methods returning either `String` (compact JSON) or `Result<CallToolResult, rmcp::Error>` (for image-bearing responses). Four tools return images: `begin_invoice_upload`, `begin_recreate`, `get_document` (with `includePdf`), and `render_pdf`. Two tool pairs (`begin_invoice_upload`/`finish_invoice_upload` and `begin_recreate`/`finish_recreate`) maintain in-memory session state via `Arc<Mutex<HashMap<Uuid, _>>>`.

## Goals / Non-Goals

**Goals:**
- Single binary with `--mcp` for server mode, CLI subcommands as default
- Every MCP tool exposed as a CLI subcommand accepting `--params '{...}'`
- `instructions` subcommand for listing/rendering MCP prompts
- All output is compact JSON to stdout
- Image content written to temp PNGs, paths included in JSON output
- Stateful tool pairs persist session to temp directory between CLI invocations
- Prep refactoring: decouple business logic from MCP response types so CLI and MCP share the same core

**Non-Goals:**
- Pretty-print or human-formatted output modes (always compact JSON)
- Individual CLI flags per tool parameter (always `--params`)
- Running as an MCP client (CLI calls methods directly, no MCP protocol)
- Custom temp directory configuration (use system tmpdir)
- Tab completion or shell integration

## Decisions

### D1: Single binary with `--mcp` flag — clap struct layout

The `--mcp` flag gates between MCP server mode and CLI mode. The clap struct uses `Option<Command>` with `subcommand_required = false`:

```rust
#[derive(Parser)]
#[command(name = "holded-mcp", subcommand_required = false)]
struct Cli {
    #[arg(long, env = "HOLDED_API_KEY")]
    api_key: Option<String>,

    /// Run as MCP server on stdio
    #[arg(long)]
    mcp: bool,

    #[command(subcommand)]
    command: Option<Command>,
}
```

When `--mcp` is present (regardless of subcommand), the binary enters MCP server mode. When absent with a subcommand, CLI dispatch runs. When absent with no subcommand, clap prints help.

**Alternative considered**: Two binaries (`holded-mcp` for server, `holded` for CLI). Rejected — same crate, same dependencies, unnecessary packaging complexity.

**Alternative considered**: `serve` subcommand instead of `--mcp` flag. Rejected — flag is simpler for MCP client configuration (just append `--mcp` to the command).

### D2: Direct method calls, not MCP client

CLI subcommands construct `HoldedMcp` and call tool methods directly. No MCP protocol involvement.

**Rationale**: The methods already exist with clean signatures. Adding MCP client→server communication would add latency, serde roundtrips, and a child-process lifecycle for zero benefit.

### D3: `--params` with serde_json deserialization — dispatch mechanism

Every subcommand takes a single `--params '{...}'` argument. Tools with no parameters omit `--params`. The `Command` enum carries a raw `Option<String>` for the params JSON:

```rust
#[derive(Subcommand)]
enum Command {
    ListContacts   { #[arg(long)] params: Option<String> },
    GetContact     { #[arg(long)] params: Option<String> },
    // ... all 23 tools + Instructions
    Instructions   { name: Option<String>, #[arg(long)] params: Option<String> },
}
```

Each match arm in the dispatch function deserializes into the correct typed struct:

```rust
Command::ListContacts { params } => {
    let p: ListContactsParams = deserialize_params(params)?;
    ToolOutput::Text(server.list_contacts(p).await)
}
```

For tools that take a bare `String` param (e.g., `render_pdf` takes `pdf_path: String`), the `--params` JSON uses an object with the param name as key: `--params '{"pdf_path": "/path/to/file.pdf"}'`. A thin wrapper struct handles this deserialization.

**Rationale**: The param structs already derive `Deserialize`. This gives the CLI the exact same schema as MCP with zero duplication. LLMs construct JSON trivially. The `serde_json::Value` → typed struct conversion happens per-arm, keeping the enum simple.

### D4: Extract `ToolOutput` sum type for tool return values

Currently tool methods return heterogeneous types: some `String`, some `Result<CallToolResult, rmcp::Error>`. Introduce a common return type:

```rust
pub enum ToolOutput {
    /// Pure text/JSON output (most tools)
    Text(String),
    /// Text metadata + raw PNG page images (4 image-bearing tools)
    TextWithImages {
        text: String,
        images: Vec<Vec<u8>>,  // raw PNG bytes
    },
}
```

The MCP wrapper converts `TextWithImages` → base64 `Content::image`. The CLI wrapper writes PNGs to tempdir and includes paths in JSON.

Note: `get_document` is the only tool that conditionally returns either variant — `ToolOutput::Text` when `include_pdf=false`, `ToolOutput::TextWithImages` when `include_pdf=true`. All other image-returning tools always return `TextWithImages`.

**Alternative considered**: Have CLI call the MCP-returning methods and extract from `CallToolResult`. Rejected — requires base64 decode roundtrip and couples CLI to MCP types.

### D5: Session persistence via temp directory

Stateful tool pairs (`begin_*/finish_*`) persist session state to a well-known temp directory:

```
/tmp/holded-mcp-sessions/<uuid>/
  meta.json       ← serialized session metadata
  source.pdf      ← raw PDF bytes
  page-1.png      ← rendered pages (for inspection)
  page-2.png
```

`begin_*` creates the directory and returns its path + UUID in the JSON output. `finish_*` reads from it and removes the directory on success (after the pipeline completes, not before — see note below).

**Serialization detail**: `PendingUpload` and `PendingRecreate` currently use `std::time::Instant` for `created_at`, which is not serializable. For `meta.json`, persist `created_at` as a Unix timestamp (seconds since epoch) via `SystemTime::now()`. This also enables the opportunistic TTL cleanup (see D5a below).

**Session lifecycle refactoring**: The core `finish_*_impl` methods are refactored to accept the session's data fields directly (`pdf_bytes: Vec<u8>`, `filename: String`, and for recreate: `doc_type: String`, `document_id: String`) rather than reading from the HashMap. Each wrapper (MCP/CLI) retrieves session data its own way and passes it in. Session cleanup (HashMap remove / tempdir delete) also happens in the wrapper, *after* the pipeline succeeds.

Note: `finish_recreate_impl` currently removes the session from the HashMap *before* running the pipeline (eager consume). `finish_invoice_upload_impl` removes *after*. Phase 1 normalizes both to remove-after-success for consistency and to enable CLI retry on failure.

**For `begin_recreate` sessions**, `meta.json` additionally includes `doc_type` and `document_id` fields (needed for validation in `finish_recreate`). No separate `old-document.json` is needed — `finish_recreate_impl` only uses `doc_type` and `document_id` from the session, not the full old document.

#### D5a: Opportunistic session cleanup (CLI mode)

CLI mode has no background cleanup task. Instead, each `begin_*` invocation scans `/tmp/holded-mcp-sessions/` and removes directories older than 1800 seconds (same TTL as MCP mode). The `created_at` Unix timestamp in `meta.json` enables this check. This is best-effort — stale directories are harmless (just disk space).

### D6: `instructions` subcommand

```
holded-mcp instructions                                  → list prompts as JSON array
holded-mcp instructions process-invoice                  → render prompt text to stdout
holded-mcp instructions review-loop --params '{"date_from":"2026-01-01","date_to":"2026-03-31"}'
```

Prompt resolution logic is extracted from the `get_prompt` handler into a standalone function:

```rust
pub fn resolve_prompt(
    name: &str,
    arguments: &HashMap<String, String>,
) -> Result<PromptOutput, String>

pub struct PromptOutput {
    pub description: String,
    pub text: String,
}
```

This function contains the conditional branching (e.g., `review_loop`'s interactive/non-interactive mode selection based on `output_file` presence) and template interpolation. It does not depend on `RequestContext` or any MCP types. Both the MCP `get_prompt` handler and the CLI `instructions` subcommand call it.

The name accepts either underscores or hyphens (normalized to underscores internally) for ergonomics.

### D7: Error handling — exit codes and JSON errors

All errors produce `{"error": "..."}` on stdout with exit code 1. This is consistent with how most tools already return errors. No stderr output except tracing logs (which go to stderr already).

### D8: "Make the change easy first" — phased refactoring

Phase 1 (prep, no behavior change):
1. Extract `ToolOutput` type to `lib.rs`
2. Refactor 4 image-returning tools: extract core logic to return `ToolOutput`, MCP wrapper converts to `CallToolResult`. `get_document` returns `Text` or `TextWithImages` conditionally on `include_pdf`
3. Refactor `finish_invoice_upload_impl` and `finish_recreate_impl`: accept session data as parameters (`pdf_bytes`, `filename`, and for recreate: `doc_type`, `document_id`). Wrappers handle session lookup + cleanup. Normalize both to remove-after-success (fixes existing inconsistency where `finish_recreate` eagerly removes before pipeline)
4. Extract `resolve_prompt(name, arguments) → Result<PromptOutput, String>` from `get_prompt` handler
5. Extract shared runtime setup (HoldedClient, ExchangeRateClient, pdfium verify, tracing) to `lib.rs`

Phase 2 (add CLI):
1. Add `src/cli.rs` with `Command` enum, dispatch function, `deserialize_params` helper
2. Update `main.rs` with `--mcp` gate using `Option<Command>` + `subcommand_required = false`
3. Implement temp-dir session persistence: write/read/cleanup for begin/finish pairs
4. Implement `instructions` subcommand using extracted `resolve_prompt`
5. Implement image-to-tmpfile for standalone tools (`render_pdf`, `get_document`)

## Risks / Trade-offs

- **[Stateful session loss]** → CLI sessions stored in `/tmp` may be cleared by OS or between reboots. Acceptable — sessions are short-lived (begin → inspect → finish within minutes). Mitigation: clear error message when session not found.
- **[Breaking change]** → Bare `holded-mcp` no longer starts MCP server. Mitigation: update all MCP client configs to pass `--mcp`. No backwards compat concern per Chief.
- **[Refactoring risk in Phase 1]** → Changing return types of 4 tool methods touches core paths. Mitigation: existing integration tests verify behavior; all refactoring is mechanical (extract, wrap).
- **[Large `Command` enum]** → 23 subcommands + `instructions`. Manageable — each variant is trivial (name + optional params string). Dispatch is a match on variant name.
