## ADDED Requirements

### Requirement: Two-phase draft document recreation — begin
The system SHALL provide a `begin_recreate` MCP tool that prepares a draft purchase document for recreation. It downloads the document's attached PDF, renders pages as PNG images, and returns the images along with the old document's metadata and a correlation UUID. This allows the agent to re-extract correct data (e.g., original currency amounts) from the PDF before providing corrected values to `finish_recreate`.

**Parameters:**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `doc_type` | String | Yes | One of: `"purchase"`, `"purchaserefund"` |
| `document_id` | String | Yes | Holded document ID to recreate |

**Returns:** A tool result with:
- A text block with JSON:
  ```json
  {
    "uuid": "<uuid>",
    "pages": 2,
    "old_document": {
      "id": "69eba0fe5e69e49ba10fcce5",
      "contact_name": "Bright!Tax",
      "contact_id": "5ac3a7b68fbd9d000f07e237",
      "date": "2024-10-21",
      "due_date": null,
      "invoice_num": "F-0019",
      "supplier_invoice_num": "45181",
      "currency": "eur",
      "currency_change": "1",
      "notes": null,
      "items": [
        {
          "name": "Tax preparation",
          "units": "1",
          "unit_price": "2575.00",
          "vat_percent": "0",
          "accounting_account_id": "..."
        }
      ],
      "total": "2575.00",
      "subtotal": "2575.00",
      "status": 0,
      "expenses_account": "623"
    }
  }
  ```
- One `Content::Image` block per page (base64 PNG, `image/png` MIME type)

**Field notes for `old_document`:**
- `items[].unit_price` values are in EUR (Holded's internal storage currency), NOT the original invoice currency. The agent MUST re-extract amounts from the PDF images if the currency needs correction.
- `currency` and `currency_change` reflect the current (potentially incorrect) values being corrected.
- `date` is ISO 8601, converted from the Holded Unix timestamp.
- `expenses_account` is the account number (not ID) for agent readability, if resolvable. May be `null` if the account ID doesn't match any known account.

#### Scenario: Successful begin recreate for draft purchase document
- **WHEN** the agent calls `begin_recreate` with `doc_type: "purchase"` and a valid `document_id` for a draft document (status 0)
- **THEN** the server SHALL fetch the full document via `GET /documents/{docType}/{documentId}`
- **AND** the server SHALL validate the document status is 0 (draft)
- **AND** the server SHALL download the PDF via `GET /documents/{docType}/{documentId}/pdf`
- **AND** the server SHALL render each PDF page to a PNG image at 300 DPI
- **AND** the server SHALL generate a UUID for this recreate session
- **AND** the server SHALL store a `PendingRecreate` session containing the UUID, doc_type, document_id, PDF bytes, old document data, and creation timestamp
- **AND** the server SHALL return the text block (JSON with uuid, page count, old document metadata) and image blocks

#### Scenario: Document is not a draft
- **WHEN** the agent calls `begin_recreate` with a document that has `status != 0` (approved)
- **THEN** the server SHALL return an error: "Document {document_id} is approved (status {status}). Only draft documents (status 0) can be recreated. Use the Holded UI for approved documents."
- **AND** no UUID SHALL be generated

#### Scenario: Document type is not purchase-side
- **WHEN** the agent calls `begin_recreate` with `doc_type` that is not `"purchase"` or `"purchaserefund"`
- **THEN** the server SHALL return an error: "begin_recreate only supports purchase-side document types (purchase, purchaserefund). Got: {doc_type}"
- **AND** no UUID SHALL be generated

#### Scenario: PDF download fails or returns empty
- **WHEN** the PDF endpoint returns an error or empty data
- **THEN** the server SHALL return an error: "Could not download PDF for document {document_id}. The document may not have an attached PDF. Cannot proceed with recreation without the original PDF."
- **AND** no UUID SHALL be generated

#### Scenario: Recreate session expiry
- **WHEN** 30 minutes pass after `begin_recreate` without a corresponding `finish_recreate`
- **THEN** the server SHALL discard the retained PDF bytes, old document data, and invalidate the UUID
- **AND** any subsequent `finish_recreate` with that UUID SHALL return an error indicating the session expired
- **AND** cleanup SHALL be performed by the same background task that sweeps expired upload sessions

### Requirement: Two-phase draft document recreation — finish
The system SHALL provide a `finish_recreate` MCP tool that accepts a UUID (from `begin_recreate`) and corrected invoice data. It SHALL orchestrate: contact resolution → new document creation → PDF attachment → verification → old document deletion. The old document is deleted ONLY after the new document is verified.

**Parameters:**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `uuid` | String | Yes | UUID from `begin_recreate` |
| `doc_type` | String | Yes | One of: `"purchase"`, `"purchaserefund"` |
| `contact_name` | String | Yes | Supplier name |
| `contact_nif` | String | No | NIF/CIF/VAT number |
| `contact_address` | String | No | Street address |
| `contact_city` | String | No | City |
| `contact_postal_code` | String | No | Postal code |
| `contact_province` | String | No | Province/state |
| `contact_country` | String | No | Country name |
| `supplier_invoice_num` | String | No | Supplier's original invoice number |
| `date` | String | Yes | Invoice date, ISO 8601 (`"2024-10-21"`) |
| `due_date` | String | No | Due date, ISO 8601 |
| `notes` | String | No | General invoice notes |
| `items` | Array | Yes | Line items (same format as `finish_invoice_upload`) |
| `expenses_account` | String | No | Expense account name or account number |
| `numbering_series` | String | No | Numbering series name or ID |
| `currency` | String | No | ISO currency code lowercase (e.g., `"usd"`) |

**Line item fields (`items` array):** Same as `finish_invoice_upload`:
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `description` | String | Yes | Line item description |
| `units` | String | Yes | Quantity (decimal string with dot separator) |
| `unit_price` | String | Yes | Price per unit (decimal string with dot separator) |
| `vat_percent` | String | No | VAT percentage |
| `retention_percent` | String | No | Retention/IRPF percentage |
| `discount` | String | No | Discount percentage |

**Returns:** A text block with JSON (same shape as `finish_invoice_upload`, with additions):
```json
{
  "doc_id": "new_document_id",
  "invoice_num": "F260042",
  "supplier_invoice_num": "45181",
  "contact_id": "5ac3a7b68fbd9d000f07e237",
  "contact_created": false,
  "total": "2575.00",
  "email_sent": null,
  "warnings": [],
  "old_document_id": "69eba0fe5e69e49ba10fcce5",
  "old_document_deleted": true,
  "currency_change": "1.0816622552874355"
}
```

#### Scenario: Successful recreation with currency correction
- **WHEN** the agent calls `finish_recreate` with a valid UUID, corrected `currency: "usd"`, and line items with original USD face values extracted from the PDF images
- **THEN** the server SHALL retrieve the `PendingRecreate` session by UUID
- **AND** the server SHALL resolve the contact by NIF (same logic as `finish_invoice_upload`)
- **AND** the server SHALL resolve line items (tax keys, expense accounts, decimal normalization — same logic as `finish_invoice_upload`)
- **AND** if `currency` is non-EUR, the server SHALL fetch the exchange rate via `ExchangeRateClient.get_currency_change(date, currency)` and set `currency_change` on the new document
- **AND** the server SHALL create a new document via `POST /documents/{docType}` with the corrected data
- **AND** the server SHALL attach the saved PDF to the new document (with `setMain: true`)
- **AND** the server SHALL verify the new document (read back, compare totals — same verification as `finish_invoice_upload`)
- **AND** only after verification passes, the server SHALL delete the old document via `DELETE /documents/{docType}/{old_document_id}`
- **AND** the server SHALL discard the retained session data
- **AND** the server SHALL return the response with `old_document_deleted: true`

#### Scenario: Successful recreation without currency change
- **WHEN** the agent calls `finish_recreate` to correct other fields (e.g., items, date, contact) without changing the currency
- **THEN** the server SHALL follow the same flow as currency correction but without fetching a new exchange rate
- **AND** if no `currency` is provided, the new document SHALL default to EUR (same as `finish_invoice_upload`)

#### Scenario: Invalid or expired UUID
- **WHEN** the agent calls `finish_recreate` with a UUID that does not exist or has expired
- **THEN** the server SHALL return an error: "Recreate session not found or expired. Call begin_recreate again."

#### Scenario: doc_type mismatch between begin and finish
- **WHEN** the agent calls `finish_recreate` with a `doc_type` different from the one used in `begin_recreate`
- **THEN** the server SHALL return an error: "doc_type mismatch: begin_recreate used '{begin_type}' but finish_recreate received '{finish_type}'. Use the same doc_type for both calls."

#### Scenario: doc_type is not purchase-side
- **WHEN** the agent calls `finish_recreate` with `doc_type` that is not `"purchase"` or `"purchaserefund"`
- **THEN** the server SHALL return an error: "finish_recreate only supports purchase-side document types (purchase, purchaserefund). Got: {doc_type}"

#### Scenario: New document creation fails
- **WHEN** the document creation step fails (Holded API error)
- **THEN** the server SHALL return an error describing the failure
- **AND** the old document SHALL NOT be deleted (it remains unchanged)
- **AND** the session SHALL be consumed (UUID invalidated) to prevent retry with stale data

#### Scenario: PDF attachment fails after creation
- **WHEN** the new document is created but PDF attachment fails
- **THEN** the server SHALL return an error that includes:
  - The new document ID (so the agent can manually attach or clean up)
  - Which step failed and why
  - A note that the old document was NOT deleted
- **AND** the old document SHALL NOT be deleted

#### Scenario: Verification fails after creation
- **WHEN** the new document is created and PDF attached, but post-creation verification fails (total mismatch, item count mismatch)
- **THEN** the server SHALL return an error with verification details
- **AND** the old document SHALL NOT be deleted
- **AND** the new document ID SHALL be included in the error so the agent can inspect or delete it

#### Scenario: Old document deletion fails after successful creation
- **WHEN** steps 1-4 (create, attach, verify) succeed but the DELETE call for the old document fails
- **THEN** the server SHALL return a successful response (the new document is correct)
- **AND** the response SHALL include `old_document_deleted: false`
- **AND** the response SHALL include a warning: "New document created successfully but failed to delete old document {old_document_id}: {error}. Please delete it manually."

#### Scenario: Partial failure with progress reporting
- **WHEN** any step in the orchestration fails
- **THEN** the error response SHALL include which steps succeeded and which failed, following the same pattern as `finish_invoice_upload` partial failure reporting

### Requirement: Remove `currency` from `update_document`
The `update_document` MCP tool SHALL NOT accept a `currency` parameter. The Holded API silently ignores `currency` on PUT requests to `/documents/{docType}/{documentId}` — the field is immutable after document creation. Exposing it misleads agents into believing currency was corrected when it was not.

#### Scenario: Agent attempts to pass currency to update_document
- **WHEN** the agent calls `update_document` with a `currency` field
- **THEN** the tool SHALL reject the call with an error indicating `currency` is not a valid parameter
- **AND** the error SHALL suggest: "Currency cannot be changed via update. Use begin_recreate/finish_recreate to correct currency on draft documents."

#### Scenario: update_document tool description
- **WHEN** the agent reads the `update_document` tool schema
- **THEN** the description SHALL state: "Update an existing document's items, date, or notes. ONLY works on un-approved (draft) documents. Cannot change currency, exchange rate, or contact — use begin_recreate/finish_recreate to correct those fields on draft documents."
- **AND** the `currency` parameter SHALL NOT appear in the tool's JSON Schema
