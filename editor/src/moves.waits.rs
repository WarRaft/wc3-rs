//! Waits, for the Console view: `TriggerSleepAction` and `PolledWait`
//! stop a trigger's action where it is, the view's time goes on, and the
//! action goes on from there. As 1.26a has them (wc3-run's
//! `tests/maps/code-waits`, `tests/maps/jass`): it goes on at the
//! network's first turn after its time; who ran it goes on at once
//! (`TriggerExecuteWait` waits for none), the trigger's next action once
//! it's done; a timer's function, a condition, what's evaluated can't
//! wait: a wait ends it.
//!
//! What's run is stopped by unwinding: each body, loop and call left
//! keeps where it was. The statement stopped in is done again, what its
//! calls gave by then remembered.

use super::events::Event;
use super::*;

/// A turn of the network, in a game of one.
const TURN: f64 = 0.1;

/// What the calls of a statement gave: which of them by its order, what,
/// which is next after it.
#[derive(Debug, Default)]
pub(super) struct Memo {
    done: Vec<(usize, Option<Val>, usize)>,
    next: usize,
    /// The one stopped in, which is next after it.
    open: Option<(usize, usize)>,
}

/// What's left to run of what's stopped.
pub(super) enum Part<'a> {
    /// A body from a statement on.
    Body(&'a [Stmt], usize, Memo),
    Loop(&'a [Stmt]),
    /// A function's end: which, its names (None: they're put back), where
    /// it's called.
    Call(usize, Option<Scope>, usize),
}

/// Stopped, the innermost first.
pub(super) struct Stopped<'a> {
    due: f64,
    /// Where, in the file shown.
    line: usize,
    pub(super) parts: Vec<Part<'a>>,
}

struct Thread<'a> {
    at: Stopped<'a>,
    /// The actions after.
    rest: Vec<usize>,
    /// The function shown itself.
    own: bool,
    started: usize,
    /// What it's run by: as the script asks, for the page.
    now: Option<Event>,
    trigger: Option<usize>,
    expired: Option<usize>,
    cause: Option<Rc<str>>,
}

#[derive(Default)]
pub(super) struct Waiting<'a> {
    stopped: Option<Stopped<'a>>,
    memo: Memo,
    /// What's run can't wait: what it is.
    ends: Option<&'static str>,
    threads: Vec<Thread<'a>>,
    started: usize,
}

/// The first turn after `t`.
fn turn(t: f64) -> f64 {
    ((t / TURN + 1e-4).floor() + 1.0) * TURN
}

/// When `PolledWait(wait)` is done (blizzard.j's: a timer looked at each
/// 0.1, or a tenth of what's left when that's over 2).
fn polled(now: f64, wait: f64) -> f64 {
    let mut at = now;
    loop {
        let left = now + wait - at;
        if left <= 1e-6 {
            return at;
        }
        at = turn(at + if left > 2.0 { left * 0.1 } else { 0.1 });
    }
}

impl<'a> Run<'a> {
    pub(super) fn stopped(&self) -> bool {
        self.waiting.stopped.is_some()
    }

    /// A wait's native; None: it's none.
    pub(super) fn wait(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        match name {
            "TriggerSleepAction" | "PolledWait" => {}
            "ExecuteFunc" => {
                let Some(Some(Val::Text(f))) = v.first() else {
                    self.note(line, "which function isn't known without the game: not run here");
                    return Some(None);
                };
                match self.function(f).or_else(|| self.functions.iter().position(|g| g.class.is_none() && g.name == f.replace("__", "."))) {
                    Some(f) => {
                        self.apart(None, |run| run.run(f, Vec::new(), Vec::new(), line, None));
                    }
                    None => self.note(line, &format!("no function {f} in the project: not run here")),
                }
                return Some(None);
            }
            _ => return None,
        }
        let now = self.timers.clock;
        let wait = v.first().and_then(|v| v.as_ref()?.real()).unwrap_or_else(|| {
            self.note(line, "how long it waits isn't known without the game: not at all here");
            0.0
        });
        let due = match name {
            "PolledWait" if wait <= 0.0 => return Some(None),
            "PolledWait" => polled(now, wait),
            _ => turn(now + wait.max(0.0)),
        };
        if let Some(what) = self.waiting.ends {
            self.note(line, &format!("{name} ends {what}: the game waits only in triggers' actions and what ExecuteFunc runs"));
        }
        let line = self.here(line);
        self.waiting.stopped = Some(Stopped { due, line, parts: Vec::new() });
        Some(None)
    }

    /// A call's value: remembered, if its statement is done again.
    pub(super) fn remembered(&mut self, call: impl FnOnce(&mut Self) -> Option<Val>) -> Option<Val> {
        let memo = &mut self.waiting.memo;
        let at = memo.next;
        memo.next += 1;
        if let Some((_, v, next)) = memo.done.iter().find(|d| d.0 == at) {
            memo.next = *next;
            return v.clone();
        }
        let v = call(self);
        let stopped = self.stopped();
        let memo = &mut self.waiting.memo;
        if stopped {
            memo.open.get_or_insert((at, memo.next));
            return None;
        }
        memo.done.push((at, v.clone(), memo.next));
        v
    }

    /// A body's statements from `start` on, that one's calls as `memo`
    /// has them.
    pub(super) fn go(&mut self, body: &'a [Stmt], start: usize, mut memo: Memo) -> Flow {
        for i in start..body.len() {
            let outer = std::mem::replace(&mut self.waiting.memo, std::mem::take(&mut memo));
            let flow = self.statement(body, i);
            let memo = std::mem::replace(&mut self.waiting.memo, outer);
            match flow {
                Flow::Next => {}
                Flow::Wait(again) => {
                    // (One that's only a call is done with it.)
                    let part = if again && memo.open.is_some() { Part::Body(body, i, memo) } else { Part::Body(body, i + 1, Memo::default()) };
                    self.left(part);
                    return Flow::Wait(false);
                }
                f => return f,
            }
        }
        Flow::Next
    }

    /// Stopping: what's left of what's unwound.
    pub(super) fn left(&mut self, part: Part<'a>) {
        if let Some(s) = &mut self.waiting.stopped {
            s.parts.push(part);
        }
    }

    pub(super) fn looped(&mut self, body: &'a [Stmt]) -> Flow {
        if body.is_empty() {
            return Flow::Next;
        }
        loop {
            match self.block(body) {
                Flow::Next => {}
                Flow::Exit => return Flow::Next,
                Flow::Wait(_) => {
                    self.left(Part::Loop(body));
                    return Flow::Wait(false);
                }
                f => return f,
            }
        }
    }

    /// Run as a thread of its own: it waits alone; `ends`: it can't.
    pub(super) fn apart(&mut self, ends: Option<&'static str>, run: impl FnOnce(&mut Self) -> Option<Val>) -> Option<Val> {
        self.apart_then(ends, Vec::new(), run).0
    }

    /// Whether it stopped, too; `rest`: the actions after it.
    fn apart_then(&mut self, ends: Option<&'static str>, rest: Vec<usize>, run: impl FnOnce(&mut Self) -> Option<Val>) -> (Option<Val>, bool) {
        if self.stopped() {
            return (None, true);
        }
        let was = std::mem::replace(&mut self.waiting.ends, ends);
        let v = run(self);
        self.waiting.ends = was;
        let Some(at) = self.waiting.stopped.take() else { return (v, false) };
        if ends.is_none() {
            self.keep(at, rest, false);
        }
        (None, true)
    }

    fn keep(&mut self, at: Stopped<'a>, rest: Vec<usize>, own: bool) {
        self.waiting.started += 1;
        let (now, trigger, expired) = self.data();
        let now = now.map(|mut n| {
            n.waited = true;
            n
        });
        self.waiting.threads.push(Thread { at, rest, own, started: self.waiting.started, now, trigger, expired, cause: self.cause.clone() });
    }

    /// A condition run: its value, false if it waits.
    pub(super) fn condition(&mut self, f: usize, line: usize) -> Option<Val> {
        let (v, stopped) = self.apart_then(Some("a condition"), Vec::new(), |run| run.run(f, Vec::new(), Vec::new(), line, None));
        if stopped { Some(Val::Bool(false)) } else { v }
    }

    /// A trigger's actions, each after the one before is done.
    pub(super) fn actions(&mut self, all: &[usize], line: usize) {
        for (i, &f) in all.iter().enumerate() {
            if self.apart_then(None, all[i + 1..].to_vec(), |run| run.run(f, Vec::new(), Vec::new(), line, None)).1 {
                return;
            }
        }
    }

    /// The function shown stopped: it goes on as the time does.
    pub(super) fn own_stopped(&mut self) {
        if let Some(at) = self.waiting.stopped.take() {
            self.keep(at, Vec::new(), true);
        }
    }

    pub(super) fn own_waits(&self) -> bool {
        self.waiting.threads.iter().any(|t| t.own)
    }

    /// The one to go on next, when.
    pub(super) fn next_wait(&self) -> Option<(usize, f64)> {
        let all = self.waiting.threads.iter().enumerate();
        all.min_by(|a, b| a.1.at.due.total_cmp(&b.1.at.due).then(a.1.started.cmp(&b.1.started))).map(|(i, t)| (i, t.at.due))
    }

    /// The function a thread is of.
    fn of_thread(&self, t: &Thread) -> usize {
        let call = t.at.parts.iter().rev().find_map(|p| if let Part::Call(f, ..) = p { Some(*f) } else { None });
        call.filter(|_| !t.own).unwrap_or(self.out.function)
    }

    /// One waited long enough: run on.
    pub(super) fn go_on(&mut self, i: usize) {
        let t = self.waiting.threads.remove(i);
        let f = self.of_thread(&t);
        let named = vec![self.name(f)];
        let Thread { at, rest, own, now, trigger, expired, cause, .. } = t;
        self.steps = 0;
        self.cause = cause.or_else(|| (!own).then(|| format!("{}'s wait", self.functions[f].name).into()));
        let key = format!("wait {:?} {f}", self.cause);
        let was = self.put_data((now, trigger, expired));
        let line = at.line;
        self.events.playing = !own;
        let stopped = self.unwound(at.parts);
        self.events.playing = true;
        match self.waiting.stopped.take() {
            Some(at) if stopped => self.keep(at, rest, own),
            _ => {
                if own {
                    self.top = self.out.top.len().saturating_sub(1);
                }
                self.actions(&rest, line);
            }
        }
        self.put_data(was);
        self.ended(&key);
        self.ran("a wait", named, None);
        self.turns(line);
    }

    /// The parts run, the innermost first; did it stop again?
    fn unwound(&mut self, mut parts: Vec<Part<'a>>) -> bool {
        for p in parts.iter_mut().rev() {
            if let Part::Call(_, scope, _) = p {
                self.scopes.extend(scope.take());
            }
        }
        let mut flow = Flow::Next;
        // What the call stopped in gives.
        let mut gave = None;
        let mut parts = parts.into_iter();
        while let Some(p) = parts.next() {
            match p {
                Part::Body(body, i, mut memo) => {
                    if !matches!(flow, Flow::Next) {
                        continue;
                    }
                    if let Some((at, next)) = memo.open.take() {
                        memo.done.push((at, gave.take(), next));
                    }
                    memo.next = 0;
                    flow = self.go(body, i, memo);
                }
                Part::Loop(body) => match flow {
                    Flow::Next => flow = self.looped(body),
                    Flow::Exit => flow = Flow::Next,
                    _ => {}
                },
                Part::Call(f, _, line) => {
                    self.scopes.pop();
                    gave = self.given_back(f, std::mem::replace(&mut flow, Flow::Next), line);
                }
            }
            if matches!(flow, Flow::Wait(_)) {
                for mut p in parts {
                    if let Part::Call(_, scope, _) = &mut p {
                        *scope = self.scopes.pop();
                    }
                    self.left(p);
                }
                return true;
            }
        }
        false
    }

    /// Those waiting, for the page.
    pub(super) fn waiting(&self) -> Vec<Value> {
        let mut all: Vec<&Thread> = self.waiting.threads.iter().collect();
        all.sort_by(|a, b| a.at.due.total_cmp(&b.at.due).then(a.started.cmp(&b.started)));
        all.into_iter().map(|t| json!({"in": t.at.due - self.timers.clock, "every": null, "wait": true, "functions": [self.name(self.of_thread(t))], "line": t.at.line})).collect()
    }
}
