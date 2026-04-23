## ADDED Requirements

### Requirement: Skill targets 32B multimodal models
The invoice processing skill SHALL be designed to be executable by a 32B parameter multimodal model with Sonnet 3.5-equivalent capabilities. Instructions SHALL be explicit and unambiguous. The skill SHALL rely on MCP tools for all non-vision work.

#### Scenario: Skill instruction clarity
- **WHEN** the skill is loaded by a 32B multimodal model
- **THEN** the skill instructions SHALL use simple, direct language
- **AND** the skill SHALL specify the exact tool call sequence (begin → extract → finish)
- **AND** the skill SHALL not require multi-step reasoning chains beyond vision extraction and tool invocation

### Requirement: MCP server is the only required toolset
The skill SHALL require only the holded-mcp MCP server tools and the model's built-in vision capability. No external scripts, Python dependencies, or other tooling SHALL be needed.

#### Scenario: No external dependencies
- **WHEN** the agent processes an invoice using the skill
- **THEN** the agent SHALL use only `begin_invoice_upload`, `finish_invoice_upload`, and optionally escape-hatch tools from the holded-mcp server
- **AND** the agent SHALL NOT invoke any external scripts or commands

### Requirement: Two-phase invoice processing workflow
The skill SHALL prescribe a two-phase workflow: begin (get images) then finish (submit data).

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

### Requirement: Supplier identification rules
The skill SHALL include rules for correctly identifying the supplier (seller) versus the buyer on an invoice, consistent with the existing `facturas-compras-holded` skill's rules.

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
The skill SHALL include rules for correct data formatting.

#### Scenario: Date format
- **WHEN** the agent extracts dates from the invoice
- **THEN** the agent SHALL provide them in ISO 8601 format (`YYYY-MM-DD`) as required by the MCP tools

#### Scenario: Decimal format
- **WHEN** the agent extracts monetary amounts
- **THEN** the agent SHALL use dot as decimal separator (e.g., `4454.34` not `4454,34`)

#### Scenario: Tax as percentage on line items
- **WHEN** the invoice shows taxes
- **THEN** the agent SHALL include the tax percentage on each line item's `vat_percent` field
- **AND** the agent SHALL NOT create separate line items for tax lines

### Requirement: Arithmetic verification using calculator
The skill SHALL instruct the agent to verify invoice totals using the `calculate` tool when the total shown on the invoice differs from expected.

#### Scenario: Total verification
- **WHEN** the agent has extracted all line items
- **THEN** the agent SHOULD use the `calculate` tool to verify that the sum of (unit_price * units * (1 + vat%/100)) matches the invoice total
- **AND** if there is a discrepancy, the agent SHALL flag it in the finish call or report it to the user

### Requirement: Edge case handling
The skill SHALL include instructions for common edge cases.

#### Scenario: Unknown supplier
- **WHEN** the agent cannot find a NIF on the invoice and the supplier is non-EU
- **THEN** the agent SHALL proceed with the supplier name only (NIF as null)

#### Scenario: Multiple pages
- **WHEN** `begin_invoice_upload` returns multiple page images
- **THEN** the agent SHALL examine ALL pages before extracting data

#### Scenario: Known vendor NIF overrides
- **WHEN** the invoice is from a known vendor whose NIF is not printed on invoices
- **THEN** the skill SHALL include a lookup table of known vendor NIFs (e.g., Anthropic → `86-1696045`)

#### Scenario: Ambiguous contact match
- **WHEN** the agent is unsure which existing contact matches the supplier
- **THEN** the agent SHALL use `list_contacts` or `get_contact` escape hatches to investigate before proceeding
