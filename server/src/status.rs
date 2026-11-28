//! What the server is busy with, for the editor's status bar.
//!
//! The loop is one thread, so while it loads projects, reads maps or
//! analyzes files, every request waits (a map's folder in the Explorer
//! too). Work that may take long says so: [`busy`] returns a guard that
//! holds its text until it's dropped, and the steps nest ("Loading the
//! workspace" › "Reading map X.w3x"). A thread of the server's
//! (`server::run_stdio`) looks at [`current`] a few times a second and
//! sends what it sees, but only work that has lasted a while: a quick step
//! never shows. Other users of the library (`wc3 mcp`) just don't look.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long work goes on before it's shown.
pub const SHOW_AFTER: Duration = Duration::from_millis(300);

/// The steps under way, the outermost first, and when the first began.
#[derive(Default)]
pub struct Steps {
    next: u64,
    steps: Vec<(u64, String)>,
    since: Option<Instant>,
}

impl Steps {
    pub fn push(&mut self, text: String, now: Instant) -> u64 {
        self.next += 1;
        if self.steps.is_empty() {
            self.since = Some(now);
        }
        self.steps.push((self.next, text));
        self.next
    }

    pub fn pop(&mut self, id: u64) {
        self.steps.retain(|(i, _)| *i != id);
        if self.steps.is_empty() {
            self.since = None;
        }
    }

    /// The steps to show at `now`: none while idle or before the work has
    /// gone on for [`SHOW_AFTER`].
    pub fn shown(&self, now: Instant) -> Vec<String> {
        match self.since {
            Some(since) if now.duration_since(since) >= SHOW_AFTER => self.steps.iter().map(|(_, s)| s.clone()).collect(),
            _ => Vec::new(),
        }
    }
}

static STEPS: Mutex<Steps> = Mutex::new(Steps { next: 0, steps: Vec::new(), since: None });

fn steps() -> std::sync::MutexGuard<'static, Steps> {
    STEPS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A step under way, until it's dropped.
#[must_use]
pub struct Busy(u64);

impl Drop for Busy {
    fn drop(&mut self) {
        steps().pop(self.0);
    }
}

/// Says the server is busy with `text` until the guard is dropped.
pub fn busy(text: impl Into<String>) -> Busy {
    Busy(steps().push(text.into(), Instant::now()))
}

/// The steps to show now, the outermost first; empty while idle.
pub fn current() -> Vec<String> {
    steps().shown(Instant::now())
}

/// A path's last part, for a step's text.
pub fn name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
#[path = "status.test.rs"]
mod tests;
