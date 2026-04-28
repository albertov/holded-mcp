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

### Requirement: XLSX metadata rows match AEAT template cell positions
Each sheet SHALL have metadata in rows 1-5 at the same cell positions as the LSI.xlsx template. For EXPEDIDAS_INGRESOS and RECIBIDAS_GASTOS: title in cell J1, metadata in cells I2-I5. For BIENES-INVERSIÓN: title in cell K1, metadata in cells K2-K5. Row 6 SHALL be blank. Column headers SHALL appear in rows 7-8 matching the template layout. Data SHALL start from row 9 (no type-descriptor or validation rows from the template).

#### Scenario: Metadata cell positions for EXPEDIDAS sheet
- **WHEN** the EXPEDIDAS_INGRESOS sheet is inspected
- **THEN** cell J1 SHALL contain `LIBRO REGISTRO FACTURAS EXPEDIDAS Y LIBRO REGISTRO DE VENTAS E INGRESOS (Nombre del fichero: {year}{nif}U@{name})`
- **AND** cell I2 SHALL contain `Ejercicio: {year}`
- **AND** cell I3 SHALL contain `NIF: {nif}`
- **AND** cell I4 SHALL contain the book-type descriptor: `U (Unificado de Facturas Emitidas -IVA- y de Ventas e Ingresos -IRPF-); E (Facturas Emitidas -IVA-); I (Ventas e Ingresos -IRPF-)`
- **AND** cell I5 SHALL contain `NOMBRE O RAZÓN SOCIAL: {name}`

#### Scenario: Metadata cell positions for RECIBIDAS sheet
- **WHEN** the RECIBIDAS_GASTOS sheet is inspected
- **THEN** cell J1 SHALL contain `LIBRO REGISTRO FACTURAS RECIBIDAS Y LIBRO REGISTRO DE COMPRAS Y GASTOS (Nombre del fichero: {year}{nif}V@{name})`
- **AND** cell I4 SHALL contain the book-type descriptor: `V (Unificado de Facturas Recibidas -IVA- y de Compras y Gastos -IRPF-); R (Facturas Recibidas -IVA-); G (Compras y Gastos -IRPF-)`

#### Scenario: Metadata cell positions for BIENES sheet
- **WHEN** the BIENES-INVERSIÓN sheet is inspected
- **THEN** cell K1 SHALL contain `LIBRO REGISTRO DE BIENES DE INVERSIÓN (Nombre del fichero: {year}{nif}W@{name})`
- **AND** cell K4 SHALL contain the book-type descriptor: `W (Unificado de Bienes de Inversión del IVA y del IRPF); S (Bienes de Inversión del IVA); B (Bienes de Inversión del IRPF)`

### Requirement: Autoliquidación columns populated from document date
Columns A (Ejercicio) and B (Periodo) SHALL be populated on every data row. Ejercicio SHALL be the 4-digit year from the document's operation date (or expedition date if no operation date). Periodo SHALL be the quarter: `1T` (Jan-Mar), `2T` (Apr-Jun), `3T` (Jul-Sep), `4T` (Oct-Dec).

#### Scenario: Q2 document
- **WHEN** a document has date in April 2025
- **THEN** column A SHALL contain `2025` and column B SHALL contain `2T`

### Requirement: Actividad columns from tool parameters
Columns C (Código), D (Tipo), and E (Grupo o Epígrafe del IAE) SHALL be populated from the tool's `activityCode`, `activityType`, and `activityIae` parameters respectively, repeated on every data row.

#### Scenario: Activity columns
- **WHEN** the tool is called with activityCode="A", activityType="05", activityIae="8431"
- **THEN** every data row SHALL have column C=`A`, column D=`05`, column E=`8431`

### Requirement: EXPEDIDAS sheet populated from issued invoices and credit notes
The EXPEDIDAS_INGRESOS sheet SHALL contain one row per tax-rate group per document, sourced from Holded document types `invoice` and `creditnote` within the fiscal year date range. The EXPEDIDAS columns are A-AJ (36 columns). Invoice identification uses split columns: K=Serie, L=Número, M=Número-Final.

#### Scenario: Invoice with single tax rate produces one row
- **WHEN** an invoice has all items at 21% IVA
- **THEN** one row SHALL appear with the aggregated Base Imponible, Tipo de IVA = `21,00`, and Cuota IVA = Base × 0.21

#### Scenario: Invoice with multiple tax rates produces multiple rows
- **WHEN** an invoice has items at both 21% and 10% IVA
- **THEN** two rows SHALL appear with the same invoice identification (Serie, Número, NIF, Nombre) but different Base Imponible, Tipo de IVA, and Cuota IVA values per tax rate group

#### Scenario: Credit note produces row with Tipo Factura R1
- **WHEN** a credit note document is transformed
- **THEN** the row SHALL have Tipo de Factura = `R1`

### Requirement: Total Factura per row equals that row's tax components
For multi-row invoices (multiple tax rates), each row's Total Factura (col U in EXPEDIDAS, col Z in RECIBIDAS) SHALL equal that row's Base Imponible + Cuota IVA + Cuota Recargo Equivalencia. The sum of all rows' Total Factura for one invoice SHALL equal the full invoice total. This matches AEAT validation rule: "en las columnas Total Factura se consignará el subtotal de cada línea, de forma que la acumulación de los datos consignados en estas columnas sea el importe total de la factura."

#### Scenario: Two-rate invoice totals
- **WHEN** an invoice has items at 21% (base 1000) and 10% (base 500)
- **THEN** row 1 SHALL have Total Factura = `1210,00` (1000 + 210) and row 2 SHALL have Total Factura = `550,00` (500 + 50)
- **AND** the sum 1210 + 550 = 1760 SHALL equal the full invoice total

#### Scenario: Exempt operation total
- **WHEN** a row has Calificación = E5 (exempt)
- **THEN** Total Factura SHALL equal Base Imponible (no IVA component)

### Requirement: Ingreso Computable for EXPEDIDAS IRPF
Column H (Ingreso Computable) SHALL be populated per row with that row's Base Imponible. For multi-row invoices, the sum of all rows' Ingreso Computable SHALL equal the total bases. Column G (Concepto de Ingreso) SHALL default to `I01` (ingresos de explotación).

#### Scenario: IRPF income columns
- **WHEN** an issued invoice row is generated
- **THEN** column G SHALL contain `I01` and column H SHALL contain that row's Base Imponible formatted in Spanish decimal

### Requirement: RECIBIDAS sheet populated from purchases and purchase refunds
The RECIBIDAS_GASTOS sheet SHALL contain one row per tax-rate group per document, sourced from Holded document types `purchase` and `purchaserefund` within the fiscal year date range. The RECIBIDAS columns are A-AP (42 columns). Invoice identification uses a SINGLE combined column: K=(Serie-Número), L=Número-Final. This differs from EXPEDIDAS which splits Serie and Número.

#### Scenario: Purchase invoice factura ID in single column
- **WHEN** a purchase with docNumber `COMP-2025-003` is transformed
- **THEN** column K SHALL contain `COMP-2025-003` as a single string (not split into Serie and Número)

#### Scenario: Purchase invoice produces row with sequential Número Recepción
- **WHEN** purchase invoices are transformed
- **THEN** each SHALL receive a monotonically increasing Número Recepción (col N), assigned after sorting by date

#### Scenario: Fecha Recepción is always populated
- **WHEN** a received invoice row is generated
- **THEN** the Fecha Recepción column (M) SHALL have a value (using document date as approximation)

### Requirement: Gasto Deducible for RECIBIDAS IRPF
Column H (Gasto Deducible) SHALL be populated per row with that row's Base Imponible. Column G (Concepto de Gasto) SHALL be mapped from the document items' expenses account where possible: account 600x→G01 (compras), account 621x→G12 (arrendamientos), account 623x→G13 (reparaciones), account 629x→G22 (otros servicios exteriores). Default to `G01` when no mapping exists.

#### Scenario: IRPF expense columns
- **WHEN** a received invoice row is generated
- **THEN** column G SHALL contain a G-code and column H SHALL contain that row's Base Imponible formatted in Spanish decimal

### Requirement: Calificación and Operación Exenta are EXPEDIDAS-only
The Calificación de la Operación (col S) and Operación Exenta (col T) columns SHALL only be populated in the EXPEDIDAS sheet. The RECIBIDAS sheet does NOT have these columns.

#### Scenario: EXPEDIDAS has Calificación column
- **WHEN** a domestic issued invoice is transformed for EXPEDIDAS
- **THEN** column S SHALL contain `S1` (sujeta, no exenta, sin inversión del sujeto pasivo)

#### Scenario: RECIBIDAS has no Calificación column
- **WHEN** a received invoice is transformed for RECIBIDAS
- **THEN** no Calificación column SHALL be written (column does not exist in RECIBIDAS layout)

### Requirement: Investment goods sheet scoped to identification columns only
The BIENES-INVERSIÓN sheet SHALL be populated with identification and fiscal data only: Autoliquidación (cols A-B, period=`4T`), Actividad (C-E), Tipo de Bien (F, mapped from PGC account prefix), Fecha Expedición (R), Factura identification (S-T), NIF Expedidor (W-Y), Nombre Expedidor (Z), Base Imponible (AA), Tipo de IVA (AB). Amortization columns (J-Q), Prorrata columns (AC-AD, AE-AG), and Baja columns (AH-AI) SHALL be left blank — Holded does not provide this data.

#### Scenario: Purchase item on account 217 detected as investment good
- **WHEN** a purchase document contains an item with accounting_account_id mapping to ExpensesAccount with account_number starting with 21 or 22
- **THEN** a row SHALL appear in BIENES-INVERSIÓN with Tipo de Bien derived from account prefix (21→material, 22→material), factura reference, and tax data populated; amortization columns left blank

#### Scenario: Tipo de Bien mapping from PGC prefix
- **WHEN** account_number starts with 21 (e.g., 217xxx)
- **THEN** Tipo de Bien SHALL be `21` (Maquinaria) or mapped from the specific sub-account per PGC chart
- **AND WHEN** account_number starts with 22 (e.g., 220xxx)
- **THEN** Tipo de Bien SHALL be `22` (Elementos de Transporte) or mapped from the specific sub-account

#### Scenario: Purchase item on account 600 not treated as investment
- **WHEN** a purchase document contains an item with accounting_account_id mapping to account_number starting with 6
- **THEN** no row SHALL appear in BIENES-INVERSIÓN for that item

### Requirement: Spanish decimal formatting for all numeric values
All numeric values in the XLSX SHALL use Spanish decimal notation: comma as decimal separator, always 2 decimal places, no thousands separator, no currency/accounting/percentage format. All amounts are in EUR (Holded stores amounts in EUR internally; foreign currency documents are already converted).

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
All date values in the XLSX SHALL be formatted as `dd/mm/yyyy` with zero-padded day and month. Timestamps SHALL be converted using `IsoDate::from_timestamp()` (timezone-aware, Europe/Madrid).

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

### Requirement: Clave de Operación is sheet-aware
Operation codes differ between EXPEDIDAS and RECIBIDAS per AEAT regulations. The classification logic MUST produce different codes depending on the target sheet.

**EXPEDIDAS operation codes:**
- `01`: General domestic operations (default)
- `02`: Exports (non-EU contacts with 0% tax)
- Intra-community deliveries: use `01` with Calificación empty + Operación Exenta = `E5` (art. 25)
- Note: code `09` in EXPEDIDAS means "travel agency intermediaries", NOT intra-community

**RECIBIDAS operation codes:**
- `01`: General domestic operations (default)
- `09`: Intra-community acquisitions (EU contact with NIF-IVA)
- Note: code `02` in RECIBIDAS means "REAGYP compensations", NOT exports

#### Scenario: Domestic issued invoice
- **WHEN** a contact has country_code `ES` and the target sheet is EXPEDIDAS
- **THEN** Clave de Operación SHALL be `01`

#### Scenario: Intra-community sale (EXPEDIDAS)
- **WHEN** a contact has EU country_code (not ES) with NIF-IVA and the target sheet is EXPEDIDAS
- **THEN** Clave de Operación SHALL be `01`, Calificación SHALL be empty, and Operación Exenta SHALL be `E5`

#### Scenario: Export (EXPEDIDAS)
- **WHEN** a contact has non-EU country_code with 0% tax and the target sheet is EXPEDIDAS
- **THEN** Clave de Operación SHALL be `02`

#### Scenario: Intra-community acquisition (RECIBIDAS)
- **WHEN** a contact has EU country_code (not ES) with NIF-IVA and the target sheet is RECIBIDAS
- **THEN** Clave de Operación SHALL be `09`

#### Scenario: Domestic purchase (RECIBIDAS)
- **WHEN** a contact has country_code `ES` and the target sheet is RECIBIDAS
- **THEN** Clave de Operación SHALL be `01`

### Requirement: IRPF retention extracted from tax groups
When document items include retention-group taxes, the system SHALL populate Tipo Retención del IRPF and Importe Retenido del IRPF columns. Retention SHALL appear on the first row only for multi-row invoices (per AEAT validation: "si una factura con retenciones tiene varias lineas, el Tipo Retención del IRPF e Importe Retenido del IRPF solo se anota una vez").

#### Scenario: Invoice with 15% IRPF retention
- **WHEN** an invoice has items with tax key `s_retention_15` (group: retention, amount: 15)
- **THEN** the first row for that invoice SHALL have Tipo Retención = `15,00` and Importe Retenido calculated from total base × 15%

### Requirement: Documents with null contact skipped with warning
Documents with `contact_id: None` SHALL be skipped and reported in a `skipped_documents` array in the output JSON, with the document ID and reason. They SHALL NOT cause the generation to fail.

#### Scenario: Document with no contact
- **WHEN** a document has `contact_id: null`
- **THEN** the document SHALL be skipped, not appear in the XLSX, and be reported in the output JSON

### Requirement: Items with no taxes treated as 0% IVA
Document items with `taxes: null` or `taxes: []` SHALL be grouped under a 0% IVA tax rate. Their base SHALL still be included in the row calculations.

#### Scenario: Item with no tax keys
- **WHEN** a document item has `taxes: null`
- **THEN** its base amount SHALL be included in the 0% IVA group with Cuota IVA = `0,00`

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
The XLSX filename uses the AEAT convention with the per-sheet book-type code. Since the file contains all three books unified, the zip and XLSX SHALL use the pattern `{year}{NIF}T@{name}` where T indicates the multi-book bundle. Inside the XLSX, each sheet's metadata row 1 uses its own book-type code (U for EXPEDIDAS, V for RECIBIDAS, W for BIENES).

#### Scenario: Output file naming
- **WHEN** params are fiscalYear=2025, nif="B12345678", name="GARCIA LOPEZ, JUAN"
- **THEN** the XLSX SHALL be named `2025B12345678T@GARCIA LOPEZ, JUAN.xlsx`
- **AND** the zip SHALL be named `2025B12345678T@GARCIA LOPEZ, JUAN.zip`
