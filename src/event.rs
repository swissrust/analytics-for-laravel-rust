//! Events: what a visitor did that a page view doesn't tell.

use serde_json::{Map, Value};

use crate::hit::{EVENT, Hit};
use crate::store::Recorder;

/// The limits of an event, so that a report stays a report.
const LONGEST_NAME: usize = 100;
const MOST_DETAILS: usize = 20;
const LONGEST_KEY: usize = 100;
const LONGEST_VALUE: usize = 500;

/// An event to record, such as an order or a sign-up.
///
/// ```no_run
/// # async fn example() {
/// analytics::event("order.placed")
///     .with("plan", "team")
///     .with("seats", 5)
///     .record()
///     .await;
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Event {
    name: String,
    details: Map<String, Value>,
    interactive: bool,
    duration: Option<i32>,
}

/// Starts an event by its name. Record it with [`Event::record`].
pub fn event(name: &str) -> Event {
    Event {
        name: name.to_owned(),
        details: Map::new(),
        interactive: true,
        duration: None,
    }
}

impl Event {
    /// A detail of the event. Never put in what identifies a person, such as an email address.
    #[must_use]
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.details.insert(key.to_owned(), value.into());
        self
    }

    /// Marks the event as something the visitor didn't do on purpose, such as an error that
    /// was shown. A visit with one page view and only such events still counts as a bounce.
    #[must_use]
    pub fn non_interactive(mut self) -> Self {
        self.interactive = false;
        self
    }

    /// How long what the event tells of took, in milliseconds.
    #[must_use]
    pub fn lasting(mut self, milliseconds: u64) -> Self {
        self.duration = Some(i32::try_from(milliseconds).unwrap_or(i32::MAX));
        self
    }

    /// Records the event for the visitor of the request that is being handled. Outside a
    /// request, such as in a job, the event is counted without a visitor.
    ///
    /// It never fails: an event that can't be recorded is logged and dropped.
    pub async fn record(self) {
        let recorder = match laravel::container::resolve::<Recorder>().await {
            Ok(recorder) => recorder,
            Err(_) => return,
        };
        let seen = crate::count::current();
        let start = match &seen {
            Some(seen) => (**seen).clone(),
            None => Hit {
                path: "/".to_owned(),
                ..Hit::default()
            },
        };

        if let Some(hit) = self.into_hit(start) {
            recorder.record(hit);
        }
    }

    /// The event as a hit of the visitor `start` describes. `None` when it has no usable name.
    pub(crate) fn into_hit(self, start: Hit) -> Option<Hit> {
        let name: String = self.name.trim().chars().take(LONGEST_NAME).collect();
        if name.is_empty() || name.chars().any(char::is_control) {
            return None;
        }

        let details: Map<String, Value> = self
            .details
            .into_iter()
            .filter(|(key, _)| !key.is_empty() && key.len() <= LONGEST_KEY)
            .take(MOST_DETAILS)
            .map(|(key, value)| {
                let text = match value {
                    Value::String(text) => text,
                    other => other.to_string(),
                };
                (
                    key,
                    Value::String(text.chars().take(LONGEST_VALUE).collect()),
                )
            })
            .collect();

        Some(Hit {
            at: crate::hit::now(),
            kind: EVENT,
            name: Some(name),
            meta: (!details.is_empty()).then(|| Value::Object(details).to_string()),
            interactive: self.interactive,
            duration: self.duration,
            status: 0,
            ..start
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_is_kept_within_its_limits() {
        let mut long = event(&"n".repeat(300))
            .with("note", "v".repeat(900))
            .with("seats", 5);
        for extra in 0..40 {
            long = long.with(&format!("key-{extra:02}"), true);
        }

        let hit = long.into_hit(Hit::default()).unwrap();
        let details: Map<String, Value> =
            serde_json::from_str(hit.meta.as_deref().unwrap()).unwrap();

        assert_eq!(hit.name.unwrap().len(), LONGEST_NAME);
        assert_eq!(details.len(), MOST_DETAILS);
        assert!(details.values().all(|value| {
            value
                .as_str()
                .is_some_and(|text| text.len() <= LONGEST_VALUE)
        }));
        assert!(event("  ").into_hit(Hit::default()).is_none());
        assert!(event("bad\nname").into_hit(Hit::default()).is_none());
    }
}
