use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Error, Debug, PartialEq)]
pub enum ParseDateError {
    #[error("Invalid date format: expected ISO 8601 (YYYY-MM-DD), got '{0}'")]
    InvalidFormat(String),
    #[error("Date out of range: '{0}'")]
    OutOfRange(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IsoDate(pub NaiveDate);

impl IsoDate {
    pub fn parse(s: &str) -> Result<Self, ParseDateError> {
        NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .map(IsoDate)
            .map_err(|_| ParseDateError::InvalidFormat(s.to_string()))
    }

    pub fn to_timestamp(&self) -> i64 {
        let dt: DateTime<Utc> =
            DateTime::<Utc>::from_naive_utc_and_offset(self.0.and_hms_opt(0, 0, 0).unwrap(), Utc);
        dt.timestamp()
    }

    pub fn from_timestamp(ts: i64) -> Option<Self> {
        DateTime::<Utc>::from_timestamp(ts, 0).and_then(|dt| {
            let naive = dt.naive_utc();
            Some(IsoDate(naive.date()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;
    use proptest::prelude::*;

    #[test]
    fn test_parse_valid_date() {
        let date = IsoDate::parse("2026-02-12").unwrap();
        assert_eq!(date.0.year(), 2026);
        assert_eq!(date.0.month(), 2);
        assert_eq!(date.0.day(), 12);
    }

    #[test]
    fn test_parse_rejects_invalid() {
        assert!(IsoDate::parse("not-a-date").is_err());
        assert!(IsoDate::parse("2026-13-01").is_err());
        assert!(IsoDate::parse("12/02/2026").is_err());
        assert!(IsoDate::parse("").is_err());
    }

    #[test]
    fn test_to_timestamp_midnight_utc() {
        let date = IsoDate::parse("2026-02-12").unwrap();
        let ts = date.to_timestamp();
        let expected = chrono::DateTime::<Utc>::from_naive_utc_and_offset(
            NaiveDate::from_ymd_opt(2026, 2, 12)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            Utc,
        )
        .timestamp();
        assert_eq!(ts, expected);
    }

    #[test]
    fn test_from_timestamp() {
        let date = IsoDate::parse("2026-02-12").unwrap();
        let ts = date.to_timestamp();
        let recovered = IsoDate::from_timestamp(ts).unwrap();
        assert_eq!(date, recovered);
    }

    proptest! {
        #[test]
        fn test_date_roundtrip(year in 1970..2100i32, month in 1..=12u32, day in 1..=28u32) {
            if let Ok(date) = IsoDate::parse(&format!("{:04}-{:02}-{:02}", year, month, day)) {
                let ts = date.to_timestamp();
                let recovered = IsoDate::from_timestamp(ts);
                prop_assert!(recovered.is_some());
                prop_assert_eq!(date, recovered.unwrap());
            }
        }
    }
}
