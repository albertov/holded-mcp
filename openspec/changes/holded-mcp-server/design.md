## Context

We are building a greenfield Rust MCP server (`holded-mcp`) that bridges AI agents to Holded's accounting platform. The primary consumer is a 32B multimodal model (Sonnet 3.5-equivalent) acting as an accounting assistant — it reads invoice images, extracts structured data, and calls MCP tools to upload them to Holded with the original PDF attached for tax compliance.

Current state: a Claude Code skill (`facturas-compras-holded`) extracts invoice data to XLSX for manual Holded import. This is being replaced by direct API integration via MCP tools.

Holded exposes two REST API modules sharing the same API-key auth:
- **Invoicing API**: `https://api.holded.com/api/invoicing/v1` (contacts, documents, taxes, expenses accounts, treasury, payment methods)
- **Accounting API**: `https://api.holded.com/api/accounting/v1` (chart of accounts, daily ledger entries)

The MCP SDK is `rmcp` v1.5 (Rust edition 2024, 8.2M downloads, mature). It provides `#[tool]` macros for declarative tool definitions. We use the stdio transport — the server runs as a child process of the MCP client, sharing the same filesystem.

## Goals / Non-Goals

**Goals:**
- Single Rust binary serving MCP over stdio (child process of the MCP client, shared filesystem)
- Composite tools that orchestrate multi-step API flows so the agent makes 1 tool call instead of 5
- Escape-hatch tools for edge cases where the agent needs to investigate or handle non-standard situations
- A decimal-precise calculator tool so the agent never does financial arithmetic itself
- Rate limiting and caching to be a polite Holded API client
- Clean enough tool schemas that a 32B model can use them reliably

**Non-Goals:**
- Covering all 145 Holded API endpoints — only accounting-relevant ones
- Real-time sync or webhooks from Holded
- Multi-tenant support (one API key per server instance)
- A web UI or dashboard
- OCR or invoice parsing — the agent model handles vision, the MCP server handles Holded

## Decisions

### D1: rmcp v1.5 SDK

**Choice**: Use the official Rust MCP SDK (`rmcp` crate v1.5).

**Alternatives considered**:
- Hand-roll JSON-RPC: Full control but enormous effort for spec compliance, no community
- TypeScript SDK: More examples available but doesn't match our Rust preference and adds a runtime dependency

**Rationale**: rmcp is the official SDK (3.3K stars, mature), provides declarative `#[tool]` macros, handles JSON-RPC protocol correctly, and supports both transports we need via feature flags. Rust edition 2024.

### D2: stdio-only transport

**Choice**: Serve MCP exclusively over stdio. The binary is invoked as a child process by the MCP client (e.g., Claude Code).

```
holded-mcp    # communicates via stdin/stdout
```

**Rationale**: The primary use case is a local agent processing invoices. stdio means agent and server share the filesystem — PDFs can be referenced by local path, no need for URL fetching or base64 encoding. This eliminates the complexity of HTTP session management, factory patterns, and axum dependencies. HTTP transport can be added later if remote agent support is needed.

### D3: Holded API client ownership

**Choice**: The `HoldedMcp` handler owns a `HoldedClient` directly (no `Arc` needed for single-session stdio).

```rust
struct HoldedMcp {
    client: HoldedClient,
    pending_uploads: HashMap<Uuid, PendingUpload>,
}
```

**Rationale**: With stdio there is exactly one MCP session. The client, rate limiter, cache, and pending uploads all live in the single handler instance. No shared-state synchronization needed.

### D4: Token bucket rate limiter with backoff

**Choice**: Token bucket (configurable, default ~5 req/sec) + exponential backoff on HTTP 429.

**Alternatives considered**:
- No rate limiting: rude client, risk of bans
- Fixed delay between requests: simple but wastes throughput on bursts

**Rationale**: Token bucket allows natural bursts (e.g., the 6 sequential calls inside `upload_purchase_invoice`) while maintaining a sustainable average rate. Configurable via `HOLDED_RATE_LIMIT` env var (requests/second).

### D5: In-memory cache with TTL

**Choice**: Cache reference data (taxes, expenses accounts, contacts) in memory with configurable TTL (default 5 minutes).

**Invalidation**: On mutation operations (e.g., `create_expenses_account` invalidates the expenses accounts cache, `create_contact` / `find_or_create_supplier` invalidates the contacts cache).

**Rationale**: Reference data changes rarely. Caching avoids redundant API calls, especially when processing multiple invoices in a batch. TTL prevents stale data from persisting indefinitely. No external cache dependency (Redis, etc.) — this is a single-process server.

### D6: Exact decimal arithmetic via `rust_decimal`

**Choice**: Use the `rust_decimal` crate for all money calculations in the `calculate` tool and internally.

**Alternatives considered**:
- f64: Floating point is unacceptable for money (0.1 + 0.2 != 0.3)
- Integer cents: Works but clumsy for expression parsing

**Rationale**: `rust_decimal` provides 128-bit decimal arithmetic with proper rounding modes. The `calculate` tool parses infix expressions (e.g., `"100.50 * 3 * 1.21"`) and evaluates with exact decimal math. This is critical — the agent must be able to verify invoice totals.

### D7: Contact resolution strategy

**Choice**: For composite tools, resolve contacts by paginating `GET /contacts` and filtering by NIF (the `code` field) client-side.

**Why not use `contactCode` on document creation directly?** It works for matching existing contacts, but:
1. We can't verify the match before committing
2. If the contact doesn't exist, Holded creates a minimal one (just name + NIF) — we want full details (address, tax operation, default expense account)
3. We need the contact ID to check for duplicates

**Optimization**: The contacts cache (D5) means we typically only paginate once per session. For new contacts not yet in cache, we create them explicitly and add to cache.

### D8: Date handling — ISO 8601 in, timestamps internally

**Choice**: All MCP tool parameters accept dates as ISO 8601 strings (`"2026-02-12"`). The server converts to Unix timestamps for Holded API calls.

**Rationale**: Agents work with human-readable dates. Unix timestamps are error-prone (off-by-one timezone issues, hard to verify in tool output). The server handles conversion consistently.

### D9: Tool router composition

**Choice**: Split tools across named `#[tool_router]` blocks, merged in the constructor.

```rust
#[tool_router(router = composite_tools)]
impl HoldedMcp { ... }

#[tool_router(router = escape_hatch_tools)]
impl HoldedMcp { ... }

#[tool_router(router = utility_tools)]
impl HoldedMcp { ... }  // calculate

// Constructor merges: composite_tools() + escape_hatch_tools() + utility_tools()
```

**Rationale**: Keeps tool definitions organized by domain while producing a single MCP server. `rmcp` supports this via `ToolRouter::Add` implementation.

### D10: Error mapping — context-rich MCP errors

**Choice**: Map Holded API errors to MCP `CallToolResult` with `is_error: true` and a structured message including:
- The Holded HTTP status code
- The Holded error body (if JSON)
- Which step of a composite operation failed
- What was already done (for composite tools, report partial progress)

**Rationale**: The agent needs enough context to decide whether to retry, use an escape hatch, or report to the user. "400 Bad Request" alone is useless; "Step 3/4 failed: create_document returned 400 — contactCode 'B1234' not found. Steps 1-2 succeeded: contact lookup returned no match." is actionable.

### D11: Tax-compliant invoice numbering via Holded numbering series

**Choice**: Delegate sequential invoice numbering to Holded's Numbering Series API. The `finish_invoice_upload` tool accepts an optional `numbering_series` parameter (name or ID) and passes the resolved `numSerieId` to the document creation endpoint. Holded auto-generates the next sequential number.

**Why this matters**: Spanish tax law requires outgoing invoice numbers to be strictly sequential with no gaps. This is not something the MCP server or agent should try to manage — Holded's numbering series are designed for this. The server's job is to ensure the `numSerieId` is always passed correctly.

**Distinction by doc type**:
- **Sales invoices**: The numbering series assigns *our* sequential invoice number. Critical for tax compliance.
- **Purchase invoices**: Holded assigns an internal tracking number via its series, but the *supplier's* invoice number (read from the PDF) is recorded separately in `invoiceNum`.

**Alternatives considered**:
- Agent generates invoice numbers: Dangerous — risks gaps, duplicates, non-compliance.
- Server generates numbers: Reimplements what Holded already does, risks desync.

### D12: File handling for PDF attachment

**Choice**: `begin_invoice_upload` accepts a local filesystem path (`pdf_path: String`). The server reads the file into memory and retains the bytes for the finish phase.

**Rationale**: With stdio transport, agent and server share the filesystem. No URL fetching or base64 encoding needed — a simple path string is the most natural interface.

## Risks / Trade-offs

**[Holded API rate limits unknown]** → We assume limits exist and implement conservative rate limiting (D4). If we discover specific limits, we adjust. Over-cautious is better than banned.

**[Contact search is O(n) over all contacts]** → The Holded API lacks NIF-based search. Paginating all contacts is expensive for large contact lists. → Mitigated by caching (D5). If a Holded account has >10K contacts, we may need to revisit with a local index.

**[Holded API may change without notice]** → The API is versioned (v1) but docs are sparse on deprecation policy. → Pin to v1 endpoints, use defensive deserialization (`#[serde(default)]` on optional fields), log unexpected response shapes.

**[32B model may struggle with complex tool schemas]** → Composite tool parameters are deliberately flat (no deeply nested objects). → Test with actual 32B model early; simplify schemas if tool-use accuracy drops.

**[Partial failure in composite tools]** → `upload_purchase_invoice` does 4-6 API calls. If step 5 fails, steps 1-4 already happened. → Report partial progress in error response (D10). The agent or user can decide what to clean up. Holded doesn't support transactions.

**[Stale cache serving wrong data]** → 5-minute TTL means up to 5 minutes of stale reference data. → Acceptable for taxes/expenses accounts which change rarely. Mutation operations invalidate immediately (D5). For contacts, the composite tools always do a fresh lookup if cache miss on NIF.

## Open Questions

- **Holded API pagination limit**: Docs say 500 items/page. What's the max page count? Need to test with real data.
- **Tax key prefix convention**: Purchase taxes appear to use `p_` prefix (e.g., `p_iva_21`) vs `s_` for sales. Need to verify this pattern holds for all tax types via the live API.
