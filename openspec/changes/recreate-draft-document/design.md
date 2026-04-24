## Context

Draft purchase documents uploaded before the exchange rate feature was implemented (commits 1c1d7c2–0fb4723) have incorrect currency metadata — `currency: "eur"` and `currencyChange: "1"` regardless of actual invoice currency. The Holded API makes `currency` and `currencyChange` immutable after document creation: the PUT endpoint silently ignores these fields despite returning `updated: true`.

The existing `update_document` MCP tool exposes a `currency` parameter that silently fails, misleading agents. The Holded update API docs don't even list `currency` or `currencyChange` as accepted fields.

The existing `begin_invoice_upload` / `finish_invoice_upload` two-phase flow provides proven infrastructure for PDF rendering, session management, contact/tax/account resolution, and post-creation verification.

## Goals / Non-Goals

**Goals:**
- Enable agents to correct any field on draft purchase documents (currency, items, contact, date, etc.)
- Provide the agent with the original PDF page images so it can re-extract face values (since Holded returns EUR-converted amounts)
- Reuse existing two-phase infrastructure (session map, PDF rendering, resolution logic, verification)
- Remove the misleading `currency` parameter from `update_document`
- Maintain safety: never delete a document without a verified replacement

**Non-Goals:**
- Fixing approved documents — those require manual intervention in Holded UI
- Fixing sales-side documents — scoped to purchase/purchaserefund only
- Exposing `delete_document` as a standalone MCP tool — it is too dangerous for direct agent use
- Batch recreation — one document at a time, agent-supervised

## Decisions

### D17: Separate `PendingRecreate` struct and session map

**Choice**: Use a new `PendingRecreate` struct stored in a separate `HashMap<Uuid, PendingRecreate>` alongside the existing `pending_uploads` map.

```rust
struct PendingRecreate {
    uuid: Uuid,
    doc_type: String,        // "purchase" or "purchaserefund"
    document_id: String,     // old document to delete after recreation
    pdf_bytes: Vec<u8>,      // downloaded from old document
    filename: String,        // original attachment filename
    old_document: Document,  // full old document data for agent reference
    created_at: Instant,     // for session expiry (same 30-min TTL)
}
```

**Alternatives considered**:
- Reuse `PendingUpload`: simpler but can't store `document_id` and `old_document` — would need to make those fields optional, muddying the type
- Enum `PendingSession { Upload(...), Recreate(...) }`: cleaner than optional fields but over-engineered for two use cases

**Rationale**: Separate struct keeps the types honest — a recreate session has different data than an upload session. The existing session cleanup task sweeps both maps (same TTL logic).

### D18: Create-then-delete ordering

**Choice**: `finish_recreate` creates the new document first, verifies it, then deletes the old document. The delete is the last operation.

```
1. Resolve contact, items, taxes, exchange rate     (same as finish_upload)
2. CREATE new document via Holded API               (same as finish_upload)
3. ATTACH saved PDF to new document                 (same as finish_upload)
4. VERIFY new document (read back, check totals)    (same as finish_upload)
5. DELETE old document                              ← new step, only after 1-4 succeed
```

**Rationale**: If creation fails, the old document is untouched — no data loss. If deletion fails after creation, the worst case is a temporary duplicate, which is safe and visible. The alternative (delete-then-create) risks losing the document if creation fails.

**Partial failure**: If steps 1-4 succeed but step 5 (delete) fails, the response includes a warning with the old document ID so the agent/user can delete it manually. The new document is already correct and usable.

### D19: `begin_recreate` returns PDF images plus old document metadata

**Choice**: `begin_recreate` returns:
1. A UUID for the session
2. PNG images of each PDF page (rendered at 300 DPI, same as `begin_invoice_upload`)
3. The old document's metadata as JSON (contact, date, items, currency, notes, etc.)

**Why include old metadata**: The agent needs to know the existing contact, date, and other fields to re-provide them in `finish_recreate`. Without this, the agent would need a separate `review_document` call. Including metadata in the begin response makes the flow self-contained: one begin call gives the agent everything it needs.

**Why re-render the PDF**: The agent must re-extract line item amounts from the PDF images because the Holded API returns EUR-converted amounts, not the original face values. A USD invoice stored as EUR shows `412.27` in the API when the PDF says `$445.06`. The agent needs the PDF to get the real numbers.

### D20: PDF source — download from old document's attachment

**Choice**: `begin_recreate` downloads the PDF using `GET /documents/{docType}/{documentId}/pdf` (the existing `get_document_pdf` client method). This returns the main attached PDF as base64.

**Concern**: `get_document_pdf` might return Holded's generated PDF rather than the original uploaded file. However, in practice for purchase invoices, the "main" attachment set via `setMain: true` during `finish_invoice_upload` is the original supplier PDF — Holded doesn't regenerate PDFs for purchases.

**Fallback**: If the PDF endpoint returns empty or fails, `begin_recreate` returns an error. The agent cannot proceed without the PDF since it needs the images to extract correct amounts.

### D21: `finish_recreate` reuses `finish_invoice_upload` infrastructure

**Choice**: `finish_recreate` accepts the same parameters as `finish_invoice_upload` (minus `uuid` being from a recreate session, minus `send_email` which is purchase-only-irrelevant) and shares the same internal resolution pipeline:

- Contact resolution (NIF lookup → `contactId`)
- Line item resolution (tax key matching, expense account matching, decimal normalization)
- Exchange rate resolution (if `currency` is non-EUR, fetch `currencyChange` from CurrencyLayer)
- `NewDocument` construction
- Document creation via `POST /documents/{docType}`
- PDF attachment via `POST /documents/{docType}/{docId}/attach`
- Post-creation verification (read back document, compare totals)

The only additions to the pipeline are:
1. Retrieve `PendingRecreate` (instead of `PendingUpload`) from the session map
2. After verification succeeds: `DELETE /documents/{docType}/{old_document_id}`
3. Include `old_document_id` and `deleted` status in the response

**Code reuse approach**: Extract shared orchestration into helper functions that both `finish_invoice_upload` and `finish_recreate` call. Don't duplicate the 200+ lines of resolution/creation/verification logic.

### D22: Remove `currency` from `update_document`

**Choice**: Remove the `currency` field from `UpdateDocumentParams` and `UpdateDocument`. Update the tool description to direct agents to `begin_recreate`/`finish_recreate` for currency corrections.

**Updated tool description**:
> "Update an existing document's items, date, or notes. ONLY works on un-approved (draft) documents. Cannot change currency, exchange rate, or contact — use begin_recreate/finish_recreate to correct those fields on draft documents."

**Breaking change**: Agents that currently pass `currency` to `update_document` will get an "unknown parameter" error. This is intentional — the parameter never worked, so the error is more honest than the silent failure.

### D23: `delete_document` client method — internal only

**Choice**: Add `delete_document(doc_type: &str, document_id: &str) -> Result<DeleteResponse>` to `HoldedClient`. This calls `DELETE /api/invoicing/v1/documents/{docType}/{documentId}`.

**Not exposed as an MCP tool**. The method is used internally by `finish_recreate` only. Direct document deletion is too dangerous for agent use — it should only happen as part of the controlled recreate flow where a replacement is verified first.

```rust
pub struct DeleteResponse {
    pub status: i64,
    pub info: String,
    pub id: String,
}
```

### D24: Scope restriction — draft purchase documents only

**Choice**: Both `begin_recreate` and `finish_recreate` are restricted to:
- **Document types**: `purchase` and `purchaserefund` only
- **Document status**: draft (`status == 0`) only

**Rationale**:
- Approved documents have official accounting significance — deleting them creates gaps and audit issues
- Sales invoices have tax-compliant sequential numbering — recreation would create numbering gaps
- Purchase documents use the supplier's invoice number, not auto-generated numbers, so recreation doesn't create numbering gaps
- Drafts have no payments, no accounting entries, no downstream references

**Enforcement**: `begin_recreate` validates both constraints before downloading the PDF. Failing early avoids wasted API calls and gives the agent a clear error.

## Risks / Trade-offs

**[Temporary duplicate if delete fails]** → After creating the new document, if the DELETE call fails (network error, API error), both old and new documents exist. → Mitigation: The response includes `old_document_id` and `deleted: false` with a warning. The agent or user can manually delete the old one. The new document is correct and usable.

**[PDF download returns wrong content]** → `get_document_pdf` might return a Holded-generated PDF instead of the original uploaded file, or might return empty if no attachment exists. → Mitigation: `begin_recreate` validates the downloaded PDF has content and is a valid PDF (same magic-byte check as `begin_invoice_upload`). If invalid, return error with instructions to re-upload.

**[Agent provides wrong data on recreate]** → The agent re-extracts data from the PDF. If extraction is wrong, the recreated document has wrong data AND the correct old document is deleted. → Mitigation: `finish_recreate` includes the same post-creation verification as `finish_invoice_upload` (read back, compare totals). Delete only happens after verification passes. If verification fails, old document is preserved.

**[Exchange rate differs from original import date]** → When recreating, the exchange rate is fetched fresh for the invoice date. If CurrencyLayer returns a different rate than what was originally used (unlikely for historical rates, but possible), the stored EUR amounts will differ slightly. → Acceptable: the whole point is to fix the exchange rate. Historical rates from CurrencyLayer are stable.
