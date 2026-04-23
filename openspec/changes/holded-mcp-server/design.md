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

**Rationale**: Token bucket allows natural bursts (e.g., the 6 sequential calls inside `finish_invoice_upload`) while maintaining a sustainable average rate. Configurable via `HOLDED_RATE_LIMIT` env var (requests/second).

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

### D13: PDF rendering via pdfium-render + nixpkgs pdfium-binaries

**Choice**: Use the `pdfium-render` Rust crate (v0.9) with dynamic linking against `pdfium-binaries` from nixpkgs. The library is loaded via `dlopen` at runtime — the binary has no link-time dependency on pdfium.

**Spike results** (verified in `spike/pdfium-test/`):
- `pdfium-binaries` from nixpkgs provides only `libpdfium.so` (5.6 MB shared library) + C headers. No static `.a` archive exists — not even in `pkgsStatic.pdfium-binaries`.
- `pdfium-render` uses `libloading` to `dlopen` pdfium at runtime. The Rust binary never links against it at compile time.
- Static linking is **not feasible** without building PDFium (a Chromium-scale C++ project) from source. Not worth the effort.
- Dynamic linking works cleanly via `patchelf --add-rpath` in the Nix derivation's `postFixup`, making the packaged binary self-contained with no wrapper script or env vars needed at runtime.

**Alternatives considered**:
- Shell out to `pdftoppm` (poppler-utils): Simpler dependency but slower (process spawn per page), harder error handling, poppler is a larger dependency than pdfium
- Pure Rust PDF crates (`lopdf` + `tiny-skia`): None offer production-quality rendering. PDFium is Chrome's battle-tested PDF engine.
- Static linking with pdfium: Impossible with prebuilt binaries, building from source is a massive yak shave

**Configuration**:
- Use `pdfium_7350` feature flag (compatible with nixpkgs builds 7363+ on stable and 7734+ on unstable)
- Initialize pdfium once at server startup, reuse the `Pdfium` instance for all PDF rendering
- In dev (`nix develop`): pdfium found via `LD_LIBRARY_PATH` / `PDFIUM_LIB_PATH` env vars
- In production (`nix build`): pdfium found via RPATH embedded by `patchelf --add-rpath`

### D14: Nix flake build strategy

**Choice**: Build with `rustPlatform.buildRustPackage` on regular glibc (not musl/static). Use a Nix flake with devShell, package derivation, treefmt, and overlay.

**Build structure**:
```
flake.nix
├── packages.default = rustPlatform.buildRustPackage {
│     nativeBuildInputs = [ pkg-config cmake perl ];  # for aws-lc-rs (reqwest TLS)
│     buildInputs = [ pdfium-binaries ];
│     postFixup = "patchelf --add-rpath ${pdfium}/lib $out/bin/holded-mcp";
│   }
├── devShells.default = mkShell {
│     packages = [ rustc cargo rust-analyzer clippy pkg-config cmake pdfium-binaries treefmt ];
│     LD_LIBRARY_PATH = "${pdfium-binaries}/lib";
│     PDFIUM_LIB_PATH = "${pdfium-binaries}/lib";
│   }
├── checks.formatting (treefmt-nix: rustfmt + nixfmt)
└── formatter (nix fmt)
```

**Why not musl/static**: pdfium-binaries only ships a glibc `.so`. Since we must dynamically link pdfium anyway, musl provides no benefit — we'd still need the shared library at runtime. The Nix closure is self-contained regardless: all dependencies (including pdfium) live in the Nix store and are referenced by RPATH.

**TLS backend**: reqwest uses the default `rustls` + `aws-lc-rs` crypto provider. This requires a C/C++ compiler and CMake at build time (via `nativeBuildInputs`) but avoids any OpenSSL dependency. aws-lc-rs is well-tested with glibc builds.

**Binary footprint**: ~8.5 MB binary + 5.6 MB libpdfium.so = ~14 MB runtime. Nix closure ~62 MB (dominated by glibc/gcc-lib shared with the system).

**Alternatives considered**:
- `pkgsStatic` with musl: Impossible due to pdfium's glibc-only `.so`
- rust-overlay / fenix for Rust toolchain: Not needed — nixpkgs-unstable ships Rust 1.91+ (edition 2024 requires 1.85+)

## Risks / Trade-offs

**[Holded API rate limits unknown]** → We assume limits exist and implement conservative rate limiting (D4). If we discover specific limits, we adjust. Over-cautious is better than banned.

**[Contact search is O(n) over all contacts]** → The Holded API lacks NIF-based search. Paginating all contacts is expensive for large contact lists. → Mitigated by caching (D5). If a Holded account has >10K contacts, we may need to revisit with a local index.

**[Holded API may change without notice]** → The API is versioned (v1) but docs are sparse on deprecation policy. → Pin to v1 endpoints, use defensive deserialization (`#[serde(default)]` on optional fields), log unexpected response shapes.

**[32B model may struggle with complex tool schemas]** → Composite tool parameters are deliberately flat (no deeply nested objects). → Test with actual 32B model early; simplify schemas if tool-use accuracy drops.

**[Partial failure in composite tools]** → `finish_invoice_upload` does 4-6 API calls. If step 5 fails, steps 1-4 already happened. → Report partial progress in error response (D10). The agent or user can decide what to clean up. Holded doesn't support transactions.

**[pdfium-render API version drift]** → The `pdfium_7350` feature flag must roughly match the nixpkgs `pdfium-binaries` build number. If nixpkgs upgrades past the crate's latest supported version, we may need to update `pdfium-render` or pin nixpkgs pdfium. → Low risk: pdfium-render tracks pdfium versions actively.

**[pdfium dlopen failure at runtime]** → If `libpdfium.so` is not found (broken RPATH, wrong Nix store path), `begin_invoice_upload` will fail. → Mitigated by verifying pdfium loads at server startup (fail fast with clear error). The `patchelf --add-rpath` in `postFixup` ensures the Nix-built binary always finds pdfium.

**[Stale cache serving wrong data]** → 5-minute TTL means up to 5 minutes of stale reference data. → Acceptable for taxes/expenses accounts which change rarely. Mutation operations invalidate immediately (D5). For contacts, the composite tools always do a fresh lookup if cache miss on NIF.

## Open Questions

- **Holded API pagination limit**: Docs say 500 items/page. What's the max page count? Need to test with real data.
- **Tax scope field values**: Do all tax entries have a `scope` field? Do the values reliably correspond to `"purchases"` and `"sales"`? The tax key resolution algorithm depends on filtering by this field. Verify via the live API.

### D15: Decimal wire format — String with dot separator

**Choice**: All monetary and decimal fields on MCP tool parameters are `String`, not JSON `number`. The server parses via `Decimal::from_str()`. The server-wide `instructions` and per-tool descriptions both specify the format convention.

**Why not JSON number**: JSON numbers are parsed by serde as `f64`. `f64` cannot represent `123.45` exactly (`123.45000000000000284...`). Converting that to `Decimal` preserves the wrong value. By using `String`, the raw text `"123.45"` reaches `Decimal::from_str()` with full fidelity.

**Format convention**: Dot decimal separator, no thousands separator. `"1234.56"` — never `"1.234,56"` or `"1,234.56"`. The agent (which sees the invoice image) is responsible for normalizing from whatever locale the invoice uses.

**Why not multi-locale parsing**: `"1,234"` is genuinely ambiguous — 1234 in US, 1.234 in Spain. The server has no locale context (only the agent does, from the image). Guessing silently corrupts tax documents. Strict canonical format is the only honest design.

**Enforcement** (three levels):
1. Server `instructions` field: "Always use dot as decimal separator, no thousands separator"
2. Per-tool JSON Schema descriptions: `"unit_price: String — decimal with dot separator, e.g. '1234.56'"`
3. Server parse validation: reject strings containing commas or spaces with error: `"Invalid decimal: use dot decimal separator, no thousands separator. Example: '1234.56'"`

**Affected fields**: `unit_price`, `units`, `vat_percent`, `retention_percent`, `discount` (in `items`), `amount` (in `pay_document`).

### D16: MCP instructions + prompts — progressive disclosure

**Choice**: The server is fully self-contained: it provides both tools AND the knowledge of how to use them, via two MCP mechanisms with **progressive disclosure**:

1. **`instructions` field** on `InitializeResult` — a **minimal pointer** (< 50 tokens) auto-injected at connection time. States what the server does and tells the agent to request the `process_invoice` prompt for detailed workflow instructions. Does NOT explain tool details, decimal conventions, or workflow steps — those live in the prompt.
2. **`prompts` capability** — on-demand detailed workflow templates. The `process_invoice` prompt contains the full invoice-processing instructions (supplier identification, NIF extraction via API lookup, data extraction, arithmetic verification). The agent pulls this when it needs to become an expert accountant.

**Why progressive disclosure**: The `instructions` field is injected into every conversation — even ones that have nothing to do with invoices. A 500-token workflow guide wastes context budget. A 30-40 token pointer costs almost nothing, and the agent pulls the full prompt only when it actually needs to process an invoice.

**Example `instructions.md`** (~30-40 tokens):
```
Holded accounting MCP server. Tools for invoice processing, contacts, documents, taxes, and payments.
For invoice workflows: request the `process_invoice` prompt.
All decimal fields use dot separator (e.g., "1234.56"). Dates are ISO 8601.
```

**No external SKILL.md**: The MCP server is the single source of truth. No separate skill file to install, no drift risk between skill and server.

**No hardcoded NIF tables**: Known vendor NIFs are looked up via the Holded API (`list_contacts`, `find_or_create_supplier`). The prompt instructs the agent to use these tools, never a static table.

**Prompt content lives in `.md` files** in the repo, embedded into the binary at compile time via `include_str!()`:

```
prompts/
├── instructions.md           → InitializeResult.instructions (< 50 tokens)
└── process-invoice.md        → MCP prompt "process_invoice" (full workflow)

src/server.rs:
  const INSTRUCTIONS: &str = include_str!("../prompts/instructions.md");
  const PROCESS_INVOICE: &str = include_str!("../prompts/process-invoice.md");
```

`include_str!()` is zero-dependency, compile-time checked (build fails if file missing), produces `&'static str`. No need for `rust-embed` or `include_dir` for a handful of known files.

**rmcp support**: `ServerInfo.instructions` is a standard field. `#[prompt_router]` + `#[prompt]` macros declare prompts. Both are fully supported in rmcp v1.5.

**Alternatives considered**:
- External SKILL.md: Requires separate installation, risks drift with server, client-specific (Claude Code only)
- Tool descriptions only: Too fragmented for workflow-level instructions
- Full workflow in instructions: Wastes context on every conversation, even non-invoice ones
- `rust-embed` / `include_dir`: Overkill for 2-3 known files

## Domain Types

### Principles

Apply typed-domain-modeling discipline: newtypes for every domain concept, opaque types with smart constructors, no primitive obsession, make illegal states unrepresentable.

**Precision target**: ≥ 0.9 (`ValidStates / Cardinality`) for all domain types.

### Newtypes — Never Pass Raw Strings/Numbers

```
┌──────────────────────────────────────────────────────────────┐
│ Domain Concept       Rust Type           Inner Type          │
├──────────────────────────────────────────────────────────────┤
│ Holded API key       ApiKey              String (opaque)     │
│ Holded object ID     HoldedId            String              │
│ Contact ID           ContactId           HoldedId            │
│ Document ID          DocumentId          HoldedId            │
│ Treasury ID          TreasuryId          HoldedId            │
│ Upload session       UploadUuid          Uuid                │
│ NIF / tax ID         Nif                 String (validated)  │
│ Tax key              TaxKey              String (e.g. p_iva) │
│ Account number       AccountNum          i64                 │
│ Numbering series ID  NumSerieId          HoldedId            │
│ Money amount         Money               rust_decimal::Dec   │
│ Invoice number       InvoiceNum          String              │
│ ISO date string      IsoDate             NaiveDate           │
│ Unix timestamp       UnixTimestamp       i64                 │
│ Email address        EmailAddress        String (validated)  │
│ DPI for rendering    RenderDpi           f32 (> 0)           │
└──────────────────────────────────────────────────────────────┘
```

All newtypes are:
- **Not pub-constructible** — use `new()` / `parse()` / `From` impls
- **Consistent everywhere** — API request types, response types, internal functions
- **Serde-transparent** — `#[serde(transparent)]` for wire format, custom `Deserialize` where validation is needed

### Sum Types — State Machines Over Booleans

```rust
/// Document type — not a string, an enum
/// Purchase-side: Purchase, PurchaseRefund → supplier contact
/// Sales-side: Invoice, CreditNote, ReceiptNote → client contact
enum DocType {
    Purchase,
    PurchaseRefund,
    Invoice,       // sales
    CreditNote,    // sales refund
    ReceiptNote,   // ticket sales refund
}

/// Contact type — derived from doc_type, not a raw string
enum ContactType {
    Supplier,
    Client,
    Debtor,
    Creditor,
    Lead,
}

/// Holded API module — determines base URL
enum ApiModule {
    Invoicing,  // api.holded.com/api/invoicing/v1
    Accounting, // api.holded.com/api/accounting/v1
}

/// Tax scope — derived from doc_type, matches Holded `scope` field value
enum TaxScope {
    Purchases, // scope field: "purchases" — purchase, purchaserefund
    Sales,     // scope field: "sales" — invoice, creditnote, receiptnote
}

/// Payment status filter
enum PaidFilter {
    Unpaid,   // → 0
    Paid,     // → 1
    Partial,  // → 2
}

/// Tax operation for contacts
enum TaxOperation {
    General,
    Intra,
    ImpExp,
    NoSujeto,
    RecEq,
    Exento,
}
```

### Key Structures

```rust
/// Line item as the agent provides it (MCP tool input)
struct LineItem {
    description: String,        // → Holded `name`
    units: Money,
    unit_price: Money,          // → Holded `subtotal`
    vat_percent: Option<Money>,
    retention_percent: Option<Money>,
    discount: Option<Money>,
}

/// Line item as Holded wants it (API request body)
struct HoldedLineItem {
    name: String,
    units: Money,
    subtotal: Money,
    taxes: Vec<TaxKey>,              // NOT a single `tax: i32`
    discount: Option<Money>,
    accounting_account_id: Option<HoldedId>,  // ObjectId, not accNum
}

/// Upload session — lives in HashMap<UploadUuid, PendingUpload>
struct PendingUpload {
    uuid: UploadUuid,
    pdf_bytes: Vec<u8>,
    filename: String,
    created_at: Instant,
}

/// Cached reference data entry
struct CacheEntry<T> {
    data: T,
    fetched_at: Instant,
}

/// Result of finish_invoice_upload — what goes back to the agent
struct UploadResult {
    doc_id: DocumentId,
    invoice_num: InvoiceNum,
    supplier_invoice_num: Option<InvoiceNum>,
    contact_id: ContactId,
    contact_created: bool,
    total: Money,
    email_sent: Option<bool>,
    warnings: Vec<String>,
}
```

### Mapping Layer (Parse, Don't Validate)

The boundary between MCP tool parameters and domain types is a **parse boundary**. Raw strings from the agent are parsed into domain types once:

```
Agent JSON → serde → ToolParams (raw strings/numbers)
                         │
                    parse boundary
                         │
                         ▼
                  Domain types (validated, typed)
                         │
                    mapping layer
                         │
                         ▼
              Holded API request types (serde → JSON)
```

- `DocType::from_str("purchase")` — validates and converts, or returns error
- `IsoDate::parse("2026-02-12")` → `NaiveDate` → `UnixTimestamp` (midnight UTC)
- `Money::parse("123.45")` — parse agent's decimal string via `Decimal::from_str()`
- `PaidFilter::from_str("unpaid")` → `PaidFilter::Unpaid` → query param `"0"`

### What NOT to Type

Holded API response types use `#[serde(default)]` with relaxed deserialization — they are **not** domain types. They are wire format. Keep them as flat structs with `Option<String>`, `Option<serde_json::Value>`, etc. Map to domain types only when consuming them.

## Testing Strategy

### Pyramid for This Project

This is an **API-heavy system** (MCP server wrapping a REST API) with orchestration logic. Adjusted pyramid per the testing-strategies skill:

```
        /\          Smoke / E2E (5%)
       /  \         - stdio transport round-trip
      /    \        - tool registration
     /------\       Integration Tests (35%)
    /        \      - Mock HTTP server for Holded API
   /          \     - Composite tool orchestration
  /            \    - Cache + rate limiter behavior
 /--------------\   Unit Tests (60%)
/                \  - Domain type parsing/validation
/                  \ - Tax key resolution
/__________________\ - Expense account matching
                     - Total computation
                     - Date conversion
                     - Calculate expression parser
```

Higher integration % than usual because the value lives in **correct orchestration** (field mappings, multi-step flows, partial failure) not just component logic.

### What Types Prove (Don't Test)

| Proven by Types | Don't Test |
|-----------------|------------|
| `DocType` is always valid | "Does parse reject 'invoice'?" — it can't; it's an enum |
| `Money` uses `rust_decimal` | "Is arithmetic exact?" — that's `rust_decimal`'s job |
| `TaxKey` exists | "Can I construct a TaxKey?" — yes, trivially |
| `HoldedLineItem` always has `taxes: Vec` | "Does it use taxes array not tax int?" — can't compile otherwise |
| `ContactId` vs `AccountNum` are different types | "Did we pass contactId not accNum?" — won't compile |

### What to Unit Test (60%)

These are **runtime behaviors** the type system can't prove:

| Component | Property to Test | Style |
|-----------|-----------------|-------|
| `IsoDate::parse` | "2026-02-12" → correct Unix timestamp at midnight UTC | Example |
| `IsoDate::parse` | Rejects "not-a-date", "2026-13-01" | Example |
| Tax key resolution | Finds `p_iva_21` for purchase + 21% VAT | Example |
| Tax key resolution | Errors on unmatched percentage | Example |
| Tax key resolution | Correct scope filtering (p_ vs s_) | Example |
| Expense account match | Case-insensitive name match | Example |
| Expense account match | Falls back to accNum parse | Example |
| Expense account match | Errors on no match | Example |
| Total computation | base × units, discount, VAT, retention | Property |
| Total computation | `total(items) == sum(item_totals)` (additive) | Property |
| Calculate parser | `"100.50 * 3"` → `301.50` | Example |
| Calculate parser | `"(250 + 175.50) * 1.21 - 50"` → `464.855` | Example |
| Calculate parser | Division with `round_to` | Example |
| Calculate parser | Operator precedence: `"2 + 3 * 4"` → `14` | Example |
| Calculate parser | Rejects `"abc"`, `"1 / 0"` | Example |
| `PaidFilter` mapping | `"unpaid"` → 0, `"paid"` → 1, `"partial"` → 2 | Example |
| Date conversion | Round-trip: date → timestamp → date | Property |
| `Nif::parse` | Accepts valid NIFs, rejects empty | Example |
| Contact type from doc_type | purchase/purchaserefund → Supplier, invoice/creditnote/receiptnote → Client | Example |
| `Money::parse` | Parses valid decimal strings, rejects commas/spaces | Example |

**Property tests** use `proptest` crate:
- Total computation: `for any (units > 0, price > 0, vat ∈ {0,4,10,21}): total > 0`
- Date round-trip: `for any valid_date: from_timestamp(to_timestamp(d)) == d`
- Calculate: `for any (a, b): parse(f"{a} + {b}") == a + b`

### What to Integration Test (35%)

Mock the Holded API with an in-process HTTP server (`wiremock` or `mockito` crate). These test **correct orchestration** — the value of the composite tools:

| Scenario | What it Proves |
|----------|---------------|
| `finish_invoice_upload` with existing contact | Full flow: NIF lookup → contactId in doc create → PDF attach. Verifies field mappings (`subtotal`, `taxes` array, `invoiceNum`, `name`). |
| `finish_invoice_upload` with new contact | Contact creation uses correct `type` (supplier/client by doc_type), then doc creation uses new contactId |
| `finish_invoice_upload` partial failure | Doc created but attach fails → error includes doc_id, reports progress |
| `finish_invoice_upload` with numbering series | `numSerieId` passed through → response includes Holded-assigned `invoiceNum` |
| `finish_invoice_upload` with email send | Sales invoice: doc create → attach → send. Verifies subject/message defaults. |
| `find_or_create_supplier` existing | Paginated contact search finds by NIF, returns `is_new: false` |
| `find_or_create_supplier` new | Creates with full address, `defaults.expensesAccountName`, returns `is_new: true` |
| `begin_invoice_upload` | Reads PDF, returns UUID + correct image count, retains bytes |
| Cache behavior | First call hits API, second call is cached, mutation invalidates |
| Rate limiter | Token bucket throttles when exhausted (not rejects — waits) |
| HTTP 429 retry | Mock returns 429 → client retries with backoff → succeeds on retry |
| `send_document` | Subject/message min lengths enforced, correct API call |
| `pay_document` | `treasury_id` → `treasury` field mapping, date conversion |

**Mock HTTP pattern**: Each integration test starts a `wiremock::MockServer`, configures expected requests/responses, runs the tool handler, and asserts both the MCP response AND the mock's received requests (verifying field mappings end-to-end).

### What to Smoke Test (5%)

Full stdio transport round-trip — verify the binary actually works as an MCP server:

| Test | What it Proves |
|------|---------------|
| Server starts, tools registered | `initialize` returns all 16 tools with correct JSON schemas |
| Tool call round-trip | Send `calculate` via stdin JSON-RPC → get correct result on stdout |
| Unknown tool | Returns proper MCP error, doesn't crash |
| Graceful shutdown | SIGTERM during idle → clean exit with 0 |

These are slow (spawn process, pipe stdin/stdout), so keep them minimal.

### Test Execution Plan

```
cargo test                    # All unit tests (~2s)
cargo test --test integration # Integration tests with mock HTTP (~5s)
cargo test --test smoke       # Stdio transport smoke tests (~3s)
nix flake check               # Formatting + all of the above
```

### Incremental Build Order

Tests are written **before implementation** (TDD), in this order matching the task groups:

```
Phase 1 (foundation):
  Unit: date conversion, calculate parser, domain type parsing
  ↓ these have zero deps, pure functions

Phase 2 (API client):
  Integration: rate limiter, cache, HTTP retry, auth header
  ↓ wiremock mock server, test HoldedClient in isolation

Phase 3 (escape hatch tools):
  Integration: each tool → correct API call + response mapping
  ↓ thin wrappers, fast to test

Phase 4 (composite tools):
  Integration: finish_invoice_upload orchestration scenarios
  ↓ the high-value tests — multi-step flows with field mappings

Phase 5 (transport):
  Smoke: stdio round-trip, tool registration
  ↓ last because it requires the full binary
```

## Resolved by Spike

- **PDF rendering approach** (resolved by `spike/pdfium-test/`): `pdfium-render` + nixpkgs `pdfium-binaries` via dynamic linking. Static linking is not feasible (no `.a` archive exists). See D13.
