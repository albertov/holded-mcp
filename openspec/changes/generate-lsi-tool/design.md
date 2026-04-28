## Context

The Holded MCP server is a Rust application (RMCP framework) that exposes 22 tools for interacting with the Holded invoicing API. It runs in dual mode: MCP server (for AI assistants) and CLI (for direct use). The codebase uses `HoldedClient` for all API communication with built-in rate limiting, retry logic, and caching.

AEAT's LSI format is an XLSX template with strict formatting rules: Spanish decimal notation (comma separator, 2dp, no thousands), `dd/mm/yyyy` dates, specific sheet names, and precise column layouts. The template (LSI.xlsx) defines 3 sheets covering issued invoices + income, received invoices + expenses, and investment goods.

The Holded API provides document listing with date range filtering, contact details with NIF, tax definitions with rate/group/scope, expenses accounts with PGC numbers, and PDF download (base64-encoded). All the data needed for LSI generation is available through existing API endpoints.

## Goals / Non-Goals

**Goals:**
- Generate a complete, AEAT-importable LSI XLSX for a full fiscal year from Holded data
- Download all document PDFs organized into quarterly folders by type (expedidas/recibidas)
- Package everything into a single zip file returned at a `/tmp` path
- Support persona física (type T, unified IVA+IRPF)
- Auto-detect operation classifications (general, export, intra-community)
- Detect investment goods from PGC accounting account prefixes (21x/22x)

**Non-Goals:**
- SII (Suministro Inmediato de Información) XML generation — different system, different format
- Persona jurídica (SL/SA) support — no IRPF columns needed, different book type
- Criterio de caja (cash basis) special handling — rare, can be added later
- Intra-community operations book (4th book) — only required for specific taxpayers
- AEAT submission — only generation, not electronic filing
- Streaming progress updates to MCP client — tracing logs only

## Decisions

### 1. New `src/lsi/` module tree (not inline in server.rs)

**Decision**: Create 7 new files under `src/lsi/` rather than adding to server.rs.

**Rationale**: server.rs is already 2500+ lines. The LSI logic is ~1500 lines of domain-specific transformation code that benefits from isolation. The module tree separates concerns: types, classification (pure logic), transformation (API + logic), XLSX generation, PDF download, and packaging.

**Alternative**: Inline in server.rs with helper functions. Rejected — would make server.rs unmaintainable and the logic untestable in isolation.

### 2. Write all XLSX values as strings

**Decision**: Write every cell value as a string using `sheet.write_string()`, never as Excel numbers or dates.

**Rationale**: AEAT requires exact formatting: `66325,12` (comma), not `66325.12` (period). Excel auto-formats number cells based on locale. Writing strings guarantees byte-exact output regardless of the system locale or Excel version used to open the file.

**Alternative**: Use Excel number formatting with custom format strings. Rejected — fragile across locales and harder to verify correctness.

### 3. Sequential PDF downloads (not parallel)

**Decision**: Download PDFs one at a time in a loop.

**Rationale**: The HoldedClient rate limiter (default 5 req/sec) serializes requests anyway. Parallel downloads with a semaphore adds complexity for no throughput gain. The rate limiter's token bucket handles the pacing; we just need to iterate.

**Alternative**: Parallel with tokio::Semaphore. Rejected — complexity with no benefit given rate limiter design.

### 4. `rust_xlsxwriter` for XLSX (not template cloning)

**Decision**: Generate XLSX from scratch using `rust_xlsxwriter`, matching the template layout programmatically.

**Rationale**: The LSI.xlsx template contains merged cells, formulas, and validation text in the instruction area. These are reference material, not part of the submitted file. Creating from scratch produces a clean file with just headers + data. `rust_xlsxwriter` is the most capable pure-Rust XLSX library, actively maintained.

**Alternative**: Clone template with Python/openpyxl. Rejected — adds Python runtime dependency to a Rust binary.

### 5. Fail-soft on individual PDF downloads

**Decision**: If a single PDF download fails, log the error and continue. Report failures in the final output.

**Rationale**: A single 404 or timeout shouldn't abort a 15-minute operation that has already generated the XLSX. The caller (LLM or human) can retry individual failures.

**Alternative**: Fail-hard on any error. Rejected — too fragile for a batch operation with hundreds of API calls.

### 6. IRPF concepto mapping heuristic

**Decision**: Map IRPF concepto de ingreso/gasto from the document context: I01 (ingresos de explotación) for income, and map expenses accounts to G-codes where possible (G01=compras, G12=arrendamientos, G19=servicios profesionales), defaulting to G01.

**Rationale**: Holded doesn't have an explicit AEAT concepto field. The expenses account name and PGC number provide the best signal. A simple mapping covers 80%+ of cases. Edge cases default safely to the most common concepto.

**Alternative**: Require the caller to provide a per-document concepto override. Rejected for v1 — too burdensome. Can be added as optional parameter later.

## Risks / Trade-offs

- **[Incomplete operation classification]** Auto-detection handles general/export/intra-community but misses special regimes (travel agencies, used goods, gold investment). → Mitigation: Default to `01` (general), which is correct for the vast majority of small business operations. The output includes Holded doc IDs as `Referencia Externa` for manual review. IMPORTANT: Operation codes are **sheet-specific** — code `09` means "travel agency" in EXPEDIDAS but "intra-community acquisitions" in RECIBIDAS. Intra-community sales in EXPEDIDAS use code `01` + Operación Exenta `E5` instead.

- **[BIENES-INVERSIÓN data limitations]** Holded does not provide amortization schedules, prorrata, or regularization data. → Mitigation: Populate only identification/fiscal columns (factura reference, NIF, base imponible, tipo IVA, tipo de bien). Leave amortization (cols J-Q), prorrata (AC-AD, AE-AG), and baja (AH-AI) columns blank. This still provides value by identifying which invoices are investment goods.

- **[Holded API rate limits during PDF download]** 200+ PDFs at rate-limited speed = 40+ seconds minimum. → Mitigation: Use existing rate limiter and retry logic. Progress logged via tracing. Fail-soft on individual failures.

- **[Fecha Recepción approximation]** Holded doesn't store when a purchase invoice was received/registered — only the invoice date. Using invoice date as reception date. → Mitigation: This is a common simplification. The date determines the first deduction period; if the user needs to adjust specific invoices, they can edit the XLSX before submission.

- **[Concepto de Gasto mapping imprecision]** The heuristic mapping from expenses accounts to G-codes won't be perfect for all categories. → Mitigation: Covers common cases (purchases, rent, professional services). Defaults to G01. User can review and adjust.

- **[4 MB XLSX limit]** AEAT caps LSI files at 4 MB. → Mitigation: For a typical year with 500 rows of text data (no images, no formulas), the XLSX will be well under 1 MB. Only a risk for extremely high-volume businesses who should be on SII anyway.
