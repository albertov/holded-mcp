## ADDED Requirements

### Requirement: Invoice processing prompt targets 32B multimodal models
The `process_invoice` MCP prompt SHALL be designed to be executable by a 32B parameter multimodal model with Sonnet 3.5-equivalent capabilities. Instructions SHALL be explicit and unambiguous. The prompt SHALL rely on MCP tools for all non-vision work.

#### Scenario: Prompt instruction clarity
- **WHEN** the model receives the `process_invoice` prompt
- **THEN** the instructions SHALL use simple, direct language
- **AND** the prompt SHALL specify the exact tool call sequence (begin → extract → finish)
- **AND** the prompt SHALL not require multi-step reasoning chains beyond vision extraction and tool invocation

### Requirement: MCP server is the only required toolset
The prompt SHALL require only the holded-mcp MCP server tools and the model's built-in vision capability. No external scripts, Python dependencies, or other tooling SHALL be needed.

#### Scenario: No external dependencies
- **WHEN** the agent processes an invoice using the prompt
- **THEN** the agent SHALL use only `begin_invoice_upload`, `finish_invoice_upload`, and optionally escape-hatch tools from the holded-mcp server
- **AND** the agent SHALL NOT invoke any external scripts or commands

### Requirement: Two-phase invoice processing workflow
The prompt SHALL prescribe a two-phase workflow: begin (get images) then finish (submit data).

#### Scenario: Complete purchase invoice workflow
- **WHEN** the agent is asked to process a purchase invoice PDF
- **THEN** the agent SHALL call `begin_invoice_upload` with the PDF path
- **AND** the agent SHALL examine the returned page images using its vision capability
- **AND** the agent SHALL extract: supplier name, supplier NIF, supplier address, invoice number, date, line items (description, units, price, VAT%, retention%), and any due date
- **AND** the agent SHALL call `finish_invoice_upload` with the UUID from begin and the extracted data
- **AND** the agent SHALL report the result to the user

#### Scenario: Complete sales invoice workflow
- **WHEN** the agent is asked to process a sales invoice
- **THEN** the agent SHALL follow the same two-phase workflow with `doc_type: "invoice"`

#### Scenario: Complete purchase refund workflow
- **WHEN** the agent is asked to process a purchase refund / supplier credit note PDF
- **THEN** the agent SHALL follow the same two-phase workflow with `doc_type: "purchaserefund"`
- **AND** the agent SHALL extract the supplier's refund/credit note number into `supplier_invoice_num`

#### Scenario: Complete sales refund (credit note) workflow
- **WHEN** the agent is asked to process a sales refund or credit note
- **THEN** the agent SHALL follow the same two-phase workflow with `doc_type: "creditnote"`

#### Scenario: Complete ticket sales refund (receipt note) workflow
- **WHEN** the agent is asked to process a ticket sales refund or receipt note
- **THEN** the agent SHALL follow the same two-phase workflow with `doc_type: "receiptnote"`
- **NOTE**: `receiptnote` is listed in Holded's document type overview but not in the API path parameter docs. Verify against the live API.

### Requirement: Supplier identification rules
The prompt SHALL include rules for correctly identifying the supplier (seller) versus the buyer on an invoice, consistent with the existing `facturas-compras-holded` skill's rules.

#### Scenario: Supplier is the issuer
- **WHEN** the agent reads an invoice image
- **THEN** the agent SHALL identify the SELLER/SUPPLIER/PROVEEDOR as the contact — the entity that ISSUED the invoice
- **AND** the agent SHALL NOT confuse the buyer (us) with the seller
- **AND** the NIF SHALL be the SELLER's tax ID, never the buyer's

#### Scenario: EU supplier VAT number
- **WHEN** the invoice is from an EU supplier
- **THEN** the agent SHALL extract the VAT number (it is legally required on EU invoices)
- **AND** the agent SHALL check header, footer, sidebar, and fine print

### Requirement: Data extraction rules
The prompt SHALL include rules for correct data formatting per the decimal wire format convention (Design D15).

#### Scenario: Date format
- **WHEN** the agent extracts dates from the invoice
- **THEN** the agent SHALL provide them in ISO 8601 format (`YYYY-MM-DD`) as required by the MCP tools

#### Scenario: Decimal format
- **WHEN** the agent extracts monetary amounts from invoices in any locale (Spanish, American, German, etc.)
- **THEN** the agent SHALL normalize to dot decimal separator with no thousands separator (e.g., `"4454.34"` not `"4454,34"` or `"4.454,34"`)
- **AND** the prompt SHALL explicitly state: "Always use dot as decimal separator. Never use comma. Remove thousands separators. Spanish '1.234,56' becomes '1234.56'. American '$1,234.56' becomes '1234.56'."

#### Scenario: Tax as percentage on line items
- **WHEN** the invoice shows taxes
- **THEN** the agent SHALL include the tax percentage on each line item's `vat_percent` field
- **AND** the agent SHALL NOT create separate line items for tax lines

### Requirement: Arithmetic verification using calculator
The prompt SHALL instruct the agent to verify line item base amounts using the `calculate` tool. The agent SHALL NOT attempt to compute VAT, discount, or retention — `finish_invoice_upload` handles these using exact decimal arithmetic.

#### Scenario: Base amount verification
- **WHEN** the agent has extracted all line items
- **THEN** the agent SHOULD use the `calculate` tool to verify that `unit_price × units` matches each line item's subtotal as shown on the invoice
- **AND** the agent SHALL NOT manually compute VAT, discount, or retention totals — the server handles these with exact decimal arithmetic
- **AND** if the invoice total looks obviously wrong compared to the visible line items, the agent SHALL flag it to the user rather than adjusting extracted values

### Requirement: Edge case handling
The prompt SHALL include instructions for common edge cases.

#### Scenario: Unknown supplier
- **WHEN** the agent cannot find a NIF on the invoice and the supplier is non-EU
- **THEN** the agent SHALL proceed with the supplier name only (NIF as null)

#### Scenario: Multiple pages
- **WHEN** `begin_invoice_upload` returns multiple page images
- **THEN** the agent SHALL examine ALL pages before extracting data

#### Scenario: Ambiguous contact match
- **WHEN** the agent is unsure which existing contact matches the supplier
- **THEN** the agent SHALL use `list_contacts` or `get_contact` escape hatches to investigate before proceeding

### Requirement: Exact parameter names in prompt
The prompt SHALL reference the exact parameter names from the `finish_invoice_upload` tool schema to avoid agent confusion.

#### Scenario: Parameter name consistency
- **WHEN** the prompt describes what data to extract
- **THEN** the prompt SHALL use: `unit_price` (not `price`), `contact_nif` (not `nif`), `contact_name` (not `supplier`), `vat_percent` (not `tax`), `description` (not `name`), `supplier_invoice_num` (not `invoice_number`)

### Requirement: Prompt content lives in repository markdown files
The prompt content SHALL be authored as `.md` files in the `prompts/` directory and embedded into the binary at compile time via `include_str!()`. No SKILL.md or external files.

#### Scenario: Prompt file location
- **WHEN** the binary is built
- **THEN** the `process_invoice` prompt content SHALL be read from `prompts/process-invoice.md`
- **AND** the build SHALL fail if the file is missing (compile-time guarantee from `include_str!()`)
