use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::Deserialize;

/// Parameters for the `generate_lsi` tool.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GenerateLsiParams {
    /// Fiscal year (e.g. 2025)
    pub fiscal_year: i32,
    /// Taxpayer NIF (e.g. "12345678Z")
    pub nif: String,
    /// Taxpayer name in AEAT format: "APELLIDOS, NOMBRE" (e.g. "GARCIA LOPEZ, JUAN")
    pub name: String,
    /// Activity code (e.g. "A")
    pub activity_code: String,
    /// Activity type (e.g. "05")
    pub activity_type: String,
    /// IAE epigraph (e.g. "8431")
    pub activity_iae: String,
}

/// Fiscal quarter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quarter {
    Q1,
    Q2,
    Q3,
    Q4,
}

impl Quarter {
    pub fn label(&self) -> &'static str {
        match self {
            Quarter::Q1 => "1T",
            Quarter::Q2 => "2T",
            Quarter::Q3 => "3T",
            Quarter::Q4 => "4T",
        }
    }
}

impl std::fmt::Display for Quarter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Invoice type per AEAT classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvoiceType {
    /// F1 — normal invoice
    F1,
    /// R1 — credit note (rectificativa)
    R1,
}

impl InvoiceType {
    pub fn code(&self) -> &'static str {
        match self {
            InvoiceType::F1 => "F1",
            InvoiceType::R1 => "R1",
        }
    }
}

/// Operation key — meaning depends on the target sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKey {
    /// 01 — General domestic
    General,
    /// 02 — Exports (EXPEDIDAS only)
    Export,
    /// 09 — Intra-community acquisitions (RECIBIDAS) or travel agency (EXPEDIDAS)
    IntraCommunityAcquisition,
}

impl OperationKey {
    pub fn code(&self) -> &'static str {
        match self {
            OperationKey::General => "01",
            OperationKey::Export => "02",
            OperationKey::IntraCommunityAcquisition => "09",
        }
    }
}

/// Calificación de la Operación (EXPEDIDAS only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Qualification {
    /// S1 — Sujeta, no exenta, sin inversión del sujeto pasivo
    S1,
    /// S2 — Sujeta, no exenta, con inversión del sujeto pasivo
    S2,
    /// N1 — No sujeta, art. 7
    N1,
    /// N2 — No sujeta, por reglas de localización
    N2,
}

impl Qualification {
    pub fn code(&self) -> &'static str {
        match self {
            Qualification::S1 => "S1",
            Qualification::S2 => "S2",
            Qualification::N1 => "N1",
            Qualification::N2 => "N2",
        }
    }
}

/// Operación Exenta codes (EXPEDIDAS only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExemptOperation {
    E1,
    E2,
    E3,
    E4,
    E5,
    E6,
}

impl ExemptOperation {
    pub fn code(&self) -> &'static str {
        match self {
            ExemptOperation::E1 => "E1",
            ExemptOperation::E2 => "E2",
            ExemptOperation::E3 => "E3",
            ExemptOperation::E4 => "E4",
            ExemptOperation::E5 => "E5",
            ExemptOperation::E6 => "E6",
        }
    }
}

/// NIF classification type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NifType {
    /// Spanish NIF — no tipo/país needed
    Spanish,
    /// 02 — EU NIF-IVA
    EuVat,
    /// 06 — Other foreign identification
    Foreign,
}

impl NifType {
    /// Returns the AEAT "Tipo" code, or None for Spanish NIFs.
    pub fn tipo_code(&self) -> Option<&'static str> {
        match self {
            NifType::Spanish => None,
            NifType::EuVat => Some("02"),
            NifType::Foreign => Some("06"),
        }
    }
}

/// Which AEAT sheet a row targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    Expedidas,
    Recibidas,
}

/// Resolved contact data needed for LSI rows.
#[derive(Debug, Clone)]
pub struct ResolvedContact {
    pub name: String,
    pub nif: String,
    pub nif_type: NifType,
    pub country_code: String,
}

/// Tax breakdown for a group of items at the same IVA rate.
#[derive(Debug, Clone)]
pub struct TaxBreakdown {
    /// Sum of item bases in this group
    pub base: Decimal,
    /// IVA rate as percentage (e.g. 21.00)
    pub iva_rate: Decimal,
    /// IVA quota = base * iva_rate / 100
    pub iva_quota: Decimal,
    /// Recargo de equivalencia rate (0 if none)
    pub recargo_rate: Decimal,
    /// Recargo quota
    pub recargo_quota: Decimal,
}

/// Retention (IRPF) info for a document.
#[derive(Debug, Clone)]
pub struct RetentionInfo {
    /// Retention rate as percentage (e.g. 15.00)
    pub rate: Decimal,
    /// Absolute retention amount (positive)
    pub amount: Decimal,
}

/// A row in the EXPEDIDAS_INGRESOS sheet.
#[derive(Debug, Clone)]
pub struct ExpedidasRow {
    pub year: i32,
    pub quarter: Quarter,
    pub activity_code: String,
    pub activity_type: String,
    pub activity_iae: String,
    /// F column: Tipo de Factura
    pub invoice_type: InvoiceType,
    /// G: Concepto de Ingreso
    pub concepto_ingreso: String,
    /// H: Ingreso Computable (this row's base)
    pub ingreso_computable: Decimal,
    /// I: Clave de Operación
    pub operation_key: OperationKey,
    /// J: Fecha de Expedición (unix timestamp)
    pub fecha_expedicion: i64,
    /// K: Serie
    pub serie: String,
    /// L: Número
    pub numero: String,
    /// M: Número-Final (empty if single invoice)
    pub numero_final: String,
    /// N-P: NIF destinatario
    pub nif_tipo: Option<String>,
    pub nif_pais: String,
    pub nif_identificacion: String,
    /// Q: Nombre destinatario
    pub nombre: String,
    /// R: Referencia Externa (Holded doc ID)
    pub referencia_externa: String,
    /// S: Calificación de la Operación
    pub calificacion: Option<Qualification>,
    /// T: Operación Exenta
    pub operacion_exenta: Option<ExemptOperation>,
    /// Tax breakdown for this row
    pub tax: TaxBreakdown,
    /// U: Total Factura (this row = base + iva + recargo)
    pub total_factura: Decimal,
    /// Retention (only on first row of multi-row invoice)
    pub retention: Option<RetentionInfo>,
}

/// A row in the RECIBIDAS_GASTOS sheet.
#[derive(Debug, Clone)]
pub struct RecibidasRow {
    pub year: i32,
    pub quarter: Quarter,
    pub activity_code: String,
    pub activity_type: String,
    pub activity_iae: String,
    /// F: Tipo de Factura
    pub invoice_type: InvoiceType,
    /// G: Concepto de Gasto
    pub concepto_gasto: String,
    /// H: Gasto Deducible (this row's base)
    pub gasto_deducible: Decimal,
    /// I: Clave de Operación
    pub operation_key: OperationKey,
    /// J: Fecha de Expedición
    pub fecha_expedicion: i64,
    /// K: Factura ID (single column: Serie-Número combined)
    pub factura_id: String,
    /// L: Número-Final
    pub numero_final: String,
    /// M: Fecha Recepción (unix timestamp, approximated from doc date)
    pub fecha_recepcion: i64,
    /// N: Número Recepción (sequential, assigned after sort)
    pub numero_recepcion: u32,
    /// O-Q: NIF expedidor
    pub nif_tipo: Option<String>,
    pub nif_pais: String,
    pub nif_identificacion: String,
    /// R: Nombre expedidor
    pub nombre: String,
    /// S: Referencia Externa
    pub referencia_externa: String,
    /// Tax breakdown
    pub tax: TaxBreakdown,
    /// Z: Total Factura
    pub total_factura: Decimal,
    /// Cuota Deducible (= cuota soportado = iva_quota)
    pub cuota_deducible: Decimal,
    /// Bien de inversión flag
    pub bien_inversion: bool,
    /// Retention
    pub retention: Option<RetentionInfo>,
}

/// A row in the BIENES-INVERSIÓN sheet.
#[derive(Debug, Clone)]
pub struct BienesInversionRow {
    pub year: i32,
    /// Always 4T for annual summary
    pub quarter: Quarter,
    pub activity_code: String,
    pub activity_type: String,
    pub activity_iae: String,
    /// F: Tipo de Bien (from PGC account prefix)
    pub tipo_bien: String,
    /// R: Fecha Expedición
    pub fecha_expedicion: i64,
    /// S: Factura identification
    pub factura_id: String,
    /// T: Número-Final
    pub numero_final: String,
    /// W-Y: NIF expedidor
    pub nif_tipo: Option<String>,
    pub nif_pais: String,
    pub nif_identificacion: String,
    /// Z: Nombre
    pub nombre: String,
    /// AA: Base Imponible
    pub base_imponible: Decimal,
    /// AB: Tipo de IVA
    pub tipo_iva: Decimal,
}

/// A PDF download job.
#[derive(Debug, Clone)]
pub struct PdfJob {
    /// Holded document type ("invoice", "creditnote", "purchase", "purchaserefund")
    pub doc_type: String,
    /// Holded document ID
    pub document_id: String,
    /// Target subfolder ("expedidas" or "recibidas")
    pub folder: String,
    /// Quarter label
    pub quarter: Quarter,
    /// Document date timestamp (for filename)
    pub date: i64,
    /// Document number (for filename)
    pub doc_number: String,
}

/// Aggregated LSI data ready for XLSX generation.
#[derive(Debug, Clone)]
pub struct LsiData {
    pub params: GenerateLsiParams,
    pub expedidas: Vec<ExpedidasRow>,
    pub recibidas: Vec<RecibidasRow>,
    pub bienes_inversion: Vec<BienesInversionRow>,
    pub pdf_jobs: Vec<PdfJob>,
    pub skipped_documents: Vec<SkippedDocument>,
}

/// A document that was skipped during transformation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SkippedDocument {
    pub document_id: String,
    pub reason: String,
}
