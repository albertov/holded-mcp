#![allow(dead_code, unused_variables)]

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use rust_decimal::Decimal;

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
    async fn get(&self, date: &str) -> Result<Option<Quotes>, ExchangeError>;

    /// Write/merge quotes for a date. Merges new keys into existing dict.
    async fn put(&self, date: &str, quotes: &Quotes) -> Result<(), ExchangeError>;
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

    fn path_for_date(&self, date: &str) -> PathBuf {
        self.dir.join(format!("forex-prices-{date}.json"))
    }
}

#[async_trait::async_trait]
impl ForexCache for FileSystemForexCache {
    async fn get(&self, date: &str) -> Result<Option<Quotes>, ExchangeError> {
        todo!("FileSystemForexCache::get")
    }

    async fn put(&self, date: &str, quotes: &Quotes) -> Result<(), ExchangeError> {
        todo!("FileSystemForexCache::put")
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
    /// For USD: returns USDEUR directly.
    /// For others (GBP, CHF, ...): cross-rate = USDEUR / USD{FROM}.
    pub async fn get_rate(
        &self,
        date: &str,
        from_currency: Currency,
    ) -> Result<Decimal, ExchangeError> {
        todo!("ExchangeRateClient::get_rate")
    }

    /// Get the Holded `currencyChange` multiplier for a currency on a date.
    ///
    /// `currencyChange = 1 / rate_to_eur`
    /// Holded direction: `stored_EUR × currencyChange = original_face_value`
    pub async fn get_currency_change(
        &self,
        date: &str,
        from_currency: Currency,
    ) -> Result<Decimal, ExchangeError> {
        todo!("ExchangeRateClient::get_currency_change")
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
    use std::sync::Mutex;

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

        let result = cache.get("2024-01-01").await.unwrap();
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
        let quotes = cache.get("2024-01-01").await.unwrap().unwrap();

        assert_eq!(quotes.get(&Currency::EUR), Some(&0.905987));
        assert_eq!(quotes.len(), 1);
    }

    #[tokio::test]
    async fn fs_cache_put_creates_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = FileSystemForexCache::new(dir.path().to_path_buf());

        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        cache.put("2024-06-15", &quotes).await.unwrap();

        // Read back through get
        let read_back = cache.get("2024-06-15").await.unwrap().unwrap();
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
        cache.put("2024-01-01", &new_quotes).await.unwrap();

        // Both EUR (original) and GBP (new) should be present
        let merged = cache.get("2024-01-01").await.unwrap().unwrap();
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
        let quotes = cache.get("2024-01-01").await.unwrap();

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
        data: Mutex<HashMap<String, Quotes>>,
    }

    impl MockCache {
        fn new() -> Self {
            Self {
                data: Mutex::new(HashMap::new()),
            }
        }

        fn with_quotes(date: &str, quotes: Quotes) -> Self {
            let mut data = HashMap::new();
            data.insert(date.to_string(), quotes);
            Self {
                data: Mutex::new(data),
            }
        }
    }

    #[async_trait::async_trait]
    impl ForexCache for MockCache {
        async fn get(&self, date: &str) -> Result<Option<Quotes>, ExchangeError> {
            Ok(self.data.lock().unwrap().get(date).cloned())
        }

        async fn put(&self, date: &str, quotes: &Quotes) -> Result<(), ExchangeError> {
            let mut data = self.data.lock().unwrap();
            let entry = data.entry(date.to_string()).or_default();
            entry.extend(quotes);
            Ok(())
        }
    }

    #[tokio::test]
    async fn get_rate_usd_returns_usdeur_directly() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);

        let cache = MockCache::with_quotes("2024-01-15", quotes);
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate("2024-01-15", Currency::USD).await.unwrap();
        // 1 USD = 0.906 EUR
        assert_eq!(rate, Decimal::from_str("0.906").unwrap());
    }

    #[tokio::test]
    async fn get_rate_gbp_computes_cross_rate() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);
        quotes.insert(Currency::GBP, 0.785);

        let cache = MockCache::with_quotes("2024-01-15", quotes);
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate("2024-01-15", Currency::GBP).await.unwrap();
        // 1 GBP = USDEUR / USDGBP = 0.906 / 0.785 ≈ 1.1541
        let expected = Decimal::from_str("0.906").unwrap()
            / Decimal::from_str("0.785").unwrap();
        assert_eq!(rate, expected);
    }

    #[tokio::test]
    async fn get_currency_change_is_inverse_of_rate() {
        let mut quotes = Quotes::new();
        quotes.insert(Currency::EUR, 0.906);

        let cache = MockCache::with_quotes("2024-01-15", quotes);
        let client = ExchangeRateClient::new(
            "test-key".to_string(),
            Box::new(cache),
        );

        let rate = client.get_rate("2024-01-15", Currency::USD).await.unwrap();
        let change = client
            .get_currency_change("2024-01-15", Currency::USD)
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

        let rate = client.get_rate("2024-01-15", Currency::EUR).await.unwrap();
        assert_eq!(rate, Decimal::ONE);
    }
}
