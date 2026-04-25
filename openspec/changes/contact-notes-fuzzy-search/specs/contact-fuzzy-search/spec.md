## ADDED Requirements

### Requirement: list_contacts supports NIF fuzzy-match filtering
The `list_contacts` MCP tool SHALL accept an optional `nif` parameter (MCP JSON: `nif`, Rust field: `nif` on `ListContactsParams` in `src/tools/escape_hatch.rs`). When provided, the tool SHALL fuzzy-match the query against all contacts' `nif` field (`ContactResponse.nif` in `src/holded/types.rs`, serialized from API's `code` field) using the following algorithm:
1. Normalize both query and stored NIF: strip dashes, dots, spaces, and leading country prefix (e.g., "ES" for Spain).
2. Compute `strsim::normalized_levenshtein` on normalized values (returns 1.0 for exact match, lower for edits).
3. Include contacts with score ≥ 0.80.
4. Return all matches above threshold with `matchScore` and full contact data, so the LLM can decide which is correct.

NIF matching uses normalized Levenshtein (good for short structured identifiers) rather than Jaro-Winkler (which is name-oriented).

#### Scenario: NIF filter exact match after normalization
- **WHEN** `list_contacts` is called with `nif: "B-1234-5678"`
- **AND** a contact exists with `nif: "B12345678"` (Rust field on `ContactResponse`)
- **THEN** both normalize to `"B12345678"`, the response SHALL include that contact with `matchScore: 1.0`

#### Scenario: NIF filter catches single-digit typo
- **WHEN** `list_contacts` is called with `nif: "B12345679"` (LLM misread last digit)
- **AND** a contact exists with `nif: "B12345678"`
- **THEN** the response SHALL include that contact with `matchScore` slightly below 1.0 (normalized Levenshtein distance of 1 on 9-char string ≈ 0.89)
- **AND** the full contact data (name, address, etc.) SHALL be visible so the LLM can verify it's the right entity

#### Scenario: NIF filter with country prefix stripped
- **WHEN** `list_contacts` is called with `nif: "ESB12345678"`
- **AND** a contact exists with `nif: "B12345678"`
- **THEN** normalization strips the "ES" prefix, the response SHALL include that contact with `matchScore: 1.0`

#### Scenario: NIF filter matches no contacts
- **WHEN** `list_contacts` is called with `nif: "X99999999"`
- **AND** no contact has a similar NIF (all scores < 0.80)
- **THEN** the response SHALL return an empty contacts array with `resultCount: 0`

### Requirement: NIF normalization strips formatting and country prefixes
The NIF normalization function SHALL:
1. Strip dashes (`-`), dots (`.`), and spaces from the value.
2. Strip a leading two-letter country code prefix if present (e.g., `"ES"`, `"DE"`, `"FR"`) — detected as two uppercase ASCII letters at the start followed by a digit or letter that begins the actual NIF.
3. Convert to uppercase for comparison.

#### Scenario: Dashes and dots stripped
- **WHEN** normalizing `"B-12.345.678"`
- **THEN** the result SHALL be `"B12345678"`

#### Scenario: Country prefix stripped
- **WHEN** normalizing `"ESB12345678"`
- **THEN** the result SHALL be `"B12345678"`

#### Scenario: No prefix to strip
- **WHEN** normalizing `"B12345678"`
- **THEN** the result SHALL be `"B12345678"` (unchanged)

#### Scenario: Non-EU format preserved
- **WHEN** normalizing `"86-1696045"` (US EIN format, e.g., Anthropic)
- **THEN** the result SHALL be `"861696045"` (dashes stripped, no country prefix detected)

### Requirement: list_contacts supports fuzzy name matching
The `list_contacts` MCP tool SHALL accept an optional `name` parameter (MCP JSON: `name`, Rust field: `name` on `ListContactsParams`). When provided, the tool SHALL fuzzy-match the query against all contacts' `name` field (`ContactResponse.name` in `src/holded/types.rs`, which is `Option<String>` — contacts with `name: None` SHALL be skipped) using the following algorithm:
1. Normalize both query and contact names: lowercase, strip legal suffixes (S.L., S.A.U., S.L.U., Inc., Ltd., Corp., LLC, GmbH, PBC — anchored at end of string), collapse whitespace, trim.
2. Compute `strsim::jaro_winkler` similarity on normalized strings.
3. Compute `strsim::sorensen_dice` similarity on normalized strings.
4. Take the maximum of the two scores as the contact's `matchScore`.
5. Include contacts with `matchScore ≥ 0.85`.
6. Sort by `matchScore` descending, return top 3.

The `strsim` crate (version 0.11) SHALL be used for Jaro-Winkler, Sørensen-Dice, and normalized Levenshtein computations.

#### Scenario: Fuzzy name matches with different casing
- **WHEN** `list_contacts` is called with `name: "acme corp"`
- **AND** a contact exists with `name: "ACME CORP"` (Rust field `ContactResponse.name`)
- **THEN** the response SHALL include that contact with `matchScore ≥ 0.85`

#### Scenario: Fuzzy name matches after legal suffix stripping
- **WHEN** `list_contacts` is called with `name: "Iberdrola Clientes"`
- **AND** a contact exists with `name: "IBERDROLA CLIENTES, S.A.U."`
- **THEN** the response SHALL include that contact with `matchScore ≥ 0.85`

#### Scenario: Fuzzy name matches with minor typos
- **WHEN** `list_contacts` is called with `name: "Iberdola Clientes"`
- **AND** a contact exists with `name: "Iberdrola Clientes"`
- **THEN** the response SHALL include that contact with `matchScore ≥ 0.85`

#### Scenario: Fuzzy name returns top 3 sorted by score
- **WHEN** `list_contacts` is called with `name: "Tech"`
- **AND** 4+ contacts score ≥ 0.85
- **THEN** the response SHALL include exactly the top 3 contacts sorted by `matchScore` descending

#### Scenario: Fuzzy name below threshold
- **WHEN** `list_contacts` is called with `name: "Completely Different Name"`
- **AND** no contact name has `matchScore ≥ 0.85` after normalization
- **THEN** the response SHALL return an empty contacts array with `resultCount: 0`

### Requirement: NIF and name filters use OR semantics
When both `nif` and `name` parameters are provided to `list_contacts`, the tool SHALL include contacts matching EITHER criterion (OR semantics). If a contact matches both (same contact found by NIF and by fuzzy name), it SHALL appear only once with the higher `matchScore`. The combined results SHALL still be sorted by score descending and capped at top 3.

#### Scenario: Both filters provided, different contacts match
- **WHEN** `list_contacts` is called with `nif: "B11111111"` and `name: "Acme"`
- **AND** contact A has `nif: "B11111111"` and `name: "Supplier X"`
- **AND** contact B has `nif: "B99999999"` and `name: "Acme Corp"`
- **THEN** the response SHALL include both contact A (NIF matchScore) and contact B (name matchScore)

#### Scenario: Both filters match same contact
- **WHEN** `list_contacts` is called with `nif: "B12345678"` and `name: "Acme"`
- **AND** contact A has `nif: "B12345678"` and `name: "Acme Corp"`
- **THEN** the response SHALL include contact A exactly once with the higher of the two match scores

### Requirement: Filters do not affect unfiltered pagination
When neither `nif` nor `name` is provided, `list_contacts` SHALL behave exactly as before: return all contacts with `limit`/`offset` pagination, no `matchScore` field, no filtering.

#### Scenario: No filters, paginated list
- **WHEN** `list_contacts` is called with only `limit: 5` and `offset: 0`
- **THEN** the response SHALL return the first 5 contacts in the same order as the current implementation
- **AND** no `matchScore` field SHALL be present on the contacts

### Requirement: Name normalization strips legal suffixes
The name normalization function SHALL strip the following legal suffixes from the end of strings (case-insensitive, with optional preceding comma and/or whitespace): S.L., S.A., S.A.U., S.L.U., S.L.L., Inc., Ltd., Corp., LLC, GmbH, PBC. Periods within suffixes are optional (e.g., "SL" and "S.L." both match). The regex SHALL be anchored to end-of-string to avoid stripping text that appears mid-name.

#### Scenario: Spanish suffix stripped
- **WHEN** normalizing "IBERDROLA CLIENTES, S.A.U."
- **THEN** the result SHALL be "iberdrola clientes"

#### Scenario: Suffix without periods stripped
- **WHEN** normalizing "Acme SAU"
- **THEN** the result SHALL be "acme"

#### Scenario: Mid-name text not stripped
- **WHEN** normalizing "SL Consulting Group"
- **THEN** the result SHALL be "sl consulting group" (the "SL" is not at end-of-string, so not stripped)

### Requirement: matchScore field included only for filtered results
Each contact in the response SHALL include a `matchScore` field (floating-point 0.0–1.0) when the result was produced by a `nif` or `name` filter. The field SHALL NOT be present when no filter was applied (plain pagination).

#### Scenario: Filtered result has matchScore
- **WHEN** `list_contacts` is called with `name: "Acme"`
- **AND** a contact matches
- **THEN** each matching contact object SHALL include `"matchScore": <float>`

#### Scenario: Unfiltered result has no matchScore
- **WHEN** `list_contacts` is called with no `nif` or `name`
- **THEN** contact objects SHALL NOT include a `matchScore` field

## REMOVED Requirements

### Requirement: find_or_create_supplier tool
**Reason**: Replaced by explicit `list_contacts(nif=..., name=...)` + `create_contact(...)` workflow. The auto-creation behavior caused duplicate contacts. The tool implementation is in `src/server.rs` (~line 1089), with `FindOrCreateSupplierParams` and `FindOrCreateSupplierResult` types in `src/tools/composite.rs` (~lines 95-152). All must be deleted, along with tool registration in `src/server.rs` (~lines 243, 280).
**Migration**: Use `list_contacts` with `nif` and/or `name` params to search. If no match found, use `create_contact` to create a new contact. Both tools already exist. Tests in `tests/smoke.rs` (tool list assertion) and `tests/integration.rs` (~4 dedicated `find_or_create_supplier` tests plus ~20 integration tests using old `contact_name` on `FinishInvoiceParams`) must be updated.
