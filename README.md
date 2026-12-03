# Analytics for Laravel Rust

[![Tests](https://github.com/swissrust/analytics-for-laravel-rust/actions/workflows/tests.yml/badge.svg)](https://github.com/swissrust/analytics-for-laravel-rust/actions/workflows/tests.yml)
[![Crates.io](https://img.shields.io/crates/v/analytics-for-laravel-rust.svg)](https://crates.io/crates/analytics-for-laravel-rust)
[![License](https://img.shields.io/crates/l/analytics-for-laravel-rust.svg)](LICENSE.md)

Self-hosted, privacy-friendly web analytics for [Laravel for Rust](https://laravel.com/rust) applications. Page views are counted on the server, without cookies. The numbers stay in your own database, and a dashboard, a command, and tools for AI agents show them.

![The dashboard](https://raw.githubusercontent.com/swissrust/analytics-for-laravel-rust/main/art/dashboard.png)

![Real user monitoring](https://raw.githubusercontent.com/swissrust/analytics-for-laravel-rust/main/art/real-users.png)

```rust
Application::configure().with_providers(|providers| {
    providers.add(analytics::AnalyticsServiceProvider);
})
```

That is the whole setup: run `laravel migrate`, and open `/_analytics`.

Say you sent a newsletter about your new pricing page, and want to know whether anyone came, from where, and whether they ordered. Page views are counted already. Name the order where it happens, and tell reports that it counts as success:

```rust
// In the handler that places the order
analytics::event("order.placed").with("plan", "team").record().await;

// Where your application registers its services
analytics::goal("Ordered", analytics::Step::event("order.placed"));
```

```sh
laravel analytics:report 7d --path /pricing
```

The report, without its tables of pages, countries, and devices:

```text
2026-11-27 to 2026-12-03: 2621 visitors (+11% against the span before), 2621 visits, 2621 page views, 29.2% bounced, 76 seconds a visit.
┌──────────────────┬──────────┬────────────┐
│ Source           ┆ Visitors ┆ Page views │
╞══════════════════╪══════════╪════════════╡
│ newsletter       ┆ 874      ┆ 874        │
│ Google           ┆ 766      ┆ 766        │
│ Direct           ┆ 654      ┆ 654        │
│ blog.example.com ┆ 218      ┆ 218        │
│ Hacker News      ┆ 109      ┆ 109        │
└──────────────────┴──────────┴────────────┘
┌─────────┬──────────┬────────┐
│ Goal    ┆ Visitors ┆ Of all │
╞═════════╪══════════╪════════╡
│ Ordered ┆ 56       ┆ 2.1%   │
└─────────┴──────────┴────────┘
```

Of the 2621 visitors who saw the pricing page, the newsletter brought 874, and 56 ordered. The dashboard shows the same, with a chart, and an agent can be [asked](#agents).

What you gain over a script from an analytics service:

- **Every visitor is counted.** The request is counted where it arrives, so there is nothing for an ad blocker to block.
- **No cookie and no consent banner for a cookie.** A visitor is a number that changes every day, and nothing is stored in the browser. See [Privacy](#privacy).
- **The numbers are rows in your own database**, not an account at another company.
- **Nothing to run.** One provider and two tables: no queue, no second service, no build step.

It counts visitors, not people: there are no returning visitors, no user journeys, and no session replays. See [What it doesn't do](#what-it-doesnt-do). And it counts visitors, not requests. Pick by the question you have:

| Your question | Package | Where it runs |
| --- | --- | --- |
| Why is the page I am working on slow, and which line is it? | [Debugbar](https://github.com/swissrust/debugbar-for-laravel-rust) | Development: one request in depth |
| What did the application do at about three, and why did that job fail? | [Mini Scope](https://github.com/swissrust/mini-scope-for-laravel-rust) | Development and production: every request, job, and command of the last 24 hours |
| Is the application getting slower, blocking its threads, or leaking memory? | [Monitor](https://github.com/swissrust/monitor-for-laravel-rust) | Production: numbers per minute and per route |
| How many people visit, from where, and which pages do they read? | **Analytics** | Production: visitors, not requests |

- [Why count on the server](#why-count-on-the-server)
- [Installation](#installation)
- [What is counted](#what-is-counted)
- [Privacy](#privacy)
- [Where visitors come from](#where-visitors-come-from)
- [The script](#the-script): [real user monitoring](#real-user-monitoring), [events from the page](#events-from-the-page)
- [Events](#events)
- [Goals and funnels](#goals-and-funnels)
- [The dashboard](#the-dashboard)
- [Reports](#reports): [filters](#filters), [agents](#agents)
- [Behind a proxy](#behind-a-proxy)
- [Configuration](#configuration)
- [Storage and speed](#storage-and-speed)
- [What it doesn't do](#what-it-doesnt-do)

## Why count on the server

Most analytics run a script in the visitor's browser that reports to another company's servers. This package counts where the request already is: in your application.

| | Script-based analytics | This package |
| --- | --- | --- |
| Blocked by ad blockers | Often, for a large share of visitors | No: there is nothing to block |
| Cookies and a consent banner | Often needed | No cookies, nothing stored in the browser |
| Where the numbers live | On somebody else's servers | In your database |
| Cost to a request | A script to download and run | A hash and a push onto a list in memory |
| Single-page navigation | Needs extra code | Inertia visits are page views already |
| Pages that don't exist | Needs extra code | Listed, because the server answered them |

Rust is what makes the counting cheap. The application is one long-lived process, so counting a page view is pushing a small record onto a list in memory, and every three seconds the list is written to the database in one statement. There is no queue to run and no write per request.

An optional [script](#the-script) adds the few things only a browser knows: how fast a page was for its visitor, the size of the screen, and clicks that lead away.

## Installation

```sh
cargo add analytics-for-laravel-rust
```

Register the provider in `src/app.rs`, and create the two tables:

```rust
Application::configure().with_providers(|providers| {
    providers.add(analytics::AnalyticsServiceProvider);
})
```

```sh
laravel migrate
```

On your own machine, the dashboard is at `/_analytics`. For production, see [The dashboard](#the-dashboard) and [Behind a proxy](#behind-a-proxy).

## What is counted

A request is a **page view** when all of this is true:

- It is a `GET`, and the answer is an HTML page with a status from 200 to 299, or an [Inertia](https://inertiajs.com) visit.
- It comes from a person's browser. Crawlers, uptime monitors, command-line clients, and headless browsers are told by their `User-Agent` and left out.
- It isn't a prefetch, and it isn't an Inertia partial reload.
- Its path isn't excluded. Paths of the framework and its packages (`/_...`, `/vendor/`, `/build/`) never count; add your own with `ANALYTICS_EXCLUDE=/admin/**`.
- Its address isn't one of `ANALYTICS_IGNORE_IPS`, such as your office's.

From page views, reports build:

| Term | Meaning |
| --- | --- |
| Visitor | A person, counted once a day. See [Privacy](#privacy) |
| Visit | A visitor's page views with less than 30 minutes between them. A new source starts a new visit |
| Bounce | A visit with one page view in which the visitor did nothing else |
| Visit length | From the first to the last thing a visitor did in a visit |
| Time on a page | From viewing it to viewing the next. The last page of a visit has none |
| Entry, exit | The first and the last page of a visit |

Reloading a page isn't viewing another one: the same path twice in a row counts once.

A `GET` for a page that doesn't exist (a 404) is not a page view. It is listed under **Not found**, with how often it was asked for, so you can fix the link or add a redirect.

## Privacy

Nothing that is stored names a person.

- **No cookies, no local storage, no fingerprint of the device.** Nothing is kept in the browser.
- **A visitor is a number that changes every day.** It is a hash of the address, the browser's name, the site, and a random salt.
- **The salt is thrown away.** Each day gets a new one, and a salt is deleted two days later at most. After that, nobody can tell which address a number stood for, not even with a copy of the database. The same person tomorrow is a different number.
- **The address and the `User-Agent` are never stored**, only what is read from them: the browser (`Chrome`), the system (`Windows`), the kind of device (`Desktop`), and the country when a proxy names it.
- **Paths are stored without their query**, which is where tokens and email addresses end up.
- **Of the referrer, only the host is kept**: `google.com`, not what was searched for.
- **Click IDs** (`gclid`, `fbclid`, `msclkid`) are dropped. That there was one is remembered as a paid visit.
- **A screen's width is stored as one of four sizes**, not as the exact width, which would help tell one visitor from another.
- **Error messages are cleaned** of what looks like an email address, a long number, or a token before they are stored.
- **Do Not Track is yours to honor.** Nothing here tracks a person, so by default every visitor is counted. With `ANALYTICS_HONOR_DO_NOT_TRACK=true`, visitors whose browser sends `DNT: 1` or `Sec-GPC: 1` aren't counted at all.

Because a visitor's number only lasts a day, a person who comes on three days counts as three visitors in a report of a week. That is the price of not following anyone, and it is the same trade the privacy-friendly analytics services make.

This describes what the package does. Whether it lets you go without a consent banner depends on your country and your site; ask someone who can tell you.

## Where visitors come from

The first request of a visit tells its source:

| Read from | Becomes |
| --- | --- |
| The `Referer` header | The site that linked: `Google`, `Hacker News`, `blog.example.com`. The site's own pages are no source |
| `utm_source`, `ref`, `source` | The source, which wins over the referrer |
| `utm_medium`, `utm_campaign` | The medium and the campaign |

Well-known hosts go by their name, so `google.de` and `google.co.uk` are both `Google`. Each source belongs to a **channel**: `Direct`, `Search`, `Social`, `AI` (ChatGPT, Claude, Perplexity, and others), `Email`, `Paid`, `Campaign`, or `Referral`.

```text
https://example.com/pricing?utm_source=newsletter&utm_medium=email&utm_campaign=launch
```

## The script

The server sees every page view. A few things only the browser knows. Add the script to the `<head>` of your pages to get them:

```html
<script defer src="/_analytics/script.js"></script>
```

`analytics::script_tag()` returns that tag. The script is 8 KB, sets no cookie, stores nothing, and sends to your own application. The package's own routes start no session either. It adds:

- [real user monitoring](#real-user-monitoring): how fast pages were for their visitors, and which scripts failed,
- screen sizes, as one of four classes,
- clicks on links that lead to other sites (`Outbound Link`), and on files (`File Download`),
- events of your own.

`ANALYTICS_SCRIPT=false` turns the script and its endpoint off.

A visitor can opt out for their own browser with `localStorage.setItem('analytics_ignore', '1')`: the script then sends nothing. Their page views are still counted on the server, as anonymous as everyone's.

### Real user monitoring

A test from your own machine tells how fast the site is for you. Real user monitoring tells how fast it was for the people who visited: on their phones, their networks, and the browsers you don't use. The script measures in each visitor's browser, and the dashboard's **Real users** section shows:

- **The [Core Web Vitals](https://web.dev/articles/vitals)**, each with the share of page loads that were good, fair, and poor:

  | Vital | Measures | Good | Poor |
  | --- | --- | --- | --- |
  | LCP, Largest Contentful Paint | When the main content was visible | up to 2.5 s | over 4 s |
  | INP, Interaction to Next Paint | How long the page took to react | up to 200 ms | over 500 ms |
  | CLS, Cumulative Layout Shift | How much the page jumped around | up to 0.1 | over 0.25 |
  | FCP, First Contentful Paint | When anything was visible | up to 1.8 s | over 3 s |
  | TTFB, Time to First Byte | How long network and server took | up to 0.8 s | over 1.8 s |

- **Percentiles, not averages.** The headline number is the 75th percentile, which is how vitals are judged: three in four visitors had it this good or better. The 50th and the 95th are next to it, because the slowest visitors are the ones an average hides.
- **Over time**, so that the release that made a page slower stands out.
- **Slow for whom:** by page, device, browser, country, and kind of connection (`4g`, `3g`).
- **Where a load's time went:** DNS, connecting, the first byte, the document being ready, everything being loaded.
- **Page changes without a full load**, as [Inertia](https://inertiajs.com) makes them: from the click to the new page.
- **JavaScript errors** your visitors ran into: the message, the script and the line, how often, for how many visitors, in which browsers, on which pages.

Errors are where analytics could pick up something personal, because scripts put all sorts of things into their messages. So before a message is stored, what looks like an email address, a long number, a token, or the query of an address is taken out of it, and only the path of the script is kept. `ANALYTICS_ERRORS=false` records none.

On a site with very many visitors, a part of them tells the same: `ANALYTICS_SPEED_SAMPLE=10` measures the speed for one visitor in ten.

To find out *why* a page is slow, see [Benchmark for Laravel Rust](https://crates.io/crates/benchmark-for-laravel-rust).

### Events from the page

```html
<button data-analytics-event="Signed up" data-analytics-plan="team">Sign up</button>
```

```js
analytics.track('Video played', { title: 'Tour' });
```

Mark a link with `data-analytics-ignore` to keep it out of the outbound clicks.

What a browser sends can be made up by whoever runs it. For numbers that matter, such as orders, record the [event on the server](#events).

The endpoint the script sends to takes little: messages of up to 4 KB, only from your own pages, with numbers a browser could have measured, and so many a minute from one visitor (60) and from one address (600).

## Events

Record what a page view doesn't tell:

```rust
analytics::event("order.placed")
    .with("plan", "team")
    .with("seats", 5)
    .record()
    .await;
```

In a handler, the event belongs to the visitor of the request. In a job or a command there is no visitor, and the event is counted without one. Recording never fails: an event that can't be recorded is dropped.

| | |
| --- | --- |
| `.with(key, value)` | A detail. Up to 20, with values of up to 500 characters |
| `.non_interactive()` | For what the visitor didn't do on purpose. A visit with one page view and only such events still bounces |
| `.lasting(milliseconds)` | How long what the event tells of took |

Never put what identifies a person into an event: no email address, no user ID.

## Goals and funnels

A **goal** is a page or an event that counts as success. Reports tell how many visitors reached it, and their share of all:

```rust
use analytics::Step;

analytics::goal("Signed up", Step::path("/welcome"));
analytics::goal("Ordered", Step::event("order.placed"));
```

A **funnel** is a way there: steps a visitor takes in this order within one visit, with other pages in between or not. Reports tell how many got to each step, and so where they drop out:

```rust
analytics::funnel(
    "Checkout",
    [Step::path("/cart"), Step::path("/checkout"), Step::event("order.placed")],
);
```

A report then has, for each step, how many visitors got there, their share of the step before (`rate`), and of the first step (`overall_rate`):

| `step` | `visitors` | `rate` | `overall_rate` |
| --- | --- | --- | --- |
| `/cart` | 1092 | 100.0 | 100.0 |
| `/checkout` | 364 | 33.3 | 33.3 |
| `Event: order.placed` | 56 | 15.4 | 5.1 |

Here two of three visitors leave between the cart and the checkout, and 15.4% of those who reach the checkout order.

Register both where your application registers its services. They are read when a report is made, so a goal you add today also counts what happened last month. A funnel has 8 steps at most.

Paths are patterns: `*` stands for one segment, `**` for any number.

| Pattern | Fits |
| --- | --- |
| `/pricing` | `/pricing` |
| `/blog/*` | `/blog/hello`, not `/blog/2026/hello` |
| `/docs/**` | `/docs` and everything under it |

## The dashboard

`/_analytics` shows the report: the totals with their change against the span before, a chart, pages, sources, places, devices, goals, events, funnels, pages that weren't found, and [real user monitoring](#real-user-monitoring). Click a row to filter by it.

It is built with [shadcn/ui](https://ui.shadcn.com) and [Recharts](https://recharts.org), follows the system's light or dark theme, and is embedded in the package: your application needs no build step for it, and it loads nothing from another server, not even its font. Its source is in the repository's `dashboard` directory; `npm install && npm run build` there rebuilds the embedded files.

Who may read it:

- **On your machine**, with `APP_DEBUG` on in the `local` environment, your own browser reads it without a token. A page on another site can't, not even by pointing its name at your machine.
- **Everywhere else**, set a token of at least 32 characters. The page asks for it, keeps it for the tab, and sends it as a bearer header, never in an address.

```ini
ANALYTICS_TOKEN=<at least 32 random characters>
```

```sh
openssl rand -hex 32
```

Without a token and outside your machine, the dashboard answers 404, and counting goes on.

## Reports

```sh
laravel analytics:report 30d
laravel analytics:report month --source Google --json
```

```rust
use analytics::Filter;

let stats = analytics::stats("7d", Filter::default()).await?;

println!("{} visitors", stats.totals.visitors);

for page in stats.pages.iter().take(3) {
    println!("{} {} visitors, {} page views", page.path, page.visitors, page.pageviews);
}
```

```text
4370 visitors
/pricing 2621 visitors, 2621 page views
/ 2513 visitors, 2732 page views
/docs/installation 1528 visitors, 1528 page views
```

`Stats` has `totals`, `previous` (the totals of the span right before), `series` for the chart, and the lists the dashboard shows: `pages`, `sources`, `channels`, `mediums`, `campaigns`, `countries`, `languages`, `browsers`, `systems`, `devices`, `screens`, `events`, `goals`, `funnels`, `not_found`, `speed`, and `errors`.

A time span is `today`, `yesterday`, `7d`, `30d` (any number of days), `month`, `12mo` (any number of months), or two dates as `2026-01-01..2026-01-31`. Days start and end in `ANALYTICS_TIMEZONE`.

The dashboard's data is at `GET /_analytics/api/stats?period=7d`, with the same token.

### Filters

```rust
let from_search = analytics::stats(
    "30d",
    Filter {
        channel: Some("Search".to_owned()),
        path: Some("/blog/**".to_owned()),
        ..Filter::default()
    },
)
.await?;
```

A report can be narrowed by `path`, `source`, `channel`, `medium`, `campaign`, `country`, `device`, `browser`, `os`, and `language`. A `path` keeps the visits that viewed such a page, and counts only the views of those pages.

### Agents

With the [MCP package](https://crates.io/crates/mcp-for-laravel-rust) installed, agents such as Claude Code can ask:

| Tool | Answers |
| --- | --- |
| `analytics_report` | The report of a time span, with filters |
| `analytics_compare` | Two time spans: which pages and sources gained or lost visitors |
| `analytics_real_users` | Real user monitoring: the vitals, slow pages and for whom, and JavaScript errors |
| `analytics_live` | How many visitors are on the site now |

So you can ask: *which pages lost visitors since last week's release?*, *is the docs page slow for mobile visitors?*, or *which script fails in Safari?* The numbers are anonymous counts. `ANALYTICS_AGENT_TOOLS=false` keeps them from agents.

A caller with a token of its own (`MCP_TOKENS`) needs an ability for these tools: `analytics.read` for `analytics_report`, `analytics_compare`, `analytics_real_users`, `analytics_live`. The owner of `MCP_TOKEN` and `mcp:serve` at the terminal may call them all.

The package ships an [agent skill](https://agentskills.io), which `laravel mcp:install` writes to `.agents/skills`.

## Behind a proxy

Two things need the proxy's help:

- **The visitor's address.** Behind a load balancer, every request seems to come from the balancer, and visitors with the same browser would count as one. Trust your proxy, as the framework's middleware documentation describes, so that the application sees the real address:

  ```rust
  .with_middleware(|middleware, _| {
      middleware.trust_proxies(["10.0.0.0/8"]);
  })
  ```

- **The country.** The package holds no address database. It reads the country from a header your proxy sets: Cloudflare's `CF-IPCountry` by default, or the one `ANALYTICS_COUNTRY_HEADER` names. Without such a header, reports have no countries.

## Configuration

| Variable | Default | |
| --- | --- | --- |
| `ANALYTICS_ENABLED` | `true` | Whether anything is counted, and the dashboard exists |
| `ANALYTICS_TOKEN` | | At least 32 characters. Opens the dashboard and its data |
| `ANALYTICS_TIMEZONE` | `UTC` | The time zone days start and end in, such as `Europe/Zurich` |
| `ANALYTICS_EXCLUDE` | | Paths that aren't counted, as patterns: `/admin/**, /health` |
| `ANALYTICS_IGNORE_IPS` | | Addresses and networks that aren't counted: `203.0.113.7, 198.51.100.0/24` |
| `ANALYTICS_COUNTRY_HEADER` | `cf-ipcountry` | The header a proxy names the visitor's country in |
| `ANALYTICS_RETENTION_DAYS` | `730` | How long hits are kept. `0` keeps them forever |
| `ANALYTICS_SESSION_MINUTES` | `30` | How long without a page view ends a visit |
| `ANALYTICS_SCRIPT` | `true` | Whether the script is served and listened to |
| `ANALYTICS_ERRORS` | `true` | Whether JavaScript errors in visitors' browsers are recorded |
| `ANALYTICS_SPEED_SAMPLE` | `100` | Of how many visitors in a hundred speed is measured |
| `ANALYTICS_HONOR_DO_NOT_TRACK` | `false` | Whether visitors whose browser sends `DNT: 1` or `Sec-GPC: 1` aren't counted at all |
| `ANALYTICS_AGENT_TOOLS` | `true` | Whether agents may read reports |

## Storage and speed

Hits are kept in two tables of your application's database, `analytics_hits` and `analytics_salts`, on SQLite, PostgreSQL, MySQL, or MariaDB. Old hits are forgotten after `ANALYTICS_RETENTION_DAYS`; `laravel analytics:prune --days 90` forgets them by hand.

A report reads the hits of its time span once and counts them in memory. Measured on a laptop with SQLite, with a release build:

| | |
| --- | --- |
| Size of a hit | About 95 bytes: a million hits are 94 MB |
| A report | About 400,000 hits a second |
| A week of a site with 10,000 page views a day (230,000 hits, with the week before) | 0.7 seconds |
| A month of the same site (970,000 hits, with the month before) | 2.4 seconds |

A report that takes longer than a quarter of a second to make is kept for a minute, so a dashboard that is looked at doesn't read the month again and again. For a site with millions of page views a day, a year at a glance is more than this design is for.

Counting costs a request one hash and one push onto a list. If the database is down, page views wait in memory, up to 100,000, and requests are answered as always.

## What it doesn't do

- **It doesn't follow people across days or devices.** No returning visitors, no cohorts, no user journeys over weeks.
- **It doesn't know who a visitor is.** It never reads who is signed in.
- **It doesn't locate addresses.** Countries come from your proxy's header.
- **It doesn't replay sessions or draw heatmaps.**
- **It doesn't import** from other analytics.
- **It doesn't catch every bot.** A program that names itself as a browser and runs no script is counted as a visitor. The 300-page-views-a-visit limit catches the greedy ones.

## License

MIT. See [LICENSE.md](LICENSE.md).
