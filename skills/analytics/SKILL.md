---
name: analytics
description: Reads and extends the visitor statistics and the real user monitoring of a Laravel for Rust application that uses the analytics-for-laravel-rust package, which is self-hosted, server-side, cookieless web analytics kept in the application's own database. Use when the user asks how many visitors or page views the site or a page has, where visitors come from, whether a campaign or a newsletter worked, which pages gained or lost traffic since a release, how a goal or a funnel converts, how fast pages are for real visitors (Core Web Vitals, LCP, INP, RUM), which JavaScript errors visitors run into, which links are broken (404), or when adding an event, a goal, a funnel, or the analytics script, or setting up the /_analytics dashboard.
---

# Analytics

The `analytics` crate counts page views on the server, as requests pass, and keeps them in two tables of the application's database. Nothing it stores names a person: a visitor is a number that changes every day.

Reach for it when the question is about visitors: how many, from where, which pages, did they reach a goal, how fast was the page in their browser. It is the wrong tool for:

- requests, routes, error rates, memory, slow queries: the monitor package;
- what one request or job did: Mini Scope, or the debugbar in development;
- who a visitor is, returning visitors, or a user's journey over days: the package doesn't know, on purpose. Use the application's own tables for what signed-in users did.

## Setup

```rust
// src/app.rs
Application::configure().with_providers(|providers| {
    providers.add(analytics::AnalyticsServiceProvider);
})
```

```sh
laravel migrate   # creates analytics_hits and analytics_salts
```

The provider adds the counting middleware, the routes, and the migration itself. Don't register `analytics::track` by hand. Locally the dashboard is at `/_analytics`; anywhere else it needs `ANALYTICS_TOKEN` (at least 32 characters, from `openssl rand -hex 32`).

## Answering questions

| Question | MCP tool |
| --- | --- |
| How many visitors, from where, on which pages? Did the goal convert? | `analytics_report` |
| What gained or lost visitors since last week, or since a release? | `analytics_compare` (needs `before`, as two dates: `2026-11-20..2026-11-26`) |
| Which page is slow, for whom? Which script fails in which browser? | `analytics_real_users` |
| Is anyone on the site now? | `analytics_live` (visitors of the last five minutes) |

The first three take `period` (`7d` when left out) and the filters `path` (a pattern such as `/blog/**`), `source` (`Google`), `channel` (`Direct`, `Search`, `Social`, `AI`, `Email`, `Paid`, `Campaign`, `Referral`), `campaign`, `country` (`CH`), `device` (`Desktop`, `Mobile`, `Tablet`), and `browser`. `analytics_report` and `analytics_real_users` take `limit` (rows per list, 10, at most 100). The tools need `mcp-for-laravel-rust` and `ANALYTICS_AGENT_TOOLS` on; a caller with its own token needs the ability `analytics.read`.

Without MCP: `laravel analytics:report 30d --json` (also `--path /blog/**`, `--source Google`), or `GET /_analytics/api/stats?period=7d&source=Google` and `GET /_analytics/api/live` with `Authorization: Bearer $ANALYTICS_TOKEN`.

- A `period` is `today`, `yesterday`, `7d`, `30d` (any number of days, today included), `month`, `12mo`, or `2026-01-01..2026-01-31`. Days start in `ANALYTICS_TIMEZONE`.
- `analytics_report` answers `summary` (one sentence) and `report`. In `report`, `totals` has `visitors`, `visits`, `pageviews`, `events`, `bounce_rate`, `visit_seconds`, and `views_per_visit`; `previous` has the same for the span right before. Report the change, not only the number.
- A **visitor** is counted once a day, so a week's visitors are the sum of its days' visitors, not distinct people. Say "visitors" and don't call them "unique users".
- `goals` and `events` have `visitors` and `conversion_rate` (percent of all visitors). `funnels` have `steps`, each with `visitors`, `rate` (of the step before), and `overall_rate` (of the first step): the step with the lowest `rate` is where visitors drop out.
- `not_found` lists paths that were asked for and don't exist, with how often: candidates for a redirect.
- A filter by `path` keeps the visits that viewed such a page and counts only the views of those pages: `pages` lists nothing else, while the bounce rate, sources, goals, and events are of the whole visits.

### "Is the page slow for visitors?"

1. Call `analytics_real_users`, with `path` for one page. `speed` is `null` until the [script](#the-script) is on the pages.
2. `speed.lcp_ms`, `inp_ms`, `cls`, `fcp_ms`, and `ttfb_ms` are the 75th percentile across real page loads. Good is up to 2500 for `lcp_ms`, 200 for `inp_ms`, 0.1 for `cls`; `rating` is `good`, `needs improvement`, or `poor`. `vitals` has each one's `p50`, `p75`, `p95`, and the share of `good`, `needs_improvement`, and `poor` loads.
3. `pages`, `devices`, `browsers`, `countries`, and `connections` tell for whom it is slow. Check `samples` before trusting a row: a handful of loads says little.
4. A slow `ttfb_ms` points at the server or the network: continue with the monitor's tools or the benchmark tools, if the application has them. A fast `ttfb_ms` with a slow `lcp_ms` points at the page: images, fonts, scripts.
5. `errors` lists the JavaScript errors visitors ran into, with `message`, `source` (`script:line:column`), `count`, `visitors`, `browsers`, and `pages`. Fix the most frequent first. An error in one browser only is usually a missing feature there.

## Recording an event

Record what matters on the server, where it can't be made up:

```rust
analytics::event("order.placed")
    .with("plan", "team")
    .with("seats", 5)
    .record()
    .await;
```

- In a handler the event belongs to the request's visitor. In a job or a command it has none, and is still counted.
- It never fails and returns nothing: don't handle an error, and don't add `?`.
- Never put an email address, a name, a user ID, or anything else that identifies a person into an event's name or details.
- `.non_interactive()` is for what the visitor didn't do on purpose, such as an error that was shown. `.lasting(milliseconds)` says how long it took.
- Limits: a name of 100 characters, 20 details, values of 500 characters. Values are stored as text.

From the page, once the script is loaded: `analytics.track('Video played', { title: 'Tour' })`, or `data-analytics-event="Signed up"` on an element. A browser can make these up; use them for clicks, not for orders.

## Goals and funnels

Register them where the application registers its services, such as a provider's `register`:

```rust
use analytics::Step;

analytics::goal("Signed up", Step::path("/welcome"));
analytics::goal("Ordered", Step::event("order.placed"));
analytics::funnel(
    "Checkout",
    [Step::path("/cart"), Step::path("/checkout"), Step::event("order.placed")],
);
```

They are read when a report is made, so they also count what happened before they were added. A funnel's steps happen in this order within one visit, and it has 8 at most. Registering a name again replaces it. In a path, `*` stands for one segment and `**` for any number.

## The script

For speed, JavaScript errors, screen sizes, and clicks on outbound links, the pages need the script in their `<head>`:

```html
<script defer src="/_analytics/script.js"></script>
```

`analytics::script_tag()` returns this tag. In an Inertia application, put it in the root template. Page views don't need the script: the server counts them, Inertia visits included. Don't count them from the browser or in a middleware of your own.

## Configuration

| Variable | Default | |
| --- | --- | --- |
| `ANALYTICS_ENABLED` | `true` | Off, nothing is counted or served, and `analytics::stats` fails |
| `ANALYTICS_TOKEN` | | Opens the dashboard and its data. Shorter than 32 characters opens nothing |
| `ANALYTICS_TIMEZONE` | `UTC` | Where days start and end: `Europe/Zurich` |
| `ANALYTICS_EXCLUDE` | | Paths not counted, as patterns: `/admin/**, /health` |
| `ANALYTICS_SCRIPT` | `true` | Whether the script is served and listened to |
| `ANALYTICS_AGENT_TOOLS` | `true` | Whether the MCP tools are registered |

Also `ANALYTICS_IGNORE_IPS` (addresses and networks not counted, such as `203.0.113.7, 198.51.100.0/24`), `ANALYTICS_COUNTRY_HEADER` (`cf-ipcountry`), `ANALYTICS_RETENTION_DAYS` (730, `0` keeps hits forever), `ANALYTICS_SESSION_MINUTES` (30), `ANALYTICS_ERRORS` (true), `ANALYTICS_SPEED_SAMPLE` (100), and `ANALYTICS_HONOR_DO_NOT_TRACK` (false). `laravel analytics:prune --days 90` forgets older hits by hand.

## Mistakes to avoid

- "No visitors" while testing by hand is usually right: `curl`, crawlers, headless browsers (Playwright, Puppeteer, Lighthouse), prefetches, non-HTML answers, and paths under `/_`, `/vendor/`, and `/build/` are never counted. Reloading the same page counts once.
- All visitors counted as one, or no countries: the application is behind a proxy. Trust it with `middleware.trust_proxies([...])`, and let it send the country header. See the README's "Behind a proxy".
- "A visitor couldn't be counted. Did the migrations run?" in the log: run `laravel migrate`.
- Don't add cookies, user IDs, or the visitor's address to anything analytics stores, and don't query `analytics_hits` to tell visitors apart across days: the number changes every day on purpose.
- Don't put `ANALYTICS_TOKEN` in a committed file or in an address. The endpoints read it as a bearer token only.

## Testing

A request counts only with a browser's `User-Agent`, and the test client sends none, so a test sets one. The route must answer HTML or be an Inertia visit. `analytics::stats` writes what was just counted before it reads; the test database needs the migrations (`refresh_database`). An event is in `stats.events`, by its `name`, with `count` and `visitors`.

```rust
use analytics::Filter;
use laravel::testing::prelude::*;

const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[laravel::test]
async fn the_pricing_page_is_counted(app: Application) {
    app.get("/pricing")
        .header("user-agent", CHROME)
        .await
        .assert_ok();

    let stats = analytics::stats("today", Filter::default()).await.unwrap();

    assert_eq!(stats.totals.pageviews, 1);
    assert_eq!(stats.pages[0].path, "/pricing");
}
```
