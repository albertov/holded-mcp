use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;
use tracing::{debug, warn};
use unicode_normalization::UnicodeNormalization;

use crate::holded::error::HoldedError;
use crate::holded::types::*;

/// Normalize text for accent-insensitive matching.
///
/// NFD decompose → strip combining diacritical marks → lowercase → trim.
/// ```text
/// "España" → "espana"
/// "Compañía de Águas" → "compania de aguas"
/// ```
pub(crate) fn normalize_for_search(s: &str) -> String {
    s.nfd()
        .filter(|c| {
            !matches!(
                c,
                '\u{0300}'..='\u{036F}'   // Combining Diacritical Marks
                | '\u{1AB0}'..='\u{1AFF}' // Extended
                | '\u{1DC0}'..='\u{1DFF}' // Supplement
                | '\u{20D0}'..='\u{20FF}' // For Symbols
                | '\u{FE20}'..='\u{FE2F}' // Half Marks
            )
        })
        .collect::<String>()
        .trim()
        .to_lowercase()
}

#[derive(Clone)]
pub struct HoldedClient {
    inner: Arc<reqwest::Client>,
    api_key: String,
    invoicing_base: String,
    #[allow(dead_code)]
    accounting_base: String,
    rate_limiter: Arc<Mutex<RateLimiter>>,
    cache: Arc<Mutex<RefDataCache>>,
}

impl HoldedClient {
    pub fn new(api_key: String) -> Self {
        Self::new_with_base(api_key, "https://api.holded.com".to_string())
    }

    pub fn new_with_base(api_key: String, base: String) -> Self {
        Self {
            inner: Arc::new(reqwest::Client::new()),
            api_key,
            invoicing_base: format!("{}/api/invoicing/v1", base),
            accounting_base: format!("{}/api/accounting/v1", base),
            rate_limiter: Arc::new(Mutex::new(RateLimiter::new(default_rate()))),
            cache: Arc::new(Mutex::new(RefDataCache::new(default_ttl()))),
        }
    }

    // -- Rate limiting --

    async fn acquire_token(&self) {
        self.rate_limiter.lock().await.acquire().await;
    }

    // -- Request execution with retry --

    async fn execute<T>(&self, builder: reqwest::RequestBuilder) -> Result<T, HoldedError>
    where
        T: serde::de::DeserializeOwned,
    {
        self.acquire_token().await;

        let mut last_err = None;
        for attempt in 0..4 {
            let resp = builder.try_clone().unwrap().send().await?;
            let status = resp.status();
            let body_bytes = resp.bytes().await?;
            let body_str = std::str::from_utf8(&body_bytes).unwrap_or("").to_string();

            if status.is_success() {
                if body_bytes.is_empty() {
                    return Err(HoldedError::Api {
                        status: status.as_u16(),
                        body: "(empty response body)".to_string(),
                    });
                }
                return serde_json::from_slice(&body_bytes).map_err(|e| {
                    debug!(
                        body = body_str,
                        error = %e,
                        "Deserialization failed"
                    );
                    HoldedError::from(e)
                });
            }

            if status.as_u16() == 429 && attempt < 3 {
                let backoff = (1.0 * 2f64.powi(attempt)).min(30.0);
                let backoff_dur = Duration::from_secs_f64(backoff);
                warn!(
                    attempt,
                    backoff_secs = backoff,
                    "HTTP 429, retrying with backoff"
                );
                tokio::time::sleep(backoff_dur).await;
                continue;
            }

            last_err = Some(HoldedError::Api {
                status: status.as_u16(),
                body: body_str,
            });
            break;
        }

        Err(last_err.unwrap_or_else(|| HoldedError::Api {
            status: 0,
            body: "Unknown error".to_string(),
        }))
    }

    // -- Contacts --

    pub async fn list_contacts(
        &self,
        page: Option<u32>,
    ) -> Result<Vec<ContactResponse>, HoldedError> {
        if let Some(cached) = self.cache.lock().await.get(CacheKind::Contacts) {
            return serde_json::from_value(cached).map_err(HoldedError::from);
        }

        let url = format!("{}/contacts", self.invoicing_base);
        let mut builder = self.inner.get(&url).header("key", &self.api_key);
        if let Some(p) = page {
            builder = builder.query(&[("page", &p.to_string())]);
        }
        let result: Vec<ContactResponse> = self.execute(builder).await?;

        if page.is_none() {
            self.cache
                .lock()
                .await
                .insert(CacheKind::Contacts, serde_json::to_value(&result)?);
        }

        Ok(result)
    }

    pub async fn get_contact(&self, contact_id: &str) -> Result<ContactResponse, HoldedError> {
        let url = format!("{}/contacts/{}", self.invoicing_base, contact_id);
        let builder = self.inner.get(&url).header("key", &self.api_key);
        self.execute(builder).await
    }

    pub async fn create_contact(
        &self,
        contact: &NewContact,
    ) -> Result<CreateResponse, HoldedError> {
        let url = format!("{}/contacts", self.invoicing_base);
        let builder = self
            .inner
            .post(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(serde_json::to_string(contact)?);
        let result: CreateResponse = self.execute(builder).await?;
        self.invalidate_cache(CacheKind::Contacts).await;
        Ok(result)
    }

    pub async fn update_contact(
        &self,
        contact_id: &str,
        update: &UpdateContact,
    ) -> Result<UpdateResponse, HoldedError> {
        let url = format!("{}/contacts/{}", self.invoicing_base, contact_id);
        let builder = self
            .inner
            .put(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(serde_json::to_string(update)?);
        let result: UpdateResponse = self.execute(builder).await?;
        self.invalidate_cache(CacheKind::Contacts).await;
        Ok(result)
    }

    pub async fn search_contact_by_nif(&self, nif: &str) -> Option<ContactResponse> {
        let needle = nif.trim().to_uppercase();
        match self.all_contacts().await {
            Ok(contacts) => contacts.into_iter().find(|c| {
                c.nif
                    .as_deref()
                    .is_some_and(|n| n.trim().to_uppercase() == needle)
            }),
            Err(e) => {
                warn!(error = %e, nif, "Failed to search contacts by NIF");
                None
            }
        }
    }

    pub async fn search_contact_by_name(&self, name: &str) -> Option<ContactResponse> {
        let needle = normalize_for_search(name);
        match self.all_contacts().await {
            Ok(contacts) => contacts.into_iter().find(|c| {
                c.name
                    .as_deref()
                    .is_some_and(|n| normalize_for_search(n) == needle)
            }),
            Err(e) => {
                warn!(error = %e, name, "Failed to search contacts by name");
                None
            }
        }
    }

    /// Fetch all contacts by iterating API pages until empty.
    pub async fn all_contacts(&self) -> Result<Vec<ContactResponse>, HoldedError> {
        let mut all = Vec::new();
        let mut page = 1;
        loop {
            let batch = self.list_contacts(Some(page)).await?;
            if batch.is_empty() {
                break;
            }
            all.extend(batch);
            page += 1;
        }
        Ok(all)
    }

    // -- Documents --

    pub async fn list_documents(
        &self,
        doc_type: &str,
        params: ListDocumentsParams,
    ) -> Result<Vec<Document>, HoldedError> {
        let url = format!("{}/documents/{}", self.invoicing_base, doc_type);
        let mut builder = self.inner.get(&url).header("key", &self.api_key);

        if let Some(ts) = params.date_from {
            builder = builder.query(&[("starttmp", &ts.to_string())]);
        }
        if let Some(ts) = params.date_to {
            builder = builder.query(&[("endtmp", &ts.to_string())]);
        }
        if let Some(paid) = params.paid {
            builder = builder.query(&[("paid", &paid.to_string())]);
        }
        if let Some(ref contact_id) = params.contact_id {
            builder = builder.query(&[("contactid", contact_id)]);
        }
        if let Some(billed) = params.billed {
            builder = builder.query(&[("billed", &(billed as u8).to_string())]);
        }
        if let Some(ref sort) = params.sort {
            builder = builder.query(&[("sort", &sort.to_string())]);
        }
        if let Some(page) = params.page {
            builder = builder.query(&[("page", &page.to_string())]);
        }

        self.execute(builder).await
    }

    /// Fetch all documents matching `params` by iterating API pages until empty.
    pub async fn all_documents(
        &self,
        doc_type: &str,
        params: ListDocumentsParams,
    ) -> Result<Vec<Document>, HoldedError> {
        let mut all = Vec::new();
        let mut page = 1u32;
        loop {
            let page_params = ListDocumentsParams {
                page: Some(page),
                ..params.clone()
            };
            let batch = self.list_documents(doc_type, page_params).await?;
            if batch.is_empty() {
                break;
            }
            all.extend(batch);
            page += 1;
        }
        Ok(all)
    }

    pub async fn get_document(
        &self,
        doc_type: &str,
        document_id: &str,
    ) -> Result<Document, HoldedError> {
        let url = format!(
            "{}/documents/{}/{}",
            self.invoicing_base, doc_type, document_id
        );
        let builder = self.inner.get(&url).header("key", &self.api_key);
        self.execute(builder).await
    }

    pub async fn create_document(
        &self,
        doc_type: &str,
        document: &NewDocument,
    ) -> Result<CreateResponse, HoldedError> {
        let url = format!("{}/documents/{}", self.invoicing_base, doc_type);
        let builder = self
            .inner
            .post(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(serde_json::to_string(document)?);
        self.execute(builder).await
    }

    pub async fn attach_document(
        &self,
        doc_type: &str,
        document_id: &str,
        pdf_bytes: &[u8],
        filename: &str,
    ) -> Result<(), HoldedError> {
        let url = format!(
            "{}/documents/{}/{}/attach",
            self.invoicing_base, doc_type, document_id
        );

        self.acquire_token().await;

        let form = reqwest::multipart::Form::new()
            .part(
                "file",
                reqwest::multipart::Part::bytes(pdf_bytes.to_vec())
                    .file_name(filename.to_string())
                    .mime_str("application/pdf")?,
            )
            .text("setMain", "true");

        let resp = self
            .inner
            .post(&url)
            .header("key", &self.api_key)
            .multipart(form)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await?;
            return Err(HoldedError::Api {
                status: status.as_u16(),
                body,
            });
        }

        Ok(())
    }

    pub async fn send_document(
        &self,
        doc_type: &str,
        document_id: &str,
        send: &SendDocument,
    ) -> Result<(), HoldedError> {
        let url = format!(
            "{}/documents/{}/{}/send",
            self.invoicing_base, doc_type, document_id
        );

        let body = serde_json::to_string(send)?;
        let builder = self
            .inner
            .post(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(body);

        self.acquire_token().await;

        let resp = builder.send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body_bytes = resp.bytes().await?;
            let body_str = std::str::from_utf8(&body_bytes).unwrap_or("").to_string();
            return Err(HoldedError::Api {
                status: status.as_u16(),
                body: body_str,
            });
        }

        Ok(())
    }

    pub async fn update_document(
        &self,
        doc_type: &str,
        document_id: &str,
        update: &UpdateDocument,
    ) -> Result<UpdateResponse, HoldedError> {
        let url = format!(
            "{}/documents/{}/{}",
            self.invoicing_base, doc_type, document_id
        );
        let builder = self
            .inner
            .put(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(serde_json::to_string(update)?);
        self.execute(builder).await
    }

    pub async fn get_document_pdf(
        &self,
        doc_type: &str,
        document_id: &str,
    ) -> Result<Vec<u8>, HoldedError> {
        let url = format!(
            "{}/documents/{}/{}/pdf",
            self.invoicing_base, doc_type, document_id
        );
        let pdf_resp: PdfResponse = {
            let builder = self.inner.get(&url).header("key", &self.api_key);
            self.execute(builder).await?
        };
        base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &pdf_resp.data)
            .map_err(|e| HoldedError::Cache(format!("Failed to decode PDF base64: {}", e)))
    }

    pub async fn delete_document(
        &self,
        doc_type: &str,
        document_id: &str,
    ) -> Result<DeleteResponse, HoldedError> {
        let url = format!(
            "{}/documents/{}/{}",
            self.invoicing_base, doc_type, document_id
        );
        let builder = self.inner.delete(&url).header("key", &self.api_key);
        self.execute(builder).await
    }

    pub async fn delete_contact(&self, contact_id: &str) -> Result<DeleteResponse, HoldedError> {
        let url = format!("{}/contacts/{}", self.invoicing_base, contact_id);
        let builder = self.inner.delete(&url).header("key", &self.api_key);
        self.execute(builder).await
    }

    pub async fn list_document_attachments(
        &self,
        doc_type: &str,
        document_id: &str,
    ) -> Result<Vec<String>, HoldedError> {
        let url = format!(
            "{}/documents/{}/{}/attachments/list",
            self.invoicing_base, doc_type, document_id
        );
        let builder = self.inner.get(&url).header("key", &self.api_key);
        let resp: AttachmentsListResponse = self.execute(builder).await?;
        Ok(resp.attachments)
    }

    // -- Reference data --

    pub async fn list_taxes(&self) -> Result<Vec<Tax>, HoldedError> {
        if let Some(cached) = self.cache.lock().await.get(CacheKind::Taxes) {
            return serde_json::from_value(cached).map_err(HoldedError::from);
        }

        let url = format!("{}/taxes", self.invoicing_base);
        let builder = self.inner.get(&url).header("key", &self.api_key);
        let result: Vec<Tax> = self.execute(builder).await?;

        self.cache
            .lock()
            .await
            .insert(CacheKind::Taxes, serde_json::to_value(&result)?);

        Ok(result)
    }

    pub async fn list_expenses_accounts(&self) -> Result<Vec<ExpensesAccount>, HoldedError> {
        if let Some(cached) = self.cache.lock().await.get(CacheKind::ExpensesAccounts) {
            return serde_json::from_value(cached).map_err(HoldedError::from);
        }

        let url = format!("{}/expensesaccounts", self.invoicing_base);
        let builder = self.inner.get(&url).header("key", &self.api_key);
        let result: Vec<ExpensesAccount> = self.execute(builder).await?;

        self.cache
            .lock()
            .await
            .insert(CacheKind::ExpensesAccounts, serde_json::to_value(&result)?);

        Ok(result)
    }

    pub async fn create_expenses_account(
        &self,
        account: &NewExpensesAccount,
    ) -> Result<CreateResponse, HoldedError> {
        let url = format!("{}/expensesaccounts", self.invoicing_base);
        let builder = self
            .inner
            .post(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(serde_json::to_string(account)?);
        let result: CreateResponse = self.execute(builder).await?;
        self.invalidate_cache(CacheKind::ExpensesAccounts).await;
        Ok(result)
    }

    pub async fn list_numbering_series(
        &self,
        doc_type: &str,
    ) -> Result<Vec<NumberingSeries>, HoldedError> {
        if let Some(cached) = self.cache.lock().await.get(CacheKind::NumberingSeries) {
            return serde_json::from_value(cached).map_err(HoldedError::from);
        }

        let url = format!("{}/numberingseries/{}", self.invoicing_base, doc_type);
        let builder = self.inner.get(&url).header("key", &self.api_key);
        // The API returns an object (not an array) when there are no
        // numbering series for the given doc type.  Deserialize to Value
        // first so we can handle both shapes.
        let raw: serde_json::Value = self.execute(builder).await?;
        let result: Vec<NumberingSeries> = if raw.is_array() {
            serde_json::from_value(raw)?
        } else {
            tracing::warn!(
                doc_type,
                response = %raw,
                "numberingseries endpoint returned non-array; treating as empty"
            );
            Vec::new()
        };

        self.cache
            .lock()
            .await
            .insert(CacheKind::NumberingSeries, serde_json::to_value(&result)?);

        Ok(result)
    }

    // -- Treasuries & Payments --

    pub async fn list_treasuries(&self) -> Result<Vec<Treasury>, HoldedError> {
        let url = format!("{}/treasury", self.invoicing_base);
        let builder = self.inner.get(&url).header("key", &self.api_key);
        self.execute(builder).await
    }

    pub async fn pay_document(
        &self,
        doc_type: &str,
        document_id: &str,
        payment: &NewPayment,
    ) -> Result<PayDocumentResponse, HoldedError> {
        let url = format!(
            "{}/documents/{}/{}/pay",
            self.invoicing_base, doc_type, document_id
        );
        let builder = self
            .inner
            .post(&url)
            .header("key", &self.api_key)
            .header("Content-Type", "application/json")
            .body(serde_json::to_string(payment)?);
        self.execute(builder).await
    }

    // -- Cache --

    pub async fn invalidate_cache(&self, kind: CacheKind) {
        self.cache.lock().await.invalidate(kind);
        debug!(?kind, "Cache invalidated");
    }
}

// -- Configuration --

fn default_rate() -> u32 {
    std::env::var("HOLDED_RATE_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5)
}

fn default_ttl() -> Duration {
    let secs: u64 = std::env::var("HOLDED_CACHE_TTL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    Duration::from_secs(secs)
}

// -- Rate Limiter (Token Bucket) --

pub struct RateLimiter {
    rate: f64,
    tokens: f64,
    max_tokens: f64,
    last_refill: Instant,
}

impl RateLimiter {
    fn new(rate: u32) -> Self {
        let rate = rate as f64;
        Self {
            max_tokens: rate,
            tokens: rate,
            rate,
            last_refill: Instant::now(),
        }
    }

    async fn acquire(&mut self) {
        self.refill();
        while self.tokens < 1.0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            self.refill();
        }
        self.tokens -= 1.0;
    }

    fn refill(&mut self) {
        let elapsed = self.last_refill.elapsed().as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.rate).min(self.max_tokens);
        self.last_refill = Instant::now();
    }
}

// -- Reference Data Cache --

struct CacheEntry {
    value: serde_json::Value,
    expires_at: Instant,
}

pub struct RefDataCache {
    ttl: Duration,
    entries: HashMap<CacheKind, CacheEntry>,
}

impl RefDataCache {
    fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: HashMap::new(),
        }
    }

    fn get(&mut self, kind: CacheKind) -> Option<serde_json::Value> {
        if let Some(entry) = self.entries.get(&kind) {
            if entry.expires_at > Instant::now() {
                return Some(entry.value.clone());
            } else {
                self.entries.remove(&kind);
            }
        }
        None
    }

    fn insert(&mut self, kind: CacheKind, value: serde_json::Value) {
        self.entries.insert(
            kind,
            CacheEntry {
                value,
                expires_at: Instant::now() + self.ttl,
            },
        );
    }

    fn invalidate(&mut self, kind: CacheKind) {
        self.entries.remove(&kind);
    }
}

// -- CacheKind --

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CacheKind {
    Taxes,
    ExpensesAccounts,
    Contacts,
    NumberingSeries,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_spanish_diacritics() {
        assert_eq!(normalize_for_search("España"), "espana");
    }

    #[test]
    fn normalize_strips_multiple_diacritics() {
        assert_eq!(
            normalize_for_search("Compañía de Águas"),
            "compania de aguas"
        );
    }

    #[test]
    fn normalize_trims_whitespace() {
        assert_eq!(normalize_for_search("  José  "), "jose");
    }

    #[test]
    fn normalize_lowercases_ascii() {
        assert_eq!(normalize_for_search("PLAIN ASCII"), "plain ascii");
    }

    #[test]
    fn normalize_handles_empty_string() {
        assert_eq!(normalize_for_search(""), "");
    }
}
