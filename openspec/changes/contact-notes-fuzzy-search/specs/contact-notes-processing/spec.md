## ADDED Requirements

### Requirement: finish_invoice_upload accepts contactId only
The `finish_invoice_upload` MCP tool (`FinishInvoiceParams` in `src/tools/composite.rs`) SHALL accept a required `contact_id` field (MCP JSON: `contactId`) instead of the current contact fields (`contact_name`, `contact_nif`, `contact_address`, `contact_city`, `contact_postal_code`, `contact_province`, `contact_country`). All 7 contact fields SHALL be removed from the params struct. The tool SHALL use the provided `contact_id` directly when creating the document via `NewDocument.contact_id` (in `src/holded/types.rs`), without performing any contact search or creation.

#### Scenario: Valid contactId accepted
- **WHEN** `finish_invoice_upload` is called with `contactId: "5aaa43d35b7064002613c048"` and valid document fields
- **THEN** the document SHALL be created with `contact_id` set to `"5aaa43d35b7064002613c048"`
- **AND** no contact search or creation SHALL occur

#### Scenario: Missing contactId rejected
- **WHEN** `finish_invoice_upload` is called without a `contactId` field
- **THEN** the tool SHALL return an error indicating `contactId` is required

#### Scenario: Old contact fields ignored
- **WHEN** `finish_invoice_upload` is called with `contactName: "Acme"` (old-style field)
- **THEN** the field SHALL be ignored (serde skips unknown fields) and the call SHALL fail if `contactId` is also missing

### Requirement: finish_recreate accepts contactId only
The `finish_recreate` MCP tool (`FinishRecreateParams` in `src/tools/composite.rs`) SHALL accept a required `contact_id` field (MCP JSON: `contactId`) instead of the current 7 contact fields, following the same pattern as `finish_invoice_upload`. All contact fields SHALL be removed. The tool SHALL use the provided `contact_id` directly.

#### Scenario: Valid contactId in recreate flow
- **WHEN** `finish_recreate` is called with `contactId: "5aaa43d35b7064002613c048"` and valid document fields
- **THEN** the new document SHALL be created with `contact_id` set to the provided value
- **AND** no contact search or creation SHALL occur

#### Scenario: Missing contactId in recreate rejected
- **WHEN** `finish_recreate` is called without a `contactId` field
- **THEN** the tool SHALL return an error indicating `contactId` is required

### Requirement: DocumentCreationInput uses contact_id only
The internal `DocumentCreationInput` struct (in `src/tools/composite.rs`) SHALL replace all 7 contact fields (`contact_name`, `contact_nif`, `contact_address`, `contact_city`, `contact_postal_code`, `contact_province`, `contact_country`) with a single `contact_id: String` field.

The `resolve_or_create_contact_from_input()` function (in `src/server.rs`, ~line 2041) SHALL be deleted entirely.

The `create_verify_attach_document()` pipeline (in `src/server.rs`, ~line 830) SHALL construct `NewDocument` with:
- `contact_id`: from `input.contact_id`
- `contact_code`: `None` (this field is `Option<String>` on `NewDocument` in `src/holded/types.rs:680` with `skip_serializing_if = "Option::is_none"`, so it will not be sent to the Holded API)
- `contact_name`: `None` (same — `Option<String>` at line 682, skipped when `None`)

These fields were previously populated from `input.contact_nif` and `input.contact_name` respectively, but since those fields no longer exist on `DocumentCreationInput`, passing `None` is correct. The Holded API creates the document association using only `contactId`.

#### Scenario: Pipeline uses provided contact_id
- **WHEN** `create_verify_attach_document` is called with a `DocumentCreationInput` containing `contact_id: "abc123"`
- **THEN** the `NewDocument` SHALL have `contact_id: "abc123"`, `contact_code: None`, `contact_name: None`
- **AND** no call to `search_contact_by_nif` or `search_contact_by_name` SHALL occur

### Requirement: DocumentCreationResult and FinishInvoiceResult omit contact_created
The `DocumentCreationResult` struct (in `src/tools/composite.rs`) SHALL remove the `contact_created: bool` field. The `FinishInvoiceResult` struct (in `src/tools/composite.rs`, ~line 81) SHALL also remove its `contact_created: bool` field if still referenced. The JSON response from both `finish_invoice_upload` (at `src/server.rs:521`) and `finish_recreate` (at `src/server.rs:810`) SHALL no longer include `contact_created`.

#### Scenario: finish_invoice_upload response has no contact_created
- **WHEN** `finish_invoice_upload` completes successfully
- **THEN** the JSON response SHALL include `doc_id`, `invoice_num`, `contact_id`, `total`, `warnings`
- **AND** SHALL NOT include `contact_created`

#### Scenario: finish_recreate response has no contact_created
- **WHEN** `finish_recreate` completes successfully
- **THEN** the JSON response SHALL include `doc_id`, `invoice_num`, `contact_id`, `total`, `warnings`, `old_document_id`, `old_document_deleted`
- **AND** SHALL NOT include `contact_created`

### Requirement: Processing prompts mandate contact lookup before document processing
All 4 prompt files (`prompts/instructions.md`, `prompts/process-invoice.md`, `prompts/invoice-loop.md`, `prompts/review-loop.md`) SHALL instruct the LLM to search for the contact in Holded using `list_contacts` (with `nif` and/or `name` filters) BEFORE extracting invoice data or creating documents. This step SHALL be mandatory — the prompts SHALL make clear that no document can be processed without first resolving a `contactId`.

The contact lookup step SHALL occur between the initial document scan (identifying the issuer's name and NIF from the PDF) and the full data extraction. This allows contact notes to influence how the extraction is performed.

#### Scenario: New invoice processing workflow
- **WHEN** an LLM follows the `process-invoice.md` prompt
- **THEN** it SHALL call `list_contacts` with the issuer's NIF and/or name BEFORE full extraction
- **AND** it SHALL pass the resolved `contactId` to `finish_invoice_upload`

#### Scenario: Invoice loop processing workflow
- **WHEN** an LLM follows the `invoice-loop.md` prompt
- **THEN** it SHALL call `list_contacts` with the issuer's NIF and/or name BEFORE full extraction
- **AND** it SHALL pass the resolved `contactId` to `finish_invoice_upload`

#### Scenario: Recreate flow requires contact lookup
- **WHEN** an LLM follows the recreate workflow (referenced in `process-invoice.md`)
- **THEN** it SHALL call `list_contacts` to resolve the contact BEFORE calling `finish_recreate`
- **AND** it SHALL pass the resolved `contactId` to `finish_recreate`

### Requirement: Warning-colored contact notes are processing instructions
The prompts SHALL instruct the LLM that contact notes with `color: "warning"` (the `ContactNote.color` field in `src/holded/types.rs:234` — an `Option<String>`, checked as `color.as_deref() == Some("warning")`) contain vendor-specific invoice processing instructions. After looking up a contact via `list_contacts` or `get_contact`, the LLM SHALL read all notes where `color` is `"warning"` and follow their instructions during extraction and document creation. Notes with other colors or `color: None` SHALL be ignored for processing purposes.

#### Scenario: Contact has warning note with expense account instruction
- **WHEN** the LLM looks up a contact and finds a note with `color: "warning"` and `description: "Always use expense account 'Marketing' for this vendor"`
- **THEN** the LLM SHALL use `"Marketing"` as the `expensesAccount` when creating the document

#### Scenario: Contact has warning note with tax instruction
- **WHEN** the LLM looks up a contact and finds a note with `color: "warning"` and `description: "This vendor uses reverse charge (ISP). Apply vatPercent p_iva_invsuj."`
- **THEN** the LLM SHALL apply `vatPercent: "p_iva_invsuj"` on all line items

#### Scenario: Contact has no warning notes
- **WHEN** the LLM looks up a contact and no notes have `color: "warning"` (including contacts where `notes` is `None` or an empty array)
- **THEN** the LLM SHALL proceed with standard extraction rules (no override)

#### Scenario: Contact has non-warning notes only
- **WHEN** the LLM looks up a contact and finds notes with `color: "primary"` and `color: "#ee575d"` but none with `color: "warning"`
- **THEN** the LLM SHALL ignore those notes and proceed with standard extraction rules

### Requirement: Review loop flags mismatches between warning notes and document data
The `review-loop.md` prompt SHALL instruct the LLM to check contact warning notes during the contact verification step (currently Step 3: "Verify Contact Data", ~lines 60-75 of `prompts/review-loop.md`). If the document data contradicts instructions in a warning note, this SHALL be flagged as a discrepancy.

#### Scenario: Expense account mismatch flagged
- **WHEN** reviewing a document whose contact has a warning note saying "Always use expense account 'Marketing'"
- **AND** the document's `expensesAccount` is "Services"
- **THEN** the review SHALL flag this as a discrepancy: expense account does not match contact note instruction

#### Scenario: Tax treatment mismatch flagged
- **WHEN** reviewing a document whose contact has a warning note saying "This vendor uses reverse charge (ISP)"
- **AND** the document's line items do not have `vatPercent: "p_iva_invsuj"`
- **THEN** the review SHALL flag this as a discrepancy: tax treatment does not match contact note instruction

#### Scenario: No warning notes, no extra checks
- **WHEN** reviewing a document whose contact has no warning notes
- **THEN** the review SHALL proceed with standard verification only (no note-based checks)

### Requirement: Prompts suggest adding warning notes for new vendors
When the LLM creates a new contact via `create_contact` (because no existing contact matched), the prompts SHALL instruct the LLM to suggest to the user: "This is a new vendor. Consider adding a 'warning' colored note in Holded with processing instructions for future invoices from this supplier."

#### Scenario: New vendor prompt suggestion
- **WHEN** the LLM calls `create_contact` for a vendor not found in Holded
- **THEN** the LLM SHALL inform the user that a new contact was created
- **AND** SHALL suggest adding a warning-colored note in the Holded UI for future processing instructions

### Requirement: Prompts remove all find_or_create_supplier references
All 4 prompt files SHALL remove any mention of `find_or_create_supplier`. The contact matching workflow SHALL be described as: `list_contacts(nif=..., name=...)` → if no match: `create_contact(...)`. The `finish_invoice_upload` and `finish_recreate` examples in prompts SHALL show `contactId` instead of contact fields.

#### Scenario: process-invoice.md uses new workflow
- **WHEN** reading `prompts/process-invoice.md`
- **THEN** the text SHALL NOT contain `find_or_create_supplier`
- **AND** SHALL describe the `list_contacts` → `create_contact` workflow
- **AND** the `finish_invoice_upload` example SHALL show `contactId` as a required field with no `contactName`/`contactNif`/etc. fields

#### Scenario: invoice-loop.md uses new workflow
- **WHEN** reading `prompts/invoice-loop.md`
- **THEN** the text SHALL NOT contain `find_or_create_supplier`
- **AND** SHALL describe the `list_contacts` → `create_contact` workflow

#### Scenario: instructions.md uses new workflow
- **WHEN** reading `prompts/instructions.md`
- **THEN** the text SHALL NOT contain `find_or_create_supplier`
- **AND** SHALL include a rule about mandatory contact lookup before processing

#### Scenario: review-loop.md uses new workflow
- **WHEN** reading `prompts/review-loop.md`
- **THEN** the text SHALL NOT contain `find_or_create_supplier`
