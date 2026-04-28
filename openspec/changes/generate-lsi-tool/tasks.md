## 1. Foundation: Module + Types + Dependencies

- [ ] 1.1 Add `rust_xlsxwriter` and `zip` dependencies to `Cargo.toml`
- [ ] 1.2 Create `src/lsi/mod.rs` with module declarations and `LsiError` enum (Api, Xlsx, Zip, Io, Data, ContactNotFound, TaxNotFound)
- [ ] 1.3 Create `src/lsi/types.rs` with `GenerateLsiParams`, `Quarter` enum, `ExpedidasRow`, `RecibidasRow`, `BienesInversionRow`, `ResolvedContact`, `TaxBreakdown`, `RetentionInfo`, `PdfJob`, `LsiData`, and supporting enums (`InvoiceType`, `OperationKey`, `Qualification`, `NifType`)
- [ ] 1.4 Add `pub mod lsi;` to `src/lib.rs`
- [ ] 1.5 Verify `cargo check` passes with empty module stubs

## 2. Classification Logic (pure functions)

- [ ] 2.1 Create `src/lsi/classify.rs` with `EU_COUNTRIES` constant and `is_spanish_nif()` function
- [ ] 2.2 Implement `classify_nif()` — returns (NifType, country_code, identification) based on NIF pattern and contact country
- [ ] 2.3 Implement sheet-aware `classify_operation_key(sheet, country_code, nif, has_zero_tax)` — EXPEDIDAS: ES→01, non-EU+0%→02, EU→01 (intra-community uses E5 exempt, NOT code 09); RECIBIDAS: ES→01, EU+NIF-IVA→09, else→01. Code 09 means "travel agency" in EXPEDIDAS but "intra-community" in RECIBIDAS.
- [ ] 2.4 Implement `classify_qualification()` for EXPEDIDAS only — maps operation key + tax rate to S1/S2/N1/N2/E1-E6. Note: Calificación and Operación Exenta columns do NOT exist in RECIBIDAS. For intra-community sales: return Operación Exenta = E5.
- [ ] 2.5 Implement `classify_invoice_type()` — maps Holded doc type string to InvoiceType enum
- [ ] 2.6 Implement `is_investment_good()` — checks if account_number leading digits are 21 or 22
- [ ] 2.7 Implement `parse_doc_number()` — splits docNumber into (serie, numero)
- [ ] 2.8 Implement `quarter_from_month()` and `sanitize_filename()` helpers
- [ ] 2.9 Write unit tests for all classify functions

## 3. Formatting Utilities

- [ ] 3.1 Implement `format_decimal_es()` in `src/lsi/xlsx.rs` — Decimal → Spanish string (`66325,12`)
- [ ] 3.2 Implement `format_date_es()` — unix timestamp → `dd/mm/yyyy` string using `IsoDate::from_timestamp()`
- [ ] 3.3 Write unit tests for formatting edge cases (zero, negative, large, dates at year boundaries)

## 4. Transform Pipeline

- [ ] 4.1 Create `src/lsi/transform.rs` with `TransformContext` struct and `ActivityInfo`
- [ ] 4.2 Implement `TransformContext::new()` — fetches taxes, expenses accounts, and all contacts from Holded in parallel
- [ ] 4.3 Implement `group_items_by_tax_rate()` — groups DocumentItems by IVA rate, sums bases, separates retention taxes
- [ ] 4.4 Implement `transform_expedida()` — converts a single issued document + resolved contact into Vec<ExpedidasRow>: one row per tax rate group, IRPF concepto=I01, ingreso_computable=row's base, retention on first row only, Total Factura per row = base+cuota_iva+cuota_recargo. Factura ID split into Serie (K) + Número (L). Calificación + Operación Exenta populated (EXPEDIDAS-only columns). Skip documents with null contact_id (add to skipped list).
- [ ] 4.5 Implement `transform_recibida()` — converts a single received document + resolved contact into Vec<RecibidasRow>: fecha_recepcion from doc date, bien_inversion from account prefix, concepto_gasto heuristic (600x→G01, 621x→G12, 623x→G13, default G01), gasto_deducible=row's base, cuota_deducible=cuota_soportado. Factura ID in SINGLE column K=(Serie-Número) — NOT split like EXPEDIDAS. No Calificación/Operación Exenta columns (RECIBIDAS doesn't have them). Items with no taxes → 0% IVA group.
- [ ] 4.6 Implement `build_lsi_data()` orchestrator — builds date range, fetches 4 doc types in parallel, transforms all, sorts by date, assigns Número Recepción sequentially, collects PdfJobs
- [ ] 4.7 Write unit tests for transform functions with known Holded document structures

## 5. XLSX Generation

- [ ] 5.1 Implement `write_expedidas_sheet()` — metadata in cells J1, I2-I5 (matching template positions), headers rows 7-8, data from row 9, all 36 columns (A-AJ). Book-type code in row 1 filename = `U`.
- [ ] 5.2 Implement `write_recibidas_sheet()` — metadata in cells J1, I2-I5, 42 columns (A-AP). Book-type code = `V`. Note: factura ID is single col K, no Calificación/Operación Exenta columns.
- [ ] 5.3 Implement `write_bienes_inversion_sheet()` — metadata in cells K1, K2-K5, 40 columns (A-AN). Book-type code = `W`. Only populate identification/fiscal columns (A-B, C-E, F, R, S-T, W-Y, Z, AA, AB); leave amortization (J-Q), prorrata (AC-AD, AE-AG), and baja (AH-AI) columns blank.
- [ ] 5.4 Implement `generate_xlsx()` — creates Workbook, calls sheet writers, returns bytes
- [ ] 5.5 Write test verifying generated XLSX has correct sheet names and metadata

## 6. PDF Download + Zip Packaging

- [ ] 6.1 Create `src/lsi/pdf_download.rs` with `create_folder_structure()` and `download_all_pdfs()`
- [ ] 6.2 Implement fail-soft download loop with progress logging and PdfDownloadReport
- [ ] 6.3 Create `src/lsi/package.rs` with `create_zip()` — walks directory tree, adds files with relative paths, deflate compression
- [ ] 6.4 Write test for zip round-trip (create temp files, zip, verify contents)

## 7. Tool + CLI Integration

- [ ] 7.1 Add `generate_lsi` tool registration in `src/server.rs` — `#[tool]` attribute, `generate_lsi_impl()` method that orchestrates build_lsi_data → generate_xlsx → download_pdfs → create_zip → cleanup → return JSON with zip_path
- [ ] 7.2 Add `GenerateLsi` variant to CLI Command enum in `src/cli.rs` and dispatch in `src/main.rs`
- [ ] 7.3 Update `tests/smoke.rs` — tool count 22→23, add `assert!(names.contains(&"generate_lsi"))`
- [ ] 7.4 Run full `cargo test` suite and fix any issues
