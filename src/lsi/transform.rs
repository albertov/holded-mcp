// Transform pipeline — Holded documents to LSI rows.

use std::collections::HashMap;

use chrono::Datelike;
use rust_decimal::Decimal;
use tracing::warn;

use crate::date::IsoDate;
use crate::holded::client::HoldedClient;
use crate::holded::types::{
    ContactResponse, Document, DocumentItem, ExpensesAccount, ListDocumentsParams, Tax,
};
use crate::lsi::LsiError;
use crate::lsi::classify::{
    classify_invoice_type, classify_nif, classify_operation_key, classify_qualification,
    concepto_gasto_from_account, is_investment_good, parse_doc_number, quarter_from_month,
};
use crate::lsi::types::{
    BienesInversionRow, ExpedidasRow, GenerateLsiParams, LsiData, PdfJob, Quarter, RecibidasRow,
    ResolvedContact, RetentionInfo, Sheet, SkippedDocument, TaxBreakdown,
};

/// Activity info from tool params, repeated on every row.
#[derive(Debug, Clone)]
pub struct ActivityInfo {
    pub code: String,
    pub tipo: String,
    pub iae: String,
}

/// Context for transforming Holded documents into LSI rows.
/// Pre-fetches reference data (taxes, expenses accounts, contacts).
pub struct TransformContext {
    pub taxes: HashMap<String, Tax>,
    pub expenses_accounts: HashMap<String, ExpensesAccount>,
    pub contacts: HashMap<String, ContactResponse>,
}

impl TransformContext {
    /// Fetch taxes, expenses accounts, and all contacts from Holded in parallel.
    pub async fn new(client: &HoldedClient) -> Result<Self, LsiError> {
        let (taxes_result, accounts_result, contacts_result) = tokio::join!(
            client.list_taxes(),
            client.list_expenses_accounts(),
            client.all_contacts(),
        );

        let taxes_list = taxes_result?;
        let accounts_list = accounts_result?;
        let contacts_list = contacts_result?;

        let taxes: HashMap<String, Tax> = taxes_list
            .into_iter()
            .filter_map(|t| t.key.clone().map(|k| (k, t)))
            .collect();

        let expenses_accounts: HashMap<String, ExpensesAccount> = accounts_list
            .into_iter()
            .map(|a| (a.id.clone(), a))
            .collect();

        let contacts: HashMap<String, ContactResponse> = contacts_list
            .into_iter()
            .filter_map(|c| c.id.clone().map(|id| (id, c)))
            .collect();

        Ok(Self {
            taxes,
            expenses_accounts,
            contacts,
        })
    }

    /// Resolve a contact by ID into the data needed for LSI rows.
    pub fn resolve_contact(&self, contact_id: &str) -> Result<ResolvedContact, LsiError> {
        let contact = self
            .contacts
            .get(contact_id)
            .ok_or_else(|| LsiError::ContactNotFound(contact_id.to_string()))?;

        let name = contact.name.clone().unwrap_or_default();
        let nif = contact.nif.clone().unwrap_or_default();
        // Country code lives on bill_address
        let country_code = contact
            .bill_address
            .as_ref()
            .and_then(|a| a.country_code.clone())
            .unwrap_or_default();

        let (nif_type, country, identification) = classify_nif(&nif, &country_code);

        Ok(ResolvedContact {
            name,
            nif: identification,
            nif_type,
            country_code: country,
        })
    }

    /// Look up a tax by key and return its rate as Decimal.
    pub fn tax_rate(&self, tax_key: &str) -> Decimal {
        self.taxes
            .get(tax_key)
            .and_then(|t| t.amount.as_ref())
            .and_then(|a| a.parse::<Decimal>().ok())
            .unwrap_or(Decimal::ZERO)
    }

    /// Check if a tax key belongs to the retention group.
    pub fn is_retention_tax(&self, tax_key: &str) -> bool {
        self.taxes
            .get(tax_key)
            .and_then(|t| t.group.as_ref())
            .is_some_and(|g| g == "retention")
    }

    /// Check if a tax key is a recargo de equivalencia tax.
    pub fn is_recargo_tax(&self, tax_key: &str) -> bool {
        self.taxes
            .get(tax_key)
            .and_then(|t| t.group.as_ref())
            .is_some_and(|g| g == "equivalence")
    }

    /// Look up expenses account number by ID.
    pub fn account_number(&self, account_id: &str) -> Option<i64> {
        self.expenses_accounts
            .get(account_id)
            .map(|a| a.account_number)
    }
}

/// Result of grouping items by tax rate.
struct TaxGroup {
    /// IVA rate
    iva_rate: Decimal,
    /// Sum of item base amounts (unit_price * qty * (1 - discount/100))
    base: Decimal,
    /// Recargo rate (if any)
    recargo_rate: Decimal,
    /// Expenses account IDs used by items in this group
    account_ids: Vec<String>,
}

/// Retention info extracted from document items.
struct ExtractedRetention {
    rate: Decimal,
    /// Computed from total base * rate / 100
    amount: Decimal,
}

/// Group document items by IVA rate, sum bases, and extract retention.
///
/// Items with no taxes are grouped under 0% IVA.
fn group_items_by_tax_rate(
    items: &[DocumentItem],
    ctx: &TransformContext,
) -> (Vec<TaxGroup>, Option<ExtractedRetention>) {
    let mut groups: HashMap<String, TaxGroup> = HashMap::new();
    let mut retention_rate: Option<Decimal> = None;
    let mut total_base = Decimal::ZERO;

    for item in items {
        let base = compute_item_base(item);
        total_base += base;

        // Determine IVA rate and recargo from taxes
        let tax_keys = item.taxes.as_deref().unwrap_or(&[]);

        let mut iva_rate = Decimal::ZERO;
        let mut recargo_rate = Decimal::ZERO;

        for key in tax_keys {
            if ctx.is_retention_tax(key) {
                let rate = ctx.tax_rate(key).abs();
                retention_rate = Some(rate);
            } else if ctx.is_recargo_tax(key) {
                recargo_rate = ctx.tax_rate(key);
            } else {
                // IVA tax
                iva_rate = ctx.tax_rate(key);
            }
        }

        let group_key = format!("{}", iva_rate);
        let account_id = item.accounting_account_id.clone().unwrap_or_default();

        let group = groups.entry(group_key).or_insert_with(|| TaxGroup {
            iva_rate,
            base: Decimal::ZERO,
            recargo_rate: Decimal::ZERO,
            account_ids: Vec::new(),
        });
        group.base += base;
        if recargo_rate != Decimal::ZERO {
            group.recargo_rate = recargo_rate;
        }
        if !account_id.is_empty() {
            group.account_ids.push(account_id);
        }
    }

    let retention = retention_rate.map(|rate| {
        let amount = (total_base * rate / Decimal::new(100, 0)).round_dp(2).abs();
        ExtractedRetention { rate, amount }
    });

    let mut result: Vec<TaxGroup> = groups.into_values().collect();
    result.sort_by(|a, b| b.iva_rate.cmp(&a.iva_rate)); // Highest rate first

    (result, retention)
}

/// Sign multiplier for refund document types.
/// Refunds (creditnote, purchaserefund) have positive amounts in Holded
/// but must be negative in LSI to subtract from totals.
fn amount_sign(holded_doc_type: &str) -> Decimal {
    match holded_doc_type {
        "creditnote" | "purchaserefund" => Decimal::NEGATIVE_ONE,
        _ => Decimal::ONE,
    }
}

/// Compute the base amount for a single item: unit_price * qty * (1 - discount/100).
fn compute_item_base(item: &DocumentItem) -> Decimal {
    let price: Decimal = item
        .unit_price
        .as_ref()
        .and_then(|p| p.parse().ok())
        .unwrap_or(Decimal::ZERO);

    let qty: Decimal = item
        .qty
        .as_ref()
        .and_then(|q| q.parse().ok())
        .unwrap_or(Decimal::ONE);

    let discount: Decimal = item
        .discount_percent
        .as_ref()
        .and_then(|d| d.parse().ok())
        .unwrap_or(Decimal::ZERO);

    let discount_factor = Decimal::ONE - discount / Decimal::new(100, 0);
    (price * qty * discount_factor).round_dp(2)
}

/// Transform a single issued document into Vec<ExpedidasRow>.
///
/// Returns one row per tax rate group. IRPF retention only on first row.
/// Skips documents with null contact_id (returns None + skipped doc info).
pub fn transform_expedida(
    doc: &Document,
    holded_doc_type: &str,
    ctx: &TransformContext,
    activity: &ActivityInfo,
) -> Result<Option<(Vec<ExpedidasRow>, Vec<PdfJob>)>, SkippedDocument> {
    let contact_id = match &doc.contact_id {
        Some(id) if !id.is_empty() => id.clone(),
        _ => {
            return Err(SkippedDocument {
                document_id: doc.id.clone(),
                reason: "null or empty contact_id".to_string(),
            });
        }
    };

    let contact = match ctx.resolve_contact(&contact_id) {
        Ok(c) => c,
        Err(e) => {
            return Err(SkippedDocument {
                document_id: doc.id.clone(),
                reason: format!("contact resolution failed: {}", e),
            });
        }
    };

    let date = IsoDate::from_timestamp(doc.date);
    let (year, month) = date.map(|d| (d.0.year(), d.0.month())).unwrap_or((0, 1));
    let quarter = quarter_from_month(month);
    let invoice_type = classify_invoice_type(holded_doc_type);

    let doc_number = doc.invoice_num.as_deref().unwrap_or("");
    let (serie, numero) = parse_doc_number(doc_number);

    let (tax_groups, retention) = group_items_by_tax_rate(&doc.items, ctx);
    let sign = amount_sign(holded_doc_type);

    let has_zero_tax = tax_groups.iter().any(|g| g.iva_rate == Decimal::ZERO);
    let operation_key = classify_operation_key(
        Sheet::Expedidas,
        &contact.country_code,
        contact.nif_type,
        has_zero_tax,
    );

    let mut rows = Vec::with_capacity(tax_groups.len());
    let mut is_first = true;

    for group in &tax_groups {
        let base = group.base * sign;
        let iva_quota = (base * group.iva_rate / Decimal::new(100, 0)).round_dp(2);
        let recargo_quota = (base * group.recargo_rate / Decimal::new(100, 0)).round_dp(2);
        let total_factura = base + iva_quota + recargo_quota;

        let (calificacion, operacion_exenta) = classify_qualification(
            operation_key,
            group.iva_rate,
            &contact.country_code,
            contact.nif_type,
        );

        let row_retention = if is_first {
            retention.as_ref().map(|r| RetentionInfo {
                rate: r.rate,
                amount: r.amount,
            })
        } else {
            None
        };

        let retention_signed = row_retention.map(|r| RetentionInfo {
            rate: r.rate,
            amount: r.amount * sign,
        });

        rows.push(ExpedidasRow {
            year,
            quarter,
            activity_code: activity.code.clone(),
            activity_type: activity.tipo.clone(),
            activity_iae: activity.iae.clone(),
            invoice_type,
            concepto_ingreso: "I01".to_string(),
            ingreso_computable: base,
            operation_key,
            fecha_expedicion: doc.date,
            serie: serie.clone(),
            numero: numero.clone(),
            numero_final: String::new(),
            nif_tipo: contact.nif_type.tipo_code().map(String::from),
            nif_pais: contact.country_code.clone(),
            nif_identificacion: contact.nif.clone(),
            nombre: contact.name.clone(),
            referencia_externa: doc.id.clone(),
            calificacion,
            operacion_exenta,
            tax: TaxBreakdown {
                base,
                iva_rate: group.iva_rate,
                iva_quota,
                recargo_rate: group.recargo_rate,
                recargo_quota,
            },
            total_factura,
            retention: retention_signed,
        });

        is_first = false;
    }

    // PDF job
    let pdf_jobs = vec![PdfJob {
        doc_type: holded_doc_type.to_string(),
        document_id: doc.id.clone(),
        folder: "expedidas".to_string(),
        quarter,
        date: doc.date,
        doc_number: doc_number.to_string(),
    }];

    Ok(Some((rows, pdf_jobs)))
}

/// Transform a single received document into Vec<RecibidasRow>.
///
/// factura_id is the full docNumber in a single column (not split).
/// numero_recepcion is set to 0 here — caller assigns sequentially after sort.
pub fn transform_recibida(
    doc: &Document,
    holded_doc_type: &str,
    ctx: &TransformContext,
    activity: &ActivityInfo,
) -> Result<Option<(Vec<RecibidasRow>, Vec<BienesInversionRow>, Vec<PdfJob>)>, SkippedDocument> {
    let contact_id = match &doc.contact_id {
        Some(id) if !id.is_empty() => id.clone(),
        _ => {
            return Err(SkippedDocument {
                document_id: doc.id.clone(),
                reason: "null or empty contact_id".to_string(),
            });
        }
    };

    let contact = match ctx.resolve_contact(&contact_id) {
        Ok(c) => c,
        Err(e) => {
            return Err(SkippedDocument {
                document_id: doc.id.clone(),
                reason: format!("contact resolution failed: {}", e),
            });
        }
    };

    let date = IsoDate::from_timestamp(doc.date);
    let (year, month) = date.map(|d| (d.0.year(), d.0.month())).unwrap_or((0, 1));
    let quarter = quarter_from_month(month);
    let invoice_type = classify_invoice_type(holded_doc_type);

    let doc_number = doc.invoice_num.as_deref().unwrap_or("");

    let (tax_groups, retention) = group_items_by_tax_rate(&doc.items, ctx);
    let sign = amount_sign(holded_doc_type);

    let has_zero_tax = tax_groups.iter().any(|g| g.iva_rate == Decimal::ZERO);
    let operation_key = classify_operation_key(
        Sheet::Recibidas,
        &contact.country_code,
        contact.nif_type,
        has_zero_tax,
    );

    // Determine if any item is an investment good
    let mut has_investment = false;
    for item in &doc.items {
        if let Some(ref acc_id) = item.accounting_account_id {
            if let Some(acc_num) = ctx.account_number(acc_id) {
                if is_investment_good(acc_num) {
                    has_investment = true;
                    break;
                }
            }
        }
    }

    // Determine concepto de gasto from the first expenses account in the first group
    let concepto = if let Some(first_group) = tax_groups.first() {
        first_group
            .account_ids
            .first()
            .and_then(|id| ctx.account_number(id))
            .map(concepto_gasto_from_account)
            .unwrap_or("G01")
    } else {
        "G01"
    };

    let mut rows = Vec::with_capacity(tax_groups.len());
    let mut bienes_rows = Vec::new();
    let mut is_first = true;

    for group in &tax_groups {
        let base = group.base * sign;
        let iva_quota = (base * group.iva_rate / Decimal::new(100, 0)).round_dp(2);
        let recargo_quota = (base * group.recargo_rate / Decimal::new(100, 0)).round_dp(2);
        let total_factura = base + iva_quota + recargo_quota;

        let row_retention = if is_first {
            retention.as_ref().map(|r| RetentionInfo {
                rate: r.rate,
                amount: r.amount * sign,
            })
        } else {
            None
        };

        rows.push(RecibidasRow {
            year,
            quarter,
            activity_code: activity.code.clone(),
            activity_type: activity.tipo.clone(),
            activity_iae: activity.iae.clone(),
            invoice_type,
            concepto_gasto: concepto.to_string(),
            gasto_deducible: base,
            operation_key,
            fecha_expedicion: doc.date,
            factura_id: doc_number.to_string(),
            numero_final: String::new(),
            fecha_recepcion: doc.date, // Approximated from doc date
            numero_recepcion: 0,       // Assigned later after sort
            nif_tipo: contact.nif_type.tipo_code().map(String::from),
            nif_pais: contact.country_code.clone(),
            nif_identificacion: contact.nif.clone(),
            nombre: contact.name.clone(),
            referencia_externa: doc.id.clone(),
            tax: TaxBreakdown {
                base,
                iva_rate: group.iva_rate,
                iva_quota,
                recargo_rate: group.recargo_rate,
                recargo_quota,
            },
            total_factura,
            cuota_deducible: iva_quota,
            bien_inversion: has_investment,
            retention: row_retention,
        });

        // If investment good, add to bienes sheet
        if has_investment {
            // Determine tipo_bien from account prefix
            let tipo_bien = group
                .account_ids
                .first()
                .and_then(|id| ctx.account_number(id))
                .map(|n| {
                    let prefix = if n >= 100_000 {
                        n / 10_000
                    } else if n >= 10_000 {
                        n / 1_000
                    } else {
                        n / 100
                    };
                    prefix.to_string()
                })
                .unwrap_or_default();

            bienes_rows.push(BienesInversionRow {
                year,
                quarter: Quarter::Q4, // Always 4T for annual
                activity_code: activity.code.clone(),
                activity_type: activity.tipo.clone(),
                activity_iae: activity.iae.clone(),
                tipo_bien,
                fecha_expedicion: doc.date,
                factura_id: doc_number.to_string(),
                numero_final: String::new(),
                nif_tipo: contact.nif_type.tipo_code().map(String::from),
                nif_pais: contact.country_code.clone(),
                nif_identificacion: contact.nif.clone(),
                nombre: contact.name.clone(),
                base_imponible: base,
                tipo_iva: group.iva_rate,
            });
        }

        is_first = false;
    }

    let pdf_jobs = vec![PdfJob {
        doc_type: holded_doc_type.to_string(),
        document_id: doc.id.clone(),
        folder: "recibidas".to_string(),
        quarter,
        date: doc.date,
        doc_number: doc_number.to_string(),
    }];

    Ok(Some((rows, bienes_rows, pdf_jobs)))
}

/// Build complete LSI data: fetch docs, transform, sort, assign sequential numbers.
pub async fn build_lsi_data(
    client: &HoldedClient,
    params: &GenerateLsiParams,
) -> Result<LsiData, LsiError> {
    let ctx = TransformContext::new(client).await?;

    let activity = ActivityInfo {
        code: params.activity_code.clone(),
        tipo: params.activity_type.clone(),
        iae: params.activity_iae.clone(),
    };

    // Build date range for the fiscal year
    let date_from = IsoDate::parse(&format!("{}-01-01", params.fiscal_year))
        .map_err(|e| LsiError::Data(e.to_string()))?;
    let date_to = IsoDate::parse(&format!("{}-12-31", params.fiscal_year))
        .map_err(|e| LsiError::Data(e.to_string()))?;

    let list_params = ListDocumentsParams {
        date_from: Some(date_from.to_timestamp()),
        date_to: Some(date_to.to_end_of_day_timestamp()),
        ..Default::default()
    };

    // Fetch all 4 document types in parallel
    let (invoices, credit_notes, purchases, purchase_refunds) = tokio::join!(
        client.all_documents("invoice", list_params.clone()),
        client.all_documents("creditnote", list_params.clone()),
        client.all_documents("purchase", list_params.clone()),
        client.all_documents("purchaserefund", list_params.clone()),
    );

    let invoices = invoices?;
    let credit_notes = credit_notes?;
    let purchases = purchases?;
    let purchase_refunds = purchase_refunds?;

    tracing::info!(
        invoices = invoices.len(),
        credit_notes = credit_notes.len(),
        purchases = purchases.len(),
        purchase_refunds = purchase_refunds.len(),
        "Fetched documents for fiscal year {}",
        params.fiscal_year
    );

    let mut expedidas = Vec::new();
    let mut recibidas = Vec::new();
    let mut bienes_inversion = Vec::new();
    let mut pdf_jobs = Vec::new();
    let mut skipped = Vec::new();

    // Transform issued documents (EXPEDIDAS)
    for (docs, doc_type) in [(&invoices, "invoice"), (&credit_notes, "creditnote")] {
        for doc in docs {
            match transform_expedida(doc, doc_type, &ctx, &activity) {
                Ok(Some((rows, jobs))) => {
                    expedidas.extend(rows);
                    pdf_jobs.extend(jobs);
                }
                Ok(None) => {}
                Err(skip) => {
                    warn!(
                        document_id = %skip.document_id,
                        reason = %skip.reason,
                        "Skipping document"
                    );
                    skipped.push(skip);
                }
            }
        }
    }

    // Transform received documents (RECIBIDAS)
    for (docs, doc_type) in [
        (&purchases, "purchase"),
        (&purchase_refunds, "purchaserefund"),
    ] {
        for doc in docs {
            match transform_recibida(doc, doc_type, &ctx, &activity) {
                Ok(Some((rows, bienes, jobs))) => {
                    recibidas.extend(rows);
                    bienes_inversion.extend(bienes);
                    pdf_jobs.extend(jobs);
                }
                Ok(None) => {}
                Err(skip) => {
                    warn!(
                        document_id = %skip.document_id,
                        reason = %skip.reason,
                        "Skipping document"
                    );
                    skipped.push(skip);
                }
            }
        }
    }

    // Sort by date
    expedidas.sort_by_key(|r| r.fecha_expedicion);
    recibidas.sort_by_key(|r| r.fecha_expedicion);

    // Assign sequential Número Recepción to recibidas
    for (i, row) in recibidas.iter_mut().enumerate() {
        row.numero_recepcion = (i + 1) as u32;
    }

    tracing::info!(
        expedidas = expedidas.len(),
        recibidas = recibidas.len(),
        bienes_inversion = bienes_inversion.len(),
        pdf_jobs = pdf_jobs.len(),
        skipped = skipped.len(),
        "LSI data transformation complete"
    );

    Ok(LsiData {
        params: params.clone(),
        expedidas,
        recibidas,
        bienes_inversion,
        pdf_jobs,
        skipped_documents: skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holded::types::{BillAddressResponse, ContactResponse, Tax};
    use crate::lsi::types::{OperationKey, Qualification};
    use rust_decimal::Decimal;

    fn make_test_ctx() -> TransformContext {
        let mut taxes = HashMap::new();
        taxes.insert(
            "s_iva_21".to_string(),
            Tax {
                key: Some("s_iva_21".to_string()),
                name: Some("IVA 21%".to_string()),
                amount: Some("21".to_string()),
                scope: None,
                group: Some("vat".to_string()),
                tax_type: None,
            },
        );
        taxes.insert(
            "s_iva_10".to_string(),
            Tax {
                key: Some("s_iva_10".to_string()),
                name: Some("IVA 10%".to_string()),
                amount: Some("10".to_string()),
                scope: None,
                group: Some("vat".to_string()),
                tax_type: None,
            },
        );
        taxes.insert(
            "s_retention_15".to_string(),
            Tax {
                key: Some("s_retention_15".to_string()),
                name: Some("IRPF -15%".to_string()),
                amount: Some("-15".to_string()),
                scope: None,
                group: Some("retention".to_string()),
                tax_type: None,
            },
        );

        let mut contacts = HashMap::new();
        contacts.insert(
            "c1".to_string(),
            ContactResponse {
                id: Some("c1".to_string()),
                custom_id: None,
                name: Some("Acme Corp".to_string()),
                nif: Some("B12345678".to_string()),
                trade_name: None,
                email: None,
                mobile: None,
                phone: None,
                r#type: None,
                iban: None,
                swift: None,
                client_record: None,
                supplier_record: None,
                bill_address: Some(BillAddressResponse {
                    address: None,
                    city: None,
                    postal_code: None,
                    province: None,
                    country: None,
                    country_code: Some("ES".to_string()),
                    info: None,
                }),
                defaults: None,
                social_networks: None,
                tags: None,
                notes: None,
                contact_persons: None,
                shipping_addresses: None,
                custom_fields: None,
            },
        );

        TransformContext {
            taxes,
            expenses_accounts: HashMap::new(),
            contacts,
        }
    }

    fn make_test_activity() -> ActivityInfo {
        ActivityInfo {
            code: "A".to_string(),
            tipo: "05".to_string(),
            iae: "8431".to_string(),
        }
    }

    #[test]
    fn group_single_tax_rate() {
        let ctx = make_test_ctx();
        let items = vec![DocumentItem {
            name: Some("Service".to_string()),
            unit_price: Some("1000".to_string()),
            qty: Some("1".to_string()),
            taxes: Some(vec!["s_iva_21".to_string()]),
            accounting_account_id: None,
            discount_percent: None,
            tax_amount: None,
        }];

        let (groups, retention) = group_items_by_tax_rate(&items, &ctx);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].iva_rate, Decimal::new(21, 0));
        assert_eq!(groups[0].base, Decimal::new(1000, 0));
        assert!(retention.is_none());
    }

    #[test]
    fn group_multiple_tax_rates() {
        let ctx = make_test_ctx();
        let items = vec![
            DocumentItem {
                name: Some("Service A".to_string()),
                unit_price: Some("1000".to_string()),
                qty: Some("1".to_string()),
                taxes: Some(vec!["s_iva_21".to_string()]),
                accounting_account_id: None,
                discount_percent: None,
                tax_amount: None,
            },
            DocumentItem {
                name: Some("Service B".to_string()),
                unit_price: Some("500".to_string()),
                qty: Some("1".to_string()),
                taxes: Some(vec!["s_iva_10".to_string()]),
                accounting_account_id: None,
                discount_percent: None,
                tax_amount: None,
            },
        ];

        let (groups, _) = group_items_by_tax_rate(&items, &ctx);
        assert_eq!(groups.len(), 2);
        // Sorted by rate descending
        assert_eq!(groups[0].iva_rate, Decimal::new(21, 0));
        assert_eq!(groups[0].base, Decimal::new(1000, 0));
        assert_eq!(groups[1].iva_rate, Decimal::new(10, 0));
        assert_eq!(groups[1].base, Decimal::new(500, 0));
    }

    #[test]
    fn group_with_retention() {
        let ctx = make_test_ctx();
        let items = vec![DocumentItem {
            name: Some("Service".to_string()),
            unit_price: Some("1000".to_string()),
            qty: Some("1".to_string()),
            taxes: Some(vec!["s_iva_21".to_string(), "s_retention_15".to_string()]),
            accounting_account_id: None,
            discount_percent: None,
            tax_amount: None,
        }];

        let (groups, retention) = group_items_by_tax_rate(&items, &ctx);
        assert_eq!(groups.len(), 1);
        assert!(retention.is_some());
        let ret = retention.unwrap();
        assert_eq!(ret.rate, Decimal::new(15, 0));
        assert_eq!(ret.amount, Decimal::new(150, 0));
    }

    #[test]
    fn group_no_taxes_is_zero_iva() {
        let ctx = make_test_ctx();
        let items = vec![DocumentItem {
            name: Some("Service".to_string()),
            unit_price: Some("100".to_string()),
            qty: Some("1".to_string()),
            taxes: None,
            accounting_account_id: None,
            discount_percent: None,
            tax_amount: None,
        }];

        let (groups, _) = group_items_by_tax_rate(&items, &ctx);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].iva_rate, Decimal::ZERO);
        assert_eq!(groups[0].base, Decimal::new(100, 0));
    }

    #[test]
    fn transform_expedida_basic() {
        let ctx = make_test_ctx();
        let activity = make_test_activity();

        let ts = IsoDate::parse("2025-04-15").unwrap().to_timestamp();
        let doc = Document {
            id: "doc1".to_string(),
            invoice_num: Some("F2025-042".to_string()),
            contact_id: Some("c1".to_string()),
            date: ts,
            due_date: None,
            num_serie_id: None,
            total: Some("1210".to_string()),
            status: None,
            items: vec![DocumentItem {
                name: Some("Service".to_string()),
                unit_price: Some("1000".to_string()),
                qty: Some("1".to_string()),
                taxes: Some(vec!["s_iva_21".to_string()]),
                accounting_account_id: None,
                discount_percent: None,
                tax_amount: None,
            }],
            contact_name: Some("Acme Corp".to_string()),
            desc: None,
            notes: None,
            currency: None,
            currency_change: None,
            subtotal: None,
            tax_total: None,
        };

        let result = transform_expedida(&doc, "invoice", &ctx, &activity);
        let (rows, _jobs) = result.unwrap().unwrap();

        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.year, 2025);
        assert_eq!(row.quarter, Quarter::Q2);
        assert_eq!(row.serie, "F2025");
        assert_eq!(row.numero, "042");
        assert_eq!(row.operation_key, OperationKey::General);
        assert_eq!(row.calificacion, Some(Qualification::S1));
        assert_eq!(row.concepto_ingreso, "I01");
        assert_eq!(row.ingreso_computable, Decimal::new(1000, 0));
        assert_eq!(row.tax.iva_rate, Decimal::new(21, 0));
        assert_eq!(row.tax.iva_quota, Decimal::new(210, 0));
        assert_eq!(row.total_factura, Decimal::new(1210, 0));
    }

    #[test]
    fn transform_expedida_skips_null_contact() {
        let ctx = make_test_ctx();
        let activity = make_test_activity();

        let doc = Document {
            id: "doc2".to_string(),
            invoice_num: Some("F2025-043".to_string()),
            contact_id: None,
            date: 0,
            due_date: None,
            num_serie_id: None,
            total: None,
            status: None,
            items: vec![],
            contact_name: None,
            desc: None,
            notes: None,
            currency: None,
            currency_change: None,
            subtotal: None,
            tax_total: None,
        };

        let result = transform_expedida(&doc, "invoice", &ctx, &activity);
        assert!(result.is_err());
        let skip = result.unwrap_err();
        assert_eq!(skip.document_id, "doc2");
    }

    #[test]
    fn transform_recibida_basic() {
        let ctx = make_test_ctx();
        let activity = make_test_activity();

        let ts = IsoDate::parse("2025-01-10").unwrap().to_timestamp();
        let doc = Document {
            id: "pdoc1".to_string(),
            invoice_num: Some("COMP-2025-003".to_string()),
            contact_id: Some("c1".to_string()),
            date: ts,
            due_date: None,
            num_serie_id: None,
            total: Some("1210".to_string()),
            status: None,
            items: vec![DocumentItem {
                name: Some("Supplies".to_string()),
                unit_price: Some("1000".to_string()),
                qty: Some("1".to_string()),
                taxes: Some(vec!["s_iva_21".to_string()]),
                accounting_account_id: None,
                discount_percent: None,
                tax_amount: None,
            }],
            contact_name: Some("Acme Corp".to_string()),
            desc: None,
            notes: None,
            currency: None,
            currency_change: None,
            subtotal: None,
            tax_total: None,
        };

        let result = transform_recibida(&doc, "purchase", &ctx, &activity);
        let (rows, bienes, _jobs) = result.unwrap().unwrap();

        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.quarter, Quarter::Q1);
        // RECIBIDAS: factura_id is the full docNumber, not split
        assert_eq!(row.factura_id, "COMP-2025-003");
        assert_eq!(row.operation_key, OperationKey::General);
        assert_eq!(row.concepto_gasto, "G01");
        assert_eq!(row.gasto_deducible, Decimal::new(1000, 0));
        assert_eq!(row.cuota_deducible, Decimal::new(210, 0));
        assert!(!row.bien_inversion);
        assert!(bienes.is_empty());
    }
}
