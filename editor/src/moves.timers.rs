//! Timers, for the Console view: the code's started, fired as the view's
//! time goes on. As 1.26a has them (wc3-run's `tests/maps/code-timers`):
//! those of one time in the order they're started, a timer's triggers
//! before its function; one let go after a pause fires at what was left,
//! then once more after its whole time and no more, periodic or not.

use super::*;

/// The least time a timer waits: one of 0, periodic, fires 10000 times a
/// second.
const LEAST: f64 = 0.0001;
/// As many as fire in all.
const FIRES: usize = 5000;

#[derive(Debug, Default)]
struct Timer {
    timeout: f64,
    periodic: bool,
    /// Its function, by its place.
    code: Option<usize>,
    /// Running: since when, till when.
    on: Option<(f64, f64)>,
    /// Not running: what was left.
    left: f64,
    /// Let go after a pause, and fired once since.
    resumed: bool,
    last: bool,
    started: usize,
    /// Triggers told of its end.
    triggers: Vec<(usize, usize)>,
    gone: bool,
    /// Not the code's: an event's.
    unnamed: bool,
    /// Where it's started, in the file shown.
    line: usize,
}

#[derive(Debug, Default)]
pub(super) struct Timers {
    all: Vec<Timer>,
    pub(super) clock: f64,
    starts: usize,
    fires: usize,
    pub(super) expired: Vec<usize>,
}

impl Timers {
    pub(super) fn gone(&self, t: usize) -> bool {
        self.all[t].gone
    }
}

impl Run<'_> {
    /// A timer's native; None: it's none.
    pub(super) fn timer(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let here = self.here(line);
        let of = |i: usize| if let Some(Some(Val::Timer(t))) = v.get(i) { Some(*t) } else { None };
        let trigger = || if let Some(Some(Val::Trigger(t))) = v.first() { Some(*t) } else { None };
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let now = self.timers.clock;
        let all = &mut self.timers.all;
        match name {
            "CreateTimer" => {
                all.push(Timer::default());
                return Some(Some(Val::Timer(all.len() - 1)));
            }
            // (A `TriggerRegisterTimerEvent`'s isn't told.)
            "GetExpiredTimer" => {
                let t = self.timers.expired.last().filter(|t| !self.timers.all[**t].unnamed);
                return Some(if self.events.playing { Some(t.map_or(Val::Null, |t| Val::Timer(*t))) } else { None });
            }
            "TriggerRegisterTimerEvent" | "TriggerRegisterTimerEventSingle" | "TriggerRegisterTimerEventPeriodic" => {
                let periodic = match v.get(2) {
                    Some(Some(Val::Bool(b))) => Some(*b),
                    Some(_) => None,
                    None => Some(name.ends_with("Periodic")),
                };
                let (Some(t), Some(timeout), Some(periodic)) = (trigger(), real(1), periodic) else {
                    self.note(line, "which trigger or when isn't known without the game: not run here");
                    return Some(None);
                };
                all.push(Timer { triggers: vec![(t, here)], unnamed: true, ..Timer::default() });
                let i = all.len() - 1;
                self.start(i, timeout, periodic, None, here);
                return Some(Some(Val::Event(0)));
            }
            "TriggerRegisterTimerExpireEvent" => {
                let (Some(t), Some(i)) = (trigger(), of(1)) else {
                    self.note(line, "which trigger or timer isn't known without the game");
                    return Some(None);
                };
                all[i].triggers.push((t, here));
                return Some(Some(Val::Event(0)));
            }
            "TimerStart" | "PauseTimer" | "ResumeTimer" | "DestroyTimer" | "TimerGetElapsed" | "TimerGetRemaining" | "TimerGetTimeout" => {}
            _ => return None,
        }
        let Some(i) = of(0) else {
            if !name.starts_with("TimerGet") && v.first() != Some(&Some(Val::Null)) {
                self.note(line, "which timer isn't known without the game");
            }
            return Some(None);
        };
        let t = &mut all[i];
        let left = t.on.map_or(t.left, |(_, due)| (due - now).max(0.0));
        Some(match name {
            "TimerStart" => {
                let code = match v.get(3) {
                    Some(Some(Val::Code(f))) => Some(*f),
                    Some(Some(Val::Null)) => None,
                    _ => {
                        self.note(line, "its function isn't known: not run here");
                        return Some(None);
                    }
                };
                match (real(1), v.get(2)) {
                    (Some(timeout), Some(Some(Val::Bool(periodic)))) => self.start(i, timeout, *periodic, code, here),
                    _ => self.note(line, "when it fires isn't known without the game: not run here"),
                }
                None
            }
            "PauseTimer" | "DestroyTimer" => {
                (t.left, t.on) = (left, None);
                if name == "DestroyTimer" {
                    t.triggers.clear();
                    t.gone = true;
                }
                None
            }
            "ResumeTimer" => {
                if t.on.is_none() && t.started > 0 {
                    t.on = Some((now, now + left));
                    (t.resumed, t.last) = (true, false);
                }
                None
            }
            "TimerGetElapsed" => Some(Val::Real(t.on.map_or(t.timeout - t.left, |(since, _)| now - since))),
            "TimerGetRemaining" => Some(Val::Real(left)),
            _ => Some(Val::Real(t.timeout)),
        })
    }

    fn start(&mut self, i: usize, timeout: f64, periodic: bool, code: Option<usize>, line: usize) {
        let now = self.timers.clock;
        self.timers.starts += 1;
        let started = self.timers.starts;
        let t = &mut self.timers.all[i];
        // (The game's reals.)
        let timeout = f64::from(timeout as f32).max(LEAST);
        *t = Timer { timeout, periodic, code, on: Some((now, now + timeout)), started, line, triggers: std::mem::take(&mut t.triggers), unnamed: t.unnamed, ..Timer::default() };
    }

    /// The one to fire next, when.
    fn next(&self) -> Option<(usize, f64)> {
        let due = |(i, t): (usize, &Timer)| Some((i, t.on?.1, t.started));
        self.timers.all.iter().enumerate().filter_map(due).min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2))).map(|n| (n.0, n.1))
    }

    /// What's started to fire at once, as the function's done: those of 0.
    pub(super) fn at_once(&mut self, line: usize) {
        while let Some(last) = self.timers.all.iter().filter(|t| !t.periodic && t.timeout <= LEAST).filter_map(|t| Some(t.on?.1)).max_by(f64::total_cmp) {
            if !self.until(last, line) {
                break;
            }
        }
    }

    /// The time goes on: the timers due till then fired; not all, if
    /// they're too many.
    pub(super) fn until(&mut self, to: f64, line: usize) -> bool {
        loop {
            self.ways_now();
            let wait = self.next_wait();
            let timer = self.next().filter(|t| wait.is_none_or(|w| t.1 <= w.1));
            let first = timer.or(wait);
            let done = self.next_done();
            // (What comes to a limit by itself: so too.)
            let look = self.next_look();
            if let Some(due) = self.next_limit().filter(|d| *d <= to + 1e-7 && first.iter().chain(&done).all(|f| *d < f.1 - 1e-7) && look.is_none_or(|l| *d <= l)) {
                self.go_to(due.max(self.timers.clock));
                self.come(line);
                continue;
            }
            // (What's made, after the timers.)
            if let Some(due) = self.next_work().filter(|d| *d <= to + 1e-7 && first.is_none_or(|f| *d < f.1 - 1e-7) && done.is_none_or(|f| *d <= f.1) && look.is_none_or(|l| *d <= l)) {
                self.go_to(due.max(self.timers.clock));
                self.works(line);
                self.limits(false, line);
                self.turns(line);
                continue;
            }
            // (A blow to come.)
            if let Some(due) = self.next_blow().into_iter().chain(self.next_attack()).chain(self.next_cast()).chain(self.next_auto()).min_by(f64::total_cmp).filter(|d| *d <= to + 1e-7 && first.iter().chain(&done).all(|f| *d <= f.1) && look.is_none_or(|l| *d <= l)) {
                self.go_to(due.max(self.timers.clock));
                match (self.next_blow(), self.next_cast()) {
                    (Some(b), _) if b <= due => self.blows(line),
                    (_, Some(c)) if c <= due => self.cast_on(line),
                    _ if self.next_auto().is_some_and(|a| a <= due) => self.auto(line),
                    _ => self.attack(line),
                }
                self.turns(line);
                continue;
            }
            // (Those walking, the ranges: a timer due then comes before.)
            if let Some(due) = look.filter(|d| *d <= to + 1e-7 && first.iter().chain(&done).all(|f| *d < f.1 - 1e-7)) {
                self.go_to(due.max(self.timers.clock));
                self.look(line);
                continue;
            }
            // (What a unit's at comes before them.)
            if let Some((u, due)) = done.filter(|d| d.1 <= to + 1e-7 && first.is_none_or(|f| d.1 <= f.1)) {
                self.timers.fires += 1;
                if self.timers.fires <= FIRES {
                    self.go_to(due.max(self.timers.clock));
                    self.done(u, line);
                    self.limits(false, line);
                    self.crossed();
                    self.turns(line);
                    continue;
                }
            }
            let Some((i, due)) = first.filter(|n| n.1 <= to + 1e-7) else { break };
            self.timers.fires += 1;
            if self.timers.fires > FIRES {
                self.note(line, &format!("{FIRES} timers fired: the time stopped at {:.2}", self.timers.clock));
                return false;
            }
            self.go_to(due.max(self.timers.clock));
            if timer.is_some() { self.fire(i, due) } else { self.go_on(i) }
        }
        self.go_to(to.max(self.timers.clock));
        true
    }

    fn fire(&mut self, i: usize, due: f64) {
        let t = &mut self.timers.all[i];
        if t.resumed || t.periodic && !t.last {
            t.last = std::mem::take(&mut t.resumed);
            t.on = Some((due, due + t.timeout));
        } else {
            t.on = None;
            if !t.last {
                t.left = 0.0;
            }
        }
        let (code, line, triggers) = (t.code, t.line, t.triggers.clone());
        self.timers.expired.push(i);
        for (t, line) in triggers {
            self.run_trigger("a timer", t, line, None);
        }
        if let Some(f) = code {
            let named = vec![self.name(f)];
            self.begin(&format!("{}'s timer", self.functions[f].name));
            self.apart(Some("a timer's function"), |run| run.run(f, Vec::new(), Vec::new(), line, None));
            self.ended(&format!("timer {f}"));
            self.ran("a timer", named, None);
        }
        self.timers.expired.pop();
        self.turns(line);
    }

    /// Those running, for the page, the next first.
    pub(super) fn pending(&self) -> Vec<Value> {
        let mut all: Vec<&Timer> = self.timers.all.iter().filter(|t| t.on.is_some() && (t.code.is_some() || !t.triggers.is_empty())).collect();
        all.sort_by(|a, b| a.on.partial_cmp(&b.on).expect("a time").then(a.started.cmp(&b.started)));
        all.sort_by(|a, b| a.on.map(|o| o.1).partial_cmp(&b.on.map(|o| o.1)).expect("a time"));
        let of = |t: &Timer| {
            let functions: Vec<Value> = t.triggers.iter().flat_map(|t| self.names(t.0)).chain(t.code.map(|f| self.name(f))).collect();
            json!({"in": t.on.map(|o| o.1 - self.timers.clock), "every": (t.periodic && !t.last && !t.resumed).then_some(t.timeout), "functions": functions, "line": t.line})
        };
        all.into_iter().map(of).collect()
    }
}
