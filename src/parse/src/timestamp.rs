//! Timestamp normalization across RFC 3339, numeric offsets, named IANA zones, syslog missing years,
//! Apache/Nginx CLF timestamps, DST gaps and overlaps, and per-source clock skew calculation.

use chrono::{DateTime, Datelike, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use logforge_core::{LogforgeError, Result};

/// Normalized UTC timestamp with original input text and observed clock skew relative to `reference_now`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedTimestamp {
    pub utc: DateTime<Utc>,
    pub original: String,
    pub clock_skew_seconds: i64,
}

/// Normalizes an input timestamp string into UTC.
///
/// - Handles explicit numeric offsets (`+02:00`, `-0500`, `Z`)
/// - Handles named IANA timezone Suffixes (`2026-03-29 03:30:00 Europe/Athens`) or source fallback zone
/// - Resolves missing years in RFC 3164 syslog (`Oct 11 22:14:15`) against `file_mtime` (or `reference_now`),
///   rolling back one year if a December log is read in January
/// - Resolves DST spring-forward gaps by advancing into the post-transition offset without failing,
///   and resolves autumn overlaps deterministically to the earliest valid occurrence
pub fn normalize_timestamp(
    raw: &str,
    source_tz: Tz,
    file_mtime: Option<DateTime<Utc>>,
    reference_now: DateTime<Utc>,
) -> Result<NormalizedTimestamp> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LogforgeError::Parse {
            parser: "timestamp".to_string(),
            reason: "empty timestamp".to_string(),
        });
    }

    let anchor = file_mtime.unwrap_or(reference_now);

    if let Some(utc) = try_parse_explicit_offset(trimmed)
        .or_else(|| try_parse_clf(trimmed))
        .or_else(|| try_parse_named_zone_suffix(trimmed))
        .or_else(|| try_parse_epoch(trimmed))
        .or_else(|| try_parse_syslog_no_year(trimmed, source_tz, anchor))
        .or_else(|| try_parse_local_naive(trimmed, source_tz))
    {
        let skew = utc.timestamp() - reference_now.timestamp();
        return Ok(NormalizedTimestamp {
            utc,
            original: trimmed.to_string(),
            clock_skew_seconds: skew,
        });
    }

    Err(LogforgeError::Parse {
        parser: "timestamp".to_string(),
        reason: format!("unrecognized timestamp '{trimmed}'"),
    })
}

fn try_parse_explicit_offset(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    for fmt in [
        "%Y-%m-%d %H:%M:%S%:z",
        "%Y-%m-%d %H:%M:%S%z",
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%d %H:%M:%S%.f%:z",
        "%Y-%m-%d %H:%M:%S%.f%z",
        "%b %d %Y %H:%M:%S %z",
    ] {
        if let Ok(dt) = DateTime::parse_from_str(s, fmt) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    None
}

fn try_parse_clf(s: &str) -> Option<DateTime<Utc>> {
    let clean = s.trim_start_matches('[').trim_end_matches(']');
    DateTime::parse_from_str(clean, "%d/%b/%Y:%H:%M:%S %z")
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn try_parse_named_zone_suffix(s: &str) -> Option<DateTime<Utc>> {
    let (datetime_part, zone_part) = s.rsplit_once(' ')?;
    let tz: Tz = zone_part.parse().ok()?;
    try_parse_local_naive(datetime_part.trim(), tz)
}

fn try_parse_epoch(s: &str) -> Option<DateTime<Utc>> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let val: i64 = s.parse().ok()?;
    if s.len() == 13 {
        DateTime::<Utc>::from_timestamp_millis(val)
    } else if s.len() == 10 {
        DateTime::<Utc>::from_timestamp(val, 0)
    } else {
        None
    }
}

fn try_parse_syslog_no_year(
    s: &str,
    tz: Tz,
    anchor_utc: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    // Example: "Oct 11 22:14:15" or "Oct  2 04:05:06"
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let month = match parts[0] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let day: u32 = parts[1].parse().ok()?;
    let time = NaiveTime::parse_from_str(parts[2], "%H:%M:%S").ok()?;

    let anchor_local = anchor_utc.with_timezone(&tz);
    let mut year = anchor_local.year();
    if month == 12 && anchor_local.month() == 1 {
        year -= 1;
    } else if month > anchor_local.month() + 1 {
        year -= 1;
    }

    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let naive = NaiveDateTime::new(date, time);
    Some(resolve_local_datetime(tz, naive))
}

fn try_parse_local_naive(s: &str, tz: Tz) -> Option<DateTime<Utc>> {
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(s, fmt) {
            return Some(resolve_local_datetime(tz, naive));
        }
    }
    None
}

/// Resolves local wall-clock time across unambiguous, ambiguous (DST fall-back overlap), and non-existent (DST spring-forward gap) instants.
fn resolve_local_datetime(tz: Tz, naive: NaiveDateTime) -> DateTime<Utc> {
    match tz.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(earliest, _latest) => earliest.with_timezone(&Utc),
        LocalResult::None => {
            // Spring-forward DST gap: step forward minute by minute up to 3 hours to land on the valid post-transition instant.
            for mins in 1..=180 {
                let shifted = naive + chrono::Duration::minutes(mins);
                match tz.from_local_datetime(&shifted) {
                    LocalResult::Single(dt) => return dt.with_timezone(&Utc),
                    LocalResult::Ambiguous(earliest, _) => return earliest.with_timezone(&Utc),
                    LocalResult::None => continue,
                }
            }
            DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_instant_in_three_timezone_formats_normalizes_to_one_utc_value() {
        let ref_now = Utc.with_ymd_and_hms(2026, 6, 1, 13, 0, 0).unwrap();
        let a = normalize_timestamp("2026-06-01T12:00:00Z", chrono_tz::UTC, None, ref_now).unwrap();
        let b = normalize_timestamp(
            "2026-06-01T15:00:00+03:00",
            chrono_tz::UTC,
            None,
            ref_now,
        )
        .unwrap();
        let c = normalize_timestamp(
            "2026-06-01 08:00:00 America/New_York",
            chrono_tz::UTC,
            None,
            ref_now,
        )
        .unwrap();
        let d = normalize_timestamp(
            "01/Jun/2026:14:00:00 +0200",
            chrono_tz::UTC,
            None,
            ref_now,
        )
        .unwrap();

        assert_eq!(a.utc, b.utc);
        assert_eq!(b.utc, c.utc);
        assert_eq!(c.utc, d.utc);
    }

    #[test]
    fn syslog_missing_year_dst_gaps_overlaps_and_skew_are_handled() {
        let ref_now = Utc.with_ymd_and_hms(2026, 1, 2, 0, 10, 0).unwrap();
        let mtime = Utc.with_ymd_and_hms(2026, 1, 1, 0, 5, 0).unwrap();

        // Missing year in December log read on Jan 1 rolls back to 2025
        let dec = normalize_timestamp(
            "Dec 31 23:58:00",
            chrono_tz::UTC,
            Some(mtime),
            ref_now,
        )
        .unwrap();
        assert_eq!(dec.utc.year(), 2025);

        // DST spring-forward gap in Europe/Athens (2026-03-29 03:30 does not exist; clocks jump 03:00 -> 04:00)
        let gap = normalize_timestamp(
            "2026-03-29 03:30:00",
            chrono_tz::Europe::Athens,
            None,
            ref_now,
        )
        .unwrap();
        assert_eq!(
            gap.utc,
            Utc.with_ymd_and_hms(2026, 3, 29, 1, 0, 0).unwrap()
        );

        // DST fall-back overlap in Europe/Athens (2026-10-25 03:30 occurs twice: EEST +03 then EET +02)
        let overlap = normalize_timestamp(
            "2026-10-25 03:30:00",
            chrono_tz::Europe::Athens,
            None,
            ref_now,
        )
        .unwrap();
        assert_eq!(
            overlap.utc,
            Utc.with_ymd_and_hms(2026, 10, 25, 0, 30, 0).unwrap()
        );

        // Clock skew calculation
        let skewed = normalize_timestamp("2026-01-02T01:10:00Z", chrono_tz::UTC, None, ref_now).unwrap();
        assert_eq!(skewed.clock_skew_seconds, 3600);
    }
}
