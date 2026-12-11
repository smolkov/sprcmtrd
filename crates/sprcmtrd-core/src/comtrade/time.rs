//! Dates and times of a recording: civil times as written in the `.cfg`,
//! without a time zone.

use jiff::SignedDuration;
use serde::Serializer;

/// A date and time of a recording.
pub type DateTime = jiff::civil::DateTime;

/// `t` plus `seconds`, to the nearest ns. Saturates at the ends of the
/// range (years −9999 and 9999) instead of failing: only a broken file gets
/// there.
pub fn add_seconds(t: DateTime, seconds: f64) -> DateTime {
    t.saturating_add(SignedDuration::from_nanos((seconds * 1e9).round() as i64))
}

/// Seconds from `from` to `to`, to the µs (truncated toward zero).
pub fn seconds_between(from: DateTime, to: DateTime) -> f64 {
    to.duration_since(from).as_micros() as f64 * 1e-6
}

/// `2020-01-01T00:00:00.012500`: ISO 8601 with the fraction in groups of
/// 3, 6 or 9 digits as needed (none for whole seconds), the form of the JSON
/// output since 0.1.
pub fn iso(t: &DateTime) -> String {
    let ns = t.subsec_nanosecond();
    let fraction = if ns == 0 {
        String::new()
    } else if ns % 1_000_000 == 0 {
        format!(".{:03}", ns / 1_000_000)
    } else if ns % 1_000 == 0 {
        format!(".{:06}", ns / 1_000)
    } else {
        format!(".{ns:09}")
    };
    format!("{}{fraction}", t.strftime("%Y-%m-%dT%H:%M:%S"))
}

/// Serializes a [`DateTime`] as [`iso`] (`#[serde(serialize_with = …)]`).
pub fn serialize<S: Serializer>(t: &DateTime, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&iso(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn iso_groups_the_fraction() {
        let t = |ns| iso(&date(2020, 1, 1).at(8, 30, 5, ns));
        assert_eq!(t(0), "2020-01-01T08:30:05");
        assert_eq!(t(500_000_000), "2020-01-01T08:30:05.500");
        assert_eq!(t(12_500_000), "2020-01-01T08:30:05.012500");
        assert_eq!(t(500_100_000), "2020-01-01T08:30:05.500100");
        assert_eq!(t(1), "2020-01-01T08:30:05.000000001");
        let json = serde_json::to_string(&Wrapped {
            t: date(1995, 2, 28).at(23, 59, 59, 600_000_000),
        })
        .unwrap();
        assert_eq!(json, r#"{"t":"1995-02-28T23:59:59.600"}"#);
    }

    #[derive(serde::Serialize)]
    struct Wrapped {
        #[serde(serialize_with = "serialize")]
        t: DateTime,
    }

    #[test]
    fn offsets_round_and_saturate() {
        let t = date(2020, 1, 1).at(0, 0, 0, 0);
        assert_eq!(add_seconds(t, 0.0125), date(2020, 1, 1).at(0, 0, 0, 12_500_000));
        assert_eq!(add_seconds(t, -1.4e-9), date(2019, 12, 31).at(23, 59, 59, 999_999_999));
        assert_eq!(add_seconds(DateTime::MAX, 1.0), DateTime::MAX);
        assert_eq!(add_seconds(DateTime::MIN, -1e9), DateTime::MIN);
        let later = date(2020, 1, 1).at(0, 0, 0, 10_000_999);
        assert_eq!(seconds_between(t, later), 0.01);
        assert_eq!(seconds_between(later, t), -0.01);
    }
}
