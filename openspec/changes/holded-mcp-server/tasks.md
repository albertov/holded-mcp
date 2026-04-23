## 1. Project Scaffolding

- [ ] 1.1 Initialize Cargo workspace with `holded-mcp` binary crate, set Rust edition 2024
- [ ] 1.2 Add dependencies: `rmcp` (server, transport-io), `reqwest`, `tokio`, `serde`, `serde_json`, `schemars`, `rust_decimal`, `uuid`, `clap`, `tracing`, `tracing-subscriber`, `chrono`, `thiserror`
- [ ] 1.3 Set up module structure: `main.rs`, `server.rs`, `holded/` (client, types, error), `tools/` (composite, escape_hatch, utility), `date.rs`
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
- [ ] 2.10 Define serde types for all Holded API request/response bodies with `#[serde(default)]` and deny_unknown_fields disabled. Key field mappings: item `subtotal` = unit price, `desc` = description, `accNum`/`accountNum` = account number, `treasury` = treasury ID, `invoiceNum` = supplier's original invoice number (for purchases)
- [ ] 2.11 Implement date conversion utilities: ISO 8601 string → Unix timestamp at midnight UTC (00:00:00Z). NOTE: verify timezone expectation against live API — Holded may expect CET
- [ ] 2.12 Implement `HoldedError` type with structured error information (HTTP status, Holded error body, context)

## 3. MCP Server Core

- [ ] 3.1 Implement `HoldedMcp` struct holding `HoldedClient` and in-flight upload sessions (`HashMap<Uuid, PendingUpload>`)
- [ ] 3.2 Implement `ServerHandler` with `#[tool_handler]` declaring tool capabilities
- [ ] 3.3 Validate `HOLDED_API_KEY` is set at startup, exit with clear error if missing
- [ ] 3.4 Implement stdio transport: `HoldedMcp::new(client).serve(stdio()).await`, logging to stderr
- [ ] 3.5 Implement graceful shutdown: catch SIGTERM/SIGINT, complete in-flight handlers (30s timeout), reject new calls

## 4. Composite Tools — Two-Phase Invoice Upload

- [ ] 4.1 Implement PDF-to-PNG conversion (evaluate: `pdfium-render`, `pdf` crate, or shell out to `pdftoppm`)
- [ ] 4.2 Implement `PendingUpload` struct: UUID, PDF bytes, filename, creation timestamp
- [ ] 4.3 Implement upload session cleanup: tokio background task spawned at startup, periodically sweeps sessions older than 30 minutes
- [ ] 4.4 Implement `begin_invoice_upload` tool: accept local file path (`pdf_path: String`), read PDF, convert to images, store in pending, return UUID + Content::Image blocks
- [ ] 4.5 Implement `finish_invoice_upload` tool: accept UUID + extracted invoice data per parameter table in composite-tools spec, orchestrate contact resolution → document creation → PDF attachment
- [ ] 4.6 Implement contact resolution within finish: search contacts by NIF (the `code` field) using cache/pagination, create if not found with full details. Use `contactId` (not `contactCode`) in document creation. Set contact `type` based on `doc_type`: `"supplier"` for purchases, `"client"` for sales invoices.
- [ ] 4.7 Implement tax key resolution within finish: fetch tax list (cached), filter by `scope` matching doc_type (`p_` for purchases, `s_` for sales), match `vat_percent` against entries with `group` = `"iva"` and `amount` = percentage, match `retention_percent` against entries with `group` = `"retention"` and `amount` = percentage. Combine matched keys into `taxes` array (not `tax` integer) per item. Error if no match found for a given percentage.
- [ ] 4.8 Implement expenses account resolution within finish: first try case-insensitive match by `name`, then parse string as integer and match against `accNum`. Set `accountingAccountId` (the ObjectId, not `accNum`) on each line item. Error if no match found.
- [ ] 4.9 Implement numbering series resolution within finish: resolve optional `numbering_series` (name or ID) to `numSerieId`, pass to Holded create document endpoint
- [ ] 4.10 Map agent's `description` → Holded `name`, agent's `unit_price` → Holded `subtotal` per line item
- [ ] 4.11 Implement partial failure reporting: track which steps succeeded, include progress in error responses
- [ ] 4.12 Implement email send for sales invoices when `send_email` is provided: call send-document API with default subject `"Invoice {invoice_num}"` and default message `"Please find attached document {invoice_num}."`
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
- [ ] 8.3 Implement `send_document` tool: doc_type, document_id, emails, optional subject (min 10 chars, default: "Invoice {doc_number}"), optional message (min 20 chars, default: "Please find attached document {doc_number}.")

## 9. Escape Hatch Tools — Numbering Series

- [ ] 9.1 Implement `list_numbering_series` tool: accept doc_type, call `GET /numberingseries/{type}`, return series with id, name, format pattern, last used number. NOTE: verify "purchase" is a valid type against live API

## 10. Escape Hatch Tools — Treasury & Payments

- [ ] 10.1 Implement `list_treasuries` tool returning id, name, type, balance, account_number (`accountNumber`), iban, bank_name (`bankname`)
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

## 13. Invoice Processing Skill

- [ ] 13.1 Write skill SKILL.md with two-phase workflow instructions (begin → examine images → extract → finish)
- [ ] 13.2 Include supplier identification rules: seller is the issuer, NIF is seller's tax ID, EU suppliers must have VAT
- [ ] 13.3 Include data formatting rules: ISO 8601 dates, dot decimal separator, tax as percentage on line items (not separate line items)
- [ ] 13.4 Include known vendor NIF override table (e.g., Anthropic → 86-1696045)
- [ ] 13.5 Include arithmetic verification instruction: use `calculate` tool to verify invoice totals
- [ ] 13.6 Include edge case instructions: missing NIF, multi-page invoices, ambiguous contacts
- [ ] 13.7 Include exact parameter names matching the `finish_invoice_upload` schema (e.g., `unit_price` not `price`, `contact_nif` not `nif`)

## 14. Integration Testing

- [ ] 14.1 Test `begin_invoice_upload` with a sample PDF: verify UUID returned, correct number of image blocks, PDF bytes retained
- [ ] 14.2 Test `finish_invoice_upload` with mock Holded API: verify contact resolution uses `contactId`, document creation uses `taxes` array (not `tax` int), `subtotal` field mapping, PDF attachment, numbering series pass-through
- [ ] 14.3 Test upload session expiry: verify background task cleans up PDF bytes after 30 minutes
- [ ] 14.4 Test `calculate` tool: arithmetic accuracy, edge cases (division, rounding, parse errors)
- [ ] 14.5 Test rate limiter: verify token bucket throttles requests, backoff on 429
- [ ] 14.6 Test cache: verify TTL expiry, invalidation on mutation
- [ ] 14.7 Test stdio transport: verify server starts, registers tools, and handles tool calls via stdin/stdout
- [ ] 14.8 Test partial failure: verify error response includes progress when document creation succeeds but attachment fails
- [ ] 14.9 Test numbering series resolution: verify `numSerieId` is passed correctly, response includes assigned invoice_num
- [ ] 14.10 Test field mappings: verify `treasury_id` → `treasury`, `description` → `desc`/`name`, `unit_price` → `subtotal`, `account_number` → `accountNum`, `supplier_invoice_num` → `invoiceNum`
- [ ] 14.11 Test contact type by doc_type: verify `doc_type: "purchase"` creates contacts with `type: "supplier"`, `doc_type: "invoice"` creates with `type: "client"`
- [ ] 14.12 Test total computation: verify discount, VAT, and retention are all applied correctly per line item using rust_decimal
