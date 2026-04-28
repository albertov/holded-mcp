## ADDED Requirements

### Requirement: MCP tool generates LSI zip for a fiscal year
The system SHALL expose an MCP tool named `generate_lsi` that accepts fiscal year, NIF, name, IAE activity parameters, fetches all relevant documents from Holded, and returns a JSON object containing the path to a generated zip file under `/tmp`.

#### Scenario: Successful generation for a fiscal year
- **WHEN** the tool is called with `{ fiscalYear: 2025, nif: "12345678Z", name: "García López, Juan", activityCode: "A", activityType: "05", activityIae: "8431" }`
- **THEN** the tool SHALL return JSON containing `zip_path` pointing to a file under `/tmp`, along with `expedidas_count`, `recibidas_count`, `bienes_inversion_count`, `pdfs_downloaded`, and `pdfs_failed` summary fields

#### Scenario: Tool registered in MCP server
- **WHEN** the MCP server lists available tools
- **THEN** `generate_lsi` SHALL appear in the tool list with a description

### Requirement: CLI command mirrors MCP tool
The system SHALL expose a CLI subcommand `generate-lsi` that accepts the same parameters as the MCP tool and prints the same JSON output to stdout.

#### Scenario: CLI invocation
- **WHEN** the user runs `cargo run -- generate-lsi --params '{"fiscalYear":2025,...}'`
- **THEN** the output SHALL be a JSON object with `zip_path` and summary fields, identical to the MCP tool response

### Requirement: XLSX workbook has three correctly-named sheets
The generated XLSX workbook SHALL contain exactly three sheets named `EXPEDIDAS_INGRESOS`, `RECIBIDAS_GASTOS`, and `BIENES-INVERSIÓN`.

#### Scenario: Sheet names match AEAT template
- **WHEN** the generated XLSX is opened
- **THEN** it SHALL contain sheets named exactly `EXPEDIDAS_INGRESOS`, `RECIBIDAS_GASTOS`, and `BIENES-INVERSIÓN` in that order

### Requirement: XLSX metadata rows match AEAT template
Each sheet SHALL have metadata in rows 1-5: title in row 1, "Ejercicio: {year}" in row 2, "NIF: {nif}" in row 3, book type descriptor in row 4, "NOMBRE O RAZÓN SOCIAL: {name}" in row 5. Column headers SHALL appear in rows 7-8. Data SHALL start from row 9.

#### Scenario: Metadata rows for EXPEDIDAS sheet
- **WHEN** the EXPEDIDAS_INGRESOS sheet is inspected
- **THEN** row 1 SHALL contain the title matching `LIBRO REGISTRO FACTURAS EXPEDIDAS Y LIBRO REGISTRO DE VENTAS E INGRESOS (Nombre del fichero: {year}{nif}T@{name})`
- **AND** row 2 SHALL contain `Ejercicio: {year}`
- **AND** row 3 SHALL contain `NIF: {nif}`

### Requirement: EXPEDIDAS sheet populated from issued invoices and credit notes
The EXPEDIDAS_INGRESOS sheet SHALL contain one row per tax-rate group per document, sourced from Holded document types `invoice` and `creditnote` within the fiscal year date range.

#### Scenario: Invoice with single tax rate produces one row
- **WHEN** an invoice has all items at 21% IVA
- **THEN** one row SHALL appear with the aggregated Base Imponible, Tipo de IVA = `21,00`, and Cuota IVA = Base × 0.21

#### Scenario: Invoice with multiple tax rates produces multiple rows
- **WHEN** an invoice has items at both 21% and 10% IVA
- **THEN** two rows SHALL appear with the same invoice identification (Serie, Número, NIF, Nombre) but different Base Imponible, Tipo de IVA, and Cuota IVA values per tax rate group
- **AND** the Total Factura SHALL be split proportionally across rows

#### Scenario: Credit note produces row with Tipo Factura R1
- **WHEN** a credit note document is transformed
- **THEN** the row SHALL have Tipo de Factura = `R1`

### Requirement: RECIBIDAS sheet populated from purchases and purchase refunds
The RECIBIDAS_GASTOS sheet SHALL contain one row per tax-rate group per document, sourced from Holded document types `purchase` and `purchaserefund` within the fiscal year date range.

#### Scenario: Purchase invoice produces row with sequential Número Recepción
- **WHEN** purchase invoices are transformed
- **THEN** each SHALL receive a monotonically increasing Número Recepción, assigned after sorting by date

#### Scenario: Fecha Recepción is always populated
- **WHEN** a received invoice row is generated
- **THEN** the Fecha Recepción column (M) SHALL have a value (using document date as approximation)

### Requirement: Investment goods detected from PGC account prefix
The BIENES-INVERSIÓN sheet SHALL be populated from purchase document items whose accounting account number starts with 21 or 22 (PGC inmobilizado).

#### Scenario: Purchase item on account 217 detected as investment good
- **WHEN** a purchase document contains an item with accounting_account_id mapping to ExpensesAccount with account_number starting with 21 or 22
- **THEN** a row SHALL appear in the BIENES-INVERSIÓN sheet

#### Scenario: Purchase item on account 600 not treated as investment
- **WHEN** a purchase document contains an item with accounting_account_id mapping to account_number starting with 6
- **THEN** no row SHALL appear in BIENES-INVERSIÓN for that item

### Requirement: Spanish decimal formatting for all numeric values
All numeric values in the XLSX SHALL use Spanish decimal notation: comma as decimal separator, always 2 decimal places, no thousands separator, no currency/accounting/percentage format.

#### Scenario: Positive amount formatting
- **WHEN** a base imponible of 66325.12 EUR is written
- **THEN** the cell SHALL contain the string `66325,12`

#### Scenario: Negative amount formatting
- **WHEN** a credit note amount of -502.36 is written
- **THEN** the cell SHALL contain the string `-502,36`

#### Scenario: Zero amount formatting
- **WHEN** a zero IVA rate is written
- **THEN** the cell SHALL contain the string `0,00`

### Requirement: Date formatting dd/mm/yyyy
All date values in the XLSX SHALL be formatted as `dd/mm/yyyy` with zero-padded day and month.

#### Scenario: Date formatting
- **WHEN** a document with Holded timestamp for May 2, 2025 is written
- **THEN** the date cell SHALL contain the string `02/05/2025`

### Requirement: NIF classification for Spanish and foreign contacts
The system SHALL classify contact NIFs as Spanish (direct in Identificación column) or foreign (with Tipo, Código País, and Identificación columns populated).

#### Scenario: Spanish NIF
- **WHEN** a contact has NIF `B12345678` and country_code `ES`
- **THEN** the NIF Tipo column SHALL be empty, Código País SHALL be empty, and Identificación SHALL contain `B12345678`

#### Scenario: EU intra-community NIF
- **WHEN** a contact has NIF `FR12345678901` and country_code `FR`
- **THEN** NIF Tipo SHALL be `02`, Código País SHALL be `FR`, and Identificación SHALL contain `FR12345678901`

#### Scenario: Non-EU foreign contact
- **WHEN** a contact has country_code `US` and an identification number
- **THEN** NIF Tipo SHALL be `06`, Código País SHALL be `US`

### Requirement: Auto-detect Clave de Operación
The system SHALL auto-detect operation codes: `01` (general) for domestic operations, `09` (intra-community) for EU contacts with NIF-IVA, `02` (export) for non-EU contacts with 0% tax. All other cases SHALL default to `01`.

#### Scenario: Domestic invoice
- **WHEN** a contact has country_code `ES`
- **THEN** Clave de Operación SHALL be `01`

#### Scenario: Intra-community operation
- **WHEN** a contact has country_code in EU (not ES) and a NIF-IVA
- **THEN** Clave de Operación SHALL be `09`

#### Scenario: Export operation
- **WHEN** a contact has a non-EU country_code and all tax rates are 0%
- **THEN** Clave de Operación SHALL be `02`

### Requirement: IRPF retention extracted from tax groups
When document items include retention-group taxes, the system SHALL populate Tipo Retención del IRPF and Importe Retenido del IRPF columns.

#### Scenario: Invoice with 15% IRPF retention
- **WHEN** an invoice has items with tax key `s_retention_15` (group: retention, amount: 15)
- **THEN** the first row for that invoice SHALL have Tipo Retención = `15,00` and Importe Retenido calculated from base × 15%

### Requirement: PDFs downloaded into quarterly folders
All document PDFs SHALL be downloaded via `get_document_pdf` and saved into `expedidas/{quarter}/` or `recibidas/{quarter}/` folders within the output directory, where quarter is `1T`, `2T`, `3T`, or `4T` based on the document date.

#### Scenario: Invoice PDF in correct quarter folder
- **WHEN** an invoice dated 2025-04-15 is processed
- **THEN** its PDF SHALL be saved to `expedidas/2T/20250415_{docNumber}.pdf`

#### Scenario: Purchase PDF in recibidas folder
- **WHEN** a purchase dated 2025-01-10 is processed
- **THEN** its PDF SHALL be saved to `recibidas/1T/20250110_{docNumber}.pdf`

### Requirement: PDF naming convention
PDF files SHALL be named `YYYYmmdd_invoiceNum.pdf` where YYYY is the 4-digit year, mm is the zero-padded month, dd is the zero-padded day (from the document date), and invoiceNum is the document's docNumber with filesystem-unsafe characters removed.

#### Scenario: PDF filename
- **WHEN** a document has date 2025-03-15 and docNumber `F2025-042`
- **THEN** the PDF SHALL be named `20250315_F2025-042.pdf`

### Requirement: PDF download fail-soft
Individual PDF download failures SHALL NOT abort the entire generation process. Failures SHALL be logged and reported in the output JSON under `pdfs_failed` count and `pdf_failures` array.

#### Scenario: One PDF fails among many
- **WHEN** 100 PDFs are to be downloaded and 1 fails with a 404 error
- **THEN** the generation SHALL complete successfully with `pdfs_downloaded: 99` and `pdfs_failed: 1`

### Requirement: Output packaged as zip
The output directory (XLSX + PDF folders) SHALL be packaged into a single zip file with deflate compression. The zip SHALL be placed under `/tmp` and the temp working directory SHALL be cleaned up after zipping.

#### Scenario: Zip file structure
- **WHEN** the zip file is inspected
- **THEN** it SHALL contain the XLSX file at the root level and `expedidas/1T/`, `expedidas/2T/`, ..., `recibidas/1T/`, ..., `recibidas/4T/` directories with PDF files

### Requirement: File naming convention follows AEAT pattern
The XLSX file and zip file SHALL be named following the pattern `{year}{NIF}T@{name}` — e.g., `2025B12345678T@GARCIA LOPEZ, JUAN.xlsx`.

#### Scenario: Output file naming
- **WHEN** params are fiscalYear=2025, nif="B12345678", name="GARCIA LOPEZ, JUAN"
- **THEN** the XLSX SHALL be named `2025B12345678T@GARCIA LOPEZ, JUAN.xlsx`
- **AND** the zip SHALL be named `2025B12345678T@GARCIA LOPEZ, JUAN.zip`
