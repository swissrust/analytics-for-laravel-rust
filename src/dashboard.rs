//! The dashboard, and who may read it.

use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::AnalyticsConfig;
use crate::local::is_asked_locally;
use crate::stats::{Filter, Stats};

/// Lets a request read reports when it presents `ANALYTICS_TOKEN` as a bearer token, or while
/// the application runs on its developer's machine. Anyone else gets a 404, which doesn't tell
/// them that there is a dashboard.
///
/// The token is only read from the `Authorization` header. In an address it would end up in
/// access logs, the browser's history, and the `Referer` of the next page.
#[middleware]
pub async fn authorize(
    config: Section<AnalyticsConfig>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let presented = match (config.usable_token(), request.bearer_token()) {
        (Some(token), Some(presented)) => same(token, presented),
        _ => false,
    };

    if !presented && !(opens_without_a_token() && is_asked_locally(&request, "")) {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}

/// Lets a request reach the dashboard's page when there is a way in at all. The page holds no
/// numbers: it asks for the token and reads them with it.
#[middleware]
pub async fn reach(
    config: Section<AnalyticsConfig>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if config.usable_token().is_none() && !opens_without_a_token() {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}

/// Whether the application runs where only its developer reaches it: `APP_DEBUG` on, in the
/// `local` or `testing` environment. `APP_DEBUG` alone isn't enough, since it gets left on.
fn opens_without_a_token() -> bool {
    let app = &laravel::config::config().app;

    app.debug && matches!(app.env.as_str(), "local" | "testing")
}

/// Compares in the same time wherever the first difference is.
fn same(expected: &str, presented: &str) -> bool {
    expected.len() == presented.len()
        && expected
            .bytes()
            .zip(presented.bytes())
            .fold(0, |differences, (a, b)| differences | (a ^ b))
            == 0
}

/// `GET /_analytics`: the dashboard's page.
pub async fn show() -> Response {
    page(
        include_str!("../public/dashboard.html"),
        "text/html; charset=utf-8",
    )
}

/// `GET /_analytics/dashboard.css`: the dashboard's stylesheet, with its font.
pub async fn stylesheet() -> Response {
    page(
        include_str!("../public/dashboard.css"),
        "text/css; charset=utf-8",
    )
}

/// `GET /_analytics/dashboard.js`: the dashboard's script.
pub async fn script() -> Response {
    page(
        include_str!("../public/dashboard.js"),
        "text/javascript; charset=utf-8",
    )
}

fn page(content: &'static str, kind: &'static str) -> Response {
    Response::new(content)
        .with_header("content-type", kind)
        .with_header("cache-control", "no-store")
        .with_header("referrer-policy", "no-referrer")
        .with_header("x-frame-options", "DENY")
        .with_header("x-content-type-options", "nosniff")
}

/// `GET /_analytics/api/stats?period=7d&source=Google`: a report, as JSON.
pub async fn stats(request: Request) -> laravel::Result<Json<Stats>> {
    let (period, filter) = asked(request.uri().query().unwrap_or_default());

    Ok(Json(crate::stats(&period, filter).await?))
}

/// `GET /_analytics/api/live`: how many visitors are on the site right now.
pub async fn live() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "visitors": crate::live().await? })))
}

/// The time span and the filter an address asks for.
fn asked(query: &str) -> (String, Filter) {
    let mut period = "7d".to_owned();
    let mut filter = Filter::default();

    for (name, value) in crate::source::parameters(query) {
        if value.is_empty() {
            continue;
        }
        let slot = match name.as_str() {
            "period" => {
                period = value;
                continue;
            }
            "path" => &mut filter.path,
            "source" => &mut filter.source,
            "channel" => &mut filter.channel,
            "medium" => &mut filter.medium,
            "campaign" => &mut filter.campaign,
            "country" => &mut filter.country,
            "device" => &mut filter.device,
            "browser" => &mut filter.browser,
            "os" => &mut filter.os,
            "language" => &mut filter.language,
            _ => continue,
        };
        *slot = Some(value);
    }

    (period, filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_the_span_and_the_filter() {
        let (period, filter) =
            asked("period=30d&source=Hacker%20News&path=/blog/**&device=&nonsense=1");

        assert_eq!(period, "30d");
        assert_eq!(filter.source.as_deref(), Some("Hacker News"));
        assert_eq!(filter.path.as_deref(), Some("/blog/**"));
        assert_eq!(filter.device, None);
        assert_eq!(asked("").0, "7d");
    }

    #[test]
    fn only_the_whole_token_is_the_token() {
        assert!(same("0123456789abcdef", "0123456789abcdef"));
        assert!(!same("0123456789abcdef", "0123456789abcdeX"));
        assert!(!same("0123456789abcdef", "0123"));
    }
}
