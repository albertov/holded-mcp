use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PendingUpload {
    pub id: Uuid,
    pub pdf_bytes: Vec<u8>,
    pub filename: String,
    pub created_at: std::time::Instant,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FinishInvoiceParams {
    pub uuid: String,
    pub doc_type: String,
    pub contact_name: String,
    #[serde(default)]
    pub contact_nif: Option<String>,
    #[serde(default)]
    pub contact_address: Option<String>,
    #[serde(default)]
    pub contact_city: Option<String>,
    #[serde(default)]
    pub contact_postal_code: Option<String>,
    #[serde(default)]
    pub contact_province: Option<String>,
    #[serde(default)]
    pub contact_country: Option<String>,
    /// The supplier's original invoice number as printed on the invoice. Every
    /// real invoice has a number — this field is mandatory.
    pub supplier_invoice_num: String,
    pub date: String,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    pub items: Vec<LineItem>,
    #[serde(default)]
    pub expenses_account: Option<String>,
    #[serde(default)]
    pub numbering_series: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub send_email: Option<String>,
    /// Invoice face value total. Pass the total shown on the invoice
    /// rather than computing it — avoids rounding discrepancies.
    #[serde(default)]
    pub total: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LineItem {
    pub description: String,
    pub units: String,
    pub unit_price: String,
    #[serde(default)]
    pub vat_percent: Option<String>,
    #[serde(default)]
    pub retention_percent: Option<String>,
    #[serde(default)]
    pub discount: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishInvoiceResult {
    pub doc_id: String,
    pub invoice_num: String,
    pub supplier_invoice_num: String,
    pub contact_id: String,
    pub contact_created: bool,
    pub total: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email_sent: Option<bool>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FindOrCreateSupplierParams {
    pub nif: String,
    pub name: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub postal_code: Option<String>,
    #[serde(default)]
    pub province: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub tax_operation: Option<String>,
    #[serde(default)]
    pub default_expenses_account: Option<String>,
}

// -- Update Document --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDocumentParams {
    pub doc_type: String,
    pub document_id: String,
    /// Updated line items. Same format as finish_invoice_upload.
    #[serde(default)]
    pub items: Option<Vec<LineItem>>,
    /// ISO date string (YYYY-MM-DD)
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// Expenses account name or number to apply to all items
    #[serde(default)]
    pub expenses_account: Option<String>,
    /// Currency code (e.g. "USD", "EUR"). Use to correct currency on existing documents.
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindOrCreateSupplierResult {
    pub id: String,
    pub name: String,
    pub code: String,
    pub is_new: bool,
}

// -- Exchange Rate --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetExchangeRateParams {
    /// ISO date (YYYY-MM-DD) for the historical rate
    pub date: String,
    /// Currency code (e.g. "USD", "GBP", "CHF")
    pub currency: String,
}
