//! One thing a visitor did, as it is stored.

use laravel::db;

/// A page view.
pub(crate) const PAGE_VIEW: i16 = 0;
/// Something a visitor did that the application or the page named.
pub(crate) const EVENT: i16 = 1;
/// How fast a page was for its visitor.
pub(crate) const SPEED: i16 = 2;
/// A JavaScript error in a visitor's browser.
pub(crate) const ERROR: i16 = 3;

/// A row of `analytics_hits`. Nothing in it names a person: the visitor is a number that
/// changes every day, and neither the address nor the `User-Agent` is kept.
#[derive(Debug, Clone, Default, PartialEq, db::FromRow)]
pub(crate) struct Hit {
    /// The row's number. Zero until the hit is stored.
    pub(crate) id: i64,
    /// Milliseconds since 1970.
    pub(crate) at: i64,
    pub(crate) visitor: i64,
    pub(crate) kind: i16,
    pub(crate) path: String,
    pub(crate) name: Option<String>,
    pub(crate) meta: Option<String>,
    pub(crate) interactive: bool,
    pub(crate) status: i16,
    pub(crate) referrer: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) medium: Option<String>,
    pub(crate) campaign: Option<String>,
    pub(crate) country: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) browser: Option<String>,
    pub(crate) os: Option<String>,
    pub(crate) device: Option<String>,
    pub(crate) screen: Option<i32>,
    pub(crate) duration: Option<i32>,
    pub(crate) lcp: Option<i32>,
    pub(crate) inp: Option<i32>,
    /// The layout shift, times a thousand.
    pub(crate) cls: Option<i32>,
    pub(crate) fcp: Option<i32>,
    pub(crate) ttfb: Option<i32>,
}

/// The longest a path is kept. Longer ones are cut, which groups them.
const LONGEST_PATH: usize = 200;

/// A path as it is stored: without its query, which may hold what identifies a person.
pub(crate) fn stored_path(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    let path: String = path.chars().take(LONGEST_PATH).collect();

    if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    }
}

/// Now, in milliseconds since 1970.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

pub(crate) const DAY: i64 = 86_400_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_stored_without_its_query() {
        assert_eq!(stored_path("/reset?token=secret#top"), "/reset");
        assert_eq!(stored_path("/posts/"), "/posts");
        assert_eq!(stored_path("/"), "/");
        assert_eq!(stored_path(""), "/");
        assert_eq!(
            stored_path(&format!("/{}", "a".repeat(500))).len(),
            LONGEST_PATH
        );
    }
}
