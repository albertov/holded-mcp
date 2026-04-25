## Why

Invoice processing currently auto-creates contacts inside `finish_invoice_upload` and `finish_recreate` via `resolve_or_create_contact_from_input()`. This causes painful duplicate contacts when name/NIF matching fails (different casing, legal suffix variations, typos). Additionally, users have no way to leave vendor-specific processing instructions that the LLM can read before extracting invoice data — so every invoice is processed from scratch with no institutional memory.

## What Changes

- **BREAKING**: `finish_invoice_upload` removes all contact fields from `FinishInvoiceParams` (`contact_name`, `contact_nif`, `contact_address`, `contact_city`, `contact_postal_code`, `contact_province`, `contact_country` — serialized as camelCase in MCP JSON: `contactName`, `contactNif`, etc.), replaced by a single required `contact_id` field (`contactId` in MCP JSON). The LLM must resolve or create the contact before calling this tool.
- **BREAKING**: `finish_recreate` (`FinishRecreateParams`) — same contact field removal, same `contact_id` replacement.
- **BREAKING**: Remove `find_or_create_supplier` MCP tool entirely, along with its params type `FindOrCreateSupplierParams` and result type `FindOrCreateSupplierResult` (both in `src/tools/composite.rs`). Contact resolution is now explicit: `list_contacts` → `create_contact`.
- Delete internal `resolve_or_create_contact_from_input()` function (in `src/server.rs`) and `contact_created` field from `DocumentCreationResult` (in `src/tools/composite.rs`).
- Enhance `list_contacts` MCP tool (params in `src/tools/escape_hatch.rs`, implementation in `src/server.rs`) with optional `nif` and `name` filter parameters (OR'd when both present). NIF matching: normalize (strip dashes/dots/spaces/country prefix), then fuzzy-match via `strsim::normalized_levenshtein` (≥0.80 threshold) — shows all matches with full contact data so LLM can decide. Name matching: normalize (lowercase, strip legal suffixes like S.L./S.A.U./Inc./Ltd., collapse whitespace), then fuzzy-match via Jaro-Winkler with Sørensen-Dice fallback (≥0.85 threshold), return top 3. All matches include a `matchScore` field (0.0–1.0). Note color convention: `ContactNote.color` (in `src/holded/types.rs`) value `"warning"` identifies processing instruction notes — this is a valid Holded API color value.
- Add `strsim` crate dependency for fuzzy string matching algorithms.
- Add name normalization module for legal suffix stripping and text cleanup.
- Update all 4 prompt files (`instructions.md`, `process-invoice.md`, `invoice-loop.md`, `review-loop.md`) to:
  - Make contact lookup mandatory before any invoice processing
  - Read `"warning"` colored contact notes as processing instructions
  - Replace `find_or_create_supplier` workflow with `list_contacts` + `create_contact`
  - Use `contactId` in `finish_invoice_upload`/`finish_recreate` calls
  - Flag mismatches between warning-note instructions and document data (review loop)
  - Suggest users add warning notes in Holded UI for new vendors

## Capabilities

### New Capabilities
- `contact-fuzzy-search`: Server-side fuzzy name matching and NIF filtering for the `list_contacts` MCP tool, including name normalization (legal suffix stripping) and similarity scoring via Jaro-Winkler/Sørensen-Dice.
- `contact-notes-processing`: Prompt-level convention where contact notes with `color: "warning"` contain vendor-specific invoice processing instructions. All processing and review workflows read these notes before/during document handling.

### Modified Capabilities
<!-- No existing specs to modify — this is a greenfield OpenSpec project -->

## Impact

- **MCP tool API (breaking)**: `finish_invoice_upload`, `finish_recreate` parameter signatures change. `find_or_create_supplier` removed. `list_contacts` gains new optional params.
- **Internal server code**: `resolve_or_create_contact_from_input()` deleted from `src/server.rs`. `DocumentCreationInput` and `DocumentCreationResult` structs simplified in `src/tools/composite.rs`. `create_verify_attach_document` pipeline in `src/server.rs` updated to use provided `contact_id` directly.
- **Tests**: `tests/smoke.rs` asserts `find_or_create_supplier` exists in tool list — must be updated. `tests/integration.rs` has tests calling `find_or_create_supplier` — must be updated or replaced.
- **Dependencies**: New `strsim = "0.11"` crate.
- **Prompts**: All 4 prompt files in `prompts/` rewritten to reflect new workflow.
- **Downstream LLM behavior**: Any LLM session using these prompts will follow the new contact-first workflow. Old sessions with cached prompts will break on `finish_invoice_upload` (missing `contactId`, extra `contact_*` fields rejected).
