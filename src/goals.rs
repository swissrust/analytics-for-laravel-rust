//! What counts as success: goals a visitor reaches, and funnels that lead there.

use std::sync::RwLock;

/// Something a visitor does: views a page, or triggers an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A page whose path fits a pattern, such as `/pricing` or `/docs/**`.
    Path(String),
    /// An event by its name, such as `order.placed`.
    Event(String),
}

impl Step {
    /// A page whose path fits the pattern: `*` stands for one segment, `**` for any number.
    pub fn path(pattern: &str) -> Self {
        Self::Path(pattern.to_owned())
    }

    /// An event by its name.
    pub fn event(name: &str) -> Self {
        Self::Event(name.to_owned())
    }

    pub(crate) fn label(&self) -> String {
        match self {
            Self::Path(pattern) => pattern.clone(),
            Self::Event(name) => format!("Event: {name}"),
        }
    }

    pub(crate) fn is_page(&self, path: &str) -> bool {
        matches!(self, Self::Path(pattern) if crate::pattern::matches(pattern, path))
    }

    pub(crate) fn is_event(&self, name: &str) -> bool {
        matches!(self, Self::Event(event) if event == name)
    }
}

/// The most steps a funnel has.
const MOST_STEPS: usize = 8;

static GOALS: RwLock<Vec<(String, Step)>> = RwLock::new(Vec::new());
static FUNNELS: RwLock<Vec<(String, Vec<Step>)>> = RwLock::new(Vec::new());

/// Names a goal: reports then tell how many visitors reached it, and the share of all.
///
/// Register goals where the application registers its services:
///
/// ```
/// use analytics::Step;
///
/// analytics::goal("Signed up", Step::path("/welcome"));
/// analytics::goal("Ordered", Step::event("order.placed"));
/// ```
///
/// Goals are read when a report is made, so a new goal also counts what happened before.
pub fn goal(name: &str, step: Step) {
    let mut goals = GOALS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    goals.retain(|(known, _)| known != name);
    goals.push((name.to_owned(), step));
}

/// Names a funnel: steps a visitor takes in this order within one visit, with other pages in
/// between or not. Reports tell how many visitors got to each step. A funnel has 8 steps at most.
///
/// ```
/// use analytics::Step;
///
/// analytics::funnel(
///     "Checkout",
///     [Step::path("/cart"), Step::path("/checkout"), Step::event("order.placed")],
/// );
/// ```
pub fn funnel(name: &str, steps: impl IntoIterator<Item = Step>) {
    let steps: Vec<Step> = steps.into_iter().take(MOST_STEPS).collect();
    let mut funnels = FUNNELS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    funnels.retain(|(known, _)| known != name);
    funnels.push((name.to_owned(), steps));
}

pub(crate) fn goals() -> Vec<(String, Step)> {
    GOALS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub(crate) fn funnels() -> Vec<(String, Vec<Step>)> {
    FUNNELS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}
