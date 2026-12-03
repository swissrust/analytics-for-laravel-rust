//! What AI agents can ask about the site's visitors, through the application's MCP server.

use mcp::Tool;
use serde_json::{Value, json};

use crate::stats::Filter;

const PERIOD: &str = "The time span: today, yesterday, 7d, 30d, month, 12mo, or two dates as 2026-01-01..2026-01-31. By default 7d.";

pub(crate) fn register() {
    mcp::register(
        filtered(Tool::new(
            "analytics_report",
            "A report of the site's visitors for a time span: visitors, visits, page views, bounce rate, and the \
             change against the span before; the chart; the top pages, sources, channels, countries, and devices; \
             events, goals, and funnels; pages that weren't found; and how fast pages were for real visitors (Core \
             Web Vitals). Numbers are anonymous counts. Use the filters to look at one page, source, or country.",
        ))
        .optional_integer("limit", "How many rows each list has at most (1 to 100). By default 10.")
        .closed_world()
        .idempotent()
        .requires("analytics.read")
        .handle(|arguments| async move {
            let mut stats = crate::stats(period_of(&arguments), filter_of(&arguments))
                .await
                .map_err(|error| error.to_string())?;
            let limit = usize::try_from(arguments["limit"].as_u64().unwrap_or(10)).unwrap_or(10).clamp(1, 100);

            stats.pages.truncate(limit);
            for rows in [
                &mut stats.sources,
                &mut stats.channels,
                &mut stats.mediums,
                &mut stats.campaigns,
                &mut stats.countries,
                &mut stats.languages,
                &mut stats.browsers,
                &mut stats.systems,
                &mut stats.devices,
                &mut stats.screens,
            ] {
                rows.truncate(limit);
            }
            stats.events.truncate(limit);
            stats.not_found.truncate(limit);
            if let Some(speed) = &mut stats.speed {
                // The whole of it is what `analytics_real_users` answers.
                speed.pages.truncate(limit);
                speed.series.clear();
                for groups in [
                    &mut speed.devices,
                    &mut speed.browsers,
                    &mut speed.countries,
                    &mut speed.connections,
                ] {
                    groups.clear();
                }
            }
            stats.errors.truncate(limit);

            Ok(json!({ "summary": crate::commands::summary(&stats), "report": stats }))
        }),
    );

    mcp::register(
        filtered(Tool::new(
            "analytics_compare",
            "Compares two time spans of the site's visitors: the totals of each, and for every page and source how \
             its visitors changed. Use it to find what gained or lost visitors, such as after a release.",
        ))
        .text("before", "The earlier time span, as two dates: 2026-01-01..2026-01-07.")
        .closed_world()
        .idempotent()
        .requires("analytics.read")
        .handle(|arguments| async move {
            let before = arguments["before"].as_str().unwrap_or_default();
            let filter = filter_of(&arguments);
            let earlier = crate::stats(before, filter.clone()).await.map_err(|error| error.to_string())?;
            let later = crate::stats(period_of(&arguments), filter)
                .await
                .map_err(|error| error.to_string())?;

            let changes = |now: Vec<(String, u64)>, then: Vec<(String, u64)>| {
                let mut changes: Vec<Value> = now
                    .iter()
                    .map(|(name, visitors)| {
                        let was = then.iter().find(|(known, _)| known == name).map_or(0, |(_, visitors)| *visitors);
                        json!({ "name": name, "before": was, "after": visitors, "change": *visitors as i64 - was as i64 })
                    })
                    .chain(
                        then.iter()
                            .filter(|(name, _)| now.iter().all(|(known, _)| known != name))
                            .map(|(name, was)| json!({ "name": name, "before": was, "after": 0, "change": -(*was as i64) })),
                    )
                    .collect();
                changes.sort_by_key(|change| -change["change"].as_i64().unwrap_or(0).abs());
                changes.truncate(20);
                changes
            };
            let pages = |stats: &crate::Stats| stats.pages.iter().map(|page| (page.path.clone(), page.visitors)).collect();
            let sources = |stats: &crate::Stats| stats.sources.iter().map(|row| (row.name.clone(), row.visitors)).collect();

            Ok(json!({
                "before": { "period": earlier.period, "totals": earlier.totals },
                "after": { "period": later.period, "totals": later.totals },
                "pages": changes(pages(&later), pages(&earlier)),
                "sources": changes(sources(&later), sources(&earlier)),
            }))
        }),
    );

    mcp::register(
        filtered(Tool::new(
            "analytics_real_users",
            "Real user monitoring: how the site behaved in its visitors' browsers over a time span. The Core Web \
             Vitals (LCP, INP, CLS, FCP, TTFB) with their 50th, 75th, and 95th percentile and the share of page \
             loads that were good, fair, and poor; where a load's time went (DNS, connecting, first byte, DOM, \
             load); the speed by page, device, browser, country, and kind of connection; how long page changes \
             without a full load took; and the JavaScript errors visitors ran into, with the script and the line. \
             Use it to find which page is slow for whom, and what breaks in which browser.",
        ))
        .optional_integer("limit", "How many rows each list has at most (1 to 100). By default 10.")
        .closed_world()
        .idempotent()
        .requires("analytics.read")
        .handle(|arguments| async move {
            let stats = crate::stats(period_of(&arguments), filter_of(&arguments))
                .await
                .map_err(|error| error.to_string())?;
            let limit = usize::try_from(arguments["limit"].as_u64().unwrap_or(10))
                .unwrap_or(10)
                .clamp(1, 100);

            let mut speed = stats.speed;
            if let Some(speed) = &mut speed {
                speed.pages.truncate(limit);
                for groups in [
                    &mut speed.devices,
                    &mut speed.browsers,
                    &mut speed.countries,
                    &mut speed.connections,
                ] {
                    groups.truncate(limit);
                }
            }
            let mut errors = stats.errors;
            errors.truncate(limit);

            Ok(json!({ "period": stats.period, "speed": speed, "errors": errors }))
        }),
    );

    mcp::register(
        Tool::new(
            "analytics_live",
            "How many visitors viewed a page of the site in the last five minutes.",
        )
        .closed_world()
        .idempotent()
        .requires("analytics.read")
        .handle(|_| async {
            let visitors = crate::live().await.map_err(|error| error.to_string())?;

            Ok(json!({ "visitors": visitors }))
        }),
    );
}

fn filtered(tool: Tool) -> Tool {
    tool.optional_text("period", PERIOD)
        .optional_text("path", "Only visits that viewed a page whose path fits this pattern: /pricing, /blog/*, /docs/**.")
        .optional_text("source", "Only visits from this source, by the name reports show: Google, Direct, blog.example.com.")
        .optional_text("channel", "Only visits from this channel: Direct, Search, Social, AI, Email, Paid, Campaign, Referral.")
        .optional_text("campaign", "Only visits of this campaign (utm_campaign).")
        .optional_text("country", "Only visits from this country, as two letters: CH.")
        .optional_text("device", "Only visits with this kind of device: Desktop, Mobile, Tablet.")
        .optional_text("browser", "Only visits with this browser: Chrome, Safari, Firefox, Edge.")
}

fn period_of(arguments: &Value) -> &str {
    arguments["period"].as_str().unwrap_or("7d")
}

fn filter_of(arguments: &Value) -> Filter {
    let text = |name: &str| arguments[name].as_str().map(str::to_owned);

    Filter {
        path: text("path"),
        source: text("source"),
        channel: text("channel"),
        campaign: text("campaign"),
        country: text("country"),
        device: text("device"),
        browser: text("browser"),
        ..Filter::default()
    }
}
