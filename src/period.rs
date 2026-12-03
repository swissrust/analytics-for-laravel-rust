//! The time span a report covers, and the steps its chart is drawn in.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde::Serialize;

/// The steps of a report's chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bucket {
    Hour,
    Day,
    Month,
}

/// A time span, in the time zone reports are made in.
#[derive(Debug, Clone)]
pub struct Period {
    /// The first millisecond of the span, since 1970.
    pub from: i64,
    /// The first millisecond after the span.
    pub to: i64,
    pub bucket: Bucket,
    /// What was asked for, such as `7d`.
    pub name: String,
    zone: TimeZone,
}

/// The longest span a report covers, in days.
const LONGEST: i64 = 3 * 366;

impl Period {
    /// Reads a span: `today`, `yesterday`, `7d` (the last seven days, today included), `month`
    /// (this month), `12mo` (the last twelve months, this one included), or two dates as
    /// `2026-01-01..2026-01-31`.
    ///
    /// # Errors
    ///
    /// Fails when the span or the time zone can't be read, or the span is longer than three years.
    pub fn parse(span: &str, zone: &str, now: i64) -> Result<Self, String> {
        let zone = TimeZone::get(zone)
            .map_err(|_| format!("`{zone}` isn't a time zone, such as Europe/Zurich."))?;
        let now = Timestamp::from_millisecond(now)
            .map_err(|error| error.to_string())?
            .to_zoned_datetime(zone.clone());
        let today = now.date();
        let unreadable = || {
            format!(
                "`{span}` isn't a time span. Use today, yesterday, 7d, 30d, month, 12mo, or two dates as 2026-01-01..2026-01-31."
            )
        };
        let name = span.trim().to_ascii_lowercase();

        let (first, after, bucket) = if name == "today" {
            (today, tomorrow_of(today)?, Bucket::Hour)
        } else if name == "yesterday" {
            (yesterday_of(today)?, today, Bucket::Hour)
        } else if name == "month" {
            let first = today.first_of_month();
            (first, add_months(first, 1)?, Bucket::Day)
        } else if let Some(months) = name.strip_suffix("mo") {
            let months: i64 = months.parse().map_err(|_| unreadable())?;
            if !(1..=36).contains(&months) {
                return Err(unreadable());
            }
            let first = add_months(today.first_of_month(), 1 - months)?;
            (first, add_months(today.first_of_month(), 1)?, Bucket::Month)
        } else if let Some(days) = name.strip_suffix('d') {
            let days: i64 = days.parse().map_err(|_| unreadable())?;
            if !(1..=LONGEST).contains(&days) {
                return Err(unreadable());
            }
            let first = today
                .checked_sub((days - 1).days())
                .map_err(|error| error.to_string())?;
            (first, tomorrow_of(today)?, bucket_for(days))
        } else if let Some((first, last)) = name.split_once("..") {
            let first: Date = first.trim().parse().map_err(|_| unreadable())?;
            let last: Date = last.trim().parse().map_err(|_| unreadable())?;
            let days = i64::from((last - first).get_days()) + 1;
            if !(1..=LONGEST).contains(&days) {
                return Err(format!(
                    "`{span}` must run forward, and for three years at most."
                ));
            }
            (first, tomorrow_of(last)?, bucket_for(days))
        } else {
            return Err(unreadable());
        };

        Ok(Self {
            from: start_of(first, &zone)?,
            to: start_of(after, &zone)?,
            bucket,
            name,
            zone,
        })
    }

    /// The span of the same length right before this one, to compare with.
    pub fn previous(&self) -> Self {
        Self {
            from: self.from - (self.to - self.from),
            to: self.from,
            ..self.clone()
        }
    }

    /// Where each step of the chart starts, and what it is called.
    pub(crate) fn steps(&self) -> Vec<(i64, String)> {
        let mut steps = Vec::new();
        let Ok(start) = Timestamp::from_millisecond(self.from) else {
            return steps;
        };
        let mut at: ZonedDateTime = start.to_zoned_datetime(self.zone.clone());

        while at.timestamp().as_millisecond() < self.to && steps.len() < 2000 {
            let (label, next) = match self.bucket {
                Bucket::Hour => (
                    at.strftime("%Y-%m-%d %H:00").to_string(),
                    at.checked_add(1.hour()),
                ),
                Bucket::Day => (at.strftime("%Y-%m-%d").to_string(), at.checked_add(1.day())),
                Bucket::Month => (at.strftime("%Y-%m").to_string(), at.checked_add(1.month())),
            };
            steps.push((at.timestamp().as_millisecond(), label));
            match next {
                Ok(next) => at = next,
                Err(_) => break,
            }
        }

        steps
    }

    /// The first and the last day of the span, as dates.
    pub(crate) fn days(&self) -> (String, String) {
        let date = |moment: i64| {
            Timestamp::from_millisecond(moment)
                .map(|at| {
                    at.to_zoned_datetime(self.zone.clone())
                        .strftime("%Y-%m-%d")
                        .to_string()
                })
                .unwrap_or_default()
        };

        (date(self.from), date(self.to - 1))
    }
}

fn bucket_for(days: i64) -> Bucket {
    match days {
        ..=2 => Bucket::Hour,
        3..=92 => Bucket::Day,
        _ => Bucket::Month,
    }
}

fn tomorrow_of(date: Date) -> Result<Date, String> {
    date.tomorrow().map_err(|error| error.to_string())
}

fn yesterday_of(date: Date) -> Result<Date, String> {
    date.yesterday().map_err(|error| error.to_string())
}

fn add_months(date: Date, months: i64) -> Result<Date, String> {
    date.checked_add(months.months())
        .map_err(|error| error.to_string())
}

fn start_of(date: Date, zone: &TimeZone) -> Result<i64, String> {
    date.to_zoned_datetime(zone.clone())
        .map(|start| start.timestamp().as_millisecond())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-03-15 11:30 UTC.
    const NOW: i64 = 1_773_574_200_000;
    const HOUR: i64 = 3_600_000;

    #[test]
    fn spans_are_read_in_the_report_s_time_zone() {
        let today = Period::parse("today", "Europe/Zurich", NOW).unwrap();
        let week = Period::parse("7d", "Europe/Zurich", NOW).unwrap();
        let year = Period::parse("12mo", "UTC", NOW).unwrap();
        let dates = Period::parse("2026-01-01..2026-01-31", "UTC", NOW).unwrap();

        assert_eq!(
            today.days(),
            ("2026-03-15".to_owned(), "2026-03-15".to_owned())
        );
        assert_eq!(today.to - today.from, 24 * HOUR);
        // Midnight in Zurich is 23:00 UTC the day before.
        assert_eq!(today.from.rem_euclid(24 * HOUR), 23 * HOUR);
        assert_eq!(today.steps().len(), 24);
        assert_eq!(
            week.days(),
            ("2026-03-09".to_owned(), "2026-03-15".to_owned())
        );
        assert_eq!(week.steps().len(), 7);
        assert_eq!(week.steps()[0].1, "2026-03-09");
        assert_eq!(
            year.days(),
            ("2025-04-01".to_owned(), "2026-03-31".to_owned())
        );
        assert_eq!(year.steps().len(), 12);
        assert_eq!(year.steps()[11].1, "2026-03");
        assert_eq!(dates.steps().len(), 31);
        assert_eq!(dates.bucket, Bucket::Day);
    }

    #[test]
    fn a_day_with_a_changed_clock_is_still_one_day() {
        // Clocks go forward in Zurich on 2026-03-29.
        let day = Period::parse("2026-03-29..2026-03-29", "Europe/Zurich", NOW).unwrap();

        assert_eq!(day.to - day.from, 23 * HOUR);
        assert_eq!(day.steps().len(), 23);
    }

    #[test]
    fn the_span_before_has_the_same_length() {
        let week = Period::parse("7d", "UTC", NOW).unwrap();
        let before = week.previous();

        assert_eq!(before.to, week.from);
        assert_eq!(before.to - before.from, week.to - week.from);
    }

    #[test]
    fn what_is_no_span_is_refused() {
        for span in [
            "",
            "week",
            "0d",
            "5000d",
            "99mo",
            "2026-02-01..2026-01-01",
            "2026-13-01..2026-13-02",
            "7",
        ] {
            assert!(Period::parse(span, "UTC", NOW).is_err(), "{span}");
        }
        assert!(Period::parse("7d", "Mars/Olympus", NOW).is_err());
    }
}
