//! Real user monitoring: how the site behaved in its visitors' browsers.
//!
//! Every number comes from a real page load on a real device and network. That is what a test
//! from your own machine can't show: the slow phone, the hotel Wi-Fi, the browser you don't use.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::hit::Hit;

/// How the site was for its visitors: speed, by page and by who was visiting.
/// Unless said otherwise, a number is the 75th percentile, which is how web vitals are judged:
/// three in four visitors had it this good or better.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Speed {
    /// How many page loads were measured.
    pub samples: u64,
    /// Largest Contentful Paint, in milliseconds: when the main content was visible.
    pub lcp_ms: Option<f64>,
    /// Interaction to Next Paint, in milliseconds: how long the page took to react.
    pub inp_ms: Option<f64>,
    /// Cumulative Layout Shift: how much the page jumped around.
    pub cls: Option<f64>,
    /// First Contentful Paint, in milliseconds.
    pub fcp_ms: Option<f64>,
    /// Time to First Byte, in milliseconds: how long the server and the network took.
    pub ttfb_ms: Option<f64>,
    /// `good`, `needs improvement`, or `poor`: the worst of LCP, INP, and CLS.
    pub rating: Option<&'static str>,
    /// Each vital with its percentiles and the share of loads that were good, fair, and poor.
    pub vitals: Vec<Vital>,
    /// Where the time of a page load went.
    pub loading: Option<Loading>,
    /// Page changes without a full load, as Inertia makes them.
    pub page_changes: Option<PageChanges>,
    /// The chart: the vitals for each hour, day, or month.
    pub series: Vec<SpeedPoint>,
    pub pages: Vec<PageSpeed>,
    pub devices: Vec<Group>,
    pub browsers: Vec<Group>,
    pub countries: Vec<Group>,
    /// By the kind of connection the browser reported: `4g`, `3g`, `2g`, `slow-2g`.
    pub connections: Vec<Group>,
}

/// One vital across all measured page loads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Vital {
    /// `LCP`, `INP`, `CLS`, `FCP`, or `TTFB`.
    pub name: &'static str,
    pub samples: u64,
    /// Milliseconds, except for CLS, which has no unit.
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
    /// The share of loads at or under the "good" threshold, in percent.
    pub good: f64,
    /// The share between "good" and "poor".
    pub needs_improvement: f64,
    pub poor: f64,
    /// The rating of the 75th percentile.
    pub rating: &'static str,
}

/// Where the time of a page load went, in milliseconds since it started (75th percentile).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Loading {
    /// Looking up the host's name.
    pub dns_ms: Option<f64>,
    /// Connecting, with the TLS handshake.
    pub connect_ms: Option<f64>,
    /// Until the first byte of the answer arrived: network and server together.
    pub ttfb_ms: Option<f64>,
    /// Until the document was read and its scripts ran (`DOMContentLoaded`).
    pub dom_ms: Option<f64>,
    /// Until everything the page asked for was loaded (`load`).
    pub load_ms: Option<f64>,
}

/// Page changes without a full load.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageChanges {
    pub samples: u64,
    /// How long a change took from the click to the new page, in milliseconds.
    pub p50_ms: f64,
    pub p75_ms: f64,
    pub p95_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpeedPoint {
    pub at: String,
    pub samples: u64,
    pub lcp_ms: Option<f64>,
    pub inp_ms: Option<f64>,
    pub cls: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageSpeed {
    pub path: String,
    pub samples: u64,
    pub lcp_ms: Option<f64>,
    pub inp_ms: Option<f64>,
    pub cls: Option<f64>,
    pub ttfb_ms: Option<f64>,
    pub rating: Option<&'static str>,
}

/// The speed for one group of visitors, such as those on a phone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    pub name: String,
    pub samples: u64,
    pub lcp_ms: Option<f64>,
    pub inp_ms: Option<f64>,
    pub cls: Option<f64>,
    pub ttfb_ms: Option<f64>,
    pub rating: Option<&'static str>,
}

/// A JavaScript error that happened in visitors' browsers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScriptError {
    pub message: String,
    /// The script and the line, such as `/build/app.js:10:5`. Empty when the browser hid it.
    pub source: String,
    /// How often it happened.
    pub count: u64,
    /// How many visitors it happened to.
    pub visitors: u64,
    pub browsers: Vec<String>,
    /// Up to five of the pages it happened on.
    pub pages: Vec<String>,
}

/// What a speed measurement carries besides the vitals. It is stored as the hit's details.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Extra {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) dns: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) con: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) dom: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) load: Option<i32>,
    /// The kind of connection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) net: Option<String>,
    /// Whether this was a page change without a full load. Its time is the hit's duration.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) soft: bool,
}

/// Where an error happened. It is stored as the hit's details.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Place {
    pub(crate) src: String,
    pub(crate) line: u32,
    pub(crate) col: u32,
}

/// The thresholds vitals are judged with: up to the first is good, over the second is poor.
/// CLS is stored times a thousand.
const LCP: (i32, i32) = (2500, 4000);
const INP: (i32, i32) = (200, 500);
const CLS: (i32, i32) = (100, 250);
const FCP: (i32, i32) = (1800, 3000);
const TTFB: (i32, i32) = (800, 1800);

const RATINGS: [&str; 3] = ["good", "needs improvement", "poor"];

#[derive(Default)]
struct Samples {
    loads: u64,
    lcp: Vec<i32>,
    inp: Vec<i32>,
    cls: Vec<i32>,
    fcp: Vec<i32>,
    ttfb: Vec<i32>,
    dns: Vec<i32>,
    connect: Vec<i32>,
    dom: Vec<i32>,
    load: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum By {
    Everyone,
    Step,
    Page,
    Device,
    Browser,
    Country,
    Connection,
}

#[derive(Default)]
struct Seen {
    count: u64,
    visitors: HashSet<i64>,
    browsers: BTreeSet<String>,
    pages: BTreeSet<String>,
}

/// Collects what browsers measured, to be made into a report.
#[derive(Default)]
pub(crate) struct Collector {
    samples: HashMap<(By, String), Samples>,
    changes: Vec<i32>,
    errors: HashMap<(String, String), Seen>,
}

impl Collector {
    /// Takes a speed measurement. `step` is the chart's step it belongs to.
    pub(crate) fn add(&mut self, hit: &Hit, step: Option<String>) {
        let extra: Extra = hit
            .meta
            .as_deref()
            .and_then(|meta| serde_json::from_str(meta).ok())
            .unwrap_or_default();
        if extra.soft {
            self.changes.extend(hit.duration);
            return;
        }

        let groups = [
            Some((By::Everyone, String::new())),
            step.map(|step| (By::Step, step)),
            Some((By::Page, hit.path.clone())),
            hit.device.clone().map(|device| (By::Device, device)),
            hit.browser.clone().map(|browser| (By::Browser, browser)),
            hit.country.clone().map(|country| (By::Country, country)),
            extra.net.clone().map(|net| (By::Connection, net)),
        ];
        for group in groups.into_iter().flatten() {
            let samples = self.samples.entry(group).or_default();
            samples.loads += 1;
            samples.lcp.extend(hit.lcp);
            samples.inp.extend(hit.inp);
            samples.cls.extend(hit.cls);
            samples.fcp.extend(hit.fcp);
            samples.ttfb.extend(hit.ttfb);
            samples.dns.extend(extra.dns);
            samples.connect.extend(extra.con);
            samples.dom.extend(extra.dom);
            samples.load.extend(extra.load);
        }
    }

    /// Takes a JavaScript error.
    pub(crate) fn add_error(&mut self, hit: &Hit) {
        let place: Place = hit
            .meta
            .as_deref()
            .and_then(|meta| serde_json::from_str(meta).ok())
            .unwrap_or_default();
        let source = match (place.src.is_empty(), place.line) {
            (true, _) => String::new(),
            (false, 0) => place.src,
            (false, line) => format!("{}:{line}:{}", place.src, place.col),
        };

        let seen = self
            .errors
            .entry((hit.name.clone().unwrap_or_default(), source))
            .or_default();
        seen.count += 1;
        seen.visitors.insert(hit.visitor);
        seen.browsers.extend(hit.browser.clone());
        if seen.pages.len() < 5 {
            seen.pages.insert(hit.path.clone());
        }
    }

    /// The errors, most frequent first.
    pub(crate) fn errors(&mut self, limit: usize) -> Vec<ScriptError> {
        let mut errors: Vec<ScriptError> = std::mem::take(&mut self.errors)
            .into_iter()
            .map(|((message, source), seen)| ScriptError {
                message,
                source,
                count: seen.count,
                visitors: seen.visitors.len() as u64,
                browsers: seen.browsers.into_iter().collect(),
                pages: seen.pages.into_iter().collect(),
            })
            .collect();
        errors.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.message.cmp(&b.message))
                .then_with(|| a.source.cmp(&b.source))
        });
        errors.truncate(limit);
        errors
    }

    /// The report of what was measured. `steps` are the chart's steps, in order. `None` when
    /// nothing was measured.
    pub(crate) fn finish(mut self, steps: &[(i64, String)], limit: usize) -> Option<Speed> {
        let mut by: HashMap<By, Vec<(String, Samples)>> = HashMap::new();
        for ((group, name), samples) in std::mem::take(&mut self.samples) {
            by.entry(group).or_default().push((name, samples));
        }
        let page_changes = changes_of(&mut self.changes);
        let mut everyone = by
            .remove(&By::Everyone)
            .and_then(|mut groups| groups.pop())
            .map(|(_, samples)| samples);
        if everyone.is_none() && page_changes.is_none() {
            return None;
        }
        let everyone = everyone.get_or_insert_with(Samples::default);

        let mut groups = |group: By| -> Vec<Group> {
            let mut groups: Vec<Group> = by
                .remove(&group)
                .unwrap_or_default()
                .into_iter()
                .map(|(name, mut samples)| {
                    let (lcp_ms, inp_ms, cls) = vitals_of(&mut samples);
                    Group {
                        name,
                        samples: samples.loads,
                        lcp_ms,
                        inp_ms,
                        cls,
                        ttfb_ms: percentile(&mut samples.ttfb, 75),
                        rating: rating_of(lcp_ms, inp_ms, cls),
                    }
                })
                .collect();
            groups.sort_by(|a, b| b.samples.cmp(&a.samples).then_with(|| a.name.cmp(&b.name)));
            groups.truncate(limit);
            groups
        };

        let pages = groups(By::Page)
            .into_iter()
            .map(|page| PageSpeed {
                path: page.name,
                samples: page.samples,
                lcp_ms: page.lcp_ms,
                inp_ms: page.inp_ms,
                cls: page.cls,
                ttfb_ms: page.ttfb_ms,
                rating: page.rating,
            })
            .collect();
        let (devices, browsers) = (groups(By::Device), groups(By::Browser));
        let (countries, connections) = (groups(By::Country), groups(By::Connection));

        let mut measured: HashMap<String, Samples> = by
            .remove(&By::Step)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let series = steps
            .iter()
            .map(|(_, label)| {
                let mut samples = measured.remove(label).unwrap_or_default();
                let (lcp_ms, inp_ms, cls) = vitals_of(&mut samples);
                SpeedPoint {
                    at: label.clone(),
                    samples: samples.loads,
                    lcp_ms,
                    inp_ms,
                    cls,
                }
            })
            .collect();

        let vitals = [
            vital("LCP", &mut everyone.lcp, LCP, 1.0),
            vital("INP", &mut everyone.inp, INP, 1.0),
            vital("CLS", &mut everyone.cls, CLS, 1000.0),
            vital("FCP", &mut everyone.fcp, FCP, 1.0),
            vital("TTFB", &mut everyone.ttfb, TTFB, 1.0),
        ]
        .into_iter()
        .flatten()
        .collect();
        let loading = Loading {
            dns_ms: percentile(&mut everyone.dns, 75),
            connect_ms: percentile(&mut everyone.connect, 75),
            ttfb_ms: percentile(&mut everyone.ttfb, 75),
            dom_ms: percentile(&mut everyone.dom, 75),
            load_ms: percentile(&mut everyone.load, 75),
        };
        let (lcp_ms, inp_ms, cls) = vitals_of(everyone);

        Some(Speed {
            samples: everyone.loads,
            lcp_ms,
            inp_ms,
            cls,
            fcp_ms: percentile(&mut everyone.fcp, 75),
            ttfb_ms: loading.ttfb_ms,
            rating: rating_of(lcp_ms, inp_ms, cls),
            vitals,
            loading: (loading.dom_ms.is_some() || loading.load_ms.is_some()).then_some(loading),
            page_changes,
            series,
            pages,
            devices,
            browsers,
            countries,
            connections,
        })
    }
}

fn changes_of(changes: &mut [i32]) -> Option<PageChanges> {
    Some(PageChanges {
        samples: changes.len() as u64,
        p50_ms: percentile(changes, 50)?,
        p75_ms: percentile(changes, 75)?,
        p95_ms: percentile(changes, 95)?,
    })
}

/// The 75th percentile of LCP, INP, and CLS.
fn vitals_of(samples: &mut Samples) -> (Option<f64>, Option<f64>, Option<f64>) {
    (
        percentile(&mut samples.lcp, 75),
        percentile(&mut samples.inp, 75),
        percentile(&mut samples.cls, 75).map(|shift| shift / 1000.0),
    )
}

fn vital(
    name: &'static str,
    samples: &mut [i32],
    (good, poor): (i32, i32),
    divisor: f64,
) -> Option<Vital> {
    let p75 = percentile(samples, 75)?;
    let total = samples.len();
    let share = |matching: usize| (matching as f64 / total as f64 * 1000.0).round() / 10.0;
    let are_good = samples.iter().filter(|value| **value <= good).count();
    let are_poor = samples.iter().filter(|value| **value > poor).count();

    Some(Vital {
        name,
        samples: total as u64,
        p50: percentile(samples, 50)? / divisor,
        p75: p75 / divisor,
        p95: percentile(samples, 95)? / divisor,
        good: share(are_good),
        needs_improvement: share(total - are_good - are_poor),
        poor: share(are_poor),
        rating: RATINGS[rated(p75, good, poor)],
    })
}

/// The value that many percent of the samples are at or below.
fn percentile(samples: &mut [i32], percent: usize) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    samples.sort_unstable();
    let position = (samples.len() * percent)
        .div_ceil(100)
        .clamp(1, samples.len());

    Some(f64::from(samples[position - 1]))
}

fn rated(value: f64, good: i32, poor: i32) -> usize {
    if value <= f64::from(good) {
        0
    } else if value <= f64::from(poor) {
        1
    } else {
        2
    }
}

/// The worst of the three vitals, by the thresholds they are judged with.
fn rating_of(lcp_ms: Option<f64>, inp_ms: Option<f64>, cls: Option<f64>) -> Option<&'static str> {
    [
        lcp_ms.map(|lcp| rated(lcp, LCP.0, LCP.1)),
        inp_ms.map(|inp| rated(inp, INP.0, INP.1)),
        cls.map(|cls| rated(cls * 1000.0, CLS.0, CLS.1)),
    ]
    .into_iter()
    .flatten()
    .max()
    .map(|worst| RATINGS[worst])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::{ERROR, SPEED};

    fn load(lcp: i32, device: &str, extra: &Extra) -> Hit {
        Hit {
            kind: SPEED,
            path: "/".to_owned(),
            lcp: Some(lcp),
            cls: Some(50),
            ttfb: Some(lcp / 10),
            device: Some(device.to_owned()),
            browser: Some("Chrome".to_owned()),
            meta: serde_json::to_string(extra).ok(),
            ..Hit::default()
        }
    }

    fn fast() -> Extra {
        Extra {
            dns: Some(10),
            con: Some(40),
            dom: Some(900),
            load: Some(1400),
            net: Some("4g".to_owned()),
            soft: false,
        }
    }

    #[test]
    fn vitals_have_percentiles_and_shares() {
        let mut collector = Collector::default();
        for lcp in [1000, 1500, 2000, 2400, 2600, 3000, 3500, 4200, 5000, 9000] {
            collector.add(
                &load(lcp, "Desktop", &fast()),
                Some("2026-03-15".to_owned()),
            );
        }

        let steps = [(0, "2026-03-15".to_owned()), (1, "2026-03-16".to_owned())];
        let speed = collector.finish(&steps, 10).unwrap();
        let lcp = &speed.vitals[0];

        assert_eq!(speed.samples, 10);
        assert_eq!((lcp.name, lcp.samples), ("LCP", 10));
        assert_eq!((lcp.p50, lcp.p75, lcp.p95), (2600.0, 4200.0, 9000.0));
        assert_eq!(
            (lcp.good, lcp.needs_improvement, lcp.poor),
            (40.0, 30.0, 30.0)
        );
        assert_eq!(lcp.rating, "poor");
        let cls = speed
            .vitals
            .iter()
            .find(|vital| vital.name == "CLS")
            .unwrap();
        assert_eq!((cls.p75, cls.good, cls.rating), (0.05, 100.0, "good"));
        assert!(
            speed.vitals.iter().all(|vital| vital.name != "INP"),
            "nothing measured, nothing reported"
        );
        assert_eq!(speed.rating, Some("poor"));
        assert_eq!(
            (speed.series[0].samples, speed.series[0].lcp_ms),
            (10, Some(4200.0))
        );
        assert_eq!((speed.series[1].samples, speed.series[1].lcp_ms), (0, None));
    }

    #[test]
    fn visitors_are_grouped_and_the_load_is_broken_down() {
        let mut collector = Collector::default();
        collector.add(&load(1000, "Desktop", &fast()), None);
        collector.add(&load(1200, "Desktop", &fast()), None);
        let slow = Extra {
            net: Some("3g".to_owned()),
            dom: Some(4000),
            load: Some(7000),
            ..fast()
        };
        collector.add(&load(6000, "Mobile", &slow), None);

        let speed = collector.finish(&[], 10).unwrap();
        let named = |groups: &[Group]| -> Vec<(String, u64, Option<&'static str>)> {
            groups
                .iter()
                .map(|group| (group.name.clone(), group.samples, group.rating))
                .collect()
        };

        assert_eq!(
            named(&speed.devices),
            [
                ("Desktop".to_owned(), 2, Some("good")),
                ("Mobile".to_owned(), 1, Some("poor"))
            ]
        );
        assert_eq!(
            named(&speed.connections),
            [
                ("4g".to_owned(), 2, Some("good")),
                ("3g".to_owned(), 1, Some("poor"))
            ]
        );
        assert_eq!(speed.browsers[0].samples, 3);
        assert!(speed.countries.is_empty());
        assert_eq!(speed.pages[0].ttfb_ms, Some(600.0));
        let loading = speed.loading.unwrap();
        assert_eq!(
            (loading.dns_ms, loading.connect_ms),
            (Some(10.0), Some(40.0))
        );
        assert_eq!(
            (loading.dom_ms, loading.load_ms),
            (Some(4000.0), Some(7000.0))
        );
    }

    #[test]
    fn page_changes_are_timed_apart_from_loads() {
        let mut collector = Collector::default();
        for ms in [80, 120, 300, 90] {
            collector.add(
                &Hit {
                    kind: SPEED,
                    path: "/posts".to_owned(),
                    duration: Some(ms),
                    meta: Some(r#"{"soft":true}"#.to_owned()),
                    ..Hit::default()
                },
                None,
            );
        }

        let speed = collector.finish(&[], 10).unwrap();
        let changes = speed.page_changes.unwrap();

        assert_eq!(speed.samples, 0);
        assert!(speed.pages.is_empty() && speed.vitals.is_empty() && speed.loading.is_none());
        assert_eq!(
            (
                changes.samples,
                changes.p50_ms,
                changes.p75_ms,
                changes.p95_ms
            ),
            (4, 90.0, 120.0, 300.0)
        );
    }

    #[test]
    fn errors_are_grouped_by_message_and_place() {
        let error = |visitor: i64, message: &str, browser: &str, path: &str| Hit {
            kind: ERROR,
            visitor,
            path: path.to_owned(),
            name: Some(message.to_owned()),
            browser: Some(browser.to_owned()),
            meta: Some(r#"{"src":"/build/app.js","line":10,"col":5}"#.to_owned()),
            ..Hit::default()
        };
        let mut collector = Collector::default();
        collector.add_error(&error(1, "x is not a function", "Safari", "/cart"));
        collector.add_error(&error(1, "x is not a function", "Safari", "/cart"));
        collector.add_error(&error(2, "x is not a function", "Chrome", "/checkout"));
        collector.add_error(&Hit {
            meta: None,
            ..error(3, "Script error.", "Firefox", "/")
        });

        let errors = collector.errors(10);

        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].message, "x is not a function");
        assert_eq!(errors[0].source, "/build/app.js:10:5");
        assert_eq!((errors[0].count, errors[0].visitors), (3, 2));
        assert_eq!(errors[0].browsers, ["Chrome", "Safari"]);
        assert_eq!(errors[0].pages, ["/cart", "/checkout"]);
        assert_eq!(errors[1].source, "");
        assert!(collector.finish(&[], 10).is_none());
    }
}
