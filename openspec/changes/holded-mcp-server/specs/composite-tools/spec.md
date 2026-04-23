## ADDED Requirements

### Requirement: Two-phase invoice upload — begin
The system SHALL provide a `begin_invoice_upload` tool that accepts a local PDF file path, reads and retains the PDF bytes, converts pages to PNG images, and returns the images along with a correlation UUID. This ensures the agent always "sees" the exact document that will be uploaded. The server and agent share a filesystem (stdio transport).

**Parameters:**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `pdf_path` | String | Yes | Local filesystem path to a PDF file |

**Returns:** A tool result with:
- A text block with JSON: `{ "uuid": "<uuid>", "pages": <count> }`
- One `Content::Image` block per page (base64 PNG, `image/png` MIME type)

#### Scenario: Begin upload from local file path
- **WHEN** the agent calls `begin_invoice_upload` with a file path (e.g., `"/tmp/invoice.pdf"`)
- **THEN** the server SHALL read the file into memory
- **AND** the server SHALL generate a UUID for this upload session
- **AND** the server SHALL convert each PDF page to a PNG image at 300 DPI
- **AND** the server SHALL return the text block and image blocks as described above
- **AND** the server SHALL retain the PDF bytes in memory keyed by the UUID

#### Scenario: Invalid PDF
- **WHEN** the provided file does not exist, is not readable, or is not a valid PDF (wrong magic bytes, corrupt)
- **THEN** the server SHALL return an error result with a clear message (e.g., "File not found", "File is not a valid PDF")
- **AND** no UUID SHALL be generated

#### Scenario: Upload session expiry
- **WHEN** 30 minutes pass after `begin_invoice_upload` without a corresponding `finish_invoice_upload`
- **THEN** the server SHALL discard the retained PDF bytes and invalidate the UUID
- **AND** any subsequent `finish_invoice_upload` with that UUID SHALL return an error indicating the session expired
- **AND** cleanup SHALL be performed by a tokio background task spawned at server startup that periodically sweeps expired sessions

### Requirement: Two-phase invoice upload — finish
The system SHALL provide a `finish_invoice_upload` tool that accepts a UUID (from `begin_invoice_upload`), document type, and extracted invoice data. It SHALL orchestrate: contact resolution → document creation → PDF attachment — all using the PDF bytes retained from the begin phase.

**Parameters:**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `uuid` | String | Yes | UUID from `begin_invoice_upload` |
| `doc_type` | String | Yes | One of: `"purchase"`, `"invoice"` (sales), `"purchaserefund"`, `"creditnote"` (sales refund), `"receiptnote"` (ticket sales refund) |
| `contact_name` | String | Yes | Supplier/client name |
| `contact_nif` | String | No | NIF/CIF/VAT number. Required for EU suppliers. |
| `contact_address` | String | No | Street address |
| `contact_city` | String | No | City |
| `contact_postal_code` | String | No | Postal code |
| `contact_province` | String | No | Province/state |
| `contact_country` | String | No | Country name. Maps to `billAddress.country` on contact creation. NOTE: Holded expects `billAddress.country` — the accepted format (name vs ISO code) should be verified against the live API. |
| `supplier_invoice_num` | String | No | The supplier's original invoice/refund number (for purchase-side doc types: `"purchase"`, `"purchaserefund"` — read from the PDF). Maps to Holded `invoiceNum` field in the create-document request body. If provided for a sales-side doc type, the server SHALL silently ignore it. |
| `date` | String | Yes | Invoice date, ISO 8601 (`"2026-02-12"`). Maps to Holded `date` field (converted to Unix timestamp at midnight UTC). |
| `due_date` | String | No | Due date, ISO 8601. Maps to Holded `dueDate` field (converted to Unix timestamp at midnight UTC). |
| `notes` | String | No | General invoice notes |
| `items` | Array | Yes | Line items (see below) |
| `expenses_account` | String | No | Expense account name or account number — resolved to `accountingAccountId` (the Holded ObjectId, not `accNum`) on each line item |
| `numbering_series` | String | No | Numbering series name or ID — resolved to `numSerieId` for tax-compliant sequential numbering |
| `currency` | String | No | ISO currency code lowercase (e.g., `"eur"`, `"usd"`) |
| `send_email` | String | No | For sales invoices only (`doc_type: "invoice"`): email address to send the document to after creation. Error if used with any other doc_type. |

**Contact type derivation by `doc_type`:**
| `doc_type` | Contact type | Side | `supplier_invoice_num` | `send_email` |
|------------|-------------|------|----------------------|-------------|
| `"purchase"` | `"supplier"` | Purchase | ✓ (supplier's invoice number) | ✗ error |
| `"purchaserefund"` | `"supplier"` | Purchase | ✓ (supplier's refund number) | ✗ error |
| `"invoice"` | `"client"` | Sales | N/A | ✓ allowed |
| `"creditnote"` | `"client"` | Sales | N/A | ✗ error |
| `"receiptnote"` | `"client"` | Sales | N/A | ✗ error |

**Line item fields (`items` array):**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `description` | String | Yes | Line item description. Maps to Holded `name` field. |
| `units` | String | Yes | Quantity. Decimal string with dot separator, e.g. `"3"` or `"1.5"`. |
| `unit_price` | String | Yes | Price per unit. Decimal string with dot separator, e.g. `"1234.56"`. Maps to Holded `subtotal` field. |
| `vat_percent` | String | No | VAT percentage, e.g. `"21"`. Resolved to a tax key. |
| `retention_percent` | String | No | Retention/IRPF percentage, e.g. `"15"`. Resolved to a tax key. |
| `discount` | String | No | Discount percentage, e.g. `"10"`. |

**Decimal format convention:** All numeric string fields use dot as decimal separator, no thousands separator. Example: `"1234.56"`, never `"1.234,56"` or `"1,234.56"`. The server SHALL reject strings containing commas or non-numeric characters (except dot and leading minus) with a clear error message. See Design D15.

**Tax key resolution algorithm:** The server SHALL use the `taxes` array field (NOT the `tax` integer field) on each line item when sending to the Holded create-document API. This is the only way to specify both IVA and retention (IRPF) simultaneously.

Resolution steps:
1. Fetch tax list from Holded (using cache when available)
2. Determine scope value from `doc_type`: purchase-side (`"purchase"`, `"purchaserefund"`) → `"purchases"`, sales-side (`"invoice"`, `"creditnote"`, `"receiptnote"`) → `"sales"` (these match the Holded tax entry `scope` field values)
3. For `vat_percent`: find the tax entry where `scope` field equals the determined scope value, `group` = `"iva"`, and `amount` numerically equals the given percentage (parse both as `Decimal` — e.g., agent's `"21.0"` matches Holded's `"21"`)
4. For `retention_percent`: find the tax entry where `scope` field equals the determined scope value, `group` = `"retention"`, and `amount` numerically equals the given percentage
5. Combine matched tax keys into a single `taxes` array per item (e.g., `["p_iva_21", "p_ret_15"]` for a purchase with 21% IVA and 15% retention)
6. If no matching tax key is found for a given percentage, return an error identifying the unresolved tax (do NOT silently omit it)

**Contact resolution:** After resolving the contact by NIF lookup (or creating a new one), the server SHALL use the `contactId` field (NOT `contactCode`) in the Holded document creation request body. Do NOT use `contactCode` — see Design D7 for rationale.

**Returns:** A text block with JSON:
```json
{
  "doc_id": "5acce41e12d56e005e0e62d3",
  "invoice_num": "F260001",
  "supplier_invoice_num": "FAC-2026-042",
  "contact_id": "5ac3a7b68fbd9d000f07e237",
  "contact_created": false,
  "total": "1351.79",
  "email_sent": null,
  "warnings": []
}
```
The `email_sent` field is `true` when email was sent successfully, `false` when send was attempted but failed (with details in `warnings`), and `null` when no email send was requested.
The `total` field SHALL be computed client-side from the line items using exact decimal arithmetic (`rust_decimal`). For each line item:
1. `base = unit_price * units`
2. `discounted = base * (1 - discount/100)` (if discount provided, else `discounted = base`)
3. `with_vat = discounted * (1 + vat_percent/100)` (if vat_percent provided, else `with_vat = discounted`)
4. `with_retention = with_vat - discounted * (retention_percent/100)` (if retention_percent provided, else `with_retention = with_vat`)
5. `total = sum of with_retention across all items`

If the Holded create-document response includes a `total` field, the server SHALL prefer it over the client-side computation. The `invoice_num` SHALL be read from the `invoiceNum` field in the Holded create-document response (Holded auto-assigns the next number from the numbering series).

**Output convention:** All MCP tool output fields SHALL use snake_case. Holded API camelCase fields SHALL be mapped to snake_case in tool responses.

#### Scenario: Successful purchase invoice upload with existing contact
- **WHEN** the agent calls `finish_invoice_upload` with a valid UUID, `doc_type: "purchase"`, supplier NIF matching an existing contact, date, and line items
- **THEN** the server SHALL find the existing contact by NIF (searching the `code` field via paginated contact list, using cache)
- **AND** the server SHALL create a purchase document in Holded using `contactId` (the resolved contact's ID)
- **AND** the server SHALL attach the retained PDF to the created document (with `setMain: true`)
- **AND** the server SHALL return the response as described above with `contact_created: false`
- **AND** the server SHALL discard the retained PDF bytes

#### Scenario: Successful purchase invoice upload with new contact
- **WHEN** the agent calls `finish_invoice_upload` with `doc_type: "purchase"` and supplier NIF not matching any existing contact
- **THEN** the server SHALL create a new contact with `type: "supplier"` using the provided name, NIF, and address
- **AND** the server SHALL invalidate the contacts cache
- **AND** the server SHALL proceed with document creation (using the new contact's ID) and PDF attachment
- **AND** the result SHALL include `contact_created: true`

#### Scenario: Successful sales invoice upload with new contact
- **WHEN** the agent calls `finish_invoice_upload` with `doc_type: "invoice"` and client NIF not matching any existing contact
- **THEN** the server SHALL create a new contact with `type: "client"` using the provided name, NIF, and address
- **AND** the server SHALL invalidate the contacts cache
- **AND** the server SHALL proceed with document creation (using the new contact's ID) and PDF attachment
- **AND** the result SHALL include `contact_created: true`

#### Scenario: Successful purchase refund upload
- **WHEN** the agent calls `finish_invoice_upload` with `doc_type: "purchaserefund"`, supplier NIF, and the supplier's refund number in `supplier_invoice_num`
- **THEN** the server SHALL resolve or create the contact with `type: "supplier"` (same as `"purchase"`)
- **AND** the server SHALL create a `purchaserefund` document with the `invoiceNum` set to the supplier's refund number
- **AND** the server SHALL attach the retained PDF

#### Scenario: Successful credit note (sales refund) upload
- **WHEN** the agent calls `finish_invoice_upload` with `doc_type: "creditnote"`
- **THEN** the server SHALL resolve or create the contact with `type: "client"` (same as `"invoice"`)
- **AND** the server SHALL create a `creditnote` document
- **AND** the server SHALL attach the retained PDF

#### Scenario: Successful receipt note (ticket sales refund) upload
- **WHEN** the agent calls `finish_invoice_upload` with `doc_type: "receiptnote"`
- **THEN** the server SHALL resolve or create the contact with `type: "client"` (same as `"invoice"`)
- **AND** the server SHALL create a `receiptnote` document
- **AND** the server SHALL attach the retained PDF

#### Scenario: Successful sales invoice upload with email send
- **WHEN** the agent calls `finish_invoice_upload` with `doc_type: "invoice"` and a `send_email` address
- **THEN** the server SHALL create the sales invoice, attach the PDF
- **AND** the server SHALL send the document via `POST /documents/invoice/{documentId}/send` with a default subject of `"Invoice {invoice_num}"` and a default message of `"Please find attached document {invoice_num}."` (where `{invoice_num}` is replaced with the actual Holded-assigned invoice number from the create-document response)
- **AND** the result SHALL include `"email_sent": true`

#### Scenario: Email send rejected for non-sales doc types
- **WHEN** the agent calls `finish_invoice_upload` with `send_email` and `doc_type` is not `"invoice"` (e.g., `"purchase"`)
- **THEN** the server SHALL return an error: "send_email is only supported for sales invoices (doc_type: \"invoice\"). Remove send_email and retry, or use send_document as an escape hatch after creation."

#### Scenario: Invalid or expired UUID
- **WHEN** the agent calls `finish_invoice_upload` with a UUID that does not exist or has expired
- **THEN** the server SHALL return an error: "Upload session not found or expired. Call begin_invoice_upload again."

#### Scenario: Partial failure with progress reporting
- **WHEN** the document creation succeeds but the PDF attachment fails
- **THEN** the server SHALL return an error result that includes:
  - Which steps succeeded (e.g., "Contact resolved: id=xxx", "Document created: id=yyy")
  - Which step failed and why
  - The document ID so the agent or user can manually attach the PDF or clean up

#### Scenario: Expenses account resolution
- **WHEN** the agent provides an `expenses_account` field (name or account number as string)
- **THEN** the server SHALL look up the matching expenses account from the cached/fetched expenses accounts list
- **AND** the server SHALL first attempt to match by `name` (case-insensitive string comparison)
- **AND** if no name match, the server SHALL parse the string as an integer and match against `accNum`
- **AND** the server SHALL set the `accountingAccountId` field on each line item to the expenses account's `id` (the Holded ObjectId string, NOT the `accNum` integer)
- **AND** if no match is found, the server SHALL return an error identifying the unresolved expenses account

#### Scenario: Numbering series for tax-compliant sequential numbers
- **WHEN** the agent provides a `numbering_series` field (name or ID)
- **THEN** the server SHALL resolve it to a `numSerieId` using the following algorithm:
  1. Fetch numbering series for the document type via `GET /numberingseries/{docType}` (using cache when available)
  2. Try exact match by `id`
  3. If no ID match, try case-insensitive match by `name`
  4. If no match found, return an error listing the available series names for that document type
- **AND** the server SHALL pass the resolved `numSerieId` to the Holded create document endpoint
- **AND** Holded SHALL auto-generate the next sequential number in that series

#### Scenario: Default numbering series
- **WHEN** the agent does not provide a `numbering_series` field
- **THEN** the server SHALL omit `numSerieId`, letting Holded use the default series for that document type

#### Scenario: Invoice number in response
- **WHEN** a document is created successfully (any doc_type)
- **THEN** the response SHALL always include the `invoice_num` assigned by Holded's numbering series
- **AND** for purchase-side doc types (`"purchase"`, `"purchaserefund"`), the response SHALL also include the `supplier_invoice_num` as provided by the agent

### Requirement: Find or create supplier
The system SHALL provide a `find_or_create_supplier` tool that searches for a contact by NIF and creates one with full details if not found.

**Parameters:**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `nif` | String | Yes | NIF/CIF/VAT number to search for (matches contact `code` field) |
| `name` | String | Yes | Supplier company name |
| `address` | String | No | Street address |
| `city` | String | No | City |
| `postal_code` | String | No | Postal code |
| `province` | String | No | Province/state |
| `country` | String | No | Country name |
| `tax_operation` | String | No | Tax operation type: `"general"`, `"intra"`, `"impexp"`, `"nosujeto"`, `"receq"`, `"exento"` |
| `default_expenses_account` | String | No | Default expense account name for this supplier. Maps directly to `defaults.expensesAccountName` on the Holded contact. This is a name string, NOT an account number or ObjectId. |

**Returns:** A text block with JSON: `{ "id": "...", "name": "...", "code": "...", "is_new": true|false }`

#### Scenario: Supplier exists
- **WHEN** the agent calls `find_or_create_supplier` with a NIF matching an existing contact's `code` field
- **THEN** the server SHALL return the contact details with `is_new: false`

#### Scenario: Supplier does not exist
- **WHEN** the agent calls `find_or_create_supplier` with a NIF not matching any contact
- **THEN** the server SHALL create a new contact via `POST /contacts` with `type: "supplier"`, `code: <nif>`, `name`, `billAddress: { address, city, postalCode, province, country }`, `taxOperation`, and optionally `defaults.expensesAccountName`
- **AND** the server SHALL invalidate the contacts cache
- **AND** the server SHALL return the new contact details with `is_new: true`

#### Scenario: NIF search across paginated contacts
- **WHEN** the Holded account has more than 500 contacts
- **THEN** the server SHALL paginate through all contacts to find a match by NIF (the `code` field)
- **AND** the server SHALL use the contacts cache when available
