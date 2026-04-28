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

// ============================================================
// Contact Response (GET /contacts, GET /contacts/{id})
// Schema: api-docs/list-contacts-1.md, api-docs/get-contact-1.md
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactResponse {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub custom_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "code", default)]
    pub nif: Option<String>,
    #[serde(default)]
    pub trade_name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub mobile: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub r#type: Option<String>,
    #[serde(default)]
    pub iban: Option<String>,
    #[serde(default)]
    pub swift: Option<String>,
    #[serde(default)]
    pub client_record: Option<serde_json::Value>,
    #[serde(default)]
    pub supplier_record: Option<serde_json::Value>,
    #[serde(rename = "billAddress", default)]
    pub bill_address: Option<BillAddressResponse>,
    #[serde(default)]
    pub defaults: Option<ContactResponseDefaults>,
    #[serde(default)]
    pub social_networks: Option<SocialNetworks>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub notes: Option<Vec<ContactNote>>,
    #[serde(default)]
    pub contact_persons: Option<Vec<ContactPerson>>,
    #[serde(default)]
    pub shipping_addresses: Option<Vec<ShippingAddressResponse>>,
    #[serde(default)]
    pub custom_fields: Option<Vec<CustomField>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillAddressResponse {
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub postal_code: Option<String>,
    #[serde(default)]
    pub province: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub info: Option<String>,
}

/// Response defaults shape — different field names from create/update.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ContactResponseDefaults {
    #[serde(default)]
    pub sales_channel: Option<serde_json::Value>,
    #[serde(default)]
    pub expenses_account: Option<serde_json::Value>,
    #[serde(default)]
    pub due_days: Option<serde_json::Value>,
    #[serde(default)]
    pub payment_method: Option<serde_json::Value>,
    #[serde(default)]
    pub discount: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub language: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub currency: Option<String>,
    #[serde(default)]
    pub tax: Option<String>,
    #[serde(default)]
    pub retention: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingAddressResponse {
    #[serde(default)]
    pub shipping_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub postal_code: Option<String>,
    #[serde(default)]
    pub province: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub private_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactNote {
    #[serde(default)]
    pub note_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub updated_at: Option<serde_json::Value>,
    #[serde(default)]
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactPerson {
    #[serde(default)]
    pub person_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub job: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub send_documents_by_default: Option<bool>,
    #[serde(default)]
    pub linkedin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomField {
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
}

// ============================================================
// New Contact (POST /contacts)
// Schema: api-docs/create-contact-1.md
// ============================================================

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewContact {
    pub r#type: String,
    pub code: String,
    pub name: String,
    #[serde(rename = "CustomId", skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mobile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isperson: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iban: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swift: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sepa_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(rename = "taxOperation", skip_serializing_if = "Option::is_none")]
    pub tax_operation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sepa_date: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_record: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supplier_record: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bill_address: Option<BillAddressCreate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering_series: Option<ContactNumberingSeries>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping_addresses: Option<Vec<ShippingAddressCreate>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defaults: Option<NewContactDefaults>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub social_networks: Option<SocialNetworks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Single note string (not array — response uses array of NoteObj).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_persons: Option<Vec<NewContactPerson>>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BillAddressCreate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub province: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NewContactDefaults {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expenses_account_record: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expenses_account_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sales_account_record: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sales_account_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_days: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sales_tax: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sales_taxes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purchases_tax: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purchases_taxes: Option<Vec<String>>,
    /// "Yes" or "No"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accumulate_in_form347: Option<String>,
    /// Valid payment method ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discount: Option<i64>,
    /// Currency ISO code in lowercase (e.g. eur, usd)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Language code: es, en, fr, de, it, ca, eu
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_trade_name_on_docs: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_country_on_docs: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingAddressCreate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub province: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// Singular "note" (not "notes").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Singular "privateNote" (not "privateNotes").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_note: Option<String>,
}

/// Contact person for CREATE — minimal fields (response has more).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewContactPerson {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

// ============================================================
// Shared (CREATE / UPDATE)
// ============================================================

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

// ============================================================
// Update Contact (PUT /contacts/{contactId})
// Schema: api-docs/update-contact-1.md
// ============================================================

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
    pub bill_address: Option<BillAddressUpdate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping_addresses: Option<Vec<ShippingAddressUpdate>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defaults: Option<UpdateContactDefaults>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub social_networks: Option<SocialNetworks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering_series: Option<ContactNumberingSeries>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BillAddressUpdate {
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
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateContactDefaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expenses_account_record: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expenses_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_account_record: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_tax: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchases_tax: Option<i64>,
    /// "Yes" or "No"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accumulate_in_form347: Option<String>,
    /// Valid payment method ID
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount: Option<i64>,
    /// Currency ISO code in lowercase (e.g. eur, usd)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Language code: es, en, fr, de, it, ca, eu
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_trade_name_on_docs: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_country_on_docs: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippingAddressUpdate {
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
    /// Plural "notes" (create uses singular "note").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Singular "privateNote".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_note: Option<String>,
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
    #[serde(rename = "docNumber", default)]
    pub invoice_num: Option<String>,
    #[serde(rename = "contact", default)]
    pub contact_id: Option<String>,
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
    #[serde(default)]
    pub name: Option<String>,
    #[serde(
        rename = "price",
        default,
        deserialize_with = "option_string_or_number"
    )]
    pub unit_price: Option<String>,
    #[serde(
        rename = "units",
        default,
        deserialize_with = "option_string_or_number"
    )]
    pub qty: Option<String>,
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
    #[serde(rename = "tax", default, deserialize_with = "option_string_or_number")]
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
    #[serde(rename = "expAccountId", skip_serializing_if = "Option::is_none")]
    pub exp_account_id: Option<String>,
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

    /// ContactResponse: minimal GET/list response.
    #[test]
    fn contact_response_deserializes_minimal() {
        let json = r#"{"id": "xyz789", "name": "Test", "code": "NIF123"}"#;
        let contact: ContactResponse =
            serde_json::from_str(json).expect("should deserialize get response");
        assert_eq!(contact.id.as_deref(), Some("xyz789"));
        assert_eq!(contact.name.as_deref(), Some("Test"));
        assert_eq!(contact.nif.as_deref(), Some("NIF123"));
    }

    /// ContactResponse: Holded API returns integer 0 for string fields.
    #[test]
    fn contact_response_handles_integer_string_fields() {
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
                "dueDays": 30,
                "currency": 0,
                "language": 0
            }
        }"#;
        let contact: ContactResponse =
            serde_json::from_str(json).expect("integer string fields should not crash");
        assert_eq!(contact.r#type.as_deref(), Some("0"));
        let addr = contact.bill_address.unwrap();
        assert_eq!(addr.postal_code.as_deref(), Some("10001"));
        let defaults = contact.defaults.unwrap();
        assert_eq!(defaults.payment_method, Some(serde_json::json!(0)));
        assert_eq!(defaults.due_days, Some(serde_json::json!(30)));
        assert_eq!(defaults.currency.as_deref(), Some("0"));
        assert_eq!(defaults.language.as_deref(), Some("0"));
    }

    /// ContactResponse: full API example from list-contacts-1.md docs.
    #[test]
    fn contact_response_deserializes_full_api_example() {
        let json = r#"{
            "id": "5aaa43d35b7064002613c048",
            "customId": "myReferenceId",
            "name": "Custom Tech Inc.",
            "code": "B3737387",
            "tradeName": "Mapple",
            "email": "email@mapple.com",
            "mobile": "63738383",
            "phone": "3949494",
            "type": "client",
            "iban": "ES436677378638786",
            "swift": "",
            "clientRecord": 0,
            "supplierRecord": 0,
            "billAddress": {
                "address": "Carrer del Mar",
                "city": "Barcelona",
                "postalCode": 8767,
                "province": "Barcelona",
                "country": "Spain",
                "countryCode": "ES",
                "info": "Random info"
            },
            "defaults": {
                "salesChannel": 0,
                "expensesAccount": 0,
                "dueDays": 3,
                "paymentMethod": 0,
                "discount": 45,
                "language": "fr",
                "currency": "eur",
                "tax": "default",
                "retention": "default"
            },
            "socialNetworks": {
                "website": "www.mapple.com"
            },
            "tags": ["tag", "otherTag"],
            "notes": [
                {
                    "noteId": "5aba2365c5d43800316b2a53",
                    "name": "My first note",
                    "description": "An important note",
                    "color": "primary",
                    "updatedAt": 1522148197,
                    "userId": "5a05cc5a60cea100094baf22"
                }
            ],
            "contactPersons": [
                {
                    "personId": "5aba40fdc5d43800316b2a55",
                    "name": "Pep",
                    "job": "Ito",
                    "phone": "966",
                    "email": "noway@frog.com",
                    "sendDocumentsByDefault": true,
                    "linkedin": "no link"
                }
            ],
            "shippingAddresses": [
                {
                    "shippingId": "5aba4147c5d43800342fc4a3",
                    "name": "Mapple shipping address",
                    "address": "c/Lafranch",
                    "city": "Vilafranca del Monport",
                    "postalCode": 899,
                    "province": "Barcelona",
                    "country": "Spain",
                    "countryCode": "ES",
                    "notes": "A public note",
                    "privateNotes": "This is a private note"
                }
            ],
            "customFields": [
                {"field": "FieldOne", "value": "valueOne"}
            ]
        }"#;
        let c: ContactResponse =
            serde_json::from_str(json).expect("full API example should deserialize");
        assert_eq!(c.id.as_deref(), Some("5aaa43d35b7064002613c048"));
        assert_eq!(c.custom_id.as_deref(), Some("myReferenceId"));
        assert_eq!(c.name.as_deref(), Some("Custom Tech Inc."));
        assert_eq!(c.nif.as_deref(), Some("B3737387"));
        assert_eq!(c.trade_name.as_deref(), Some("Mapple"));
        assert_eq!(c.r#type.as_deref(), Some("client"));
        assert_eq!(c.client_record, Some(serde_json::json!(0)));
        assert_eq!(c.supplier_record, Some(serde_json::json!(0)));

        let addr = c.bill_address.unwrap();
        assert_eq!(addr.postal_code.as_deref(), Some("8767"));
        assert_eq!(addr.country_code.as_deref(), Some("ES"));
        assert_eq!(addr.info.as_deref(), Some("Random info"));

        let d = c.defaults.unwrap();
        assert_eq!(d.sales_channel, Some(serde_json::json!(0)));
        assert_eq!(d.expenses_account, Some(serde_json::json!(0)));
        assert_eq!(d.due_days, Some(serde_json::json!(3)));
        assert_eq!(d.payment_method, Some(serde_json::json!(0)));
        assert_eq!(d.discount, Some(serde_json::json!(45)));
        assert_eq!(d.language.as_deref(), Some("fr"));
        assert_eq!(d.currency.as_deref(), Some("eur"));
        assert_eq!(d.tax.as_deref(), Some("default"));
        assert_eq!(d.retention.as_deref(), Some("default"));

        let notes = c.notes.unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(
            notes[0].note_id.as_deref(),
            Some("5aba2365c5d43800316b2a53")
        );

        let persons = c.contact_persons.unwrap();
        assert_eq!(persons.len(), 1);
        assert_eq!(persons[0].name.as_deref(), Some("Pep"));
        assert_eq!(persons[0].send_documents_by_default, Some(true));

        let shipping = c.shipping_addresses.unwrap();
        assert_eq!(shipping.len(), 1);
        assert_eq!(
            shipping[0].shipping_id.as_deref(),
            Some("5aba4147c5d43800342fc4a3")
        );
        assert_eq!(shipping[0].postal_code.as_deref(), Some("899"));

        let custom = c.custom_fields.unwrap();
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].field.as_deref(), Some("FieldOne"));
    }

    /// ContactResponse: unknown fields in defaults are silently skipped.
    /// This is the original bug — salesTax/salesTaxes from the create schema
    /// appearing in responses no longer crashes because ContactResponseDefaults
    /// doesn't have those fields.
    #[test]
    fn contact_response_ignores_unknown_defaults_fields() {
        let json = r#"{
            "id": "bug-contact",
            "defaults": {
                "salesChannel": 0,
                "dueDays": 30,
                "salesTax": 0,
                "salesTaxes": ["tax1", "tax2"],
                "purchasesTax": 0,
                "purchasesTaxes": ["tax3"]
            }
        }"#;
        let c: ContactResponse =
            serde_json::from_str(json).expect("unknown defaults fields should be skipped");
        let d = c.defaults.unwrap();
        assert_eq!(d.sales_channel, Some(serde_json::json!(0)));
        assert_eq!(d.due_days, Some(serde_json::json!(30)));
        // salesTax, salesTaxes, purchasesTax, purchasesTaxes are silently ignored
    }

    /// NewContact serializes to the create-contact schema.
    #[test]
    fn new_contact_serializes_create_schema() {
        let contact = NewContact {
            r#type: "supplier".to_string(),
            code: "B12345".to_string(),
            name: "Test Corp".to_string(),
            custom_id: None,
            email: None,
            mobile: None,
            phone: None,
            isperson: None,
            iban: None,
            swift: None,
            sepa_ref: None,
            group_id: None,
            tax_operation: Some("general".to_string()),
            sepa_date: None,
            client_record: None,
            supplier_record: None,
            bill_address: Some(BillAddressCreate {
                address: Some("Calle Mayor 1".to_string()),
                city: Some("Madrid".to_string()),
                postal_code: Some("28001".to_string()),
                province: None,
                country: Some("Spain".to_string()),
            }),
            numbering_series: None,
            shipping_addresses: None,
            defaults: Some(NewContactDefaults {
                expenses_account_name: Some("Gastos".to_string()),
                sales_taxes: Some(vec!["tax1".to_string()]),
                ..Default::default()
            }),
            social_networks: None,
            tags: None,
            note: None,
            contact_persons: None,
        };
        let json: serde_json::Value = serde_json::to_value(&contact).unwrap();
        assert_eq!(json["type"], "supplier");
        assert_eq!(json["code"], "B12345");
        assert_eq!(json["taxOperation"], "general");
        assert_eq!(json["billAddress"]["postalCode"], "28001");
        assert_eq!(json["defaults"]["expensesAccountName"], "Gastos");
        assert_eq!(json["defaults"]["salesTaxes"], serde_json::json!(["tax1"]));
        // Fields not in create schema should be absent
        assert!(
            json.get("billAddress")
                .unwrap()
                .get("countryCode")
                .is_none()
        );
        assert!(json.get("billAddress").unwrap().get("info").is_none());
    }

    /// UpdateContact serializes to the update-contact schema.
    #[test]
    fn update_contact_serializes_update_schema() {
        let update = UpdateContact {
            name: Some("Updated Corp".to_string()),
            code: None,
            trade_name: None,
            email: None,
            mobile: None,
            phone: None,
            contact_type: None,
            isperson: None,
            iban: None,
            swift: None,
            sepa_ref: None,
            sepa_date: None,
            client_record: None,
            supplier_record: None,
            group_id: None,
            tax_operation: None,
            bill_address: Some(BillAddressUpdate {
                address: Some("New Street 5".to_string()),
                country_code: Some("ES".to_string()),
                ..Default::default()
            }),
            shipping_addresses: None,
            defaults: Some(UpdateContactDefaults {
                due_days: Some(30),
                ..Default::default()
            }),
            social_networks: None,
            numbering_series: None,
        };
        let json: serde_json::Value = serde_json::to_value(&update).unwrap();
        assert_eq!(json["name"], "Updated Corp");
        assert_eq!(json["billAddress"]["address"], "New Street 5");
        assert_eq!(json["billAddress"]["countryCode"], "ES");
        assert_eq!(json["defaults"]["dueDays"], 30);
        // None fields should be absent (skip_serializing_if)
        assert!(json.get("code").is_none());
        // Update schema has no salesTaxes/purchasesTaxes
        assert!(json.get("defaults").unwrap().get("salesTaxes").is_none());
    }

    /// Document entity uses "id", "docNumber", "contact", "products".
    #[test]
    fn document_deserializes_get_response() {
        let json = r#"{"id": "doc789", "docNumber": "P-002", "contact": "c1", "date": 1700000000, "products": []}"#;
        let doc: Document = serde_json::from_str(json).expect("should deserialize get response");
        assert_eq!(doc.id, "doc789");
        assert_eq!(doc.invoice_num.as_deref(), Some("P-002"));
        assert_eq!(doc.contact_id.as_deref(), Some("c1"));
    }

    /// Orphaned documents (contact deleted) return null for `contact`.
    #[test]
    fn document_deserializes_null_contact() {
        let json = r#"{"id": "doc789", "docNumber": "P-002", "contact": null, "date": 1700000000, "products": []}"#;
        let doc: Document = serde_json::from_str(json).expect("null contact should deserialize");
        assert_eq!(doc.contact_id, None);
    }

    /// Documents with missing `contact` field also deserialize.
    #[test]
    fn document_deserializes_absent_contact() {
        let json = r#"{"id": "doc789", "docNumber": "P-002", "date": 1700000000, "products": []}"#;
        let doc: Document = serde_json::from_str(json).expect("absent contact should deserialize");
        assert_eq!(doc.contact_id, None);
    }

    /// Draft documents may have null docNumber.
    #[test]
    fn document_deserializes_null_invoice_num() {
        let json = r#"{"id": "doc789", "docNumber": null, "contact": "c1", "date": 1700000000, "products": []}"#;
        let doc: Document = serde_json::from_str(json).expect("null docNumber should deserialize");
        assert_eq!(doc.invoice_num, None);
    }

    /// Items with null name should deserialize.
    #[test]
    fn document_item_deserializes_null_name() {
        let json = r#"{"id": "d1", "docNumber": "P-1", "contact": "c1", "date": 1700000000,
            "products": [{"name": null, "price": "10.00", "units": "1"}]}"#;
        let doc: Document = serde_json::from_str(json).expect("null item name should deserialize");
        assert_eq!(doc.items[0].name, None);
    }

    /// Items with null price/units should deserialize.
    #[test]
    fn document_item_deserializes_null_price_and_units() {
        let json = r#"{"id": "d1", "docNumber": "P-1", "contact": "c1", "date": 1700000000,
            "products": [{"name": "Svc", "price": null, "units": null}]}"#;
        let doc: Document =
            serde_json::from_str(json).expect("null price/units should deserialize");
        assert_eq!(doc.items[0].unit_price, None);
        assert_eq!(doc.items[0].qty, None);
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
        let item: DocumentItem = serde_json::from_str(json).expect("should match real API shape");
        assert_eq!(item.name.as_deref(), Some("Consultoría"));
        assert_eq!(item.unit_price.as_deref(), Some("100.5"));
        assert_eq!(item.qty.as_deref(), Some("2"));
        assert_eq!(item.taxes.as_deref(), Some(&["p_iva_21".to_string()][..]));
        assert_eq!(item.accounting_account_id.as_deref(), Some("ea1"));
        assert_eq!(item.discount_percent.as_deref(), Some("10"));
    }
}
