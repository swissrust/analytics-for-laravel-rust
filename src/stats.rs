//! Turns hits into a report: visits, pages, sources, events, goals, funnels, and speed.
//!
//! Hits are read once, oldest first, and counted as they pass. What is kept in memory is one
//! small state per visitor of the day being read, not the hits themselves.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::goals::Step;
use crate::hit::{DAY, EVENT, Hit, PAGE_VIEW, SPEED};
use crate::period::{Bucket, Period};
use crate::source::Source;

/// What narrows a report down. Each value is compared without regard to case.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    /// Only visits that viewed a page whose path fits this pattern, such as `/blog/**`.
    pub path: Option<String>,
    /// The source's name, such as `Google` or `blog.example.com`.
    pub source: Option<String>,
    /// `Direct`, `Search`, `Social`, `AI`, `Email`, `Paid`, `Campaign`, or `Referral`.
    pub channel: Option<String>,
    pub medium: Option<String>,
    pub campaign: Option<String>,
    /// A two-letter country code, such as `CH`.
    pub country: Option<String>,
    /// `Desktop`, `Mobile`, or `Tablet`.
    pub device: Option<String>,
    pub browser: Option<String>,
    pub os: Option<String>,
    pub language: Option<String>,
}

/// A report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub period: Span,
    pub filter: Filter,
    pub totals: Totals,
    /// The totals of the span of the same length right before, when asked for.
    pub previous: Option<Totals>,
    /// The chart: one point for each hour, day, or month.
    pub series: Vec<Point>,
    pub pages: Vec<Page>,
    pub sources: Vec<Row>,
    pub channels: Vec<Row>,
    pub mediums: Vec<Row>,
    pub campaigns: Vec<Row>,
    pub countries: Vec<Row>,
    pub languages: Vec<Row>,
    pub browsers: Vec<Row>,
    pub systems: Vec<Row>,
    pub devices: Vec<Row>,
    /// Screen classes, known for visitors whose browser ran the script.
    pub screens: Vec<Row>,
    pub events: Vec<Reached>,
    pub goals: Vec<Reached>,
    pub funnels: Vec<Funnel>,
    /// Paths that were asked for and don't exist, with how often.
    pub not_found: Vec<Count>,
    /// How fast pages were for their visitors. `None` without the script.
    pub speed: Option<Speed>,
}

/// The time span of a report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Span {
    pub name: String,
    /// The first and the last day, as `2026-01-31`.
    pub from: String,
    pub to: String,
    pub bucket: Bucket,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Totals {
    /// People, counted once a day.
    pub visitors: u64,
    /// Visits: a visitor's page views with less than half an hour between them.
    pub visits: u64,
    pub pageviews: u64,
    pub events: u64,
    /// The share of visits with one page view and nothing else, in percent.
    pub bounce_rate: f64,
    /// How long a visit lasted on average, in seconds.
    pub visit_seconds: f64,
    pub views_per_visit: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    /// The hour, day, or month: `2026-01-31 14:00`, `2026-01-31`, or `2026-01`.
    pub at: String,
    pub visitors: u64,
    pub visits: u64,
    pub pageviews: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub visitors: u64,
    pub visits: u64,
    pub pageviews: u64,
    pub bounce_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    pub path: String,
    pub visitors: u64,
    pub pageviews: u64,
    /// Visits that started on this page.
    pub entries: u64,
    /// Visits that ended on this page.
    pub exits: u64,
    /// How long the page was looked at on average, in seconds. `None` when every view was the
    /// last of its visit.
    pub seconds: Option<f64>,
}

/// An event or a goal, and how many reached it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reached {
    pub name: String,
    /// How often it happened. For a goal, the same as `visitors`.
    pub count: u64,
    pub visitors: u64,
    /// The share of all visitors, in percent.
    pub conversion_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Funnel {
    pub name: String,
    pub steps: Vec<FunnelStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FunnelStep {
    pub step: String,
    pub visitors: u64,
    /// The share of the visitors of the step before, in percent.
    pub rate: f64,
    /// The share of the visitors of the first step, in percent.
    pub overall_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Count {
    pub name: String,
    pub count: u64,
}

/// How fast pages were for their visitors: the Core Web Vitals, measured in real browsers.
/// Each number is the 75th percentile, which is how the vitals are judged.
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
    pub pages: Vec<PageSpeed>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageSpeed {
    pub path: String,
    pub samples: u64,
    pub lcp_ms: Option<f64>,
    pub inp_ms: Option<f64>,
    pub cls: Option<f64>,
    pub rating: Option<&'static str>,
}

/// A visit with more page views than this is a program's, and isn't counted.
const MOST_VIEWS_A_VISIT: usize = 300;
/// The longest one page counts as looked at.
const LONGEST_ON_A_PAGE: i64 = 30 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Dimension {
    Total,
    Step,
    Page,
    Source,
    Channel,
    Medium,
    Campaign,
    Country,
    Language,
    Browser,
    System,
    Device,
    Screen,
    Event,
    Goal,
    Funnel,
    NotFound,
}

#[derive(Debug, Clone, Copy, Default)]
struct Counter {
    visitors: u64,
    visits: u64,
    pageviews: u64,
    bounces: u64,
    entries: u64,
    exits: u64,
    count: u64,
    /// Milliseconds looked at, and over how many views.
    looked: i64,
    looks: u64,
}

struct Visit {
    started: i64,
    last: i64,
    source: Source,
    views: Vec<(String, i64)>,
    events: Vec<(String, i64, bool)>,
}

#[derive(Default)]
struct Visitor {
    /// The counters this visitor was already counted in as a visitor.
    seen: HashSet<u32>,
    visit: Option<Visit>,
    country: Option<String>,
    language: Option<String>,
    browser: Option<String>,
    os: Option<String>,
    device: Option<String>,
    screen: Option<i32>,
}

/// Counts hits into a report.
pub(crate) struct Aggregator {
    period: Period,
    filter: Filter,
    gap: i64,
    goals: Vec<(String, Step)>,
    funnels: Vec<(String, Vec<Step>)>,
    steps: Vec<(i64, String)>,
    keys: HashMap<Dimension, HashMap<String, u32>>,
    counters: Vec<Counter>,
    visitors: HashMap<i64, Visitor>,
    day: i64,
    totals: Sums,
    speed: HashMap<String, Samples>,
}

#[derive(Default)]
struct Sums {
    events: u64,
    lasted: i64,
}

#[derive(Default)]
struct Samples {
    count: u64,
    lcp: Vec<i32>,
    inp: Vec<i32>,
    cls: Vec<i32>,
    fcp: Vec<i32>,
    ttfb: Vec<i32>,
}

impl Aggregator {
    pub(crate) fn new(
        period: Period,
        filter: Filter,
        session_minutes: u64,
        goals: Vec<(String, Step)>,
        funnels: Vec<(String, Vec<Step>)>,
    ) -> Self {
        Self {
            steps: period.steps(),
            period,
            filter,
            gap: i64::try_from(session_minutes.clamp(1, 240)).unwrap_or(30) * 60_000,
            goals,
            funnels,
            keys: HashMap::new(),
            counters: Vec::new(),
            visitors: HashMap::new(),
            day: i64::MIN,
            totals: Sums::default(),
            speed: HashMap::new(),
        }
    }

    /// Counts a portion of hits, which follow the ones counted before.
    pub(crate) fn add(&mut self, mut hits: Vec<Hit>) {
        // Hits are written in portions by each process, so neighbours can be slightly out of order.
        hits.sort_by_key(|hit| hit.at);

        for hit in hits {
            // A visitor's number is only good for a day, so yesterday's visitors are done.
            let day = hit.at.div_euclid(DAY);
            if day != self.day {
                self.close_everyone();
                self.day = day;
            }
            self.count(hit);
        }
    }

    fn count(&mut self, hit: Hit) {
        if hit.kind == PAGE_VIEW && hit.status == 404 {
            if self
                .filter
                .path
                .as_deref()
                .is_none_or(|pattern| crate::pattern::matches(pattern, &hit.path))
            {
                let key = self.key(Dimension::NotFound, &hit.path);
                self.counters[key as usize].count += 1;
            }
            return;
        }
        if hit.kind == SPEED {
            self.count_speed(&hit);
        }
        // An event the application recorded outside a request has no visitor.
        if hit.visitor == 0 {
            if hit.kind == EVENT && self.filter == Filter::default() {
                self.totals.events += 1;
                let key = self.key(Dimension::Event, hit.name.as_deref().unwrap_or_default());
                self.counters[key as usize].count += 1;
            }
            return;
        }

        let mut visitor = self.visitors.remove(&hit.visitor).unwrap_or_default();
        visitor.country = visitor.country.or(hit.country);
        visitor.language = visitor.language.or(hit.language);
        visitor.browser = visitor.browser.or(hit.browser);
        visitor.os = visitor.os.or(hit.os);
        visitor.device = visitor.device.or(hit.device);
        visitor.screen = visitor.screen.or(hit.screen);

        let source = Source {
            referrer: hit.referrer,
            source: hit.source,
            medium: hit.medium,
            campaign: hit.campaign,
        };
        let starts_anew = visitor.visit.as_ref().is_none_or(|visit| {
            (hit.at - visit.last).abs() > self.gap
                || (hit.kind == PAGE_VIEW && source.is_known() && source != visit.source)
        });
        if starts_anew {
            self.close(&mut visitor);
            visitor.visit = Some(Visit {
                started: hit.at,
                last: hit.at,
                source,
                views: Vec::new(),
                events: Vec::new(),
            });
        }

        if let Some(visit) = &mut visitor.visit {
            visit.last = visit.last.max(hit.at);
            match hit.kind {
                // Reloading a page isn't viewing another one.
                PAGE_VIEW if visit.views.last().is_none_or(|(path, _)| *path != hit.path) => {
                    visit.views.push((hit.path, hit.at));
                }
                EVENT => visit
                    .events
                    .push((hit.name.unwrap_or_default(), hit.at, hit.interactive)),
                _ => {}
            }
        }

        self.visitors.insert(hit.visitor, visitor);
    }

    fn count_speed(&mut self, hit: &Hit) {
        let same = |wanted: &Option<String>, value: &Option<String>| {
            wanted.as_deref().is_none_or(|wanted| {
                value
                    .as_deref()
                    .is_some_and(|value| value.eq_ignore_ascii_case(wanted))
            })
        };
        let filter = &self.filter;
        let admitted = filter
            .path
            .as_deref()
            .is_none_or(|pattern| crate::pattern::matches(pattern, &hit.path))
            && same(&filter.country, &hit.country)
            && same(&filter.device, &hit.device)
            && same(&filter.browser, &hit.browser)
            && same(&filter.os, &hit.os)
            && same(&filter.language, &hit.language);
        if !admitted {
            return;
        }

        let samples = self.speed.entry(hit.path.clone()).or_default();
        samples.count += 1;
        samples.lcp.extend(hit.lcp);
        samples.inp.extend(hit.inp);
        samples.cls.extend(hit.cls);
        samples.fcp.extend(hit.fcp);
        samples.ttfb.extend(hit.ttfb);
    }

    fn close_everyone(&mut self) {
        let visitors = std::mem::take(&mut self.visitors);
        for (_, mut visitor) in visitors {
            self.close(&mut visitor);
        }
    }

    /// Counts a visitor's finished visit, when the filter lets it in.
    fn close(&mut self, visitor: &mut Visitor) {
        let Some(visit) = visitor.visit.take() else {
            return;
        };
        if visit.views.len() > MOST_VIEWS_A_VISIT
            || (visit.views.is_empty() && visit.events.is_empty())
        {
            return;
        }

        let source = visit.source.name();
        let channel = visit.source.channel();
        let same = |wanted: &Option<String>, value: Option<&str>| {
            wanted
                .as_deref()
                .is_none_or(|wanted| value.is_some_and(|value| value.eq_ignore_ascii_case(wanted)))
        };
        let filter = self.filter.clone();
        let admitted = same(&filter.source, Some(&source))
            && same(&filter.channel, Some(channel))
            && same(&filter.medium, visit.source.medium.as_deref())
            && same(&filter.campaign, visit.source.campaign.as_deref())
            && same(&filter.country, visitor.country.as_deref())
            && same(&filter.device, visitor.device.as_deref())
            && same(&filter.browser, visitor.browser.as_deref())
            && same(&filter.os, visitor.os.as_deref())
            && same(&filter.language, visitor.language.as_deref());
        let fits = |path: &str| {
            filter
                .path
                .as_deref()
                .is_none_or(|pattern| crate::pattern::matches(pattern, path))
        };
        if !admitted || (filter.path.is_some() && !visit.views.iter().any(|(path, _)| fits(path))) {
            return;
        }

        let views = visit.views.iter().filter(|(path, _)| fits(path)).count() as u64;
        let has_views = !visit.views.is_empty();
        let bounced =
            visit.views.len() == 1 && !visit.events.iter().any(|(_, _, interactive)| *interactive);
        let seen = &mut visitor.seen;

        // The totals, the chart's step, and every way a visit is told apart.
        let step = self.step_of(visit.started);
        let mut told_by = vec![
            (Dimension::Total, String::new()),
            (Dimension::Source, source),
            (Dimension::Channel, channel.to_owned()),
        ];
        told_by.extend(step.map(|step| (Dimension::Step, step)));
        let named = [
            (Dimension::Medium, visit.source.medium.clone()),
            (Dimension::Campaign, visit.source.campaign.clone()),
            (Dimension::Country, visitor.country.clone()),
            (Dimension::Language, visitor.language.clone()),
            (Dimension::Browser, visitor.browser.clone()),
            (Dimension::System, visitor.os.clone()),
            (Dimension::Device, visitor.device.clone()),
            (
                Dimension::Screen,
                visitor
                    .screen
                    .map(|width| crate::agent::screen_class(i64::from(width)).to_owned()),
            ),
        ];
        told_by.extend(
            named
                .into_iter()
                .filter_map(|(dimension, name)| Some((dimension, name?))),
        );

        if has_views {
            for (dimension, name) in &told_by {
                let key = self.key(*dimension, name);
                let counter = &mut self.counters[key as usize];
                counter.visits += 1;
                counter.pageviews += views;
                counter.bounces += u64::from(bounced);
                counter.visitors += u64::from(seen.insert(key));
            }
            self.totals.lasted += visit.last - visit.started;
        }

        for (position, (path, at)) in visit.views.iter().enumerate() {
            if !fits(path) {
                continue;
            }
            let key = self.key(Dimension::Page, path);
            let counter = &mut self.counters[key as usize];
            counter.pageviews += 1;
            counter.entries += u64::from(position == 0);
            counter.exits += u64::from(position + 1 == visit.views.len());
            counter.visitors += u64::from(seen.insert(key));
            if let Some((_, next)) = visit.views.get(position + 1) {
                counter.looked += (next - at).clamp(0, LONGEST_ON_A_PAGE);
                counter.looks += 1;
            }
        }

        for (name, _, _) in &visit.events {
            self.totals.events += 1;
            let key = self.key(Dimension::Event, name);
            let counter = &mut self.counters[key as usize];
            counter.count += 1;
            counter.visitors += u64::from(seen.insert(key));
        }

        let goals = std::mem::take(&mut self.goals);
        for (name, step) in &goals {
            let reached = visit.views.iter().any(|(path, _)| step.is_page(path))
                || visit
                    .events
                    .iter()
                    .any(|(event, _, _)| step.is_event(event));
            if reached {
                let key = self.key(Dimension::Goal, name);
                self.counters[key as usize].visitors += u64::from(seen.insert(key));
            }
        }
        self.goals = goals;

        let funnels = std::mem::take(&mut self.funnels);
        for (index, (_, steps)) in funnels.iter().enumerate() {
            for step in 0..steps_taken(steps, &visit) {
                let key = self.key(Dimension::Funnel, &format!("{index}:{step}"));
                self.counters[key as usize].visitors += u64::from(seen.insert(key));
            }
        }
        self.funnels = funnels;
    }

    fn key(&mut self, dimension: Dimension, name: &str) -> u32 {
        let names = self.keys.entry(dimension).or_default();
        if let Some(key) = names.get(name) {
            return *key;
        }

        let key = u32::try_from(self.counters.len()).unwrap_or(u32::MAX);
        names.insert(name.to_owned(), key);
        self.counters.push(Counter::default());
        key
    }

    /// The label of the chart's step a moment belongs to.
    fn step_of(&self, moment: i64) -> Option<String> {
        let after = self.steps.partition_point(|(start, _)| *start <= moment);

        after
            .checked_sub(1)
            .map(|index| self.steps[index].1.clone())
    }

    fn of(&self, dimension: Dimension) -> Vec<(&str, Counter)> {
        self.keys
            .get(&dimension)
            .into_iter()
            .flatten()
            .map(|(name, key)| (name.as_str(), self.counters[*key as usize]))
            .collect()
    }

    fn rows(&self, dimension: Dimension, limit: usize) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .of(dimension)
            .into_iter()
            .filter(|(_, counter)| counter.visits > 0)
            .map(|(name, counter)| Row {
                name: name.to_owned(),
                visitors: counter.visitors,
                visits: counter.visits,
                pageviews: counter.pageviews,
                bounce_rate: percent(counter.bounces, counter.visits),
            })
            .collect();
        rows.sort_by(|a, b| {
            b.visitors
                .cmp(&a.visitors)
                .then_with(|| a.name.cmp(&b.name))
        });
        rows.truncate(limit);
        rows
    }

    pub(crate) fn totals(&mut self) -> Totals {
        self.close_everyone();
        let total = self
            .of(Dimension::Total)
            .first()
            .map(|(_, counter)| *counter)
            .unwrap_or_default();

        Totals {
            visitors: total.visitors,
            visits: total.visits,
            pageviews: total.pageviews,
            events: self.totals.events,
            bounce_rate: percent(total.bounces, total.visits),
            visit_seconds: ratio(self.totals.lasted as f64 / 1000.0, total.visits),
            views_per_visit: ratio(total.pageviews as f64, total.visits),
        }
    }

    /// The report of everything counted. `limit` is how many rows each list has at most.
    pub(crate) fn finish(mut self, limit: usize) -> Stats {
        let totals = self.totals();
        let (from, to) = self.period.days();

        let points: HashMap<&str, Counter> = self.of(Dimension::Step).into_iter().collect();
        let series = self
            .steps
            .iter()
            .map(|(_, label)| {
                let counter = points.get(label.as_str()).copied().unwrap_or_default();
                Point {
                    at: label.clone(),
                    visitors: counter.visitors,
                    visits: counter.visits,
                    pageviews: counter.pageviews,
                }
            })
            .collect();

        let mut pages: Vec<Page> = self
            .of(Dimension::Page)
            .into_iter()
            .map(|(path, counter)| Page {
                path: path.to_owned(),
                visitors: counter.visitors,
                pageviews: counter.pageviews,
                entries: counter.entries,
                exits: counter.exits,
                seconds: (counter.looks > 0)
                    .then(|| ratio(counter.looked as f64 / 1000.0, counter.looks)),
            })
            .collect();
        pages.sort_by(|a, b| {
            b.visitors
                .cmp(&a.visitors)
                .then_with(|| a.path.cmp(&b.path))
        });
        pages.truncate(limit);

        let mut events: Vec<Reached> = self
            .of(Dimension::Event)
            .into_iter()
            .map(|(name, counter)| Reached {
                name: name.to_owned(),
                count: counter.count,
                visitors: counter.visitors,
                conversion_rate: percent(counter.visitors, totals.visitors),
            })
            .collect();
        events.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        events.truncate(limit);

        let reached: HashMap<&str, Counter> = self.of(Dimension::Goal).into_iter().collect();
        let goals = self
            .goals
            .iter()
            .map(|(name, _)| {
                let visitors = reached
                    .get(name.as_str())
                    .map_or(0, |counter| counter.visitors);
                Reached {
                    name: name.clone(),
                    count: visitors,
                    visitors,
                    conversion_rate: percent(visitors, totals.visitors),
                }
            })
            .collect();

        let taken: HashMap<&str, Counter> = self.of(Dimension::Funnel).into_iter().collect();
        let funnels = self
            .funnels
            .iter()
            .enumerate()
            .map(|(index, (name, steps))| {
                let visitors: Vec<u64> = (0..steps.len())
                    .map(|step| {
                        taken
                            .get(format!("{index}:{step}").as_str())
                            .map_or(0, |counter| counter.visitors)
                    })
                    .collect();

                Funnel {
                    name: name.clone(),
                    steps: steps
                        .iter()
                        .enumerate()
                        .map(|(step, definition)| FunnelStep {
                            step: definition.label(),
                            visitors: visitors[step],
                            rate: match step {
                                0 => 100.0,
                                step => percent(visitors[step], visitors[step - 1]),
                            },
                            overall_rate: percent(visitors[step], visitors[0]),
                        })
                        .collect(),
                }
            })
            .collect();

        let mut not_found: Vec<Count> = self
            .of(Dimension::NotFound)
            .into_iter()
            .map(|(name, counter)| Count {
                name: name.to_owned(),
                count: counter.count,
            })
            .collect();
        not_found.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        not_found.truncate(limit);

        Stats {
            period: Span {
                name: self.period.name.clone(),
                from,
                to,
                bucket: self.period.bucket,
            },
            filter: self.filter.clone(),
            totals,
            previous: None,
            series,
            pages,
            sources: self.rows(Dimension::Source, limit),
            channels: self.rows(Dimension::Channel, limit),
            mediums: self.rows(Dimension::Medium, limit),
            campaigns: self.rows(Dimension::Campaign, limit),
            countries: self.rows(Dimension::Country, limit),
            languages: self.rows(Dimension::Language, limit),
            browsers: self.rows(Dimension::Browser, limit),
            systems: self.rows(Dimension::System, limit),
            devices: self.rows(Dimension::Device, limit),
            screens: self.rows(Dimension::Screen, limit),
            events,
            goals,
            funnels,
            not_found,
            speed: speed_of(std::mem::take(&mut self.speed), limit),
        }
    }
}

/// How many of a funnel's steps a visit took, in order.
fn steps_taken(steps: &[Step], visit: &Visit) -> usize {
    let mut happened: Vec<(i64, bool, &str)> = visit
        .views
        .iter()
        .map(|(path, at)| (*at, true, path.as_str()))
        .chain(
            visit
                .events
                .iter()
                .map(|(name, at, _)| (*at, false, name.as_str())),
        )
        .collect();
    happened.sort_by_key(|(at, ..)| *at);

    let mut taken = 0;
    for (_, is_view, name) in happened {
        let Some(step) = steps.get(taken) else {
            break;
        };
        if (is_view && step.is_page(name)) || (!is_view && step.is_event(name)) {
            taken += 1;
        }
    }
    taken
}

fn speed_of(by_page: HashMap<String, Samples>, limit: usize) -> Option<Speed> {
    let mut all = Samples::default();
    let mut pages: Vec<PageSpeed> = by_page
        .into_iter()
        .map(|(path, mut samples)| {
            all.count += samples.count;
            all.lcp.extend(&samples.lcp);
            all.inp.extend(&samples.inp);
            all.cls.extend(&samples.cls);
            all.fcp.extend(&samples.fcp);
            all.ttfb.extend(&samples.ttfb);

            let (lcp_ms, inp_ms) = (p75(&mut samples.lcp), p75(&mut samples.inp));
            let cls = p75(&mut samples.cls).map(|shift| shift / 1000.0);
            PageSpeed {
                path,
                samples: samples.count,
                lcp_ms,
                inp_ms,
                cls,
                rating: rating_of(lcp_ms, inp_ms, cls),
            }
        })
        .collect();
    if all.count == 0 {
        return None;
    }
    pages.sort_by(|a, b| b.samples.cmp(&a.samples).then_with(|| a.path.cmp(&b.path)));
    pages.truncate(limit);

    let (lcp_ms, inp_ms) = (p75(&mut all.lcp), p75(&mut all.inp));
    let cls = p75(&mut all.cls).map(|shift| shift / 1000.0);

    Some(Speed {
        samples: all.count,
        lcp_ms,
        inp_ms,
        cls,
        fcp_ms: p75(&mut all.fcp),
        ttfb_ms: p75(&mut all.ttfb),
        rating: rating_of(lcp_ms, inp_ms, cls),
        pages,
    })
}

/// The value three quarters of the samples are at or below.
fn p75(samples: &mut [i32]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    samples.sort_unstable();
    let position = (samples.len() * 3).div_ceil(4).clamp(1, samples.len());

    Some(f64::from(samples[position - 1]))
}

/// The worst of the three vitals, by the thresholds they are judged with.
fn rating_of(lcp_ms: Option<f64>, inp_ms: Option<f64>, cls: Option<f64>) -> Option<&'static str> {
    let rated = |value: Option<f64>, good: f64, poor: f64| {
        value.map(|value| {
            if value <= good {
                0
            } else if value <= poor {
                1
            } else {
                2
            }
        })
    };

    [
        rated(lcp_ms, 2500.0, 4000.0),
        rated(inp_ms, 200.0, 500.0),
        rated(cls, 0.1, 0.25),
    ]
    .into_iter()
    .flatten()
    .max()
    .map(|worst| ["good", "needs improvement", "poor"][worst])
}

/// A share in percent, with one decimal.
fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        (part as f64 / whole as f64 * 1000.0).round() / 10.0
    }
}

fn ratio(sum: f64, count: u64) -> f64 {
    if count == 0 {
        0.0
    } else {
        (sum / count as f64 * 10.0).round() / 10.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-03-15 00:00 UTC.
    const MIDNIGHT: i64 = 1_773_532_800_000;
    const MINUTE: i64 = 60_000;

    fn view(visitor: i64, minute: i64, path: &str) -> Hit {
        Hit {
            at: MIDNIGHT + minute * MINUTE,
            visitor,
            kind: PAGE_VIEW,
            path: path.to_owned(),
            interactive: true,
            status: 200,
            browser: Some("Chrome".to_owned()),
            device: Some("Desktop".to_owned()),
            country: Some("CH".to_owned()),
            ..Hit::default()
        }
    }

    fn event(visitor: i64, minute: i64, name: &str) -> Hit {
        Hit {
            kind: EVENT,
            name: Some(name.to_owned()),
            ..view(visitor, minute, "/checkout")
        }
    }

    fn from(mut hit: Hit, referrer: &str) -> Hit {
        hit.referrer = Some(referrer.to_owned());
        hit
    }

    fn report(hits: Vec<Hit>, filter: Filter) -> Stats {
        let period = Period::parse("2026-03-15..2026-03-16", "UTC", MIDNIGHT).unwrap();
        let goals = vec![
            ("Ordered".to_owned(), Step::event("order.placed")),
            ("Saw pricing".to_owned(), Step::path("/pricing")),
        ];
        let funnels = vec![(
            "Checkout".to_owned(),
            vec![
                Step::path("/cart"),
                Step::path("/checkout"),
                Step::event("order.placed"),
            ],
        )];
        let mut aggregator = Aggregator::new(period, filter, 30, goals, funnels);
        aggregator.add(hits);
        aggregator.finish(10)
    }

    fn visits() -> Vec<Hit> {
        vec![
            // Visitor 1 comes from Google, looks around, and orders.
            from(view(1, 0, "/"), "google.com"),
            view(1, 1, "/pricing"),
            view(1, 3, "/cart"),
            view(1, 4, "/checkout"),
            event(1, 5, "order.placed"),
            // Visitor 2 looks at one page and leaves.
            view(2, 10, "/pricing"),
            // Visitor 3 comes twice, with an hour in between, and reloads once.
            from(view(3, 20, "/"), "news.ycombinator.com"),
            view(3, 21, "/cart"),
            view(3, 90, "/"),
            view(3, 90, "/"),
        ]
    }

    #[test]
    fn visits_are_told_apart_and_counted() {
        let stats = report(visits(), Filter::default());

        assert_eq!(stats.totals.visitors, 3);
        assert_eq!(stats.totals.visits, 4);
        assert_eq!(stats.totals.pageviews, 8);
        assert_eq!(stats.totals.events, 1);
        // Visitor 2, and visitor 3's second visit.
        assert_eq!(stats.totals.bounce_rate, 50.0);
        assert_eq!(stats.totals.views_per_visit, 2.0);
        // 5 minutes, 0, 1 minute, and 0: 90 seconds a visit.
        assert_eq!(stats.totals.visit_seconds, 90.0);
    }

    #[test]
    fn pages_know_their_entries_exits_and_time() {
        let stats = report(visits(), Filter::default());
        let page = |path: &str| stats.pages.iter().find(|page| page.path == path).unwrap();

        assert_eq!((page("/").visitors, page("/").pageviews), (2, 3));
        assert_eq!((page("/").entries, page("/").exits), (3, 1));
        assert_eq!(page("/").seconds, Some(60.0));
        assert_eq!(
            (page("/pricing").visitors, page("/pricing").entries),
            (2, 1)
        );
        // Visitor 1 spent two minutes on it; visitor 2 left from it, which tells nothing.
        assert_eq!(page("/pricing").seconds, Some(120.0));
        assert_eq!(page("/checkout").exits, 1);
        assert_eq!(page("/checkout").seconds, None);
    }

    #[test]
    fn sources_channels_and_the_chart_are_counted() {
        let stats = report(visits(), Filter::default());
        let names: Vec<(&str, u64)> = stats
            .sources
            .iter()
            .map(|row| (row.name.as_str(), row.visitors))
            .collect();
        let channels: Vec<&str> = stats.channels.iter().map(|row| row.name.as_str()).collect();

        // Visitor 3's second visit came from nowhere, so that visitor counts for two sources.
        assert_eq!(names, [("Direct", 2), ("Google", 1), ("Hacker News", 1)]);
        assert_eq!(channels, ["Direct", "Search", "Social"]);
        assert_eq!(stats.countries[0].name, "CH");
        assert_eq!(stats.countries[0].visitors, 3);
        assert_eq!(stats.series.len(), 48);
        assert_eq!(stats.series[0].at, "2026-03-15 00:00");
        assert_eq!((stats.series[0].visitors, stats.series[0].visits), (3, 3));
        assert_eq!((stats.series[1].visitors, stats.series[1].visits), (1, 1));
    }

    #[test]
    fn events_goals_and_funnels_are_counted() {
        let stats = report(visits(), Filter::default());

        assert_eq!(stats.events[0].name, "order.placed");
        assert_eq!((stats.events[0].count, stats.events[0].visitors), (1, 1));
        assert_eq!(stats.goals[0].visitors, 1);
        assert_eq!(stats.goals[0].conversion_rate, 33.3);
        assert_eq!(stats.goals[1].visitors, 2);

        let steps: Vec<(u64, f64)> = stats.funnels[0]
            .steps
            .iter()
            .map(|step| (step.visitors, step.rate))
            .collect();
        assert_eq!(steps, [(2, 100.0), (1, 50.0), (1, 100.0)]);
        assert_eq!(stats.funnels[0].steps[2].overall_rate, 50.0);
        assert_eq!(stats.funnels[0].steps[2].step, "Event: order.placed");
    }

    #[test]
    fn a_filter_narrows_the_report_down() {
        let search = report(
            visits(),
            Filter {
                channel: Some("search".to_owned()),
                ..Filter::default()
            },
        );
        let pricing = report(
            visits(),
            Filter {
                path: Some("/pricing".to_owned()),
                ..Filter::default()
            },
        );

        assert_eq!((search.totals.visitors, search.totals.pageviews), (1, 4));
        assert_eq!(search.sources.len(), 1);
        assert_eq!((pricing.totals.visitors, pricing.totals.visits), (2, 2));
        assert_eq!(pricing.totals.pageviews, 2);
        assert_eq!(pricing.pages.len(), 1);
    }

    #[test]
    fn a_new_day_a_new_campaign_and_too_many_views_start_or_end_visits() {
        let mut hits = vec![
            view(1, 0, "/"),
            Hit {
                source: Some("newsletter".to_owned()),
                ..view(1, 2, "/offer")
            },
            // The same number the next day is another visitor.
            view(1, 24 * 60 + 1, "/"),
        ];
        hits.extend((0..400).map(|page| view(9, 100, &format!("/page-{page}"))));

        let stats = report(hits, Filter::default());

        assert_eq!(stats.totals.visits, 3);
        assert_eq!(stats.totals.visitors, 2);
        assert_eq!(stats.totals.pageviews, 3);
        assert!(stats.sources.iter().any(|row| row.name == "newsletter"));
    }

    #[test]
    fn missing_pages_and_events_without_a_visitor_are_counted_apart() {
        let stats = report(
            vec![
                Hit {
                    status: 404,
                    ..view(1, 0, "/old-page")
                },
                Hit {
                    status: 404,
                    ..view(2, 1, "/old-page")
                },
                Hit {
                    visitor: 0,
                    ..event(0, 2, "invoice.paid")
                },
            ],
            Filter::default(),
        );

        assert_eq!(stats.totals.visitors, 0);
        assert_eq!(stats.totals.pageviews, 0);
        assert_eq!(stats.not_found[0].name, "/old-page");
        assert_eq!(stats.not_found[0].count, 2);
        assert_eq!(stats.totals.events, 1);
        assert_eq!((stats.events[0].count, stats.events[0].visitors), (1, 0));
    }

    #[test]
    fn speed_is_the_75th_percentile_and_rated() {
        let load = |lcp: i32, cls: i32, path: &str| Hit {
            kind: SPEED,
            lcp: Some(lcp),
            cls: Some(cls),
            screen: Some(390),
            ..view(1, 0, path)
        };
        let stats = report(
            vec![
                view(1, 0, "/"),
                load(1000, 10, "/"),
                load(2000, 20, "/"),
                load(3000, 30, "/"),
                load(5000, 400, "/slow"),
            ],
            Filter::default(),
        );
        let speed = stats.speed.unwrap();

        assert_eq!(speed.samples, 4);
        assert_eq!(speed.lcp_ms, Some(3000.0));
        assert_eq!(speed.cls, Some(0.03));
        assert_eq!(speed.inp_ms, None);
        assert_eq!(speed.rating, Some("needs improvement"));
        assert_eq!(speed.pages[0].path, "/");
        assert_eq!(speed.pages[1].rating, Some("poor"));
        assert_eq!(stats.screens[0].name, "Phone");
    }

    #[test]
    fn nothing_counted_is_a_report_of_zeros() {
        let stats = report(Vec::new(), Filter::default());

        assert_eq!(stats.totals, Totals::default());
        assert!(stats.pages.is_empty());
        assert!(stats.speed.is_none());
        assert_eq!(stats.funnels[0].steps[0].visitors, 0);
    }
}
