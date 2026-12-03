//! Keeps what was counted: in memory for a few seconds, then in the application's database.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use laravel::db;
use sha2::{Digest, Sha256};

use crate::hit::{DAY, Hit};
use crate::stats::Stats;

/// How many hits wait in memory at most. Past that, new ones are dropped: analytics must
/// never be what takes an application down.
const MOST_WAITING: usize = 100_000;
/// How many rows one insert writes, which keeps it under every database's parameter limit.
const ROWS_AN_INSERT: usize = 400;
/// How many rows are read at a time.
const ROWS_A_READ: i64 = 20_000;

/// The application's analytics: what waits to be written, and the salts of the last days.
#[derive(Default)]
pub struct Recorder {
    waiting: Mutex<Vec<Hit>>,
    salts: Mutex<HashMap<i64, String>>,
    reports: Mutex<HashMap<String, (Instant, Stats)>>,
}

/// A report that took longer than this to make is kept for a while, so that a large site's
/// dashboard doesn't read a month of hits every time somebody looks at it.
const SLOW: Duration = Duration::from_millis(250);
const KEPT_FOR: Duration = Duration::from_secs(60);
const MOST_KEPT: usize = 64;

impl Recorder {
    /// A report that was made a moment ago for the same question, when making it was slow.
    pub(crate) fn kept(&self, question: &str) -> Option<Stats> {
        let reports = self
            .reports
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        reports
            .get(question)
            .filter(|(made, _)| made.elapsed() < KEPT_FOR)
            .map(|(_, stats)| stats.clone())
    }

    /// Keeps a report for the next ones who ask the same, when it `took` long to make.
    pub(crate) fn keep(&self, question: String, stats: &Stats, took: Duration) {
        if took < SLOW {
            return;
        }
        let mut reports = self
            .reports
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        reports.retain(|_, (made, _)| made.elapsed() < KEPT_FOR);
        if reports.len() < MOST_KEPT {
            reports.insert(question, (Instant::now(), stats.clone()));
        }
    }

    /// Takes a hit, to be written with the next flush.
    pub(crate) fn record(&self, hit: Hit) {
        let mut waiting = self
            .waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if waiting.len() < MOST_WAITING {
            waiting.push(hit);
        }
    }

    /// Writes what waits to the database. What can't be written is logged and let go.
    pub async fn flush(&self) -> laravel::Result<usize> {
        let hits = std::mem::take(
            &mut *self
                .waiting
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );

        for rows in hits.chunks(ROWS_AN_INSERT) {
            db::query!(
                "INSERT INTO analytics_hits (at, visitor, kind, path, name, meta, interactive, status, referrer, source, medium, campaign, country, language, browser, os, device, screen, duration, lcp, inp, cls, fcp, ttfb) VALUES {...rows(at, visitor, kind, path, name, meta, interactive, status, referrer, source, medium, campaign, country, language, browser, os, device, screen, duration, lcp, inp, cls, fcp, ttfb)}"
            )
            .insert()
            .await?;
        }

        Ok(hits.len())
    }

    /// Reads the hits of a time span, oldest first, and hands them to `each` in portions.
    pub(crate) async fn read(
        &self,
        from: i64,
        to: i64,
        mut each: impl FnMut(Vec<Hit>),
    ) -> laravel::Result<()> {
        let mut after = 0_i64;

        loop {
            let rows: Vec<Hit> = db::query!(
                "SELECT id, at, visitor, kind, path, name, meta, interactive, status, referrer, source, medium, campaign, country, language, browser, os, device, screen, duration, lcp, inp, cls, fcp, ttfb FROM analytics_hits WHERE at >= {from} AND at < {to} AND id > {after} ORDER BY id LIMIT {ROWS_A_READ}"
            )
            .select_as()
            .await?;
            let Some(last) = rows.last() else {
                return Ok(());
            };
            after = last.id;
            let is_last = (rows.len() as i64) < ROWS_A_READ;

            each(rows);
            if is_last {
                return Ok(());
            }
        }
    }

    /// How many visitors viewed a page since a moment.
    pub(crate) async fn visitors_since(&self, moment: i64) -> laravel::Result<i64> {
        Ok(db::query!(
            "SELECT COUNT(DISTINCT visitor) FROM analytics_hits WHERE at >= {moment} AND kind = 0"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
    }

    /// Forgets hits older than a number of days. Returns how many.
    pub async fn prune(&self, days: u64) -> laravel::Result<u64> {
        let before = crate::hit::now()
            - i64::try_from(days)
                .unwrap_or(i64::MAX / DAY)
                .saturating_mul(DAY);

        db::query!("DELETE FROM analytics_hits WHERE at < {before}")
            .delete()
            .await
    }

    /// The number a visitor goes by today. It is made from the address, the browser, and the
    /// site, with a random salt that is thrown away two days later: after that, nobody can tell
    /// which address a number stood for, not even with the database.
    pub(crate) async fn visitor(
        &self,
        moment: i64,
        address: &str,
        user_agent: &str,
        host: &str,
    ) -> laravel::Result<i64> {
        let salt = self.salt_of(moment.div_euclid(DAY)).await?;
        let mut hash = Sha256::new();
        for part in [salt.as_str(), address, user_agent, host] {
            hash.update(part.as_bytes());
            hash.update([0]);
        }
        let digest = hash.finalize();
        let number = i64::from_be_bytes(digest[..8].try_into().unwrap_or_default());

        // Zero stands for "no visitor", as for events the application itself records.
        Ok(if number == 0 { 1 } else { number })
    }

    async fn salt_of(&self, day: i64) -> laravel::Result<String> {
        if let Some(salt) = self.remembered(day) {
            return Ok(salt);
        }

        let day_number = i32::try_from(day).unwrap_or(i32::MAX);
        let stored = db::query!("SELECT salt FROM analytics_salts WHERE day = {day_number}")
            .scalar::<String>()
            .await?;
        let salt = match stored {
            Some(salt) => salt,
            None => {
                let fresh = laravel::str::random(48);
                // Another process may have made today's salt in the same moment; then its
                // salt is the one, so that both count a visitor as the same.
                let _ = db::query!(
                    "INSERT INTO analytics_salts (day, salt) VALUES ({day_number}, {fresh})"
                )
                .insert()
                .await;
                let outdated = day_number - 1;
                let _ = db::query!("DELETE FROM analytics_salts WHERE day < {outdated}")
                    .delete()
                    .await;

                db::query!("SELECT salt FROM analytics_salts WHERE day = {day_number}")
                    .scalar::<String>()
                    .await?
                    .unwrap_or(fresh)
            }
        };

        let mut salts = self
            .salts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        salts.retain(|known, _| *known >= day - 1);
        salts.insert(day, salt.clone());

        Ok(salt)
    }

    fn remembered(&self, day: i64) -> Option<String> {
        self.salts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&day)
            .cloned()
    }
}
