//! LOCAL FORK: what a terminal has done since its tab was last in front, for the marker the
//! vertical tabs panel puts on a tab that is not the active one.
//!
//! Each terminal view owns a [`TabActivity`]. The view records output and requests for
//! attention as they happen, which costs it a clock read and two stores; the workspace reads
//! the result about once a second and clears it for the tab the user is looking at.

use std::cell::Cell;
use std::time::Duration;

use instant::Instant;

/// How long after its last output a terminal still counts as working.
const WORKING_WINDOW: Duration = Duration::from_secs(3);

/// What a tab that is not in front has to say for itself. Ordered by how much it matters:
/// a tab with several terminals shows the greatest of theirs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum TabMarker {
    /// Nothing has happened since the tab was last looked at.
    #[default]
    None,
    /// A command produced output since the tab was last looked at and has gone quiet: it
    /// finished, or it is waiting.
    Unseen,
    /// A command is producing output now.
    Working,
    /// A program rang the bell or sent a notification.
    NeedsYou,
}

impl TabMarker {
    /// Whether the tab is waiting on the user, which keeps it out of the Idle group.
    pub fn wants_the_user(self) -> bool {
        match self {
            TabMarker::None | TabMarker::Working => false,
            TabMarker::Unseen | TabMarker::NeedsYou => true,
        }
    }

    fn from_parts(
        since_last_output: Option<Duration>,
        has_unseen_output: bool,
        wants_attention: bool,
    ) -> Self {
        if wants_attention {
            TabMarker::NeedsYou
        } else if !has_unseen_output {
            TabMarker::None
        } else if since_last_output.is_some_and(|elapsed| elapsed < WORKING_WINDOW) {
            TabMarker::Working
        } else {
            TabMarker::Unseen
        }
    }
}

#[derive(Default)]
pub struct TabActivity {
    last_output_at: Cell<Option<Instant>>,
    has_unseen_output: Cell<bool>,
    wants_attention: Cell<bool>,
}

impl TabActivity {
    /// A running command produced output.
    pub fn record_output(&self) {
        self.last_output_at.set(Some(Instant::now()));
        self.has_unseen_output.set(true);
    }

    /// A program rang the bell or sent a notification.
    pub fn record_attention_request(&self) {
        self.wants_attention.set(true);
    }

    /// The user is looking at this terminal's tab.
    pub fn mark_seen(&self) {
        self.has_unseen_output.set(false);
        self.wants_attention.set(false);
    }

    pub fn marker(&self, now: Instant) -> TabMarker {
        TabMarker::from_parts(
            self.last_output_at
                .get()
                .map(|at| now.saturating_duration_since(at)),
            self.has_unseen_output.get(),
            self.wants_attention.get(),
        )
    }
}

#[cfg(test)]
#[path = "tab_activity_tests.rs"]
mod tests;
