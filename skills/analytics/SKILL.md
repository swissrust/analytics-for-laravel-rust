---
name: analytics
description: Reads and extends the visitor statistics and the real user monitoring of a Laravel for Rust application that uses the analytics-for-laravel-rust package (self-hosted, server-side, cookieless analytics). Use when asked how many visitors a site or a page has, where visitors come from, which pages gained or lost traffic, how fast pages are for real visitors (Core Web Vitals, RUM), which JavaScript errors visitors run into, how a goal or a funnel converts, or when adding an event, a goal, a funnel, or the analytics script to the application.
---

# Analytics

The `analytics` crate counts page views on the server and keeps them in the application's database. Nothing it stores names a person.

## Answering questions

| Question | Tool |
| --- | --- |
| How many visitors, from where, on which pages? | `analytics_report` |
| What changed since last week, or since a release? | `analytics_compare` |
| Which page is slow, for whom? Which script fails in which browser? | `analytics_real_users` |
| Is anyone on the site now? | `analytics_live` |

From a terminal: `laravel analytics:report 30d --json`.

- A `period` is `today`, `yesterday`, `7d`, `30d`, `month`, `12mo`, or `2026-01-01..2026-01-31`.
- Narrow a report with `path` (a pattern such as `/blog/**`), `source`, `channel`, `campaign`, `country`, `device`, or `browser`.
- `totals` has the numbers of the span, `previous` those of the span right before. Report the change, not only the number.
- A **visitor** is counted once a day, so a week's visitors are the sum of its days' visitors, not distinct people. Say "visitors" and don't call them "unique users".
- `speed` is real user monitoring, and `null` until the script is on the pages. Its numbers are the 75th percentile across real visitors: `lcp_ms` up to 2500 is good, `inp_ms` up to 200, `cls` up to 0.1. `vitals` has each one's p50, p75, p95 and the share of good, fair, and poor loads; `devices`, `browsers`, `countries`, and `connections` tell for whom it is slow.
- A slow `ttfb_ms` points at the server or the network; a fast one with a slow `lcp_ms` points at the page: images, fonts, scripts. To find out why the server is slow, measure the path with the benchmark tools, if the application has them.
- `errors` lists JavaScript errors visitors ran into, with `source` as `script:line:column`. Fix the most frequent first, and check `browsers`: an error in one browser only is usually a missing feature there.
- `not_found` lists paths that were asked for and don't exist: candidates for a redirect.

## Recording an event

Record what matters on the server, where it can't be made up:

```rust
analytics::event("order.placed")
    .with("plan", "team")
    .record()
    .await;
```

- In a handler the event belongs to the request's visitor. In a job it has none, which is fine.
- It never fails and returns nothing: don't handle an error.
- Never put an email address, a name, a user ID, or anything else that identifies a person into an event's name or details.
- Use `.non_interactive()` for what the visitor didn't do on purpose, such as an error that was shown.

## Goals and funnels

Register them where the application registers its services:

```rust
use analytics::Step;

analytics::goal("Ordered", Step::event("order.placed"));
analytics::funnel(
    "Checkout",
    [Step::path("/cart"), Step::path("/checkout"), Step::event("order.placed")],
);
```

They are read when a report is made, so they also count what happened before they were added. In a path, `*` stands for one segment and `**` for any number.

## The script

For speed, screen sizes, and outbound clicks, the pages need the script in their `<head>`:

```html
<script defer src="/_analytics/script.js"></script>
```

In an Inertia application, that is the root template. Page views don't need the script: the server counts them, Inertia visits included.

## What not to do

- Don't add cookies, user IDs, or the visitor's address to anything analytics stores: the package's promise is that it stores nothing personal.
- Don't count page views from the browser. The server already does.
- Don't query `analytics_hits` to tell visitors apart across days: the visitor number changes every day on purpose.
- Don't put `ANALYTICS_TOKEN` in a committed file or in an address.
