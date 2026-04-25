## 1. Dependencies and New Module

- [x] 1.1 Add `strsim = "0.11"` to `Cargo.toml` dependencies
- [x] 1.2 Create `src/normalize.rs` module with two public functions: `normalize_name(s: &str) -> String` (lowercase, strip legal suffixes via regex anchored at end-of-string, collapse whitespace, trim) and `normalize_nif(s: &str) -> String` (strip dashes/dots/spaces, strip leading 2-letter country prefix, uppercase). Add `mod normalize;` to `src/main.rs` or `src/lib.rs`.
- [x] 1.3 Write unit tests for `normalize_name`: "IBERDROLA CLIENTES, S.A.U." → "iberdrola clientes", "Acme SAU" → "acme", "SL Consulting Group" → "sl consulting group", "Acme, S.L.U." → "acme"
- [x] 1.4 Write unit tests for `normalize_nif`: "B-12.345.678" → "B12345678", "ESB12345678" → "B12345678", "86-1696045" → "861696045", "B12345678" → "B12345678"

## 2. Enhance list_contacts with NIF and Name Filters

- [x] 2.1 Add optional `nif: Option<String>` and `name: Option<String>` fields to `ListContactsParams` in `src/tools/escape_hatch.rs`
- [x] 2.2 Update `list_contacts` implementation in `src/server.rs` (~line 1180): when `nif` is provided, normalize both query and each `ContactResponse.nif` field, compute `strsim::normalized_levenshtein`, include contacts with score ≥ 0.80. When `name` is provided, normalize both query and each `ContactResponse.name` field (skip contacts where `name` is `None`), compute max of `strsim::jaro_winkler` and `strsim::sorensen_dice`, include contacts with score ≥ 0.85, cap at top 3. When both provided, OR the results, deduplicate by contact ID keeping higher score. When neither provided, preserve current pagination behavior.
- [x] 2.3 Add `matchScore` field to each contact in the filtered response JSON. Do NOT include `matchScore` when no filters are applied (unfiltered pagination mode).
- [x] 2.4 Write integration tests for NIF filtering: exact match after normalization (score 1.0), single-digit typo caught (score ~0.89), country prefix stripped, no match returns empty array
- [x] 2.5 Write integration tests for name filtering: case-insensitive match, legal suffix stripped match, typo match, top-3 cap, below-threshold returns empty
- [x] 2.6 Write integration tests for OR semantics: both filters match different contacts (both returned), both match same contact (deduplicated with higher score)

## 3. Remove find_or_create_supplier

- [x] 3.1 Delete `FindOrCreateSupplierParams` and `FindOrCreateSupplierResult` structs from `src/tools/composite.rs` (~lines 95-152)
- [x] 3.2 Delete `find_or_create_supplier` tool method and `find_or_create_supplier_impl` from `src/server.rs` (~lines 1089-1170). Remove tool registration from `src/server.rs` (~lines 243, 280).
- [x] 3.3 Update `tests/smoke.rs`: remove `find_or_create_supplier` from tool list assertion
- [x] 3.4 Update `tests/integration.rs`: remove or replace the ~4 dedicated `find_or_create_supplier` tests (`test_find_or_create_supplier_existing`, `_new`, `_returns_input_params_for_new`, `_name_fallback`)

## 4. Strip Contact Fields from finish_invoice_upload

- [x] 4.1 In `FinishInvoiceParams` (`src/tools/composite.rs` ~line 26): remove `contact_name: String`, `contact_nif: Option<String>`, `contact_address: Option<String>`, `contact_city: Option<String>`, `contact_postal_code: Option<String>`, `contact_province: Option<String>`, `contact_country: Option<String>`. Add `contact_id: String` field.
- [x] 4.2 In `DocumentCreationInput` (`src/tools/composite.rs` ~line 198): replace the same 7 contact fields with `contact_id: String`.
- [x] 4.3 Update `finish_invoice_upload_impl` in `src/server.rs` (~line 472): construct `DocumentCreationInput` with `contact_id: params.contact_id.clone()` instead of the 7 contact fields.
- [x] 4.4 Remove `contact_created: bool` from `DocumentCreationResult` (`src/tools/composite.rs` ~line 225) and `FinishInvoiceResult` (~line 81). Update JSON response construction in `finish_invoice_upload_impl` (~line 521) to not include `contact_created`.

## 5. Strip Contact Fields from finish_recreate

- [x] 5.1 In `FinishRecreateParams` (`src/tools/composite.rs` ~line 158): remove the same 7 contact fields (`contact_name`, `contact_nif`, `contact_address`, `contact_city`, `contact_postal_code`, `contact_province`, `contact_country`). Add `contact_id: String` field.
- [x] 5.2 Update `finish_recreate_impl` in `src/server.rs` (~line 737): construct `DocumentCreationInput` with `contact_id: params.contact_id.clone()` instead of the 7 contact fields.
- [x] 5.3 Update JSON response construction in `finish_recreate_impl` (~line 810) to not include `contact_created`.

## 6. Update create_verify_attach_document Pipeline

- [x] 6.1 Delete `resolve_or_create_contact_from_input()` function from `src/server.rs` (~line 2041)
- [x] 6.2 Update `create_verify_attach_document()` in `src/server.rs` (~line 830): replace the `resolve_or_create_contact` call (~line 849) with direct use of `input.contact_id`. Set `NewDocument.contact_code` to `None` and `NewDocument.contact_name` to `None` (both are `Option<String>` with `skip_serializing_if` in `src/holded/types.rs:679-682`).
- [x] 6.3 Update `tests/integration.rs`: change all `finish_invoice_upload` test calls (~20 call sites) to use `contactId` instead of `contactName`/`contactNif`/etc. fields. Each test must resolve or hard-code a valid contact ID.

## 7. Update Prompts

- [x] 7.1 Update `prompts/instructions.md`: add critical rule about mandatory contact lookup before processing. Define `"warning"` color note convention. Remove all `find_or_create_supplier` references. Update rule 7 to describe `list_contacts(nif=..., name=...)` + `create_contact(...)` workflow.
- [x] 7.2 Update `prompts/process-invoice.md`: insert "Contact Lookup" section between Phase 1 (Upload/Analyze) and extraction. After quick-scanning issuer name/NIF, call `list_contacts`. If found, read `"warning"` notes for processing instructions. Replace `find_or_create_supplier` in "Classify and Match" section with `list_contacts` + `create_contact`. Update `finish_invoice_upload` example to show `contactId` field only (no `contactName`/`contactNif`/etc.). Add teach-loop suggestion for new vendors. Update edge cases section.
- [x] 7.3 Update `prompts/invoice-loop.md`: same changes as `process-invoice.md` — insert contact lookup, replace `find_or_create_supplier`, update `finish_invoice_upload` example, add teach-loop.
- [x] 7.4 Update `prompts/review-loop.md`: in Step 3 (Verify Contact Data, ~lines 60-75), add check for `"warning"` colored notes. Flag mismatches between warning-note instructions and document data as discrepancies. Remove any `find_or_create_supplier` references.

## 8. Verify

- [x] 8.1 Run `cargo build` — confirm no compilation errors
- [x] 8.2 Run `cargo test` — confirm all tests pass
- [x] 8.3 Grep all source files for `find_or_create_supplier` — confirm zero occurrences outside of git history
- [x] 8.4 Grep all prompt files for `find_or_create_supplier` — confirm zero occurrences
- [x] 8.5 Grep prompt files for `contactName` / `contactNif` / `contactAddress` — confirm zero occurrences in `finish_invoice_upload` / `finish_recreate` examples (old field names should not appear in tool call examples)
