// Classification logic — pure functions for LSI categorization.

use rust_decimal::Decimal;

use crate::lsi::types::{
    ExemptOperation, InvoiceType, NifType, OperationKey, Qualification, Quarter, Sheet,
};

/// EU member state ISO 3166-1 alpha-2 codes (excluding ES).
pub const EU_COUNTRIES: &[&str] = &[
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "FI", "FR", "GR", "HR", "HU", "IE", "IT", "LT",
    "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

/// Check if a NIF looks like a Spanish NIF/CIF/NIE pattern.
///
/// Spanish tax IDs are exactly 9 characters:
/// - NIF: 8 digits + 1 letter (e.g. 12345678Z)
/// - CIF: 1 letter (A-H,J,N,P-S,U,V,W) + 7 digits + 1 check char (e.g. B12345678)
/// - NIE: X/Y/Z + 7 digits + 1 letter (e.g. X1234567L)
pub fn is_spanish_nif(nif: &str) -> bool {
    if nif.len() != 9 {
        return false;
    }
    let first = nif.as_bytes()[0];
    matches!(first, b'0'..=b'9' | b'A'..=b'H' | b'J' | b'N' | b'P'..=b'S' | b'U' | b'V' | b'W' | b'X' | b'Y' | b'Z')
}

/// Classify a contact's NIF into (NifType, country_code, identification).
///
/// Logic:
/// - If country_code is "ES" or NIF looks Spanish → Spanish
/// - If country_code is in EU → EuVat
/// - Otherwise → Foreign
pub fn classify_nif(nif: &str, country_code: &str) -> (NifType, String, String) {
    let cc = country_code.to_uppercase();

    if cc == "ES" || (cc.is_empty() && is_spanish_nif(nif)) {
        return (NifType::Spanish, String::new(), nif.to_string());
    }

    if EU_COUNTRIES.contains(&cc.as_str()) {
        return (NifType::EuVat, cc, nif.to_string());
    }

    (NifType::Foreign, cc, nif.to_string())
}

/// Classify the Clave de Operación, which is **sheet-aware**.
///
/// EXPEDIDAS:
///   - ES → 01
///   - non-EU + 0% → 02 (export)
///   - EU → 01 (intra-community uses E5 exempt, NOT code 09)
///
/// RECIBIDAS:
///   - ES → 01
///   - EU + NIF-IVA → 09 (intra-community acquisition)
///   - else → 01
pub fn classify_operation_key(
    sheet: Sheet,
    country_code: &str,
    nif_type: NifType,
    has_zero_tax: bool,
) -> OperationKey {
    let cc = country_code.to_uppercase();

    match sheet {
        Sheet::Expedidas => {
            if cc == "ES" || cc.is_empty() {
                return OperationKey::General;
            }
            if !EU_COUNTRIES.contains(&cc.as_str()) && has_zero_tax {
                return OperationKey::Export;
            }
            // EU or non-EU with tax: general (intra-community uses E5, not code 09)
            OperationKey::General
        }
        Sheet::Recibidas => {
            if cc == "ES" || cc.is_empty() {
                return OperationKey::General;
            }
            if EU_COUNTRIES.contains(&cc.as_str()) && nif_type == NifType::EuVat {
                return OperationKey::IntraCommunityAcquisition;
            }
            OperationKey::General
        }
    }
}

/// Classify Calificación and Operación Exenta (EXPEDIDAS only).
///
/// Returns (Option<Qualification>, Option<ExemptOperation>).
/// - Domestic with tax > 0% → (S1, None)
/// - EU intra-community → (None, E5) — exempt delivery art. 25
/// - Export → (None, None) — no calificación for exports
/// - 0% tax domestic → (S1, None) — still sujeta but at 0%
pub fn classify_qualification(
    operation_key: OperationKey,
    iva_rate: Decimal,
    country_code: &str,
    nif_type: NifType,
) -> (Option<Qualification>, Option<ExemptOperation>) {
    let cc = country_code.to_uppercase();

    // Intra-community sale (EU, not ES)
    if EU_COUNTRIES.contains(&cc.as_str()) && nif_type == NifType::EuVat {
        return (None, Some(ExemptOperation::E5));
    }

    // Export to non-EU
    if operation_key == OperationKey::Export {
        return (None, None);
    }

    // Domestic: sujeta
    if iva_rate > Decimal::ZERO {
        (Some(Qualification::S1), None)
    } else {
        // 0% IVA domestic — still S1 (sujeta, no exenta)
        (Some(Qualification::S1), None)
    }
}

/// Map Holded document type string to InvoiceType.
pub fn classify_invoice_type(holded_doc_type: &str) -> InvoiceType {
    match holded_doc_type {
        "creditnote" | "purchaserefund" => InvoiceType::R1,
        _ => InvoiceType::F1,
    }
}

/// Check if an expenses account is for investment goods (PGC 21x or 22x).
pub fn is_investment_good(account_number: i64) -> bool {
    let prefix = account_number / 10_000; // Get first 2 digits of 6-digit account
    // For shorter account numbers, adjust
    let leading = if account_number >= 100_000 {
        account_number / 10_000
    } else if account_number >= 10_000 {
        account_number / 1_000
    } else if account_number >= 1_000 {
        account_number / 100
    } else {
        prefix
    };
    leading == 21 || leading == 22
}

/// Parse a docNumber into (serie, numero).
///
/// If the docNumber contains a separator (last '-'), split there.
/// Otherwise, the entire string is the numero with empty serie.
pub fn parse_doc_number(doc_number: &str) -> (String, String) {
    if let Some(pos) = doc_number.rfind('-') {
        let serie = &doc_number[..pos];
        let numero = &doc_number[pos + 1..];
        (serie.to_string(), numero.to_string())
    } else {
        (String::new(), doc_number.to_string())
    }
}

/// Map a month (1-12) to a fiscal quarter.
pub fn quarter_from_month(month: u32) -> Quarter {
    match month {
        1..=3 => Quarter::Q1,
        4..=6 => Quarter::Q2,
        7..=9 => Quarter::Q3,
        _ => Quarter::Q4,
    }
}

/// Remove filesystem-unsafe characters from a filename.
pub fn sanitize_filename(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect()
}

/// Map expenses account number prefix to AEAT concepto de gasto code.
pub fn concepto_gasto_from_account(account_number: i64) -> &'static str {
    let prefix = if account_number >= 100_000 {
        account_number / 100 // 6-digit → first 4 digits (e.g. 600100 → 6001)
    } else if account_number >= 10_000 {
        account_number / 10 // 5-digit → first 4 digits
    } else {
        account_number // already short
    };

    // Match on the leading 3 digits for category
    let cat3 = prefix / 10; // trim to 3-digit prefix
    let cat3 = if cat3 > 999 { cat3 / 10 } else { cat3 };

    match cat3 {
        600 => "G01", // Compras
        621 => "G12", // Arrendamientos y cánones
        623 => "G13", // Reparaciones y conservación
        629 => "G22", // Otros servicios exteriores
        _ => "G01",   // Default
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    // -- is_spanish_nif --

    #[test]
    fn spanish_nif_personal() {
        assert!(is_spanish_nif("12345678Z"));
    }

    #[test]
    fn spanish_cif() {
        assert!(is_spanish_nif("B12345678"));
    }

    #[test]
    fn spanish_nie() {
        assert!(is_spanish_nif("X1234567L"));
    }

    #[test]
    fn foreign_nif_not_spanish() {
        assert!(!is_spanish_nif("FR12345678901"));
    }

    #[test]
    fn empty_nif_not_spanish() {
        assert!(!is_spanish_nif(""));
    }

    // -- classify_nif --

    #[test]
    fn classify_nif_spanish() {
        let (nif_type, pais, id) = classify_nif("B12345678", "ES");
        assert_eq!(nif_type, NifType::Spanish);
        assert!(pais.is_empty());
        assert_eq!(id, "B12345678");
    }

    #[test]
    fn classify_nif_eu() {
        let (nif_type, pais, id) = classify_nif("FR12345678901", "FR");
        assert_eq!(nif_type, NifType::EuVat);
        assert_eq!(pais, "FR");
        assert_eq!(id, "FR12345678901");
    }

    #[test]
    fn classify_nif_non_eu() {
        let (nif_type, pais, _) = classify_nif("123456", "US");
        assert_eq!(nif_type, NifType::Foreign);
        assert_eq!(pais, "US");
    }

    #[test]
    fn classify_nif_empty_country_spanish_pattern() {
        let (nif_type, _, _) = classify_nif("B12345678", "");
        assert_eq!(nif_type, NifType::Spanish);
    }

    // -- classify_operation_key --

    #[test]
    fn op_key_expedidas_domestic() {
        let key = classify_operation_key(Sheet::Expedidas, "ES", NifType::Spanish, false);
        assert_eq!(key, OperationKey::General);
    }

    #[test]
    fn op_key_expedidas_export() {
        let key = classify_operation_key(Sheet::Expedidas, "US", NifType::Foreign, true);
        assert_eq!(key, OperationKey::Export);
    }

    #[test]
    fn op_key_expedidas_eu_not_09() {
        // EU in EXPEDIDAS should be 01, NOT 09
        let key = classify_operation_key(Sheet::Expedidas, "FR", NifType::EuVat, false);
        assert_eq!(key, OperationKey::General);
    }

    #[test]
    fn op_key_recibidas_domestic() {
        let key = classify_operation_key(Sheet::Recibidas, "ES", NifType::Spanish, false);
        assert_eq!(key, OperationKey::General);
    }

    #[test]
    fn op_key_recibidas_eu_intra_community() {
        let key = classify_operation_key(Sheet::Recibidas, "FR", NifType::EuVat, false);
        assert_eq!(key, OperationKey::IntraCommunityAcquisition);
    }

    #[test]
    fn op_key_recibidas_non_eu() {
        let key = classify_operation_key(Sheet::Recibidas, "US", NifType::Foreign, false);
        assert_eq!(key, OperationKey::General);
    }

    // -- classify_qualification --

    #[test]
    fn qualification_domestic_with_tax() {
        let (q, e) = classify_qualification(
            OperationKey::General,
            Decimal::new(21, 0),
            "ES",
            NifType::Spanish,
        );
        assert_eq!(q, Some(Qualification::S1));
        assert_eq!(e, None);
    }

    #[test]
    fn qualification_eu_intra_community() {
        let (q, e) =
            classify_qualification(OperationKey::General, Decimal::ZERO, "FR", NifType::EuVat);
        assert_eq!(q, None);
        assert_eq!(e, Some(ExemptOperation::E5));
    }

    #[test]
    fn qualification_export() {
        let (q, e) =
            classify_qualification(OperationKey::Export, Decimal::ZERO, "US", NifType::Foreign);
        assert_eq!(q, None);
        assert_eq!(e, None);
    }

    // -- classify_invoice_type --

    #[test]
    fn invoice_type_normal() {
        assert_eq!(classify_invoice_type("invoice"), InvoiceType::F1);
    }

    #[test]
    fn invoice_type_credit_note() {
        assert_eq!(classify_invoice_type("creditnote"), InvoiceType::R1);
    }

    #[test]
    fn invoice_type_purchase() {
        assert_eq!(classify_invoice_type("purchase"), InvoiceType::F1);
    }

    #[test]
    fn invoice_type_purchase_refund() {
        assert_eq!(classify_invoice_type("purchaserefund"), InvoiceType::R1);
    }

    // -- is_investment_good --

    #[test]
    fn investment_good_21x() {
        assert!(is_investment_good(217000));
    }

    #[test]
    fn investment_good_22x() {
        assert!(is_investment_good(220000));
    }

    #[test]
    fn not_investment_600x() {
        assert!(!is_investment_good(600100));
    }

    #[test]
    fn not_investment_621x() {
        assert!(!is_investment_good(621000));
    }

    // -- parse_doc_number --

    #[test]
    fn parse_doc_number_with_separator() {
        let (serie, numero) = parse_doc_number("F2025-042");
        assert_eq!(serie, "F2025");
        assert_eq!(numero, "042");
    }

    #[test]
    fn parse_doc_number_no_separator() {
        let (serie, numero) = parse_doc_number("12345");
        assert!(serie.is_empty());
        assert_eq!(numero, "12345");
    }

    #[test]
    fn parse_doc_number_multiple_separators() {
        let (serie, numero) = parse_doc_number("COMP-2025-003");
        assert_eq!(serie, "COMP-2025");
        assert_eq!(numero, "003");
    }

    // -- quarter_from_month --

    #[test]
    fn quarters() {
        assert_eq!(quarter_from_month(1), Quarter::Q1);
        assert_eq!(quarter_from_month(3), Quarter::Q1);
        assert_eq!(quarter_from_month(4), Quarter::Q2);
        assert_eq!(quarter_from_month(6), Quarter::Q2);
        assert_eq!(quarter_from_month(7), Quarter::Q3);
        assert_eq!(quarter_from_month(9), Quarter::Q3);
        assert_eq!(quarter_from_month(10), Quarter::Q4);
        assert_eq!(quarter_from_month(12), Quarter::Q4);
    }

    // -- sanitize_filename --

    #[test]
    fn sanitize_removes_unsafe_chars() {
        assert_eq!(sanitize_filename("F2025/042"), "F2025042");
        assert_eq!(sanitize_filename("A:B*C?D"), "ABCD");
    }

    #[test]
    fn sanitize_keeps_safe_chars() {
        assert_eq!(sanitize_filename("F2025-042"), "F2025-042");
    }

    // -- concepto_gasto_from_account --

    #[test]
    fn concepto_gasto_compras() {
        assert_eq!(concepto_gasto_from_account(600100), "G01");
    }

    #[test]
    fn concepto_gasto_arrendamientos() {
        assert_eq!(concepto_gasto_from_account(621000), "G12");
    }

    #[test]
    fn concepto_gasto_reparaciones() {
        assert_eq!(concepto_gasto_from_account(623000), "G13");
    }

    #[test]
    fn concepto_gasto_default() {
        assert_eq!(concepto_gasto_from_account(631000), "G01");
    }
}
