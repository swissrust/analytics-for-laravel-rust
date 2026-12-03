//! Counts page views on the server, as requests pass.

use std::net::IpAddr;
use std::sync::Arc;

use laravel::config::Section;
use laravel::container::Inject;
use laravel::http::{Next, Request, Response, middleware};

use crate::config::AnalyticsConfig;
use crate::hit::{Hit, PAGE_VIEW};
use crate::store::Recorder;

tokio::task_local! {
    static CURRENT: Arc<Hit>;
}

/// Paths that belong to the framework and its packages, not to the site.
const INTERNAL: [&str; 6] = [
    "/_",
    "/vendor/",
    "/build/",
    "/up",
    "/favicon",
    "/robots.txt",
];

/// Counts a request as a page view when it is one: a person's browser got an HTML page, or
/// an Inertia visit. The provider adds this middleware itself.
#[middleware]
pub async fn track(
    recorder: Inject<Recorder>,
    config: Section<AnalyticsConfig>,
    request: Request,
    next: Next,
) -> Response {
    let Some(seen) = seen(&recorder, &config, &request, request.path()).await else {
        return next.run(request).await;
    };

    let is_get = request.method() == "GET";
    let is_visit =
        is_get && !request.prefetch() && request.header("x-inertia-partial-data").is_none();
    let asked_for_a_page = request.accepts(&["text/html"]) || request.header("x-inertia").is_some();
    let seen = Arc::new(seen);

    let response = CURRENT.scope(Arc::clone(&seen), next.run(request)).await;

    let status = response.status().as_u16();
    let is_a_page = response.headers().contains_key("x-inertia")
        || response
            .headers()
            .get("content-type")
            .and_then(|kind| kind.to_str().ok())
            .is_some_and(|kind| kind.starts_with("text/html"));
    let counts = is_visit
        && (((200..300).contains(&status) && is_a_page) || (status == 404 && asked_for_a_page));
    if counts {
        recorder.record(Hit {
            status: i16::try_from(status).unwrap_or(0),
            ..(*seen).clone()
        });
    }

    response
}

/// What a request tells about its visitor, as the start of a hit. `None` for what is never
/// counted: programs, excluded paths, and ignored addresses.
///
/// `path` is the page the visitor is on: the request's own, or the one the script names.
pub(crate) async fn seen(
    recorder: &Recorder,
    config: &AnalyticsConfig,
    request: &Request,
    path: &str,
) -> Option<Hit> {
    let user_agent = request.header("user-agent").unwrap_or_default();
    if INTERNAL.iter().any(|prefix| path.starts_with(prefix))
        || crate::agent::is_program(user_agent)
        || crate::pattern::matches_any(config.exclude.as_deref().unwrap_or_default(), path)
        || is_ignored(
            request.ip(),
            config.ignore_ips.as_deref().unwrap_or_default(),
        )
        || (config.honor_do_not_track && asks_not_to_be_tracked(request))
    {
        return None;
    }

    let at = crate::hit::now();
    let host = request.host();
    let visitor = match recorder
        .visitor(at, &request.ip().to_string(), user_agent, &host)
        .await
    {
        Ok(visitor) => visitor,
        Err(error) => {
            // Analytics must never be what fails a request.
            tracing::warn!(target: "analytics", %error, "A visitor couldn't be counted. Did the migrations run?");
            return None;
        }
    };
    let agent = crate::agent::read(user_agent);
    let source = crate::source::read(request.header("referer"), request.uri().query(), &host);

    Some(Hit {
        at,
        visitor,
        kind: PAGE_VIEW,
        path: crate::hit::stored_path(path),
        interactive: true,
        referrer: source.referrer,
        source: source.source,
        medium: source.medium,
        campaign: source.campaign,
        country: country_of(request.header(config.country_header.as_str())),
        language: request
            .header("accept-language")
            .and_then(crate::agent::language_of),
        browser: Some(agent.browser.to_owned()),
        os: Some(agent.os.to_owned()),
        device: Some(agent.device.to_owned()),
        ..Hit::default()
    })
}

/// Whether the browser asks not to be tracked, with either of the two headers for it.
fn asks_not_to_be_tracked(request: &Request) -> bool {
    request.header("dnt") == Some("1") || request.header("sec-gpc") == Some("1")
}

/// The visitor of the request that is being handled, as the start of a hit.
pub(crate) fn current() -> Option<Arc<Hit>> {
    CURRENT.try_with(Arc::clone).ok()
}

/// A country as two capital letters. Proxies name unknown ones `XX`, and Tor `T1`.
fn country_of(header: Option<&str>) -> Option<String> {
    let country = header?.trim().to_ascii_uppercase();

    (country.len() == 2
        && country.chars().all(|letter| letter.is_ascii_uppercase())
        && country != "XX")
        .then_some(country)
}

/// Whether an address is one of a list of addresses and networks, such as `10.0.0.0/8`.
fn is_ignored(address: IpAddr, list: &str) -> bool {
    let bits_of = |address: IpAddr| match address {
        IpAddr::V4(address) => (u128::from(u32::from(address)), 32_u32),
        IpAddr::V6(address) => (u128::from(address), 128),
    };
    let (bits, width) = bits_of(address);

    list.split(',').map(str::trim).any(|entry| {
        let (network, prefix) = match entry.split_once('/') {
            Some((network, prefix)) => (network, prefix.parse::<u32>().ok()),
            None => (entry, None),
        };
        let Ok(network) = network.parse::<IpAddr>() else {
            return false;
        };
        let (network, network_width) = bits_of(network);
        let prefix = prefix.unwrap_or(width).min(width);

        network_width == width
            && (prefix == 0 || (bits >> (width - prefix)) == (network >> (width - prefix)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_networks_are_ignored() {
        let ignored = |address: &str, list: &str| is_ignored(address.parse().unwrap(), list);

        assert!(ignored("203.0.113.7", "203.0.113.7"));
        assert!(ignored("198.51.100.77", "203.0.113.7, 198.51.100.0/24"));
        assert!(!ignored("198.51.101.77", "198.51.100.0/24"));
        assert!(ignored("2001:db8::1", "2001:db8::/32"));
        assert!(!ignored("2001:db9::1", "2001:db8::/32"));
        assert!(!ignored("203.0.113.7", ""));
        assert!(!ignored("203.0.113.7", "nonsense, 10.0.0.0/8, ::/0"));
        assert!(ignored("203.0.113.7", "0.0.0.0/0"));
    }

    #[test]
    fn a_country_is_two_letters() {
        assert_eq!(country_of(Some("ch")).as_deref(), Some("CH"));
        assert_eq!(country_of(Some("XX")), None);
        assert_eq!(country_of(Some("Switzerland")), None);
        assert_eq!(country_of(None), None);
    }
}
