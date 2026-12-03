use laravel::console::{Console, command};

use crate::stats::{Filter, Row, Stats};

/// Show a report of the site's visitors
#[command("analytics:report")]
pub async fn report(
    /// The time span: today, yesterday, 7d, 30d, month, 12mo, or 2026-01-01..2026-01-31.
    #[arg(default_value = "7d")]
    period: String,
    /// Only count visits that viewed a page whose path fits this pattern, such as /blog/**.
    #[arg(long)]
    path: Option<String>,
    /// Only count visits from this source, such as Google.
    #[arg(long)]
    source: Option<String>,
    /// Print the whole report as JSON.
    #[arg(long)]
    json: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let filter = Filter {
        path,
        source,
        ..Filter::default()
    };
    let stats = match crate::stats(&period, filter).await {
        Ok(stats) => stats,
        Err(error) => {
            console.error(error.to_string());
            return Ok(2);
        }
    };

    if json {
        console.line(serde_json::to_string_pretty(&stats)?);
        return Ok(0);
    }

    console.line(summary(&stats));
    list(
        console,
        "Page",
        stats
            .pages
            .iter()
            .map(|page| (page.path.clone(), page.visitors, page.pageviews)),
    );
    list(console, "Source", rows(&stats.sources));
    list(console, "Country", rows(&stats.countries));
    list(console, "Device", rows(&stats.devices));
    if !stats.goals.is_empty() {
        let goals: Vec<[String; 3]> = stats
            .goals
            .iter()
            .map(|goal| {
                [
                    goal.name.clone(),
                    goal.visitors.to_string(),
                    format!("{}%", goal.conversion_rate),
                ]
            })
            .collect();
        console.table(["Goal", "Visitors", "Of all"], goals);
    }
    if let Some(speed) = &stats.speed {
        console.line(format!(
            "Speed for visitors ({} page loads, 75th percentile): {}. LCP {}, INP {}, CLS {}.",
            speed.samples,
            speed.rating.unwrap_or("unknown"),
            speed
                .lcp_ms
                .map_or("-".to_owned(), |lcp| format!("{lcp:.0} ms")),
            speed
                .inp_ms
                .map_or("-".to_owned(), |inp| format!("{inp:.0} ms")),
            speed.cls.map_or("-".to_owned(), |cls| format!("{cls:.2}")),
        ));
    }

    Ok(0)
}

/// Forget hits older than a number of days
#[command("analytics:prune")]
pub async fn prune(
    /// How many days to keep. By default, `ANALYTICS_RETENTION_DAYS`.
    #[arg(long)]
    days: Option<u64>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let configured = laravel::config::config()
        .section::<crate::AnalyticsConfig>()
        .retention_days;
    let days = days.unwrap_or(configured);
    if days == 0 {
        console.line(
            "Hits are kept forever (ANALYTICS_RETENTION_DAYS=0). Pass --days to forget older ones.",
        );
        return Ok(0);
    }

    let forgotten = crate::recorder().await?.prune(days).await?;
    console.success(format!(
        "{forgotten} hits older than {days} days were forgotten."
    ));

    Ok(0)
}

/// The report's headline, with the change since the span before.
pub(crate) fn summary(stats: &Stats) -> String {
    let totals = &stats.totals;
    let change = stats
        .previous
        .filter(|previous| previous.visitors > 0)
        .map(|previous| {
            let percent = (totals.visitors as f64 - previous.visitors as f64)
                / previous.visitors as f64
                * 100.0;
            format!(" ({percent:+.0}% against the span before)")
        })
        .unwrap_or_default();

    format!(
        "{} to {}: {} visitors{change}, {} visits, {} page views, {}% bounced, {:.0} seconds a visit.",
        stats.period.from,
        stats.period.to,
        totals.visitors,
        totals.visits,
        totals.pageviews,
        totals.bounce_rate,
        totals.visit_seconds
    )
}

fn rows(rows: &[Row]) -> impl Iterator<Item = (String, u64, u64)> + '_ {
    rows.iter()
        .map(|row| (row.name.clone(), row.visitors, row.pageviews))
}

fn list(console: &mut Console, title: &str, rows: impl Iterator<Item = (String, u64, u64)>) {
    let rows: Vec<[String; 3]> = rows
        .take(8)
        .map(|(name, visitors, pageviews)| [name, visitors.to_string(), pageviews.to_string()])
        .collect();
    if !rows.is_empty() {
        console.table([title, "Visitors", "Page views"], rows);
    }
}
