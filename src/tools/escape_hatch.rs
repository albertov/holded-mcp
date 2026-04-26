use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

// -- PDF Path --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PdfPathParams {
    /// Absolute path to a PDF file on disk.
    pub pdf_path: String,
}

// -- List Contacts --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListContactsParams {
    /// Maximum number of contacts to return (default: 10).
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// Number of contacts to skip (default: 0). Use with limit to paginate.
    #[serde(default)]
    pub offset: u32,
    /// Fuzzy-match contacts by NIF/tax ID. Normalizes formatting and uses
    /// Levenshtein distance (threshold ≥ 0.80). Returns all matches with matchScore.
    #[serde(default)]
    pub nif: Option<String>,
    /// Fuzzy-match contacts by name. Tries full-string similarity, then substring
    /// containment, then sliding-window fuzzy (threshold ≥ 0.85). Returns top 5 with matchScore.
    #[serde(default)]
    pub name: Option<String>,
}

fn default_limit() -> u32 {
    10
}

// -- Get Contact --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetContactParams {
    pub contact_id: String,
}

// -- Delete Contact --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteContactParams {
    pub contact_id: String,
}

// -- Create Contact --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateContactParams {
    pub r#type: String,
    pub code: String,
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
    pub expenses_account_name: Option<String>,
}

// -- Update Contact --

use crate::holded::types::{
    BillAddressUpdate, ContactNumberingSeries, ShippingAddressUpdate, SocialNetworks,
    UpdateContactDefaults,
};

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateContactParams {
    pub contact_id: String,
    #[serde(default)]
    pub name: Option<String>,
    /// NIF / tax ID
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub trade_name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub mobile: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    /// Contact type: supplier, debtor, creditor, client, lead
    #[serde(rename = "type", default)]
    pub contact_type: Option<String>,
    /// When true the contact is a person instead of a company
    #[serde(default)]
    pub isperson: Option<bool>,
    #[serde(default)]
    pub iban: Option<String>,
    #[serde(default)]
    pub swift: Option<String>,
    #[serde(default)]
    pub sepa_ref: Option<String>,
    #[serde(default)]
    pub sepa_date: Option<f64>,
    #[serde(default)]
    pub client_record: Option<i64>,
    #[serde(default)]
    pub supplier_record: Option<i64>,
    #[serde(default)]
    pub group_id: Option<String>,
    /// Tax operation: general, intra, impexp, nosujeto, receq, exento (Spain)
    #[serde(default)]
    pub tax_operation: Option<String>,
    /// Billing address. Replaces the entire object — include all fields you want to keep.
    #[serde(default)]
    pub bill_address: Option<BillAddressUpdate>,
    /// Shipping addresses. Replaces the entire array.
    #[serde(default)]
    pub shipping_addresses: Option<Vec<ShippingAddressUpdate>>,
    /// Contact defaults. Replaces the entire object — include all fields you want to keep.
    #[serde(default)]
    pub defaults: Option<UpdateContactDefaults>,
    /// Social networks. Replaces the entire object.
    #[serde(default)]
    pub social_networks: Option<SocialNetworks>,
    /// Numbering series (IDs). Replaces the entire object.
    #[serde(default)]
    pub numbering_series: Option<ContactNumberingSeries>,
}

// -- List Documents --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListDocumentsParams {
    pub doc_type: String,
    #[serde(default)]
    pub date_from: Option<String>,
    #[serde(default)]
    pub date_to: Option<String>,
    /// Filter by payment status: "unpaid", "paid", or "partial".
    #[serde(default)]
    pub paid: Option<String>,
    #[serde(default)]
    pub contact_id: Option<String>,
    /// Filter by billed status: "billed" or "not_billed".
    #[serde(default)]
    pub billed: Option<String>,
    /// Sort order: "created-asc" or "created-desc".
    #[serde(default)]
    pub sort: Option<String>,
    /// Maximum number of documents to return (default: 10).
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// Number of documents to skip (default: 0). Use with limit to paginate.
    #[serde(default)]
    pub offset: u32,
}

// -- Get Document --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetDocumentParams {
    pub doc_type: String,
    pub document_id: String,
    /// When true, also fetch and render the attached PDF as page images.
    #[serde(default)]
    pub include_pdf: bool,
}

// -- Send Document --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SendDocumentParams {
    pub doc_type: String,
    pub document_id: String,
    pub emails: Vec<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

// -- List Numbering Series --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListNumberingSeriesParams {
    pub doc_type: String,
}

// -- Pay Document --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayDocumentParams {
    pub doc_type: String,
    pub document_id: String,
    pub date: String,
    pub amount: String,
    pub treasury_id: String,
    #[serde(default)]
    pub description: Option<String>,
}

// -- Create Expenses Account --

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateExpensesAccountParams {
    pub name: String,
    pub description: String,
    pub account_number: i64,
}

// -- Paid Filter --

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(try_from = "&str")]
pub enum PaidFilter {
    Unpaid,
    Paid,
    Partial,
}

impl PaidFilter {
    pub fn to_i64(self) -> i64 {
        match self {
            PaidFilter::Unpaid => 0,
            PaidFilter::Paid => 1,
            PaidFilter::Partial => 2,
        }
    }
}

impl TryFrom<&str> for PaidFilter {
    type Error = String;

    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "unpaid" => Ok(PaidFilter::Unpaid),
            "paid" => Ok(PaidFilter::Paid),
            "partial" => Ok(PaidFilter::Partial),
            _ => Err(format!(
                "Invalid paid filter: '{}'. Expected 'unpaid', 'paid', or 'partial'.",
                s
            )),
        }
    }
}
