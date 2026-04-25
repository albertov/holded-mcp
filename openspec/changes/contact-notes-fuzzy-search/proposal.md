## Why

Invoice processing currently auto-creates contacts inside `finish_invoice_upload` and `finish_recreate` via `resolve_or_create_contact_from_input()`. This causes painful duplicate contacts when name/NIF matching fails (different casing, legal suffix variations, typos). Additionally, users have no way to leave vendor-specific processing instructions that the LLM can read before extracting invoice data — so every invoice is processed from scratch with no institutional memory.

## What Changes

- **BREAKING**: `finish_invoice_upload` removes all `contact_*` fields (`contactName`, `contactNif`, `contactAddress`, `contactCity`, `contactPostalCode`, `contactProvince`, `contactCountry`), replaced by a single required `contactId` field. The LLM must resolve or create the contact before calling this tool.
- **BREAKING**: `finish_recreate` — same contact field removal, same `contactId` replacement.
- **BREAKING**: Remove `find_or_create_supplier` MCP tool entirely. Contact resolution is now explicit: `list_contacts` → `create_contact`.
- Delete internal `resolve_or_create_contact_from_input()` function and `contact_created` from `DocumentCreationResult`.
- Enhance `list_contacts` MCP tool with optional `nif` (exact match) and `name` (fuzzy match) filter parameters. Fuzzy matching uses Jaro-Winkler (≥0.85 threshold) with Sørensen-Dice fallback, after normalizing names (lowercase, strip legal suffixes like S.L./S.A.U./Inc./Ltd., collapse whitespace). Returns top 3 matches sorted by score, each with a `matchScore` field (0.0–1.0).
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
- **Internal server code**: `resolve_or_create_contact_from_input()` deleted. `DocumentCreationInput` and `DocumentCreationResult` structs simplified. `create_verify_attach_document` pipeline updated.
- **Dependencies**: New `strsim = "0.11"` crate.
- **Prompts**: All 4 prompt files in `prompts/` rewritten to reflect new workflow.
- **Downstream LLM behavior**: Any LLM session using these prompts will follow the new contact-first workflow. Old sessions with cached prompts will break on `finish_invoice_upload` (missing `contactId`, extra `contact_*` fields rejected).
