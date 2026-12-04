# Changelog

## 0.5.0

- Needs Laravel for Rust 0.2 and MCP for Laravel Rust 2. An application on Laravel for Rust 0.1 stays on version 0.4 of this package. Nothing else changes: no code or configuration of an application needs to be touched for this package.

## 0.4.1

- The documentation on docs.rs builds again. The framework's database needs a driver to build since Laravel for Rust 0.1.6; the feature `docs-rs` chooses SQLite for the documentation only. Nothing changes for applications.

## 0.4.0

- The tools for agents need an ability from callers with a token of their own: `analytics.read` for `analytics_report`, `analytics_compare`, `analytics_real_users`, `analytics_live`. Nothing changes for `MCP_TOKEN` and for `mcp:serve`.
- Needs MCP for Laravel Rust 1.2.

## 0.3.0

- A new dashboard, built with shadcn/ui and Recharts: cards for the headline numbers, charts with tooltips, tabs for visitors and real users, and a light and a dark theme that follow the system. The view is part of the address (`/_analytics#real-users`).
- The dashboard is now two embedded files, a script and a stylesheet with its font. Nothing is loaded from another server.

## 0.2.0

Real user monitoring.

- Each vital (LCP, INP, CLS, FCP, TTFB) is reported with its 50th, 75th, and 95th percentile, and the share of page loads that were good, fair, and poor.
- The vitals over time, and by page, device, browser, country, and kind of connection.
- Where a page load's time went: DNS, connecting, first byte, document ready, loaded.
- Page changes without a full load, as Inertia makes them, are timed.
- JavaScript errors in visitors' browsers are recorded, grouped by message and place. What looks like an email address, a long number, a token, or the query of an address is taken out of a message before it is stored. `ANALYTICS_ERRORS=false` turns them off.
- The dashboard has a section for all of it, and agents the tool `analytics_real_users`.
- `ANALYTICS_SPEED_SAMPLE` measures the speed for a part of the visitors only.
- `ANALYTICS_HONOR_DO_NOT_TRACK` leaves out visitors whose browser sends `DNT: 1` or `Sec-GPC: 1`.
- A screen's width is stored as one of four sizes, not as the exact width.
- `Stats::speed` has more fields, and `Stats::errors` is new. `PageSpeed` gained `ttfb_ms`.

## 0.1.1

- The script's endpoint also limits how much one address sends a minute, so that the limit for a visitor can't be passed by naming a different browser each time.

## 0.1.0

- Page views are counted on the server, without cookies: HTML pages and Inertia visits that a person's browser asked for. Programs, prefetches, excluded paths, and ignored addresses are left out.
- A visitor is a number that changes every day, made with a random salt that is thrown away. Neither the address nor the `User-Agent` is stored, and paths are stored without their query.
- Visits, bounces, visit length, time on a page, entries, and exits.
- Sources from the `Referer` header and from `utm_source`, `ref`, and `source`; mediums, campaigns, and channels, with a channel for AI assistants.
- Countries from a proxy's header, languages, browsers, systems, devices, and screen classes.
- An optional script that reports the Core Web Vitals of real visitors, screen sizes, outbound clicks, downloads, and events from the page.
- `analytics::event` records events on the server; `analytics::goal` and `analytics::funnel` name what counts as success.
- Pages that weren't found are listed with how often they were asked for.
- A dashboard at `/_analytics`, opened by a token or, locally, by the developer's own browser.
- `analytics:report` and `analytics:prune`, `analytics::stats` in code, and the tools `analytics_report`, `analytics_compare`, and `analytics_live` for agents, with an agent skill.
