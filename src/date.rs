use std::sync::LazyLock;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Holded stores dates as epoch timestamps representing midnight in the
/// account's local timezone.  We need to convert through that timezone
/// so that extracting the date component gives the correct calendar day.
///
/// Defaults to Europe/Madrid; override with `HOLDED_TIMEZONE` env var.
static HOLDED_TZ: LazyLock<Tz> = LazyLock::new(|| {
    std::env::var("HOLDED_TIMEZONE")
        .ok()
        .and_then(|s| s.parse::<Tz>().ok())
        .unwrap_or(chrono_tz::Europe::Madrid)
});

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
        self.0
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(*HOLDED_TZ)
            .single()
            // Midnight is never in a DST gap in Europe/Madrid (clocks
            // change at 2 am/3 am), so .single() always returns Some.
            // The fallback to 3 am is purely defensive.
            .unwrap_or_else(|| {
                self.0
                    .and_hms_opt(3, 0, 0)
                    .unwrap()
                    .and_local_timezone(*HOLDED_TZ)
                    .unwrap()
            })
            .timestamp()
    }

    /// Timestamp for end of day (23:59:59) in the Holded timezone.
    /// Use for date range upper bounds so the entire day is included.
    pub fn to_end_of_day_timestamp(&self) -> i64 {
        self.0
            .and_hms_opt(23, 59, 59)
            .unwrap()
            .and_local_timezone(*HOLDED_TZ)
            .single()
            .unwrap_or_else(|| {
                self.0
                    .and_hms_opt(23, 0, 0)
                    .unwrap()
                    .and_local_timezone(*HOLDED_TZ)
                    .unwrap()
            })
            .timestamp()
    }

    pub fn from_timestamp(ts: i64) -> Option<Self> {
        DateTime::<Utc>::from_timestamp(ts, 0).map(|dt| {
            let local = dt.with_timezone(&*HOLDED_TZ);
            IsoDate(local.date_naive())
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
    fn test_to_timestamp_midnight_madrid() {
        // 2026-02-12 is in CET (UTC+1), so midnight Madrid = 2026-02-11T23:00:00Z
        let date = IsoDate::parse("2026-02-12").unwrap();
        let ts = date.to_timestamp();
        // Midnight CET = UTC-1h
        let expected = chrono::DateTime::<Utc>::from_naive_utc_and_offset(
            NaiveDate::from_ymd_opt(2026, 2, 11)
                .unwrap()
                .and_hms_opt(23, 0, 0)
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

    #[test]
    fn from_timestamp_holded_cest_epoch() {
        // Holded stores May 21 as midnight CEST (UTC+2) = 1716242400
        // i.e. 2024-05-20T22:00:00Z — current code wrongly returns May 20
        let date = IsoDate::from_timestamp(1716242400).unwrap();
        assert_eq!(date.0.to_string(), "2024-05-21");
    }

    #[test]
    fn test_to_end_of_day_timestamp() {
        // 2024-12-31 end of day in CET (UTC+1) = 2024-12-31T22:59:59Z
        let date = IsoDate::parse("2024-12-31").unwrap();
        let start = date.to_timestamp();
        let end = date.to_end_of_day_timestamp();
        // End of day should be 23h59m59s after start of day
        assert_eq!(end - start, 23 * 3600 + 59 * 60 + 59);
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
