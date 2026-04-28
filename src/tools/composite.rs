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

#[derive(Debug, Clone)]
pub struct PendingRecreate {
    pub id: uuid::Uuid,
    pub doc_type: String,
    pub document_id: String,
    pub pdf_bytes: Vec<u8>,
    pub filename: String,
    pub old_document: crate::holded::types::Document,
    pub created_at: std::time::Instant,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FinishInvoiceParams {
    pub uuid: String,
    pub doc_type: String,
    /// Holded contact ID. Must be resolved via list_contacts + create_contact before calling.
    pub contact_id: String,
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
    /// Invoice currency as lowercase ISO code (e.g. "eur", "usd").
    pub currency: String,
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
    /// Tax keys to apply (e.g. `["p_iva_21"]`, `["p_iva_adqintrabs_0"]`).
    /// Use `list_taxes` to discover available keys.
    #[serde(default)]
    pub taxes: Option<Vec<String>>,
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
    pub total: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email_sent: Option<bool>,
    pub warnings: Vec<String>,
}

// -- Begin Recreate --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BeginRecreateParams {
    /// Document type: "purchase" or "purchaserefund"
    pub doc_type: String,
    /// Holded document ID to recreate
    pub document_id: String,
}

// -- Update Document --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDocumentParams {
    pub doc_type: String,
    pub document_id: String,
    /// Updated line items. Same format as finish_purchase_upload.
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
}

// -- Finish Recreate --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FinishRecreateParams {
    /// UUID from begin_recreate
    pub uuid: String,
    /// Document type: "purchase" or "purchaserefund"
    pub doc_type: String,
    /// Holded contact ID. Must be resolved via list_contacts + create_contact before calling.
    pub contact_id: String,
    #[serde(default)]
    pub supplier_invoice_num: Option<String>,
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
    /// Invoice currency as lowercase ISO code (e.g. "eur", "usd").
    pub currency: String,
    /// Invoice face value total for verification
    #[serde(default)]
    pub total: Option<String>,
}

// -- Finish Sale Upload --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FinishSaleUploadParams {
    /// UUID from begin_invoice_upload
    pub uuid: String,
    /// Holded contact ID (customer). Must be resolved via list_contacts + create_contact first.
    pub contact_id: String,
    /// The invoice number from the originating platform. Will be set as the
    /// Holded document number to preserve the original numbering.
    pub invoice_num: String,
    /// Invoice date in ISO format (YYYY-MM-DD)
    pub date: String,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// Line items with description, units, unit_price, taxes (use s_* tax keys for sales), discount
    pub items: Vec<LineItem>,
    #[serde(default)]
    pub numbering_series: Option<String>,
    /// Invoice currency as lowercase ISO code (e.g. "eur", "usd").
    pub currency: String,
    /// Invoice face value total. Pass the total shown on the invoice
    /// rather than computing it — avoids rounding discrepancies.
    #[serde(default)]
    pub total: Option<String>,
}

// -- Shared Document Creation --

/// Common input for the shared create-verify-attach pipeline.
pub(crate) struct DocumentCreationInput {
    pub doc_type: String,
    pub contact_id: String,
    pub invoice_num: Option<String>,
    pub date: String,
    pub due_date: Option<String>,
    pub notes: Option<String>,
    pub items: Vec<LineItem>,
    pub expenses_account: Option<String>,
    pub numbering_series: Option<String>,
    pub currency: String,
    pub total: Option<String>,
    pub pdf_bytes: Vec<u8>,
    pub filename: String,
}

/// Result from the shared create-verify-attach pipeline.
pub(crate) struct DocumentCreationResult {
    pub doc_id: String,
    pub invoice_num: String,
    pub contact_id: String,
    pub total: String,
    pub warnings: Vec<String>,
    pub currency_change: Option<f64>,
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
