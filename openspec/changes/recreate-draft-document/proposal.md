## Why

Draft purchase documents uploaded before the exchange rate feature (commits 1c1d7c2–0fb4723) have wrong currency metadata — they defaulted to `currency: "eur"` with `currencyChange: "1"` regardless of the invoice's actual currency. The Holded API makes `currency` and `currencyChange` immutable after document creation: the PUT endpoint silently ignores these fields (returns `updated: true` but does not persist changes). The current `update_document` MCP tool exposes a `currency` parameter that silently fails, misleading agents into believing they corrected the currency when nothing changed.

The only viable path is to delete the incorrect document and recreate it with the correct currency and exchange rate — which requires API capabilities (delete) and MCP tools (two-phase recreate) that don't exist yet.

## What Changes

- **New**: Two-phase draft document recreation flow (`begin_recreate` + `finish_recreate`) — analogous to `begin_invoice_upload` / `finish_invoice_upload`. The begin phase returns the document's attached PDF as rendered PNG pages plus existing metadata; the agent re-extracts data from the images (since Holded returns EUR-converted amounts, not original face values); the finish phase deletes the old document and creates a new one with correct currency, exchange rate, and agent-provided data.
- **New**: `delete_document` method on the Holded API client — `DELETE /documents/{docType}/{documentId}`. Used internally by `finish_recreate`, not exposed as a standalone MCP tool.
- **BREAKING**: Remove `currency` parameter from `update_document` MCP tool — it is silently ignored by the Holded API. Removing it prevents agents from being misled. The tool description will direct agents to `begin_recreate`/`finish_recreate` for currency corrections.

## Capabilities

### New Capabilities
- `draft-document-recreate`: Two-phase MCP tool pair for correcting any field on draft purchase documents by deleting and recreating them. Covers `begin_recreate` (PDF rendering + metadata retrieval) and `finish_recreate` (delete old + create new + re-attach PDF). Scoped to draft (status 0) purchase-side documents only.

### Modified Capabilities
- `holded-api-client`: Add `delete_document` method — `DELETE /api/invoicing/v1/documents/{docType}/{documentId}`

## Impact

- `src/server.rs` — new MCP tool registrations for `begin_recreate` and `finish_recreate`; update `update_document` tool description and remove `currency` parameter
- `src/tools/composite.rs` — new `BeginRecreateParams`, `FinishRecreateParams` structs; remove `currency` from `UpdateDocumentParams`
- `src/holded/client.rs` — new `delete_document` method
- `src/holded/types.rs` — remove `currency` from `UpdateDocument` struct; add any new types for recreate response
- Reuses existing infrastructure: `PendingUpload` session map (or parallel `PendingRecreate` map), PDF-to-PNG rendering, exchange rate client, contact/tax/account resolution from `finish_invoice_upload`
