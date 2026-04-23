## 0. Nix Build Environment

- [ ] 0.1 Create `flake.nix` with nixpkgs-unstable input + treefmt-nix input. Use `forEachSystem` with `genAttrs` + overlay pattern (no flake-utils). Pin treefmt-nix nixpkgs follows.
- [ ] 0.2 Create devShell with: `rustc`, `cargo`, `rust-analyzer`, `clippy`, `pkg-config`, `cmake`, `perl` (for aws-lc-rs), `pdfium-binaries`, treefmt wrapper. Set `LD_LIBRARY_PATH` and `PDFIUM_LIB_PATH` to `${pdfium-binaries}/lib`.
- [ ] 0.3 Create package derivation: `rustPlatform.buildRustPackage` with `nativeBuildInputs = [ pkg-config cmake perl ]`, `buildInputs = [ pdfium-binaries ]`, `postFixup` running `patchelf --add-rpath ${pdfium}/lib $out/bin/holded-mcp`. Use `cargoLock.lockFile` for vendoring.
- [ ] 0.4 Configure treefmt-nix with `rustfmt` + `nixfmt`. Wire into `checks.formatting`, `devShells` packages, and `formatter` output.
- [ ] 0.5 Add `.envrc` with `use flake` for nix-direnv integration
- [ ] 0.6 Verify pdfium loads at startup: call `Pdfium::bind_to_library()` during server init and fail fast with clear error if dlopen fails
- [ ] 0.7 Verify: `nix develop` enters shell with all tools, `nix build` produces working binary, `nix flake check` passes

## 1. Project Scaffolding

- [ ] 1.1 Initialize Cargo workspace with `holded-mcp` binary crate, set Rust edition 2024
- [ ] 1.2 Add dependencies: `rmcp` (server, transport-io, macros, base64), `reqwest` (default TLS = rustls + aws-lc-rs), `pdfium-render` (features: image_latest, thread_safe, pdfium_7350), `image`, `tokio`, `serde`, `serde_json`, `schemars`, `rust_decimal`, `uuid`, `clap`, `tracing`, `tracing-subscriber`, `chrono`, `thiserror`. Dev dependencies: `proptest`, `wiremock`, `tokio-test`
- [ ] 1.3 Set up module structure: `main.rs`, `server.rs`, `holded/` (client, types, error), `tools/` (composite, escape_hatch, utility), `pdf.rs`, `date.rs`
- [ ] 1.4 Set up `tracing-subscriber` logging to stderr with configurable log level via `RUST_LOG`

## 2. Holded API Client

- [ ] 2.1 Implement `HoldedClient` struct with `reqwest::Client`, API key, and base URL routing (invoicing vs accounting module)
- [ ] 2.2 Implement authenticated request builder: `key` header on all requests, `Content-Type: application/json`
- [ ] 2.3 Implement token-bucket rate limiter (default 5 req/sec, configurable via `HOLDED_RATE_LIMIT`)
- [ ] 2.4 Implement exponential backoff retry on HTTP 429 (1s start, 30s max, 3 retries)
- [ ] 2.5 Implement in-memory TTL cache for reference data (taxes, expenses accounts, contacts); default 5 min TTL via `HOLDED_CACHE_TTL_SECS`
- [ ] 2.6 Implement cache invalidation on mutation operations
- [ ] 2.7 Implement pagination helper: iterate through pages until empty response. NOTE: verify `?page=N` works against live Holded API early — docs don't explicitly document it for all endpoints
- [ ] 2.8 Implement multipart/form-data file upload for document attachment endpoint
- [ ] 2.9 Implement send-document API wrapper: `POST /documents/{docType}/{documentId}/send` with emails, subject (min 10 chars), message (min 20 chars)
- [ ] 2.10 Define serde types for all Holded API request/response bodies with `#[serde(default)]` and deny_unknown_fields disabled. Key field mappings: line item `name` = agent's description (NOT `desc`), line item `subtotal` = agent's unit_price, `accNum`/`accountNum` = account number, `treasury` = treasury ID, `invoiceNum` = supplier's original invoice number (for purchases). For expenses accounts and payments: `desc` = description.
- [ ] 2.11 Implement date conversion utilities: ISO 8601 string → Unix timestamp at midnight UTC (00:00:00Z). NOTE: verify timezone expectation against live API — Holded may expect CET
- [ ] 2.12 Implement `HoldedError` type with structured error information (HTTP status, Holded error body, context)

## 3. MCP Server Core

- [ ] 3.1 Implement `HoldedMcp` struct holding `HoldedClient` and in-flight upload sessions (`HashMap<Uuid, PendingUpload>`)
- [ ] 3.2 Implement `ServerHandler` with `#[tool_handler]` declaring tool capabilities
- [ ] 3.3 Validate `HOLDED_API_KEY` is set at startup, exit with clear error if missing
- [ ] 3.4 Implement stdio transport: `HoldedMcp::new(client).serve(stdio()).await`, logging to stderr
- [ ] 3.5 Implement graceful shutdown: catch SIGTERM/SIGINT, complete in-flight handlers (30s timeout), reject new calls

## 4. Composite Tools — Two-Phase Invoice Upload

- [ ] 4.1 Implement PDF-to-PNG conversion using `pdfium-render` with `pdfium_7350` feature. Initialize pdfium once (reuse instance). Render each page at 300 DPI. Return `Vec<Vec<u8>>` of PNG-encoded bytes. See Design D13.
- [ ] 4.2 Implement `PendingUpload` struct: UUID, PDF bytes, filename, creation timestamp
- [ ] 4.3 Implement upload session cleanup: tokio background task spawned at startup, periodically sweeps sessions older than 30 minutes
- [ ] 4.4 Implement `begin_invoice_upload` tool: accept local file path (`pdf_path: String`), read PDF, convert to images, store in pending, return UUID + Content::Image blocks
- [ ] 4.5 Implement `finish_invoice_upload` tool: accept UUID + extracted invoice data per parameter table in composite-tools spec, orchestrate contact resolution → document creation → PDF attachment
- [ ] 4.6 Implement contact resolution within finish: search contacts by NIF (the `code` field) using cache/pagination, create if not found with full details. Use `contactId` (not `contactCode`) in document creation. Set contact `type` based on `doc_type`: `"supplier"` for purchase-side (`"purchase"`, `"purchaserefund"`), `"client"` for sales-side (`"invoice"`, `"creditnote"`, `"receiptnote"`).
- [ ] 4.7 Implement tax key resolution within finish: fetch tax list (cached), filter by `scope` field value matching doc_type (`"purchases"` for purchase-side, `"sales"` for sales-side), match `vat_percent` against entries with `group` = `"iva"` and `amount` numerically equal (parse both as Decimal), match `retention_percent` against `group` = `"retention"` similarly. Combine matched keys into `taxes` array (not `tax` integer) per item. Error if no match found for a given percentage.
- [ ] 4.8 Implement expenses account resolution within finish: first try case-insensitive match by `name`, then parse string as integer and match against `accNum`. Set `accountingAccountId` (the ObjectId, not `accNum`) on each line item. Error if no match found.
- [ ] 4.9 Implement numbering series resolution within finish: resolve optional `numbering_series` (name or ID) to `numSerieId`, pass to Holded create document endpoint
- [ ] 4.10 Map agent's `description` → Holded `name`, agent's `unit_price` → Holded `subtotal` per line item
- [ ] 4.11 Implement partial failure reporting: track which steps succeeded, include progress in error responses
- [ ] 4.12 Implement email send when `send_email` is provided: error if `doc_type` is not `"invoice"` (invoice only, not creditnote/receiptnote). Call send-document API with default subject `"Invoice {invoice_num}"` and default message `"Please find attached document {invoice_num}."` (substitute actual invoice number). Set `email_sent` in response (`true`/`false`/`null`).
- [ ] 4.13 Ensure finish response includes `invoice_num` (Holded-assigned), and for purchases also `supplier_invoice_num` (mapped to Holded `invoiceNum` field in request). Compute `total` client-side using rust_decimal: per item `base = unit_price * units`, apply discount, add VAT, subtract retention. Prefer Holded's `total` from response if returned.

## 5. Composite Tools — Find or Create Supplier

- [ ] 5.1 Implement `find_or_create_supplier` tool per parameter table in composite-tools spec
- [ ] 5.2 Handle contact search across paginated results using cache
- [ ] 5.3 On create: set `type: "supplier"`, `code: <nif>`, `billAddress: { address, city, postalCode, province, country }`, `taxOperation`, `defaults.expensesAccountName`

## 6. Escape Hatch Tools — Contacts

- [ ] 6.1 Implement `list_contacts` tool with optional page parameter
- [ ] 6.2 Implement `get_contact` tool accepting contact_id
- [ ] 6.3 Implement `create_contact` tool per parameter table in escape-hatch-tools spec (maps to Holded field names)

## 7. Escape Hatch Tools — Reference Data

- [ ] 7.1 Implement `list_taxes` tool returning key, name, amount (percentage), scope, group, type
- [ ] 7.2 Implement `list_expenses_accounts` tool returning id, name, description (from `desc`), account_number (from `accNum`)
- [ ] 7.3 Implement `create_expenses_account` tool: name → `name`, description → `desc`, account_number → `accountNum` (integer); invalidate cache on success

## 8. Escape Hatch Tools — Documents & Email

- [ ] 8.1 Implement `list_documents` tool with doc_type, optional date_from/date_to (ISO 8601 → midnight UTC timestamp), paid filter (`"unpaid"→0, "paid"→1, "partial"→2`), contact_id filter, pagination
- [ ] 8.2 Implement `get_document` tool returning full document detail with line items and payment status
- [ ] 8.3 Implement `send_document` tool: doc_type, document_id, emails, optional subject (min 10 chars), optional message (min 20 chars). No server-side defaults — if omitted, pass through to Holded which uses its own email template.

## 9. Escape Hatch Tools — Numbering Series

- [ ] 9.1 Implement `list_numbering_series` tool: accept doc_type, call `GET /numberingseries/{type}`, return series with id, name, format pattern, last used number. NOTE: verify "purchase" is a valid type against live API

## 10. Escape Hatch Tools — Treasury & Payments

- [ ] 10.1 Implement `list_treasuries` tool returning id, name, type, balance, account_number (`accountNumber`), iban, swift, bank, bank_name (`bankname`)
- [ ] 10.2 Implement `pay_document` tool: maps `treasury_id` param to Holded `treasury` field, `description` to `desc`, date to midnight UTC timestamp

## 11. Utility Tools

- [ ] 11.1 Implement `calculate` tool: parse infix arithmetic expressions, evaluate with `rust_decimal`, support +, -, *, /, parentheses
- [ ] 11.2 Implement optional `round_to` parameter for decimal rounding. Without rounding, return at rust_decimal native precision (up to 28 significant digits)
- [ ] 11.3 Return clear parse error messages for invalid expressions

## 12. Tool Router Composition

- [ ] 12.1 Define `#[tool_router(router = composite_tools)]` for begin_invoice_upload, finish_invoice_upload, find_or_create_supplier
- [ ] 12.2 Define `#[tool_router(router = escape_hatch_tools)]` for: list_contacts, get_contact, create_contact, list_taxes, list_expenses_accounts, create_expenses_account, list_documents, get_document, send_document, list_numbering_series, list_treasuries, pay_document
- [ ] 12.3 Define `#[tool_router(router = utility_tools)]` for calculate
- [ ] 12.4 Merge routers in `HoldedMcp::new()`: `composite_tools() + escape_hatch_tools() + utility_tools()`

## 13. MCP Prompts — Progressive Disclosure

- [ ] 13.1 Create `prompts/` directory with `instructions.md` (< 50 tokens): brief server description, pointer to `process_invoice` prompt, decimal format convention, ISO 8601 dates. Embedded via `include_str!()` into `InitializeResult.instructions`.
- [ ] 13.2 Create `prompts/process-invoice.md` with full two-phase workflow instructions (begin → examine images → extract → finish). Embedded via `include_str!()` into `#[prompt]` handler.
- [ ] 13.3 In process-invoice prompt: include supplier identification rules — seller is the issuer, NIF is seller's tax ID, EU suppliers must have VAT number
- [ ] 13.4 In process-invoice prompt: include data formatting rules — ISO 8601 dates, dot decimal separator with explicit locale normalization examples, tax as percentage on line items (not separate line items)
- [ ] 13.5 In process-invoice prompt: include arithmetic verification instruction — use `calculate` tool to verify base amounts only (unit_price × units per line item). Do NOT instruct agent to compute VAT/discount/retention — server handles those with exact decimal math.
- [ ] 13.6 In process-invoice prompt: include edge case instructions — missing NIF (use `list_contacts`/`find_or_create_supplier` for lookup, proceed with name only if non-EU), multi-page invoices, ambiguous contacts (use escape-hatch tools to investigate)
- [ ] 13.7 In process-invoice prompt: include exact parameter names matching the `finish_invoice_upload` schema (e.g., `unit_price` not `price`, `contact_nif` not `nif`, `supplier_invoice_num` not `invoice_number`)
- [ ] 13.8 Implement `#[prompt_router]` and `#[prompt]` handler for `process_invoice` returning the embedded markdown content
- [ ] 13.9 Wire `instructions` into `ServerInfo` from the embedded `instructions.md`

## 14. Unit Tests (Phase 1 — pure functions, no deps)

- [ ] 14.1 Test `IsoDate::parse`: "2026-02-12" → correct Unix timestamp at midnight UTC; rejects invalid dates
- [ ] 14.2 Test date round-trip with `proptest`: `from_timestamp(to_timestamp(d)) == d` for any valid date
- [ ] 14.3 Test `calculate` parser: arithmetic accuracy (`"100.50 * 3"` → `301.50`), operator precedence (`"2 + 3 * 4"` → `14`), division with `round_to`, parentheses, parse errors, division by zero
- [ ] 14.4 Test `calculate` with `proptest`: `parse(f"{a} + {b}") == a + b` for random decimals
- [ ] 14.5 Test total computation: base × units, discount, VAT, retention per formula in composite-tools spec. Property: `total(items) == sum(item_totals)` (additive)
- [ ] 14.6 Test tax key resolution: finds `p_iva_21` for purchase + 21% VAT, `s_ret_15` for sales + 15% retention, errors on unmatched percentage, correct scope filtering (purchaserefund → `"purchases"`, creditnote/receiptnote → `"sales"`)
- [ ] 14.7 Test expense account matching: case-insensitive name match, fallback to accNum parse, error on no match
- [ ] 14.8 Test `DocType` → `ContactType` mapping: purchase/purchaserefund → Supplier, invoice/creditnote/receiptnote → Client
- [ ] 14.9 Test `PaidFilter` mapping: "unpaid" → 0, "paid" → 1, "partial" → 2
- [ ] 14.10 Test `Money::parse`: accepts valid decimal strings ("123.45", "0", "-10.5"), rejects commas ("1,234.56"), spaces, and non-numeric characters

## 15. Integration Tests (Phase 2-4 — wiremock mock HTTP)

- [ ] 15.1 Set up `wiremock::MockServer` test harness: factory for creating `HoldedClient` pointed at mock server
- [ ] 15.2 Test HoldedClient auth: verify `key` header on all requests, `Content-Type: application/json`
- [ ] 15.3 Test rate limiter: token bucket throttles when exhausted (waits, doesn't reject)
- [ ] 15.4 Test HTTP 429 retry: mock returns 429 → client retries with backoff → succeeds on retry
- [ ] 15.5 Test cache: first call hits API, second call cached, mutation invalidates
- [ ] 15.6 Test `begin_invoice_upload`: reads sample PDF, returns UUID + correct image count, retains PDF bytes
- [ ] 15.7 Test `finish_invoice_upload` existing contact: full flow (NIF lookup → contactId in doc create → PDF attach). Assert mock received: `subtotal` field, `taxes` array, `invoiceNum`, `name` mapping, `contactId` (not `contactCode`)
- [ ] 15.8 Test `finish_invoice_upload` new contact: contact creation uses correct `type` (supplier for purchase, client for invoice), then doc creation uses new contactId
- [ ] 15.9 Test `finish_invoice_upload` partial failure: doc created but attach fails → error includes doc_id + progress report
- [ ] 15.10 Test `finish_invoice_upload` with numbering series: `numSerieId` passed through, response includes assigned invoiceNum
- [ ] 15.11 Test `finish_invoice_upload` email send: sales invoice → doc create → attach → send with correct subject/message defaults
- [ ] 15.12 Test `find_or_create_supplier` existing: paginated search finds by NIF, returns `is_new: false`
- [ ] 15.13 Test `find_or_create_supplier` new: creates with full address + `defaults.expensesAccountName`, returns `is_new: true`
- [ ] 15.14 Test `send_document`: subject/message min lengths enforced, correct API call structure
- [ ] 15.15 Test `pay_document`: `treasury_id` → `treasury`, `description` → `desc`, date → timestamp
- [ ] 15.16 Test upload session expiry: verify background task cleans up PDF bytes after timeout
- [ ] 15.17 Test field mappings end-to-end: `unit_price` → `subtotal`, `account_number` → `accountNum`, `supplier_invoice_num` → `invoiceNum`
- [ ] 15.18 Test `finish_invoice_upload` email send failure: doc create + attach succeed, send returns error → response has `email_sent: false`, warning includes failure reason, doc_id still returned
- [ ] 15.19 Test `finish_invoice_upload` with invalid numbering series: provided name matches no ID or name → error lists available series names for that doc type
- [ ] 15.20 Test `finish_invoice_upload` with `send_email` on purchase doc_type → returns error containing "send_email is only supported for sales invoices (doc_type: \"invoice\")"
- [ ] 15.21 Test `finish_invoice_upload` with `doc_type: "purchaserefund"`: contact resolved as supplier, `supplier_invoice_num` → Holded `invoiceNum`, correct doc type in API call
- [ ] 15.22 Test `finish_invoice_upload` with `doc_type: "creditnote"`: contact resolved as client, `supplier_invoice_num` silently ignored if provided
- [ ] 15.23 Test `finish_invoice_upload` with `doc_type: "receiptnote"`: contact resolved as client, correct doc type in API call

## 16. Smoke Tests (Phase 5 — stdio transport)

- [ ] 16.1 Test server starts and reports all 16 tools with correct JSON schemas via MCP `initialize`
- [ ] 16.2 Test tool call round-trip: send `calculate` via stdin JSON-RPC → correct result on stdout
- [ ] 16.3 Test unknown tool: returns proper MCP error, doesn't crash
- [ ] 16.4 Test graceful shutdown: SIGTERM during idle → clean exit with 0
