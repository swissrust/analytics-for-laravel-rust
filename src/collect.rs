//! Takes what the browser script sends: how fast a page was, and events.
//!
//! This is the one endpoint anyone can post to, so it takes little: small, bounded numbers and
//! names, only from the site's own pages, and only so many a minute from one visitor. It
//! answers every request the same way, so that it tells nothing about what it kept.

use std::collections::HashMap;
use std::sync::Mutex;

use laravel::config::Section;
use laravel::container::Inject;
use laravel::http::{Request, Response, StatusCode};
use laravel::prelude::IntoResponse;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::config::AnalyticsConfig;
use crate::hit::{Hit, SPEED};
use crate::store::Recorder;

/// The largest body the endpoint reads.
const LARGEST_BODY: usize = 4096;
/// How many messages one visitor may send a minute, and how many may come from one address,
/// which an office shares. The second limit is what holds when a program sends under a
/// different browser's name each time.
const MOST_A_MINUTE: u32 = 60;
const MOST_FROM_AN_ADDRESS: u32 = 600;

/// What the script sends.
#[derive(Debug, Deserialize)]
struct Sent {
    /// `speed` or `event`.
    t: String,
    /// The page's path.
    p: String,
    /// The screen's width.
    w: Option<f64>,
    /// An event's name, details, and whether the visitor did it on purpose.
    n: Option<String>,
    m: Option<Map<String, Value>>,
    i: Option<bool>,
    lcp: Option<f64>,
    inp: Option<f64>,
    cls: Option<f64>,
    fcp: Option<f64>,
    ttfb: Option<f64>,
}

/// How many messages each visitor, and each address, sent in the current minute. Both are
/// known by a number that can't be turned back into an address.
#[derive(Default)]
pub(crate) struct Senders {
    minute: i64,
    sent: HashMap<i64, u32>,
}

impl Senders {
    fn admits(&mut self, sender: i64, most: u32, now: i64) -> bool {
        let minute = now.div_euclid(60_000);
        if minute != self.minute {
            self.minute = minute;
            self.sent.clear();
        }
        let sent = self.sent.entry(sender).or_default();
        *sent += 1;

        *sent <= most
    }
}

/// `POST /_analytics/collect`
pub async fn store(
    recorder: Inject<Recorder>,
    config: Section<AnalyticsConfig>,
    senders: Inject<Mutex<Senders>>,
    request: Request,
) -> Response {
    let taken = StatusCode::NO_CONTENT.into_response();
    let too_large = request
        .header("content-length")
        .and_then(|length| length.parse::<usize>().ok())
        .is_some_and(|length| length > LARGEST_BODY);
    if !config.script || too_large || !is_from_the_site(&request) {
        return taken;
    }
    // A body without a stated length is measured once it is read.
    let Some(sent) = request
        .json::<Value>()
        .ok()
        .filter(|sent| sent.to_string().len() <= LARGEST_BODY)
        .and_then(|sent| serde_json::from_value::<Sent>(sent).ok())
    else {
        return taken;
    };
    let Some(seen) = crate::count::seen(&recorder, &config, &request, &sent.p).await else {
        return taken;
    };
    let Ok(address) = recorder
        .visitor(seen.at, &request.ip().to_string(), "", &request.host())
        .await
    else {
        return taken;
    };
    let admitted = {
        let mut senders = senders
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        senders.admits(address, MOST_FROM_AN_ADDRESS, seen.at)
            && senders.admits(seen.visitor, MOST_A_MINUTE, seen.at)
    };
    if !admitted {
        return taken;
    }

    let seen = Hit {
        screen: sent.w.and_then(|width| within(width, 100.0, 20_000.0)),
        // Where the visitor came from is read from page views, not from a message's `Referer`.
        referrer: None,
        source: None,
        medium: None,
        campaign: None,
        ..seen
    };

    let hit = match sent.t.as_str() {
        "speed" => Some(Hit {
            kind: SPEED,
            interactive: false,
            lcp: sent.lcp.and_then(|lcp| within(lcp, 0.0, 120_000.0)),
            inp: sent.inp.and_then(|inp| within(inp, 0.0, 60_000.0)),
            cls: sent.cls.and_then(|cls| within(cls * 1000.0, 0.0, 10_000.0)),
            fcp: sent.fcp.and_then(|fcp| within(fcp, 0.0, 120_000.0)),
            ttfb: sent.ttfb.and_then(|ttfb| within(ttfb, 0.0, 120_000.0)),
            ..seen
        }),
        "event" => {
            let mut event = crate::event::event(sent.n.as_deref().unwrap_or_default());
            for (key, value) in sent.m.unwrap_or_default() {
                event = event.with(&key, value);
            }
            if sent.i == Some(false) {
                event = event.non_interactive();
            }
            event.into_hit(seen)
        }
        _ => None,
    };
    if let Some(hit) = hit {
        recorder.record(hit);
    }

    taken
}

/// `GET /_analytics/script.js`
pub async fn script(config: Section<AnalyticsConfig>) -> Response {
    if !config.script {
        return StatusCode::NOT_FOUND.into_response();
    }

    Response::new(include_str!("../public/script.js"))
        .with_header("content-type", "text/javascript; charset=utf-8")
        .with_header("cache-control", "public, max-age=3600")
        .with_header("x-content-type-options", "nosniff")
}

/// Whether the browser says the request was made by one of the site's own pages. Another
/// site's page can post here too, but the browser then says so. Everything the browser says
/// must agree, and it must say something.
fn is_from_the_site(request: &Request) -> bool {
    let site = request
        .header("sec-fetch-site")
        .map(|site| site == "same-origin");
    let origin = request.header("origin").map(|origin| {
        origin
            .split_once("://")
            .is_some_and(|(_, host)| host.eq_ignore_ascii_case(&request.host()))
    });

    (site.is_some() || origin.is_some()) && site.unwrap_or(true) && origin.unwrap_or(true)
}

/// A measurement as a whole number, when it is one a browser could have measured.
fn within(value: f64, least: f64, most: f64) -> Option<i32> {
    (value.is_finite() && (least..=most).contains(&value)).then_some(value.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_only_sends_so_much_a_minute() {
        let mut senders = Senders::default();

        assert!((0..MOST_A_MINUTE).all(|_| senders.admits(7, MOST_A_MINUTE, 1000)));
        assert!(!senders.admits(7, MOST_A_MINUTE, 2000));
        assert!(senders.admits(8, MOST_A_MINUTE, 2000));
        assert!(senders.admits(7, MOST_A_MINUTE, 61_000));
    }

    #[test]
    fn measurements_out_of_range_are_dropped() {
        assert_eq!(within(1234.4, 0.0, 120_000.0), Some(1234));
        assert_eq!(within(-1.0, 0.0, 120_000.0), None);
        assert_eq!(within(9e12, 0.0, 120_000.0), None);
        assert_eq!(within(f64::NAN, 0.0, 120_000.0), None);
    }
}
