## Why

We currently process purchase invoices via a Claude Code skill that generates XLSX files for manual import into Holded. This requires human intervention for every batch and can't be used by autonomous agents. We need a programmatic bridge between AI agents and Holded's accounting platform so that a 32B multimodal model can process invoices end-to-end: read the image, extract data, and upload it to Holded — with the original PDF attached for tax compliance — in a single automated workflow.

## What Changes

- New Rust binary (`holded-mcp`) implementing an MCP server using the `rmcp` SDK (v1.5)
- Serves over **stdio** transport (agent and server share filesystem)
- **Two-phase invoice upload** ensuring document integrity — the agent always sees the exact PDF that gets uploaded:
  - `begin_invoice_upload`: accepts a local PDF file path, retains bytes, converts to PNG images, returns images + correlation UUID
  - `finish_invoice_upload`: accepts UUID + extracted invoice data, orchestrates contact resolution + document creation + PDF attachment using the retained bytes. Supports purchases, sales invoices, purchase refunds, credit notes (sales refunds), and receipt notes (ticket sales refunds).
  - `find_or_create_supplier`: search contacts by NIF, create with full details if missing
- **12 escape-hatch tools** for investigation and edge cases:
  - `list_contacts`, `get_contact`, `create_contact` (browse/inspect/create contacts)
  - `list_taxes` (discover valid tax keys)
  - `list_expenses_accounts`, `create_expenses_account` (manage expense categories)
  - `list_documents`, `get_document` (browse/inspect documents)
  - `list_numbering_series` (discover configured numbering series per doc type for tax-compliant sequential invoice numbers)
  - `list_treasuries` (see bank accounts)
  - `pay_document` (record payment against a document)
  - `send_document` (send document by email — also serves as escape hatch when composite tool email send fails)
- **1 utility tool**: `calculate` (evaluate arithmetic expressions with exact decimal math — LLMs cannot be trusted with financial arithmetic)
- Internal rate limiting (token bucket, exponential backoff on 429) to be a polite API client
- In-memory caching of reference data (taxes, expenses accounts) with TTL-based refresh
- A new agent skill (replacing the XLSX-based `facturas-compras-holded`) designed for 32B multimodal models

## Capabilities

### New Capabilities
- `mcp-server-core`: MCP server binary with stdio transport, configuration, and startup
- `holded-api-client`: Typed HTTP client for Holded's REST API with auth, rate limiting, and caching
- `composite-tools`: Two-phase invoice upload (begin/finish with UUID correlation for document integrity) and find_or_create_supplier
- `escape-hatch-tools`: Low-level MCP tools exposing individual Holded API operations for edge cases and a decimal-precise arithmetic calculator for money computations
- `invoice-processing-skill`: Agent skill for processing purchase/sales invoices and refunds via MCP, targeting 32B multimodal models

### Modified Capabilities

(none — greenfield project)

## Impact

- **New binary**: `holded-mcp` Rust crate, depends on `rmcp`, `reqwest`, `pdfium-render`, `tokio`, `serde`, `schemars`
- **Nix flake**: `flake.nix` with devShell, package derivation, treefmt. Binary dynamically links `libpdfium.so` from nixpkgs `pdfium-binaries` via RPATH (see Design D13, D14).
- **New skill**: Replaces `facturas-compras-holded` XLSX workflow with MCP tool calls
- **External dependency**: Holded REST API (invoicing v1 + accounting v1), nixpkgs `pdfium-binaries` (runtime)
- **Auth**: Requires `HOLDED_API_KEY` environment variable
- **Deployment**: Local binary, invoked as a child process by the MCP client (e.g., Claude Code). Built and distributed via `nix build`.
