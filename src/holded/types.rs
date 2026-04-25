use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

// -- Serde helpers for Holded's inconsistent API --

/// Convert an f64 to a clean decimal string, rounding to 2 decimal places.
///
/// The Holded API returns monetary amounts as JSON numbers which suffer from
/// IEEE 754 floating-point errors (e.g., `41.849999999999994` for `41.85`).
/// Using `rust_decimal` to round to 2dp produces clean monetary strings.
fn f64_to_decimal_string(v: f64) -> String {
    use rust_decimal::prelude::*;
    match Decimal::from_f64_retain(v) {
        Some(d) => d.round_dp(2).normalize().to_string(),
        None => v.to_string(), // fallback for NaN/Inf
    }
}

/// Deserialize a value that may be a JSON string or number into a `String`.
///
/// The Holded API inconsistently returns amount/money fields as either strings
/// (`"41.85"`) or numbers (`41.849999999999994`). This helper accepts both.
fn string_or_number<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de;

    struct StringOrNumberVisitor;

    impl<'de> de::Visitor<'de> for StringOrNumberVisitor {
        type Value = String;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a string or number")
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.to_owned())
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(f64_to_decimal_string(v))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }
    }

    deserializer.deserialize_any(StringOrNumberVisitor)
}

/// Like `string_or_number` but for `Option<String>` — also accepts null.
fn option_string_or_number<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de;

    struct OptionStringOrNumberVisitor;

    impl<'de> de::Visitor<'de> for OptionStringOrNumberVisitor {
        type Value = Option<String>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a string, number, or null")
        }

        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_owned()))
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(f64_to_decimal_string(v)))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
    }

    deserializer.deserialize_any(OptionStringOrNumberVisitor)
}

// -- Contact --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "code", default)]
    pub nif: Option<String>,
    #[serde(rename = "billAddress", default)]
    pub bill_address: Option<Address>,
    #[serde(rename = "taxOperation", default)]
    pub tax_operation: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub r#type: Option<String>,
    #[serde(default)]
    pub defaults: Option<ContactDefaults>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub postal_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub province: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContactDefaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expenses_account_record: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub expenses_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_account_record: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub sales_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_tax: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchases_tax: Option<i64>,
    /// "Yes" or "No"
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub accumulate_in_form347: Option<String>,
    /// Valid payment method ID
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub payment_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount: Option<i64>,
    /// Currency ISO code in lowercase (e.g. eur, usd)
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub currency: Option<String>,
    /// Language code: es, en, fr, de, it, ca, eu
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "option_string_or_number")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_trade_name_on_docs: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_country_on_docs: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewContact {
    pub r#type: String,
    pub code: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bill_address: Option<Address>,
    #[serde(rename = "taxOperation", skip_serializing_if = "Option::is_none")]
    pub tax_operation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defaults: Option<ContactDefaults>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippingAddress {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub province: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SocialNetworks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContactNumberingSeries {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invoice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchases_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waybill: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateContact {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trade_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mobile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub contact_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isperson: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iban: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swift: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sepa_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sepa_date: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_record: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supplier_record: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_operation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bill_address: Option<Address>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping_addresses: Option<Vec<ShippingAddress>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defaults: Option<ContactDefaults>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub social_networks: Option<SocialNetworks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering_series: Option<ContactNumberingSeries>,
}

// -- Tax --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tax {
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub amount: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(rename = "type", default)]
    pub tax_type: Option<String>,
}

// -- Expenses Account --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpensesAccount {
    pub id: String,
    pub name: String,
    #[serde(rename = "accountNum")]
    pub account_number: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewExpensesAccount {
    pub name: String,
    #[serde(rename = "desc")]
    pub description: String,
    #[serde(rename = "accountNum")]
    pub account_number: i64,
}

// -- Document --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    #[serde(rename = "docNumber")]
    pub invoice_num: String,
    #[serde(rename = "contact")]
    pub contact_id: String,
    pub date: i64,
    #[serde(rename = "dueDate", default)]
    pub due_date: Option<i64>,
    #[serde(rename = "numSerieId", default)]
    pub num_serie_id: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub total: Option<String>,
    #[serde(default)]
    pub status: Option<i64>,
    #[serde(rename = "products")]
    pub items: Vec<DocumentItem>,
    #[serde(rename = "contactName", default)]
    pub contact_name: Option<String>,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub currency_change: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub subtotal: Option<String>,
    #[serde(rename = "tax", default, deserialize_with = "option_string_or_number")]
    pub tax_total: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentItem {
    pub name: String,
    #[serde(rename = "price", deserialize_with = "string_or_number")]
    pub unit_price: String,
    #[serde(rename = "units", deserialize_with = "string_or_number")]
    pub qty: String,
    #[serde(default)]
    pub taxes: Option<Vec<String>>,
    #[serde(rename = "account", default)]
    pub accounting_account_id: Option<String>,
    #[serde(
        rename = "discount",
        default,
        deserialize_with = "option_string_or_number"
    )]
    pub discount_percent: Option<String>,
    #[serde(
        rename = "tax",
        default,
        deserialize_with = "option_string_or_number"
    )]
    pub tax_amount: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewDocument {
    #[serde(rename = "contactId")]
    pub contact_id: String,
    #[serde(rename = "contactCode", skip_serializing_if = "Option::is_none")]
    pub contact_code: Option<String>,
    #[serde(rename = "contactName", skip_serializing_if = "Option::is_none")]
    pub contact_name: Option<String>,
    pub date: i64,
    #[serde(rename = "dueDate", skip_serializing_if = "Option::is_none")]
    pub due_date: Option<i64>,
    #[serde(rename = "notes", skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub items: Vec<NewDocumentItem>,
    #[serde(rename = "invoiceNum", skip_serializing_if = "Option::is_none")]
    pub invoice_num: Option<String>,
    #[serde(rename = "numSerieId", skip_serializing_if = "Option::is_none")]
    pub num_serie_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Exchange rate override (Holded direction: EUR × currencyChange = original).
    /// Only accepted on document creation, not update.
    #[serde(rename = "currencyChange", skip_serializing_if = "Option::is_none")]
    pub currency_change: Option<f64>,
    #[serde(rename = "applyContactDefaults")]
    pub apply_contact_defaults: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewDocumentItem {
    pub name: String,
    #[serde(rename = "units")]
    pub qty: String,
    #[serde(rename = "subtotal")]
    pub unit_price: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taxes: Option<Vec<String>>,
    #[serde(
        rename = "accountingAccountId",
        skip_serializing_if = "Option::is_none"
    )]
    pub accounting_account_id: Option<String>,
    #[serde(rename = "discount", skip_serializing_if = "Option::is_none")]
    pub discount_percent: Option<String>,
}

/// Sort order for document list queries.
#[derive(Debug, Clone, Copy)]
pub enum DocumentSort {
    CreatedAsc,
    CreatedDesc,
}

impl fmt::Display for DocumentSort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreatedAsc => write!(f, "created-asc"),
            Self::CreatedDesc => write!(f, "created-desc"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ListDocumentsParams {
    pub date_from: Option<i64>,
    pub date_to: Option<i64>,
    pub paid: Option<i64>,
    pub contact_id: Option<String>,
    pub billed: Option<bool>,
    pub sort: Option<DocumentSort>,
    pub page: Option<u32>,
}

// -- Send Document --

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendDocument {
    pub emails: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// -- Numbering Series --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberingSeries {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "format", default)]
    pub format_pattern: Option<String>,
    #[serde(rename = "lastUsed", default)]
    pub last_used: Option<i64>,
    #[serde(rename = "type", default)]
    pub series_type: Option<String>,
}

// -- Treasury --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Treasury {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub treasury_type: String,
    #[serde(deserialize_with = "string_or_number")]
    pub balance: String,
    #[serde(
        rename = "accountNumber",
        default,
        deserialize_with = "option_string_or_number"
    )]
    pub account_number: Option<String>,
    #[serde(default)]
    pub iban: Option<String>,
    #[serde(default)]
    pub swift: Option<String>,
    #[serde(default)]
    pub bank: Option<String>,
    #[serde(rename = "bankname", default)]
    pub bank_name: Option<String>,
}

// -- Payment --

/// Response from `POST /documents/{docType}/{documentId}/pay`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PayDocumentResponse {
    #[serde(default)]
    pub status: Option<i64>,
    #[serde(rename = "invoiceId", default)]
    pub invoice_id: Option<String>,
    #[serde(rename = "invoiceNum", default)]
    pub invoice_num: Option<String>,
    #[serde(rename = "paymentId", default)]
    pub payment_id: Option<String>,
}

/// Request body for `POST /documents/{docType}/{documentId}/pay`.
/// `document_id` and `doc_type` go in the URL, not the body.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPayment {
    pub date: i64,
    pub amount: String,
    pub treasury: String,
    #[serde(rename = "desc", skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

// -- Create Response --
//
// All Holded create endpoints return a small envelope:
//   {"status": 1, "id": "..."}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResponse {
    pub id: String,
    #[serde(default)]
    pub status: Option<i64>,
    #[serde(rename = "invoiceNum", default)]
    pub invoice_num: Option<String>,
}

// -- Delete Response --

#[derive(Debug, Clone, Deserialize)]
pub struct DeleteResponse {
    pub status: i64,
    #[serde(default)]
    pub info: String,
    #[serde(default)]
    pub id: String,
}

// -- Update Document --

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDocument {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<NewDocumentItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<i64>,
    #[serde(rename = "desc", skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(rename = "expAccountId", skip_serializing_if = "Option::is_none")]
    pub exp_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResponse {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub status: Option<i64>,
    #[serde(default)]
    pub info: Option<String>,
}

// -- PDF Response --

#[derive(Debug, Clone, Deserialize)]
pub struct PdfResponse {
    pub status: Option<i64>,
    pub data: String,
}

// -- Attachments --

#[derive(Debug, Clone, Deserialize)]
pub struct AttachmentsListResponse {
    #[allow(dead_code)]
    pub status: Option<i64>,
    #[serde(default)]
    pub attachments: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Upstream API returns null for some Tax fields.
    /// Deserialization must not fail on nulls.
    #[test]
    fn tax_deserializes_with_null_fields() {
        let json = r#"[
            {
                "key": "p_iva_21",
                "name": "IVA 21%",
                "amount": "21",
                "scope": "purchases",
                "group": "iva",
                "type": "percent"
            },
            {
                "key": "p_iva_0",
                "name": null,
                "amount": "0",
                "scope": "purchases",
                "group": "iva",
                "type": null
            }
        ]"#;
        let taxes: Vec<Tax> = serde_json::from_str(json).expect("should deserialize nulls");
        assert_eq!(taxes.len(), 2);
        // First tax: all fields present
        assert_eq!(taxes[0].key.as_deref(), Some("p_iva_21"));
        assert_eq!(taxes[0].name.as_deref(), Some("IVA 21%"));
        // Second tax: null fields become None
        assert_eq!(taxes[1].key.as_deref(), Some("p_iva_0"));
        assert_eq!(taxes[1].name, None);
        assert_eq!(taxes[1].tax_type, None);
    }

    /// Missing fields also deserialize to None (not just null).
    #[test]
    fn tax_deserializes_with_missing_fields() {
        let json = r#"{"key": "p_iva_21"}"#;
        let tax: Tax = serde_json::from_str(json).expect("should deserialize missing fields");
        assert_eq!(tax.key.as_deref(), Some("p_iva_21"));
        assert_eq!(tax.name, None);
        assert_eq!(tax.amount, None);
        assert_eq!(tax.scope, None);
        assert_eq!(tax.group, None);
        assert_eq!(tax.tax_type, None);
    }

    /// CreateResponse handles the envelope from all create endpoints.
    #[test]
    fn create_response_from_contact_create() {
        let json = r#"{"status": 1, "info": "Created", "id": "abc123"}"#;
        let resp: CreateResponse =
            serde_json::from_str(json).expect("should deserialize create response");
        assert_eq!(resp.id, "abc123");
        assert_eq!(resp.status, Some(1));
        assert_eq!(resp.invoice_num, None);
    }

    #[test]
    fn create_response_from_document_create() {
        let json = r#"{"status": 1, "id": "doc456", "invoiceNum": "P-001"}"#;
        let resp: CreateResponse =
            serde_json::from_str(json).expect("should deserialize create response");
        assert_eq!(resp.id, "doc456");
        assert_eq!(resp.status, Some(1));
        assert_eq!(resp.invoice_num.as_deref(), Some("P-001"));
    }

    /// Contact entity uses "id" (GET/list responses).
    #[test]
    fn contact_deserializes_get_response() {
        let json = r#"{"id": "xyz789", "name": "Test", "code": "NIF123"}"#;
        let contact: Contact = serde_json::from_str(json).expect("should deserialize get response");
        assert_eq!(contact.id.as_deref(), Some("xyz789"));
        assert_eq!(contact.name.as_deref(), Some("Test"));
        assert_eq!(contact.nif.as_deref(), Some("NIF123"));
    }

    /// Bug: Holded API returns integer 0 for string fields like type,
    /// paymentMethod, and postalCode. Deserialization must not crash.
    #[test]
    fn contact_deserializes_integer_string_fields() {
        let json = r#"{
            "id": "abc123",
            "name": "Bright!Tax",
            "code": "US12345",
            "type": 0,
            "billAddress": {
                "address": "123 Main St",
                "city": "New York",
                "postalCode": 10001,
                "province": "NY",
                "country": "US"
            },
            "defaults": {
                "paymentMethod": 0,
                "expensesAccountName": 0,
                "currency": 0,
                "language": 0,
                "accumulateInForm347": 0,
                "dueDays": 30
            }
        }"#;
        let contact: Contact =
            serde_json::from_str(json).expect("integer string fields should not crash");
        assert_eq!(contact.r#type.as_deref(), Some("0"));
        let addr = contact.bill_address.unwrap();
        assert_eq!(addr.postal_code.as_deref(), Some("10001"));
        let defaults = contact.defaults.unwrap();
        assert_eq!(defaults.payment_method.as_deref(), Some("0"));
        assert_eq!(defaults.expenses_account_name.as_deref(), Some("0"));
        assert_eq!(defaults.due_days, Some(30));
    }

    /// Document entity uses "id", "docNumber", "contact", "products".
    #[test]
    fn document_deserializes_get_response() {
        let json = r#"{"id": "doc789", "docNumber": "P-002", "contact": "c1", "date": 1700000000, "products": []}"#;
        let doc: Document = serde_json::from_str(json).expect("should deserialize get response");
        assert_eq!(doc.id, "doc789");
        assert_eq!(doc.invoice_num, "P-002");
        assert_eq!(doc.contact_id, "c1");
    }

    /// Bug 4: Holded API returns numeric total with floating-point error.
    /// Deserialization should round to 2dp for clean monetary values.
    #[test]
    fn document_deserializes_numeric_total_with_precision() {
        let json = r#"{
            "id": "doc001",
            "docNumber": "P-100",
            "contact": "c1",
            "date": 1700000000,
            "products": [],
            "total": 41.849999999999994
        }"#;
        let doc: Document =
            serde_json::from_str(json).expect("numeric total should deserialize to string");
        assert_eq!(doc.total.as_deref(), Some("41.85"));
    }

    /// String totals must still work.
    #[test]
    fn document_deserializes_string_total() {
        let json = r#"{
            "id": "doc002",
            "docNumber": "P-101",
            "contact": "c1",
            "date": 1700000000,
            "products": [],
            "total": "100.50"
        }"#;
        let doc: Document = serde_json::from_str(json).expect("string total should still work");
        assert_eq!(doc.total.as_deref(), Some("100.50"));
    }

    /// Null total should deserialize to None.
    #[test]
    fn document_deserializes_null_total() {
        let json = r#"{
            "id": "doc003",
            "docNumber": "P-102",
            "contact": "c1",
            "date": 1700000000,
            "products": [],
            "total": null
        }"#;
        let doc: Document =
            serde_json::from_str(json).expect("null total should deserialize to None");
        assert_eq!(doc.total, None);
    }

    /// Document with currency and currencyChange from a USD invoice
    #[test]
    fn document_deserializes_currency_change() {
        let json = r#"{
            "id": "doc-usd",
            "docNumber": "P-200",
            "contact": "c1",
            "date": 1700000000,
            "products": [],
            "currency": "USD",
            "currencyChange": 1.08,
            "subtotal": 445.06,
            "tax": 0
        }"#;
        let doc: Document =
            serde_json::from_str(json).expect("should deserialize USD invoice with currencyChange");
        assert_eq!(doc.currency.as_deref(), Some("USD"));
        assert_eq!(doc.currency_change.as_deref(), Some("1.08"));
        assert_eq!(doc.subtotal.as_deref(), Some("445.06"));
        assert_eq!(doc.tax_total.as_deref(), Some("0"));
    }

    /// PayDocumentResponse: successful payment
    #[test]
    fn pay_document_response_deserializes_success() {
        let json = r#"{
            "status": 1,
            "invoiceId": "doc123",
            "invoiceNum": "P-001",
            "paymentId": "pay456"
        }"#;
        let resp: PayDocumentResponse =
            serde_json::from_str(json).expect("should deserialize success response");
        assert_eq!(resp.status, Some(1));
        assert_eq!(resp.invoice_id.as_deref(), Some("doc123"));
        assert_eq!(resp.invoice_num.as_deref(), Some("P-001"));
        assert_eq!(resp.payment_id.as_deref(), Some("pay456"));
    }

    /// PayDocumentResponse with missing fields
    #[test]
    fn pay_document_response_deserializes_partial() {
        let json = r#"{"status": 0}"#;
        let resp: PayDocumentResponse =
            serde_json::from_str(json).expect("should deserialize partial response");
        assert_eq!(resp.status, Some(0));
        assert_eq!(resp.invoice_id, None);
        assert_eq!(resp.invoice_num, None);
        assert_eq!(resp.payment_id, None);
    }

    /// UpdateResponse: API may omit id field
    #[test]
    fn update_response_deserializes_without_id() {
        let json = r#"{"status": 1, "info": "Updated"}"#;
        let resp: UpdateResponse =
            serde_json::from_str(json).expect("should deserialize without id");
        assert_eq!(resp.status, Some(1));
        assert_eq!(resp.info.as_deref(), Some("Updated"));
        assert_eq!(resp.id, None);
    }

    /// Treasury: real API shape (id not _id, balance as number, accountNumber as number)
    #[test]
    fn treasury_deserializes_real_api_shape() {
        let json = r#"{
            "id": "t1",
            "name": "Caja",
            "type": "cash",
            "balance": 1234.56,
            "accountNumber": 572,
            "iban": "ES12345",
            "swift": null
        }"#;
        let t: Treasury = serde_json::from_str(json).expect("should match real API shape");
        assert_eq!(t.id, "t1");
        assert_eq!(t.name, "Caja");
        assert_eq!(t.treasury_type, "cash");
        assert_eq!(t.balance, "1234.56");
        assert_eq!(t.account_number.as_deref(), Some("572"));
        assert_eq!(t.iban.as_deref(), Some("ES12345"));
        assert_eq!(t.swift, None);
    }

    /// ExpensesAccount: real API shape (no desc field in API)
    #[test]
    fn expenses_account_deserializes_real_api_shape() {
        let json = r##"{
            "id": "ea1",
            "name": "Arrendamientos y cánones",
            "color": "#ff0000",
            "accountNum": 621
        }"##;
        let a: ExpensesAccount = serde_json::from_str(json).expect("should match real API shape");
        assert_eq!(a.id, "ea1");
        assert_eq!(a.name, "Arrendamientos y cánones");
        assert_eq!(a.account_number, 621);
    }

    /// Document items use API field names: price, units, account, discount
    #[test]
    fn document_item_deserializes_real_api_shape() {
        let json = r#"{
            "name": "Consultoría",
            "price": 100.50,
            "units": 2,
            "taxes": ["p_iva_21"],
            "account": "ea1",
            "discount": 10
        }"#;
        let item: DocumentItem =
            serde_json::from_str(json).expect("should match real API shape");
        assert_eq!(item.name, "Consultoría");
        assert_eq!(item.unit_price, "100.5");
        assert_eq!(item.qty, "2");
        assert_eq!(item.taxes.as_deref(), Some(&["p_iva_21".to_string()][..]));
        assert_eq!(item.accounting_account_id.as_deref(), Some("ea1"));
        assert_eq!(item.discount_percent.as_deref(), Some("10"));
    }
}
