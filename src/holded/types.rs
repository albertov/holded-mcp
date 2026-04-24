use serde::{Deserialize, Deserializer, Serialize};

// -- Serde helpers for Holded's inconsistent API --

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
            Ok(v.to_string())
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
            Ok(Some(v.to_string()))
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Contact {
    #[serde(rename = "_id")]
    pub id: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "code")]
    pub nif: Option<String>,
    #[serde(rename = "billAddress")]
    pub bill_address: Option<Address>,
    #[serde(rename = "taxOperation")]
    pub tax_operation: Option<String>,
    pub r#type: Option<String>,
    pub defaults: Option<ContactDefaults>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Address {
    pub address: Option<String>,
    pub city: Option<String>,
    #[serde(rename = "postalCode")]
    pub postal_code: Option<String>,
    pub province: Option<String>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ContactDefaults {
    #[serde(rename = "expensesAccountName")]
    pub expenses_account_name: Option<String>,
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

// -- Tax --

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tax {
    pub key: Option<String>,
    pub name: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub amount: Option<String>,
    pub scope: Option<String>,
    pub group: Option<String>,
    #[serde(rename = "type")]
    pub tax_type: Option<String>,
}

// -- Expenses Account --

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExpensesAccount {
    pub id: String,
    pub name: String,
    #[serde(rename = "desc")]
    pub description: String,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Document {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(rename = "invoiceNum")]
    pub invoice_num: String,
    #[serde(rename = "contactId")]
    pub contact_id: String,
    pub date: i64,
    #[serde(rename = "dueDate")]
    pub due_date: Option<i64>,
    #[serde(rename = "numSerieId")]
    pub num_serie_id: Option<String>,
    #[serde(default, deserialize_with = "option_string_or_number")]
    pub total: Option<String>,
    pub status: Option<i64>,
    pub items: Vec<DocumentItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DocumentItem {
    pub name: String,
    #[serde(rename = "subtotal", deserialize_with = "string_or_number")]
    pub unit_price: String,
    #[serde(deserialize_with = "string_or_number")]
    pub qty: String,
    pub taxes: Option<Vec<String>>,
    #[serde(rename = "accountingAccountId")]
    pub accounting_account_id: Option<String>,
    #[serde(
        rename = "discountPercent",
        default,
        deserialize_with = "option_string_or_number"
    )]
    pub discount_percent: Option<String>,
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewDocumentItem {
    pub name: String,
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
    #[serde(rename = "discountPercent", skip_serializing_if = "Option::is_none")]
    pub discount_percent: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ListDocumentsParams {
    pub date_from: Option<i64>,
    pub date_to: Option<i64>,
    pub paid: Option<i64>,
    pub contact_id: Option<String>,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NumberingSeries {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    #[serde(rename = "format")]
    pub format_pattern: String,
    #[serde(rename = "lastUsed")]
    pub last_used: i64,
    #[serde(rename = "type")]
    pub series_type: String,
}

// -- Treasury --

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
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
    pub iban: Option<String>,
    pub swift: Option<String>,
    pub bank: Option<String>,
    #[serde(rename = "bankname")]
    pub bank_name: Option<String>,
}

// -- Payment --

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Payment {
    pub id: String,
    #[serde(rename = "documentId")]
    pub document_id: String,
    pub date: i64,
    #[serde(rename = "amount", deserialize_with = "string_or_number")]
    pub amount: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPayment {
    #[serde(rename = "documentId")]
    pub document_id: String,
    pub date: i64,
    pub amount: String,
    pub treasury: String,
    #[serde(rename = "desc", skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

// -- Create Response --
//
// All Holded create endpoints return a small envelope:
//   {"status": 1, "id": "...", "invoiceNum": "..."}
// Note: "id" (no underscore), unlike GET/list which returns "_id".

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CreateResponse {
    pub id: String,
    pub status: Option<i64>,
    #[serde(rename = "invoiceNum")]
    pub invoice_num: Option<String>,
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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateResponse {
    pub id: String,
    pub status: Option<i64>,
    pub info: Option<String>,
}

// -- PDF Response --

#[derive(Debug, Clone, Deserialize)]
pub struct PdfResponse {
    pub status: Option<i64>,
    pub data: String,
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

    /// Contact entity uses _id only (GET/list responses).
    #[test]
    fn contact_deserializes_get_response() {
        let json = r#"{"_id": "xyz789", "name": "Test", "code": "NIF123"}"#;
        let contact: Contact = serde_json::from_str(json).expect("should deserialize get response");
        assert_eq!(contact.id.as_deref(), Some("xyz789"));
        assert_eq!(contact.name.as_deref(), Some("Test"));
        assert_eq!(contact.nif.as_deref(), Some("NIF123"));
    }

    /// Document entity uses _id only (GET/list responses).
    #[test]
    fn document_deserializes_get_response() {
        let json =
            r#"{"_id": "doc789", "invoiceNum": "P-002", "contactId": "c1", "date": 1700000000}"#;
        let doc: Document = serde_json::from_str(json).expect("should deserialize get response");
        assert_eq!(doc.id, "doc789");
        assert_eq!(doc.invoice_num, "P-002");
    }

    /// Bug 2: Holded API returns numeric total (41.849999999999994) where
    /// our type expects a string. Deserialization must accept both.
    #[test]
    fn document_deserializes_numeric_total() {
        let json = r#"{
            "_id": "doc001",
            "invoiceNum": "P-100",
            "contactId": "c1",
            "date": 1700000000,
            "total": 41.849999999999994
        }"#;
        let doc: Document =
            serde_json::from_str(json).expect("numeric total should deserialize to string");
        assert_eq!(doc.total.as_deref(), Some("41.849999999999994"));
    }

    /// String totals must still work.
    #[test]
    fn document_deserializes_string_total() {
        let json = r#"{
            "_id": "doc002",
            "invoiceNum": "P-101",
            "contactId": "c1",
            "date": 1700000000,
            "total": "100.50"
        }"#;
        let doc: Document = serde_json::from_str(json).expect("string total should still work");
        assert_eq!(doc.total.as_deref(), Some("100.50"));
    }

    /// Null total should deserialize to None.
    #[test]
    fn document_deserializes_null_total() {
        let json = r#"{
            "_id": "doc003",
            "invoiceNum": "P-102",
            "contactId": "c1",
            "date": 1700000000,
            "total": null
        }"#;
        let doc: Document =
            serde_json::from_str(json).expect("null total should deserialize to None");
        assert_eq!(doc.total, None);
    }

    /// Payment amount can come back as a number from the API.
    #[test]
    fn payment_deserializes_numeric_amount() {
        let json = r#"{"id": "pay001", "documentId": "doc1", "date": 1700000000, "amount": 41.86}"#;
        let payment: Payment =
            serde_json::from_str(json).expect("numeric amount should deserialize to string");
        assert_eq!(payment.amount, "41.86");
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

    /// ExpensesAccount: real API shape (id not _id, accountNum as number, no desc)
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
}
