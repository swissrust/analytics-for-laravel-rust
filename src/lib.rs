//! Self-hosted, privacy-friendly web analytics for Laravel for Rust applications.
//!
//! Page views are counted on the server, as requests pass: no cookie, no script, and nothing
//! an ad blocker could block. A visitor is a number that changes every day and can't be turned
//! back into an address. An optional script adds what only a browser knows: how fast pages
//! were, screen sizes, and clicks that lead away.
//!
//! - [`AnalyticsServiceProvider`] registers everything.
//! - [`event`] records what a visitor did; [`goal`] and [`funnel`] name what counts as success.
//! - [`stats`] makes a report; the dashboard at `/_analytics`, `analytics:report`, and the
//!   tools for agents show it.
//!
//! See the [README](https://github.com/swissrust/analytics-for-laravel-rust) for the guide.

mod agent;
mod collect;
mod commands;
mod config;
mod count;
mod dashboard;
mod event;
mod goals;
mod hit;
mod local;
pub mod pattern;
mod period;
mod privacy;
mod provider;
mod rum;
mod source;
mod stats;
mod store;
mod tools;

use laravel::container::Inject;

pub use config::AnalyticsConfig;
pub use count::track;
pub use dashboard::{authorize, reach};
pub use event::{Event, event};
pub use goals::{Step, funnel, goal};
pub use period::{Bucket, Period};
pub use provider::AnalyticsServiceProvider;
pub use rum::{Group, Loading, PageChanges, PageSpeed, ScriptError, Speed, SpeedPoint, Vital};
pub use stats::{
    Count, Filter, Funnel, FunnelStep, Page, Point, Reached, Row, Span, Stats, Totals,
};
pub use store::Recorder;

/// How many rows each list of a report has at most.
const MOST_ROWS: usize = 100;
/// How long a visitor counts as being on the site after a page view.
const LIVE_FOR: i64 = 5 * 60 * 1000;

/// The application's recorder.
///
/// # Errors
///
/// Fails when [`AnalyticsServiceProvider`] isn't registered, or analytics is turned off.
pub async fn recorder() -> laravel::Result<Inject<Recorder>> {
    laravel::container::resolve::<Recorder>().await
}

/// A report of a time span: `today`, `yesterday`, `7d`, `30d`, `month`, `12mo`, or two dates
/// as `2026-01-01..2026-01-31`. Its `previous` holds the totals of the span right before.
///
/// A report that takes longer than a quarter of a second to make is kept for a minute.
///
/// # Errors
///
/// Fails with a 422 when the span can't be read, and when the database can't be.
pub async fn stats(period: &str, filter: Filter) -> laravel::Result<Stats> {
    let config = laravel::config::config()
        .section::<AnalyticsConfig>()
        .clone();
    let period = Period::parse(period, &config.timezone, hit::now())
        .map_err(|error| laravel::Error::new(422, std::io::Error::other(error)))?;
    let recorder = recorder().await?;
    let question = format!(
        "{} {} {} {filter:?}",
        period.from, period.to, config.timezone
    );
    if let Some(stats) = recorder.kept(&question) {
        return Ok(stats);
    }
    let started = std::time::Instant::now();
    // What this process counted in the last seconds belongs in the report.
    recorder.flush().await?;

    let count = async |period: Period| -> laravel::Result<stats::Aggregator> {
        let (from, to) = (period.from, period.to);
        let mut aggregator = stats::Aggregator::new(
            period,
            filter.clone(),
            config.session_minutes,
            goals::goals(),
            goals::funnels(),
        );
        recorder.read(from, to, |hits| aggregator.add(hits)).await?;

        Ok(aggregator)
    };

    let previous = count(period.previous()).await?.totals();
    let mut stats = count(period).await?.finish(MOST_ROWS);
    stats.previous = Some(previous);
    recorder.keep(question, &stats, started.elapsed());

    Ok(stats)
}

/// How many visitors viewed a page in the last five minutes.
///
/// # Errors
///
/// Fails when the database can't be read.
pub async fn live() -> laravel::Result<i64> {
    let recorder = recorder().await?;
    recorder.flush().await?;

    recorder.visitors_since(hit::now() - LIVE_FOR).await
}

/// Writes what was counted in the last seconds to the database. This happens by itself every
/// few seconds; tests call it to read what they just did.
///
/// # Errors
///
/// Fails when the database can't be written.
pub async fn flush() -> laravel::Result<usize> {
    recorder().await?.flush().await
}

/// The tag that loads the browser script. Put it in the `<head>` of your pages.
pub fn script_tag() -> &'static str {
    r#"<script defer src="/_analytics/script.js"></script>"#
}
