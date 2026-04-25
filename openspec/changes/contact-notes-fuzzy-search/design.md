## Context

The Holded MCP server (`src/server.rs`) processes purchase invoices via a two-phase workflow: `begin_invoice_upload` → `finish_invoice_upload`. A parallel `begin_recreate` → `finish_recreate` flow handles correcting immutable fields on existing drafts. Both flows accept contact fields (`contact_name`, `contact_nif`, `contact_address`, etc.) and internally call `resolve_or_create_contact_from_input()` (in `src/server.rs` ~line 2041) which searches by NIF then name, and auto-creates a contact if no match is found. This auto-creation uses exact string matching, causing duplicate contacts when names differ in casing, legal suffixes, or minor variations.

The `list_contacts` MCP tool (params: `src/tools/escape_hatch.rs:8`, implementation: `src/server.rs:1180`) currently supports only `limit`/`offset` pagination — no search/filter. The `find_or_create_supplier` tool (`src/server.rs:1089`) performs NIF/name search + creation but discards contact notes in its response.

Contact notes (`ContactNote` type in `src/holded/types.rs:226`) have `name`, `description`, and `color` fields. The Holded API returns these on `list_contacts` and `get_contact` responses but provides no server-side name/NIF filtering.

Four prompt files in `prompts/` guide LLM invoice processing but contain no contact-lookup-first step and reference `find_or_create_supplier` as the contact resolution mechanism.

## Goals / Non-Goals

**Goals:**
- Eliminate duplicate contact creation by removing implicit contact creation from `finish_invoice_upload` and `finish_recreate`
- Enable vendor-specific processing instructions via contact notes with `color: "warning"`
- Provide fuzzy name matching for contact search so near-matches (case, suffixes, typos) are found
- Make all 4 prompt workflows contact-lookup-first: the LLM must resolve the contact before creating the document

**Non-Goals:**
- Adding note creation/modification capability (Holded API lacks structured note creation with color control)
- Changing `create_contact` or `update_contact` MCP tools
- Modifying the Holded API interaction (all filtering is server-side in our Rust code)
- Changing document verification logic beyond noting contact-note-based discrepancies

## Decisions

### 1. Fuzzy matching algorithm: `strsim` with Jaro-Winkler primary, Sørensen-Dice fallback

**Choice:** Use `strsim = "0.11"` crate. Score with Jaro-Winkler first (prefix-weighted, ideal for company names where the distinctive part comes first). For ambiguous scores, fall back to Sørensen-Dice on bigrams (handles word reordering better).

**Alternatives considered:**
- `nucleo` (Helix editor team): Smith-Waterman with affine gaps — designed for fzf-style subsequence matching, not overall string similarity. Wrong tool for name matching.
- `fuzzy-matcher`: Archived January 2026, read-only. Not maintained.
- Embedding-based semantic matching: Overkill for business name matching. Adds ML dependency.

**Rationale:** Jaro-Winkler was designed by the US Census Bureau specifically for name matching. It gives bonus weight to shared prefixes, which is right for company names. `strsim` is pure Rust, zero dependencies, under the `rapidfuzz` organization, actively maintained.

### 2. NIF normalization before matching

**Choice:** Before computing NIF similarity, normalize both values:
1. Strip dashes (`-`), dots (`.`), and spaces
2. Strip leading two-letter country code prefix (e.g., "ES", "DE") if present
3. Convert to uppercase

**Rationale:** LLMs commonly misread or reformat NIFs from PDFs — adding dashes ("B-1234-5678"), including country prefixes ("ESB12345678"), or swapping a digit. Normalization catches the formatting issues; fuzzy matching (Levenshtein ≤ ~2 edits) catches the OCR/transcription errors. The LLM sees all matches with full contact data and can verify the right entity by cross-referencing name and address.

### 3. Name normalization before matching

**Choice:** Before computing similarity scores, normalize both the query and stored contact names:
1. `to_lowercase()`
2. Strip legal suffixes via regex: `(?i),?\s*(s\.?[al]\.?u?\.?|s\.?l\.?l?\.?|inc\.?|ltd\.?|corp\.?|llc\.?|gmbh|pbc)\s*$`
3. Collapse consecutive whitespace to single space
4. Trim leading/trailing whitespace

**Rationale:** Legal suffixes are the #1 source of false negatives. "Iberdrola Clientes" vs "IBERDROLA CLIENTES, S.A.U." should match — after normalization both become "iberdrola clientes".

### 4. Scoring and result format for `list_contacts`

**Choice:** When `name` filter is provided:
- Compute Jaro-Winkler score on normalized names
- Compute Sørensen-Dice score on normalized names
- Take the higher of the two scores
- Threshold: ≥ 0.85 to include
- Return top 3 matches, sorted by score descending
- Each result includes `matchScore` (0.0–1.0)

When `nif` filter is provided:
- Normalize query and stored NIF: strip dashes, dots, spaces, leading country prefix (e.g., "ES")
- Compute `strsim::normalized_levenshtein` on normalized values
- Threshold: ≥ 0.80 to include
- Return ALL matches above threshold with full contact data and `matchScore` — the LLM decides which is correct by cross-referencing name + NIF + address
- Normalized Levenshtein is used (not Jaro-Winkler) because NIFs are short structured identifiers, not natural language names

When both `nif` and `name` are provided:
- OR semantics — a contact matching either is included
- Deduplication by contact ID (if same contact matches both, use higher score)

When neither filter is provided:
- Current behavior preserved: paginated list of all contacts

### 5. `contactId`-only interface for document creation

**Choice:** Both `FinishInvoiceParams` and `FinishRecreateParams` replace all 7 `contact_*` fields with a single required `contact_id: String` field. The `DocumentCreationInput` struct gets the same treatment.

**Rationale:** This is the forcing function. If the LLM can't pass contact fields to `finish_invoice_upload`/`finish_recreate`, it MUST look up or create the contact first via `list_contacts` + `create_contact`. During that lookup, it will see the contact's notes. No bypass possible.

**`NewDocument` impact:** The `NewDocument` struct (in `src/holded/types.rs:676`) has optional `contact_code` and `contact_name` fields alongside the required `contact_id`. Currently populated from `input.contact_nif` and `input.contact_name`. After migration, both SHALL be set to `None` — they are `Option<String>` with `skip_serializing_if = "Option::is_none"`, so they simply won't be sent to the Holded API. The Holded API creates the document association using only `contactId`.

### 6. "Warning" color convention for processing notes

**Choice:** Contact notes with `color: "warning"` are vendor-specific invoice processing instructions. The LLM reads these after contact lookup and follows them during extraction and document creation. All other note colors are regular CRM notes — ignored during invoice processing.

**Rationale:** The user manages these notes in the Holded UI. The `"warning"` color is a valid Holded API color value. Using color rather than naming convention is simpler — no text parsing, just a field equality check.

### 7. Removal of `find_or_create_supplier`

**Choice:** Delete the tool entirely (implementation in `src/server.rs:1089`, params/result types in `src/tools/composite.rs:95-152`). The LLM workflow becomes: `list_contacts(nif=...)` → if no match: `list_contacts(name=...)` → if no match: `create_contact(...)`.

**Alternative considered:** Keep `find_or_create_supplier` but enhance it to return notes. Rejected because: (a) it still auto-creates contacts (the dupe source), (b) notes need to be available before extraction, not after, (c) the explicit 2-step workflow is more auditable.

## Risks / Trade-offs

**[Risk: Threshold too strict]** Jaro-Winkler ≥ 0.85 may miss valid matches for very short names or highly abbreviated names. → **Mitigation:** The Sørensen-Dice fallback catches some of these. The LLM can also do a second search with a different query. Threshold can be tuned later without API changes.

**[Risk: Performance with large contact lists]** Fuzzy matching iterates all cached contacts for each name search. → **Mitigation:** Contacts are cached server-side after first API call. Jaro-Winkler is O(n×m) per pair where n,m are string lengths (short for company names). Even 10,000 contacts would take <10ms. Not a real concern.

**[Risk: Breaking change for existing LLM sessions]** Removing contact fields from `finish_invoice_upload`/`finish_recreate` will break any LLM session using cached/old prompts. → **Mitigation:** All prompt files are updated in the same change. The MCP server returns clear error messages for unknown fields. The LLM will see the new tool schema on next connection.

**[Risk: Normalization strips meaningful parts]** Legal suffix regex might incorrectly strip text that isn't a suffix (e.g., a company named "SL Consulting"). → **Mitigation:** The regex is anchored to end-of-string with optional preceding comma/space. "SL Consulting" would not match because "SL" is not at the end. Edge cases are possible but rare for Spanish business names.

**[Trade-off: Extra tool calls]** The old flow was 1 call (`find_or_create_supplier`). The new flow is 1-3 calls (`list_contacts` → possibly `list_contacts` again → possibly `create_contact`). → **Accepted:** The extra calls are cheap (cached contacts), and the payoff — no more dupes, processing notes — is worth it. The LLM's latency per call is negligible compared to the cost of cleaning up duplicate contacts.

## Open Questions

None — all design decisions resolved during exploration.
