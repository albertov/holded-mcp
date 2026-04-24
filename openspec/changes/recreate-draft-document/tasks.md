## 1. Holded API Client — Delete Document

- [ ] 1.1 Add `DeleteResponse` struct to `src/holded/types.rs` (`status: i64`, `info: String`, `id: String`) with `Deserialize`, `serde(default)` on optional fields
- [ ] 1.2 Add `delete_document(doc_type: &str, document_id: &str) -> Result<DeleteResponse>` to `HoldedClient` in `src/holded/client.rs` — sends `DELETE /documents/{docType}/{documentId}` through the rate limiter
- [ ] 1.3 Integration test: mock `DELETE /documents/purchase/{id}` returning `{"status": 1, "info": "Successfully deleted", "id": "..."}` — verify client parses correctly

## 2. Remove `currency` from `update_document`

- [ ] 2.1 Remove `currency: Option<String>` field from `UpdateDocumentParams` in `src/tools/composite.rs`
- [ ] 2.2 Remove `currency: Option<String>` field from `UpdateDocument` struct in `src/holded/types.rs`
- [ ] 2.3 Remove currency handling from `update_document` handler in `src/server.rs` (the line that maps `params.currency` into `UpdateDocument`)
- [ ] 2.4 Update `update_document` tool description in `src/server.rs` — change from "items, date, notes, or currency" to "items, date, or notes" and add: "Cannot change currency, exchange rate, or contact — use begin_recreate/finish_recreate to correct those fields on draft documents."

## 3. Recreate Session Infrastructure

- [ ] 3.1 Add `PendingRecreate` struct to `src/server.rs` (or `src/tools/composite.rs`): `uuid: Uuid`, `doc_type: String`, `document_id: String`, `pdf_bytes: Vec<u8>`, `filename: String`, `old_document: Document`, `created_at: Instant`
- [ ] 3.2 Add `pending_recreates: HashMap<Uuid, PendingRecreate>` field to `HoldedMcp` struct
- [ ] 3.3 Update the session cleanup background task to sweep expired `pending_recreates` entries (same 30-minute TTL as `pending_uploads`)

## 4. `begin_recreate` MCP Tool

- [ ] 4.1 Add `BeginRecreateParams` struct: `doc_type: String`, `document_id: String`
- [ ] 4.2 Implement `begin_recreate` tool handler in `src/server.rs`:
  - Validate `doc_type` is purchase-side (`purchase` or `purchaserefund`)
  - Fetch document via `client.get_document()`, validate `status == 0`
  - Download PDF via `client.get_document_pdf()`, validate non-empty
  - Render PDF pages to PNG at 300 DPI (reuse existing pdfium rendering code)
  - Build old document metadata JSON (contact, date, items, currency, etc.)
  - Store `PendingRecreate` session
  - Return text block (uuid, pages, old_document) + image blocks
- [ ] 4.3 Register `begin_recreate` on the `composite_tools` router with description: "Prepare a draft purchase document for recreation. Returns the document's PDF as rendered page images plus current metadata. Use this when a document has incorrect currency, exchange rate, or other immutable fields that cannot be fixed via update_document. After reviewing the images, call finish_recreate with corrected data."
- [ ] 4.4 Integration test: mock GET document (status 0) + GET PDF → verify returns UUID, correct page count, old document metadata in JSON, and PNG image blocks
- [ ] 4.5 Integration test: mock GET document (status 1, approved) → verify returns error mentioning draft-only

## 5. Extract Shared Orchestration from `finish_invoice_upload`

- [ ] 5.1 Extract the contact resolution + line item resolution + exchange rate resolution + NewDocument construction + document creation + PDF attachment + verification pipeline into reusable helper function(s) that both `finish_invoice_upload` and `finish_recreate` can call. Keep `finish_invoice_upload` working identically — this is a refactor, not a behavior change.
- [ ] 5.2 Run existing `finish_invoice_upload` tests to verify the refactor preserves behavior

## 6. `finish_recreate` MCP Tool

- [ ] 6.1 Add `FinishRecreateParams` struct — same fields as `FinishInvoiceParams` minus `send_email`, with `uuid` replacing `pdf_path`
- [ ] 6.2 Implement `finish_recreate` tool handler in `src/server.rs`:
  - Retrieve `PendingRecreate` session by UUID (error if not found/expired)
  - Validate `doc_type` matches session's `doc_type`
  - Validate `doc_type` is purchase-side
  - Call shared orchestration (contact resolution → creation → attachment → verification)
  - On verification success: call `client.delete_document(session.doc_type, session.document_id)`
  - Handle delete failure: return success with `old_document_deleted: false` + warning
  - Return response JSON with `doc_id`, `invoice_num`, `supplier_invoice_num`, `contact_id`, `contact_created`, `total`, `warnings`, `old_document_id`, `old_document_deleted`, `currency_change`
- [ ] 6.3 Register `finish_recreate` on the `composite_tools` router with description: "Complete draft document recreation. Provide corrected data (extracted from the PDF images returned by begin_recreate). Creates a new document with the corrected data, attaches the original PDF, verifies the result, then deletes the old document. Returns the same data as finish_invoice_upload plus old_document_id and old_document_deleted fields."
- [ ] 6.4 Integration test: full recreate flow — mock GET document, GET PDF, POST create, POST attach, GET verify, DELETE old → verify new doc created with correct currency/rate, old doc deleted, response shape correct
- [ ] 6.5 Integration test: creation fails → verify old document NOT deleted, error includes failure details
- [ ] 6.6 Integration test: verification fails → verify old document NOT deleted, error includes new doc ID
- [ ] 6.7 Integration test: delete fails after successful creation → verify response has `old_document_deleted: false` and warning, but overall result is success
- [ ] 6.8 Integration test: doc_type mismatch between begin and finish → verify error

## 7. Prompt Update

- [ ] 7.1 Update `prompts/process-invoice.md` (or equivalent prompt file) to mention `begin_recreate`/`finish_recreate` as the workflow for correcting currency or exchange rate on existing draft documents
