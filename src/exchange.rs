#![allow(dead_code, unused_variables)]

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use rust_decimal::Decimal;

use crate::date::IsoDate;

// ---------------------------------------------------------------------------
// Currency enum — used everywhere internally, String only at boundaries
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Currency {
    EUR,
    USD,
    GBP,
    CHF,
    JPY,
    CAD,
    AUD,
    SEK,
    NOK,
    DKK,
    PLN,
    CZK,
    HUF,
    RON,
    BGN,
    HRK,
    ISK,
    TRY,
    BRL,
    MXN,
    CNY,
    INR,
    KRW,
    SGD,
    HKD,
    NZD,
    ZAR,
}

impl Currency {
    /// CurrencyLayer quote key for this currency relative to USD source.
    /// e.g., EUR → "USDEUR", GBP → "USDGBP"
    pub fn quote_key(self) -> String {
        format!("USD{}", self.as_str())
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::EUR => "EUR",
            Self::USD => "USD",
            Self::GBP => "GBP",
            Self::CHF => "CHF",
            Self::JPY => "JPY",
            Self::CAD => "CAD",
            Self::AUD => "AUD",
            Self::SEK => "SEK",
            Self::NOK => "NOK",
            Self::DKK => "DKK",
            Self::PLN => "PLN",
            Self::CZK => "CZK",
            Self::HUF => "HUF",
            Self::RON => "RON",
            Self::BGN => "BGN",
            Self::HRK => "HRK",
            Self::ISK => "ISK",
            Self::TRY => "TRY",
            Self::BRL => "BRL",
            Self::MXN => "MXN",
            Self::CNY => "CNY",
            Self::INR => "INR",
            Self::KRW => "KRW",
            Self::SGD => "SGD",
            Self::HKD => "HKD",
            Self::NZD => "NZD",
            Self::ZAR => "ZAR",
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Currency {
    type Err = ExchangeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "EUR" => Ok(Self::EUR),
            "USD" => Ok(Self::USD),
            "GBP" => Ok(Self::GBP),
            "CHF" => Ok(Self::CHF),
            "JPY" => Ok(Self::JPY),
            "CAD" => Ok(Self::CAD),
            "AUD" => Ok(Self::AUD),
            "SEK" => Ok(Self::SEK),
            "NOK" => Ok(Self::NOK),
            "DKK" => Ok(Self::DKK),
            "PLN" => Ok(Self::PLN),
            "CZK" => Ok(Self::CZK),
            "HUF" => Ok(Self::HUF),
            "RON" => Ok(Self::RON),
            "BGN" => Ok(Self::BGN),
            "HRK" => Ok(Self::HRK),
            "ISK" => Ok(Self::ISK),
            "TRY" => Ok(Self::TRY),
            "BRL" => Ok(Self::BRL),
            "MXN" => Ok(Self::MXN),
            "CNY" => Ok(Self::CNY),
            "INR" => Ok(Self::INR),
            "KRW" => Ok(Self::KRW),
            "SGD" => Ok(Self::SGD),
            "HKD" => Ok(Self::HKD),
            "NZD" => Ok(Self::NZD),
            "ZAR" => Ok(Self::ZAR),
            other => Err(ExchangeError::CurrencyNotFound(other.to_string())),
        }
    }
}

// ---------------------------------------------------------------------------
// Error types
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    #[error("CURRENCYLAYER_API_KEY not set. Cannot process non-EUR invoices without exchange rate configuration.")]
    ApiKeyMissing,

    #[error("CurrencyLayer API error (status {status}): {body}")]
    ApiError { status: u16, body: String },

    #[error("Unknown currency: {0}")]
    CurrencyNotFound(String),

    #[error("Invalid API response: {0}")]
    InvalidResponse(String),

    #[error("Cache I/O error: {0}")]
    CacheIo(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    JsonParse(#[from] serde_json::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
}

// ---------------------------------------------------------------------------
// ForexCache trait — pluggable, Send + Sync for thread safety
// ---------------------------------------------------------------------------

/// Quotes are keyed by target Currency (source is always USD).
/// e.g., { EUR: 0.906, GBP: 0.72 } means 1 USD = 0.906 EUR, 1 USD = 0.72 GBP
pub type Quotes = HashMap<Currency, f64>;

#[async_trait::async_trait]
pub trait ForexCache: Send + Sync {
    /// Read cached quotes for a date. Returns None if no cache entry exists.
    async fn get(&self, date: IsoDate) -> Result<Option<Quotes>, ExchangeError>;

    /// Write/merge quotes for a date. Merges new keys into existing dict.
    async fn put(&self, date: IsoDate, quotes: &Quotes) -> Result<(), ExchangeError>;
}

// ---------------------------------------------------------------------------
// FileSystemForexCache — reads/writes forex-prices/ directory
// ---------------------------------------------------------------------------

pub struct FileSystemForexCache {
    dir: PathBuf,
}

impl FileSystemForexCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path_for_date(&self, date: IsoDate) -> PathBuf {
        self.dir.join(format!("forex-prices-{}.json", date.0))
    }
}

#[async_trait::async_trait]
impl ForexCache for FileSystemForexCache {
    async fn get(&self, date: IsoDate) -> Result<Option<Quotes>, ExchangeError> {
        let path = self.path_for_date(date);
        if !path.exists() {
            return Ok(None);
        }
        let content = std::fs::read_to_string(&path)?;
        let raw: serde_json::Value = serde_json::from_str(&content)?;
        let Some(raw_quotes) = raw.get("quotes").and_then(|q| q.as_object()) else {
            return Ok(None);
        };
        let mut quotes = Quotes::new();
        for (key, value) in raw_quotes {
            if let (Some(currency), Some(rate)) = (parse_quote_key(key), value.as_f64()) {
                quotes.insert(currency, rate);
            }
        }
        Ok(Some(quotes))
    }

    async fn put(&self, date: IsoDate, quotes: &Quotes) -> Result<(), ExchangeError> {
        let path = self.path_for_date(date);

        // Read existing file if present, merge quotes into it
        let mut raw: serde_json::Value = if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            serde_json::from_str(&content)?
        } else {
            serde_json::json!({
                "success": true,
                "historical": true,
                "date": date.0.to_string(),
                "source": "USD",
                "quotes": {}
            })
        };

        // Merge new quotes into the existing quotes object
        let raw_quotes = raw
            .get_mut("quotes")
            .and_then(|q| q.as_object_mut())
            .ok_or_else(|| ExchangeError::InvalidResponse(
                "Cache file missing 'quotes' object".to_string(),
            ))?;
        for (currency, &rate) in quotes {
            raw_quotes.insert(currency.quote_key(), serde_json::json!(rate));
        }

        // Write back
        let content = serde_json::to_string(&raw)?;
        std::fs::write(&path, content)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// ExchangeRateClient — fetches from CurrencyLayer with caching
// ---------------------------------------------------------------------------

pub struct ExchangeRateClient {
    api_key: String,
    http: reqwest::Client,
    cache: Box<dyn ForexCache>,
}

impl ExchangeRateClient {
    pub fn new(api_key: String, cache: Box<dyn ForexCache>) -> Self {
        Self {
            api_key,
            http: reqwest::Client::new(),
            cache,
        }
    }

    /// Get the exchange rate: 1 unit of `from_currency` = X EUR.
    ///
    /// For EUR: returns 1 (identity).
    /// For USD: returns USDEUR directly.
    /// For others (GBP, CHF, ...): cross-rate = USDEUR / USD{FROM}.
    pub async fn get_rate(
        &self,
        date: IsoDate,
        from_currency: Currency,
    ) -> Result<Decimal, ExchangeError> {
        // EUR → EUR is always 1
        if from_currency == Currency::EUR {
            return Ok(Decimal::ONE);
        }

        // Determine which quotes we need
        let needed: Vec<Currency> = if from_currency == Currency::USD {
            vec![Currency::EUR]
        } else {
            vec![Currency::EUR, from_currency]
        };

        // Check cache first
        let cached = self.cache.get(date).await?;
        let all_present = cached
            .as_ref()
            .is_some_and(|q| needed.iter().all(|c| q.contains_key(c)));

        let quotes = if all_present {
            cached.unwrap()
        } else {
            // Fetch from CurrencyLayer
            let fetched = self.fetch_from_api(date, &needed).await?;
            // Merge into cache
            self.cache.put(date, &fetched).await?;
            // Return merged: start with cached (if any), overlay fetched
            let mut merged = cached.unwrap_or_default();
            merged.extend(&fetched);
            merged
        };

        let usd_eur = quotes
            .get(&Currency::EUR)
            .ok_or_else(|| ExchangeError::InvalidResponse(
                "USDEUR quote not found in response".to_string(),
            ))?;
        let usd_eur = Decimal::try_from(*usd_eur)
            .map_err(|e| ExchangeError::InvalidResponse(format!("Invalid USDEUR rate: {e}")))?;

        if from_currency == Currency::USD {
            return Ok(usd_eur);
        }

        // Cross-rate: FROM_EUR = USDEUR / USD_FROM
        let usd_from = quotes
            .get(&from_currency)
            .ok_or_else(|| ExchangeError::CurrencyNotFound(from_currency.to_string()))?;
        let usd_from = Decimal::try_from(*usd_from)
            .map_err(|e| ExchangeError::InvalidResponse(
                format!("Invalid USD{from_currency} rate: {e}"),
            ))?;

        if usd_from.is_zero() {
            return Err(ExchangeError::InvalidResponse(
                format!("USD{from_currency} rate is zero, cannot compute cross-rate"),
            ));
        }

        Ok(usd_eur / usd_from)
    }

    /// Get the Holded `currencyChange` multiplier for a currency on a date.
    ///
    /// `currencyChange = 1 / rate_to_eur`
    /// Holded direction: `stored_EUR × currencyChange = original_face_value`
    pub async fn get_currency_change(
        &self,
        date: IsoDate,
        from_currency: Currency,
    ) -> Result<Decimal, ExchangeError> {
        let rate = self.get_rate(date, from_currency).await?;
        if rate.is_zero() {
            return Err(ExchangeError::InvalidResponse(
                format!("Rate for {from_currency} is zero, cannot compute currencyChange"),
            ));
        }
        Ok(Decimal::ONE / rate)
    }

    /// Fetch quotes from CurrencyLayer historical API.
    async fn fetch_from_api(
        &self,
        date: IsoDate,
        currencies: &[Currency],
    ) -> Result<Quotes, ExchangeError> {
        let currency_list: String = currencies
            .iter()
            .map(|c| c.as_str())
            .collect::<Vec<_>>()
            .join(",");

        let url = format!(
            "http://api.currencylayer.com/historical?access_key={}&date={}&currencies={}",
            self.api_key, date.0, currency_list
        );

        let resp = self.http.get(&url).send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ExchangeError::ApiError {
                status: status.as_u16(),
                body,
            });
        }

        let body: CurrencyLayerResponse = resp.json().await?;

        if !body.success {
            let info = body
                .error
                .and_then(|e| e.info)
                .unwrap_or_else(|| "Unknown error".to_string());
            return Err(ExchangeError::ApiError {
                status: 200,
                body: info,
            });
        }

        let raw_quotes = body.quotes.ok_or_else(|| {
            ExchangeError::InvalidResponse("Response missing 'quotes' field".to_string())
        })?;

        let mut quotes = Quotes::new();
        for (key, rate) in &raw_quotes {
            if let Some(currency) = parse_quote_key(key) {
                quotes.insert(currency, *rate);
            }
        }

        Ok(quotes)
    }
}

// ---------------------------------------------------------------------------
// CurrencyLayer API response shape
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
struct CurrencyLayerResponse {
    success: bool,
    #[allow(dead_code)]
    date: Option<String>,
    quotes: Option<HashMap<String, f64>>,
    error: Option<CurrencyLayerError>,
}

#[derive(Debug, serde::Deserialize)]
struct CurrencyLayerError {
    #[allow(dead_code)]
    code: Option<i32>,
    info: Option<String>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Parse a CurrencyLayer quote key like "USDEUR" into a Currency.
/// Returns None if the key doesn't start with "USD" or the currency is unknown.
fn parse_quote_key(key: &str) -> Option<Currency> {
    let target = key.strip_prefix("USD")?;
    Currency::from_str(target).ok()
}

/// Serialize Quotes back to the CurrencyLayer "USDXXX" key format.
fn quotes_to_api_keys(quotes: &Quotes) -> HashMap<String, f64> {
    quotes
        .iter()
        .map(|(currency, &rate)| (currency.quote_key(), rate))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::IsoDate;
    use std::sync::Mutex;

    /// Helper to construct IsoDate in tests
    fn date(s: &str) -> IsoDate {
        IsoDate::parse(s).unwrap()
    }

    // -- Currency parsing tests (pure, no stubs involved) --------------------

    #[test]
    fn currency_round_trips_through_str() {
        for currency in [
            Currency::EUR,
            Currency::USD,
            Currency::GBP,
            Currency::CHF,
        ] {
            let s = currency.as_str();
            let parsed: Currency = s.parse().unwrap();
            assert_eq!(currency, parsed);
        }
    }

    #[test]
    fn currency_parse_case_insensitive() {
        assert_eq!("eur".parse::<Currency>().unwrap(), Currency::EUR);
        assert_eq!("Usd".parse::<Currency>().unwrap(), Currency::USD);
        assert_eq!("gbp".parse::<Currency>().unwrap(), Currency::GBP);
    }

    #[test]
    fn currency_parse_unknown_returns_error() {
        let err = "XYZ".parse::<Currency>().unwrap_err();
        assert!(matches!(err, ExchangeError::CurrencyNotFound(s) if s == "XYZ"));
    }

    // -- Quote key helpers (pure) -------------------------------------------

    #[test]
    fn parse_quote_key_valid() {
        assert_eq!(parse_quote_key("USDEUR"), Some(Currency::EUR));
        assert_eq!(parse_quote_key("USDGBP"), Some(Currency::GBP));
    }

    #[test]
    fn parse_quote_key_invalid_prefix() {
        assert_eq!(parse_quote_key("EURSD"), None);
    }

    #[test]
    fn parse_quote_key_unknown_currency() {
        assert_eq!(parse_quote_key("USDXYZ"), None);
    }

    #[test]
    fn quotes_to_api_keys_produces_usd_prefixed_keys() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        quotes.insert(Currency::GBP, 0.72);

        let api_keys = quotes_to_api_keys(&quotes);
        assert_eq!(api_keys.get("USDEUR"), Some(&0.906));
        assert_eq!(api_keys.get("USDGBP"), Some(&0.72));
        assert_eq!(api_keys.len(), 2);
    }

    // -- FileSystemForexCache tests -----------------------------------------

    #[tokio::test]
    async fn fs_cache_get_returns_none_for_missing_date() {
        let dir = tempfile::tempdir().unwrap();
        let cache = FileSystemForexCache::new(dir.path().to_path_buf());

        let result = cache.get(date("2024-01-01")).await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn fs_cache_reads_existing_currencylayer_format() {
        let dir = tempfile::tempdir().unwrap();
        // Write a file in the exact format of existing forex-prices/ cache
        let content = r#"{"success":true,"terms":"https://currencylayer.com/terms","privacy":"https://currencylayer.com/privacy","historical":true,"date":"2024-01-01","timestamp":1704153599,"source":"USD","quotes":{"USDEUR":0.905987}}"#;
        std::fs::write(
            dir.path().join("forex-prices-2024-01-01.json"),
            content,
        )
        .unwrap();

        let cache = FileSystemForexCache::new(dir.path().to_path_buf());
        let quotes = cache.get(date("2024-01-01")).await.unwrap().unwrap();

        assert_eq!(quotes.get(&Currency::EUR), Some(&0.905987));
        assert_eq!(quotes.len(), 1);
    }

    #[tokio::test]
    async fn fs_cache_put_creates_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = FileSystemForexCache::new(dir.path().to_path_buf());

        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        cache.put(date("2024-06-15"), &quotes).await.unwrap();

        // Read back through get
        let read_back = cache.get(date("2024-06-15")).await.unwrap().unwrap();
        assert_eq!(read_back.get(&Currency::EUR), Some(&0.906));
    }

    #[tokio::test]
    async fn fs_cache_put_merges_new_quotes_into_existing() {
        let dir = tempfile::tempdir().unwrap();
        // Pre-populate with EUR only (like existing cache files)
        let content = r#"{"success":true,"terms":"https://currencylayer.com/terms","privacy":"https://currencylayer.com/privacy","historical":true,"date":"2024-01-01","timestamp":1704153599,"source":"USD","quotes":{"USDEUR":0.905987}}"#;
        std::fs::write(
            dir.path().join("forex-prices-2024-01-01.json"),
            content,
        )
        .unwrap();

        let cache = FileSystemForexCache::new(dir.path().to_path_buf());

        // Merge GBP into the existing file
        let mut new_quotes = Quotes::new();
        new_quotes.insert(Currency::GBP, 0.785);
        cache.put(date("2024-01-01"), &new_quotes).await.unwrap();

        // Both EUR (original) and GBP (new) should be present
        let merged = cache.get(date("2024-01-01")).await.unwrap().unwrap();
        assert_eq!(merged.get(&Currency::EUR), Some(&0.905987));
        assert_eq!(merged.get(&Currency::GBP), Some(&0.785));
    }

    #[tokio::test]
    async fn fs_cache_reads_real_forex_prices_file() {
        // Test against an actual file from the existing cache if available
        let path = PathBuf::from("forex-prices");
        if !path.exists() {
            return; // Skip if not in holded-mcp directory
        }

        let cache = FileSystemForexCache::new(path);
        let quotes = cache.get(date("2024-01-01")).await.unwrap();

        if let Some(quotes) = quotes {
            // If the file exists, EUR quote must be present
            assert!(quotes.contains_key(&Currency::EUR));
            let eur_rate = quotes[&Currency::EUR];
            // Sanity: USDEUR rate should be between 0.5 and 1.5
            assert!(eur_rate > 0.5 && eur_rate < 1.5, "USDEUR rate {eur_rate} outside sane range");
        }
    }

    // -- ExchangeRateClient tests (with mock cache) -------------------------

    /// In-memory cache for testing ExchangeRateClient without filesystem
    struct MockCache {
        data: Mutex<HashMap<IsoDate, Quotes>>,
    }

    impl MockCache {
        fn new() -> Self {
            Self {
                data: Mutex::new(HashMap::new()),
            }
        }

        fn with_quotes(d: IsoDate, quotes: Quotes) -> Self {
            let mut data = HashMap::new();
            data.insert(d, quotes);
            Self {
                data: Mutex::new(data),
            }
        }
    }

    #[async_trait::async_trait]
    impl ForexCache for MockCache {
        async fn get(&self, date: IsoDate) -> Result<Option<Quotes>, ExchangeError> {
            Ok(self.data.lock().unwrap().get(&date).cloned())
        }

        async fn put(&self, date: IsoDate, quotes: &Quotes) -> Result<(), ExchangeError> {
            let mut data = self.data.lock().unwrap();
            let entry = data.entry(date).or_default();
            entry.extend(quotes);
            Ok(())
        }
    }

    #[tokio::test]
    async fn get_rate_usd_returns_usdeur_directly() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        let d = date("2024-01-15");

        let cache = MockCache::with_quotes(d, quotes);
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate(d, Currency::USD).await.unwrap();
        // 1 USD = 0.906 EUR
        assert_eq!(rate, Decimal::from_str("0.906").unwrap());
    }

    #[tokio::test]
    async fn get_rate_gbp_computes_cross_rate() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        quotes.insert(Currency::GBP, 0.785);
        let d = date("2024-01-15");

        let cache = MockCache::with_quotes(d, quotes);
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate(d, Currency::GBP).await.unwrap();
        // 1 GBP = USDEUR / USDGBP = 0.906 / 0.785 ≈ 1.1541
        let expected = Decimal::from_str("0.906").unwrap()
            / Decimal::from_str("0.785").unwrap();
        assert_eq!(rate, expected);
    }

    #[tokio::test]
    async fn get_currency_change_is_inverse_of_rate() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        let d = date("2024-01-15");

        let cache = MockCache::with_quotes(d, quotes);
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate(d, Currency::USD).await.unwrap();
        let change = client
            .get_currency_change(d, Currency::USD)
            .await
            .unwrap();

        // currencyChange = 1 / rate
        assert_eq!(change, Decimal::ONE / rate);
    }

    #[tokio::test]
    async fn get_rate_eur_returns_one() {
        // EUR → EUR rate should always be 1.0
        let cache = MockCache::new();
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate(date("2024-01-15"), Currency::EUR).await.unwrap();
        assert_eq!(rate, Decimal::ONE);
    }
}
