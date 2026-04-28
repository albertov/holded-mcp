## Why

Spanish tax law requires all taxpayers to maintain "Libros Registro" (accounting books) for IVA and IRPF. The AEAT provides an official XLSX template (LSI format) for non-SII taxpayers to submit these books and import them into Pre303 (quarterly VAT) and Renta Web (IRPF). Today, generating these books from Holded is a tedious manual process — extracting documents, classifying operations, formatting numbers, downloading PDFs. This tool automates the entire workflow for a full fiscal year.

## What Changes

- **New MCP tool `generate_lsi`**: Fetches all invoices and purchases for a fiscal year from Holded, transforms them into AEAT-compliant LSI format, generates an XLSX workbook with 3 sheets (EXPEDIDAS_INGRESOS, RECIBIDAS_GASTOS, BIENES-INVERSIÓN), downloads all document PDFs organized into quarterly folders, and packages everything into a zip file. Returns the `/tmp` path to the zip.
- **New CLI command `generate-lsi`**: Same functionality accessible from the command line.
- **New `src/lsi/` module tree**: 7 new Rust source files for types, classification, transformation, XLSX generation, PDF download, and zip packaging.
- **New dependencies**: `rust_xlsxwriter` for XLSX generation, `zip` for packaging.

## Capabilities

### New Capabilities
- `lsi-generation`: End-to-end generation of AEAT LSI accounting books from Holded data — data fetching, Holded→AEAT transformation (tax classification, operation codes, NIF handling, multi-tax-rate row splitting), XLSX generation, PDF download into quarterly folders, and zip packaging.

### Modified Capabilities
<!-- No existing spec-level behavior changes -->

## Impact

- **New files**: `src/lsi/{mod,types,classify,transform,xlsx,pdf_download,package}.rs` (7 files)
- **Modified files**: `Cargo.toml` (deps), `src/lib.rs` (module), `src/server.rs` (tool registration), `src/cli.rs` + `src/main.rs` (CLI command), `tests/smoke.rs` (22→23 tools)
- **Dependencies**: `rust_xlsxwriter ^0.85`, `zip ^2` (deflate only)
- **APIs used**: Holded invoicing API (documents, contacts, taxes, expenses accounts, PDF download) + existing rate-limited client
- **Runtime**: Long-running operation (5-15 min for a full year with 200+ documents due to rate-limited PDF downloads)
