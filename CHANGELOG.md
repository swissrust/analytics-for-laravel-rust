# Changelog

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
