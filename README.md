# holded-mcp

AI agent bridge to the [Holded](https://www.holded.com/) accounting platform. Runs as an [MCP](https://modelcontextprotocol.io) server (for Claude Desktop, Cursor, etc.) or as a standalone CLI.

## What it does

- **PDF → images** — renders PDF invoices and receipts into page images for AI visual inspection
- **Invoice processing** — two-phase workflow: extract data from PDF, create purchase/sale documents in Holded
- **Contact management** — find, create, update suppliers and customers with fuzzy NIF/name search
- **Document operations** — list, get, update, send documents; register payments
- **Reference data** — taxes, expenses accounts, treasuries, numbering series
- **Exact arithmetic** — decimal calculator with no floating-point surprises
- **Exchange rates** — historical EUR conversion via CurrencyLayer (optional)
- **LSI generation** — AEAT-compliant accounting books (Libros Registro) as XLSX + PDF archive

## Quick start

### As an MCP server

```bash
HOLDED_API_KEY=your_key holded-mcp --mcp
```

Configure your MCP client (e.g. `claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "holded": {
      "command": "holded-mcp",
      "args": ["--mcp"],
      "env": {
        "HOLDED_API_KEY": "your_key"
      }
    }
  }
}
```

### As a CLI

```bash
# List contacts (fuzzy search by name)
HOLDED_API_KEY=your_key holded-mcp ListContacts --params '{"name": "acme"}'

# Render a PDF as images
HOLDED_API_KEY=your_key holded-mcp RenderPdf --params '{"pdfPath": "/path/to/invoice.pdf"}'

# Calculate with exact decimal arithmetic
HOLDED_API_KEY=your_key holded-mcp Calculate --params '{"expression": "100.50 * 1.21"}'

# List available AI workflow prompts
holded-mcp Instructions
```

## Environment variables

| Variable | Required | Description |
|---|---|---|
| `HOLDED_API_KEY` | Yes | [Holded API key](https://app.holded.com/settings/apikeys) |
| `CURRENCYLAYER_API_KEY` | No | Historical exchange rates for non-EUR invoices. Without it, only EUR documents are accepted. |

## Tools

| Tool | Description |
|---|---|
| `begin_invoice_upload` | Render a PDF as page images, return UUID for upload session |
| `finish_purchase_upload` | Create a purchase document in Holded from extracted data |
| `finish_sale_upload` | Create a sale invoice in Holded from extracted data |
| `begin_recreate` | Prepare a draft document for recreation (fix currency/exchange rate) |
| `finish_recreate` | Complete document recreation with corrected data |
| `render_pdf` | Render any local PDF as page images (read-only) |
| `get_document` | Get a document by ID, optionally with PDF pages |
| `update_document` | Update items, date, notes on draft documents |
| `list_documents` | List documents with filters (date, contact, paid/billed status) |
| `send_document` | Send a document via email |
| `list_contacts` | List contacts with fuzzy name/NIF search |
| `get_contact` | Get a contact by ID |
| `create_contact` | Create a new contact |
| `update_contact` | Partial update of an existing contact |
| `delete_contact` | Delete a contact (must have no associated documents) |
| `list_taxes` | List available tax keys (e.g. `p_iva_21`) |
| `list_expenses_accounts` | List expenses accounts |
| `create_expenses_account` | Create a new expenses account |
| `list_treasuries` | List bank accounts |
| `pay_document` | Register a payment for a document |
| `list_numbering_series` | List numbering series for a document type |
| `calculate` | Exact decimal arithmetic expression evaluator |
| `get_exchange_rate` | Historical EUR exchange rate for a given date/currency |
| `generate_lsi` | Generate AEAT LSI accounting books (XLSX + ZIP with PDFs) |

## AI workflow prompts

Three built-in prompts guide AI agents through common workflows:

- **`process_invoice`** — Full two-phase workflow: render PDF → extract data → create document
- **`invoice_loop`** — Process all invoices in a directory, one by one
- **`review_loop`** — Review existing documents against their PDFs, find and fix discrepancies (interactive or non-interactive)

List available prompts: `holded-mcp Instructions`

## Build

```bash
# Nix development shell
nix develop

# Or with direnv
direnv allow  # if you have a .envrc

# Build and run
cargo run -- --mcp
cargo run -- ListContacts --params '{"name": "test"}'
```

Requires Rust toolchain, pkg-config, cmake, perl, and libpdfium. The Nix flake provides all dependencies.

## License

MIT — Copyright (c) 2026 Alberto Y Valverde
