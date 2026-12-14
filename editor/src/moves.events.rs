//! What's told by the frames the code makes, for the Console view: its
//! triggers made and registered (`BlzTriggerRegisterFrameEvent`), and run
//! as the player clicks, turns, types there. The function's run anew with
//! all that was done each time, so the text changed is followed. As
//! wc3-run's `frame_events` has it (checked by its
//! `tests/maps/code-events`): what's told comes back in a turn, so when
//! what runs is done.

use std::collections::VecDeque;

use fdf_rs::defs::is_a;
use fdf_rs::layout::What as Is;
use super::*;

pub(super) const CLICK: i64 = 1;
const ENTER: i64 = 2;
const LEAVE: i64 = 3;
const UP: i64 = 4;
const WHEEL: i64 = 6;
const CHECKED: i64 = 7;
const UNCHECKED: i64 = 8;
const TEXT_CHANGED: i64 = 9;
const ITEM_CHANGED: i64 = 10;
const VALUE_CHANGED: i64 = 13;
const CANCEL: i64 = 14;
const ACCEPT: i64 = 15;
const TEXT_ENTER: i64 = 16;

/// `FRAMEEVENT_...`, by their numbers.
const EVENTS: [(i64, &str); 16] = [
    (CLICK, "CONTROL_CLICK"),
    (ENTER, "MOUSE_ENTER"),
    (LEAVE, "MOUSE_LEAVE"),
    (UP, "MOUSE_UP"),
    (5, "MOUSE_DOWN"),
    (WHEEL, "MOUSE_WHEEL"),
    (CHECKED, "CHECKBOX_CHECKED"),
    (UNCHECKED, "CHECKBOX_UNCHECKED"),
    (TEXT_CHANGED, "EDITBOX_TEXT_CHANGED"),
    (ITEM_CHANGED, "POPUPMENU_ITEM_CHANGED"),
    (11, "MOUSE_DOUBLECLICK"),
    (12, "SPRITE_ANIM_UPDATE"),
    (VALUE_CHANGED, "SLIDER_VALUE_CHANGED"),
    (CANCEL, "DIALOG_CANCEL"),
    (ACCEPT, "DIALOG_ACCEPT"),
    (TEXT_ENTER, "EDITBOX_ENTER"),
];

/// What a function that makes triggers calls.
const CALLS: [&str; 13] = ["CreateTimer", "TimerStart", "TriggerRegisterTimerEvent", "TriggerRegisterTimerExpireEvent", "CreateTrigger", "DestroyTrigger", "EnableTrigger", "DisableTrigger", "TriggerAddAction", "TriggerAddCondition", "TriggerExecute", "TriggerEvaluate", "BlzTriggerRegisterFrameEvent"];

pub(super) fn hears(name: &str) -> bool {
    CALLS.contains(&name) || name.starts_with("TriggerRegister") || name.starts_with("Dialog")
}

/// An event's number by its constant's name.
pub(super) fn named(name: &str) -> Option<i64> {
    let name = name.strip_prefix("FRAMEEVENT_")?;
    EVENTS.iter().find(|e| e.1 == name).map(|e| e.0)
}

pub(super) fn name_of(event: i64) -> String {
    EVENTS.iter().find(|e| e.0 == event).map_or_else(|| event.to_string(), |e| e.1.to_string())
}

/// What the player did with a frame, in the view.
#[derive(Debug, Clone, Default)]
pub struct Act {
    /// Which: a node's `id`.
    pub(super) frame: String,
    /// `click`, `over`, `away`, `wheel`, `value`, `text`, `enter`, `item`,
    /// `cancel`, `accept`; with no frame: `time`, `key`, `chat`, `button`
    /// (a dialog's), `event` ([`super::told`]),
    /// `select` (a unit: its place).
    pub(super) act: String,
    /// The value put, the wheel's turn, the item's place.
    pub(super) value: f64,
    pub(super) text: String,
    /// The value there was: another's there now (the code says another),
    /// it isn't put.
    was: Option<f64>,
}

impl Act {
    /// The view's: `[{"frame", "act", "value", "text", "was"}]`.
    pub fn read(all: &str) -> Vec<Act> {
        let all: Vec<Value> = serde_json::from_str(all).unwrap_or_default();
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        all.iter().map(|a| Act { frame: text(&a["frame"]), act: text(&a["act"]), value: a["value"].as_f64().unwrap_or(0.0), text: text(&a["text"]), was: a["was"].as_f64() }).collect()
    }
}

#[derive(Debug, Default)]
struct Trigger {
    off: bool,
    gone: bool,
    /// Functions, by their places.
    actions: Vec<usize>,
    conditions: Vec<usize>,
}

#[derive(Debug, Clone)]
struct Heard {
    trigger: usize,
    frame: Key,
    event: i64,
    /// Where it's registered, in the file shown.
    line: usize,
}

/// An event told: a frame's, or another's ([`super::told`]).
#[derive(Debug, Clone, Default)]
pub(super) struct Event {
    frame: Key,
    event: i64,
    value: f64,
    text: String,
    /// What's run by it waited: nothing of it is told any more.
    pub(super) waited: bool,
    /// Another's: what it tells, by the natives that ask.
    pub(super) data: Vec<(&'static str, Val)>,
    /// Made to come: a condition not known is taken as true.
    pub(super) made: bool,
    /// A unit selected, or let go.
    pub(super) picked: Option<(usize, bool)>,
    /// Units to be selected, or let go: it comes to it in its turn.
    pub(super) asks: bool,
    /// Which of the told's hears it, alone.
    pub(super) to: Option<usize>,
}

#[derive(Debug, Default)]
pub(super) struct Events {
    triggers: Vec<Trigger>,
    heard: Vec<Heard>,
    /// Told, their triggers not run yet.
    told: VecDeque<Event>,
    /// Whose triggers run now.
    now: Vec<Event>,
    running: Vec<usize>,
    checked: HashSet<Key>,
    /// What the player did that's run: how it's said, what tells it from
    /// others.
    by: Option<(String, String)>,
    /// How many times each line was run, by what ran it.
    runs: HashMap<String, HashMap<usize, usize>>,
    /// What the player did is run: not the function itself.
    pub(super) playing: bool,
}

impl Events {
    pub(super) fn gone(&self, t: usize) -> bool {
        self.triggers[t].gone
    }

    pub(super) fn tell_other(&mut self, e: Event) {
        self.told.push_back(e);
    }

    /// Told now, while a filter's asked; None: no more.
    pub(super) fn tell_now(&mut self, e: Option<Event>) {
        match e {
            Some(e) => self.now.push(e),
            None => _ = self.now.pop(),
        }
    }

    /// What's told now.
    pub(super) fn now(&self) -> Option<&Event> {
        self.now.last()
    }
}

/// A frame waited on: by its key, which events, where registered, the
/// trigger's functions.
pub(super) type Waits = Vec<(Key, i64, usize, Vec<Value>)>;

/// What a frame of a kind is told by (the game's classes: any control
/// takes any control's event, whether it ever tells it or not).
fn takes(kind: &str, event: i64) -> bool {
    if is_a(kind, "SIMPLEFRAME") {
        return is_a(kind, "SIMPLEBUTTON") && !is_a(kind, "SIMPLECHECKBOX") && matches!(event, CLICK | ENTER | LEAVE);
    }
    match event {
        CANCEL | ACCEPT => is_a(kind, "DIALOG"),
        5 | 11 | 12 => false,
        _ => control(kind),
    }
}

/// Does the mouse come to it (a control; a BACKDROP over one is seen
/// through, a TEXT isn't)?
pub(crate) fn control(kind: &str) -> bool {
    if is_a(kind, "SIMPLEFRAME") { is_a(kind, "SIMPLEBUTTON") } else { is_a(kind, "CONTROL") && !is_a(kind, "DIALOG") }
}

/// An event a control takes and never tells, why.
fn never(kind: &str, event: i64) -> Option<&'static str> {
    let is = |kinds: &[&str]| kinds.iter().any(|k| is_a(kind, k));
    Some(match event {
        CLICK if is(&["CHECKBOX"]) => "its click is told as CHECKBOX_CHECKED and CHECKBOX_UNCHECKED",
        CHECKED | UNCHECKED if !is(&["CHECKBOX"]) => "only a CHECKBOX tells it",
        TEXT_CHANGED | TEXT_ENTER if !is(&["EDITBOX", "SLASHCHATBOX"]) => "only an EDITBOX tells it",
        ITEM_CHANGED if !is(&["POPUPMENU", "MENU"]) => "only a POPUPMENU and a MENU tell it",
        VALUE_CHANGED if !is(&["SLIDER"]) => "only a SLIDER tells it",
        _ => return None,
    })
}

/// The frames made, as the view says them between one run and another:
/// by their names, which of those of the name.
pub(super) fn ids(ops: &[Op]) -> HashMap<Key, String> {
    let mut of: HashMap<&str, usize> = HashMap::new();
    ops.iter()
        .filter_map(|o| {
            let What::Made(_, name, ..) = &o.what else { return None };
            let n = of.entry(name).or_default();
            *n += 1;
            Some((o.frame.clone(), format!("{name}#{n}")))
        })
        .collect()
}

/// A frame's, or one's in it.
pub(super) fn id(ids: &HashMap<Key, String>, key: &str) -> Option<String> {
    let (root, at) = key.split_at(key.find('.').unwrap_or(key.len()));
    ids.get(root).map(|i| format!("{i}{at}"))
}

impl Run<'_> {
    /// `function F`, `function S.m`: which.
    pub(super) fn code(&self, name: &str) -> Option<usize> {
        let Some((of, method)) = name.rsplit_once('.') else { return self.function(name) };
        let s = self.scopes.last()?;
        self.types.method(self.types.named(of, s.class, &s.library)?, method).or_else(|| self.function(name))
    }

    /// The kind of a frame the code made (or one in it).
    fn kind(&self, f: &Key) -> Option<String> {
        self.definition_of(f).map(|is| if let Is::Frame(d) = is { d.kind.clone() } else { String::new() })
    }

    /// A trigger's native, or one of an event's data; None: it's none.
    pub(super) fn trigger(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        let of = if let Some(Val::Trigger(t)) = first { Some(t) } else { None };
        let code = |i: usize| if let Some(Some(Val::Code(f))) = v.get(i) { Some(*f) } else { None };
        let e = &mut self.events;
        Some(match name {
            "CreateTrigger" => {
                e.triggers.push(Trigger::default());
                Some(Val::Trigger(e.triggers.len() - 1))
            }
            "DestroyTrigger" | "EnableTrigger" | "DisableTrigger" | "TriggerClearActions" | "TriggerClearConditions" => {
                match of {
                    Some(t) => {
                        let t = &mut e.triggers[t];
                        match name {
                            "DestroyTrigger" => t.gone = true,
                            "EnableTrigger" => t.off = false,
                            "DisableTrigger" => t.off = true,
                            "TriggerClearActions" => t.actions.clear(),
                            _ => t.conditions.clear(),
                        }
                    }
                    None if first.is_none() => self.note(line, "which trigger isn't known without the game"),
                    None => {}
                }
                None
            }
            "IsTriggerEnabled" => of.map(|t| Val::Bool(!e.triggers[t].off && !e.triggers[t].gone)),
            "TriggerAddAction" | "TriggerAddCondition" => {
                match (of, code(1)) {
                    (Some(t), Some(f)) if name == "TriggerAddAction" => e.triggers[t].actions.push(f),
                    (Some(t), Some(f)) => e.triggers[t].conditions.push(f),
                    (_, _) if first == Some(Val::Null) => {}
                    _ => self.note(line, "which trigger or function isn't known without the game"),
                }
                None
            }
            "Condition" | "Filter" => first,
            "TriggerEvaluate" => return Some(self.holds(of?, line).map(Val::Bool)),
            // (`TriggerExecuteWait` waits for nothing in the game.)
            "TriggerExecute" | "TriggerExecuteWait" => {
                self.act(of?, line);
                None
            }
            "ConditionalTriggerExecute" => {
                if self.holds(of?, line) == Some(true) {
                    self.act(of?, line);
                }
                None
            }
            "GetTriggeringTrigger" => e.running.last().map(|t| Val::Trigger(*t)),
            "ConvertFrameEventType" => if let Some(Val::Int(i)) = first { Some(Val::Event(i)) } else { None },
            "BlzGetTriggerFrame" | "BlzGetTriggerFrameEvent" | "BlzGetTriggerFrameValue" | "BlzGetTriggerFrameText" => {
                let playing = e.playing;
                let now = e.now.last().filter(|n| !n.frame.is_empty()).cloned();
                if now.as_ref().is_some_and(|n| n.waited) {
                    self.note(line, &format!("{name} tells nothing after a wait: ask it before, into a variable"));
                }
                match (name, now.filter(|n| !n.waited)) {
                    ("BlzGetTriggerFrame", Some(n)) => Some(Val::Frame(n.frame)),
                    ("BlzGetTriggerFrameEvent", Some(n)) => Some(Val::Event(n.event)),
                    ("BlzGetTriggerFrameValue", Some(n)) => Some(Val::Real(n.value)),
                    (_, Some(n)) => Some(Val::Text(n.text)),
                    _ if !playing => None,
                    ("BlzGetTriggerFrameValue", _) => Some(Val::Real(0.0)),
                    ("BlzGetTriggerFrameText", _) => Some(Val::Text(String::new())),
                    _ => Some(Val::Null),
                }
            }
            // The map's as the player seen has it.
            "GetLocalPlayer" => self.defs.viewer().map(Val::Player),
            "GetTriggerPlayer" => match e.now.last()? {
                n if n.frame.is_empty() => n.data.iter().find(|d| d.0 == name).map(|d| d.1.clone()),
                _ => self.defs.viewer().map(Val::Player),
            },
            "Player" => if let Some(Val::Int(i)) = first { Some(Val::Player(i)) } else { None },
            "GetPlayerId" => if let Some(Val::Player(i)) = first { Some(Val::Int(i)) } else { None },
            "BlzTriggerRegisterFrameEvent" => {
                let (Some(t), Some(Some(Val::Frame(f))), Some(Some(Val::Event(event)))) = (of, v.get(1), v.get(2)) else {
                    let null = v.iter().take(2).any(|v| *v == Some(Val::Null));
                    self.note(line, if null { "nothing registered: null" } else { "what's registered isn't known without the game" });
                    return Some(null.then_some(Val::Null));
                };
                let (f, event) = (self.same(f), *event);
                if let Some(kind) = self.kind(&f) {
                    if !takes(&kind, event) {
                        self.note(line, &format!("a {} tells no {}: not registered, null", if kind.is_empty() { "String or Texture" } else { &kind }, name_of(event)));
                        return Some(Some(Val::Null));
                    }
                    if let Some(why) = never(&kind, event) {
                        self.note(line, &format!("a {kind} never tells {}: {why}", name_of(event)));
                    }
                }
                let line = self.here(line);
                self.events.heard.push(Heard { trigger: t, frame: f, event, line });
                Some(Val::Event(0))
            }
            _ => return None,
        })
    }

    /// A trigger's conditions: all of them true (none: true); None: one
    /// isn't known.
    fn holds(&mut self, t: usize, line: usize) -> Option<bool> {
        let all = self.events.triggers[t].conditions.clone();
        let mut known = true;
        self.events.running.push(t);
        let mut out = true;
        for f in all {
            match self.condition(f, line) {
                Some(Val::Bool(true)) => {}
                Some(Val::Bool(false)) => out = false,
                _ => known = false,
            }
        }
        self.events.running.pop();
        if out && !known { None } else { Some(out) }
    }

    fn act(&mut self, t: usize, line: usize) {
        let all = self.events.triggers[t].actions.clone();
        self.events.running.push(t);
        self.actions(&all, line);
        self.events.running.pop();
    }

    /// A frame tells an event: to who's registered, once what runs is done.
    fn tell(&mut self, f: &Key, event: i64, value: f64, text: &str) {
        if self.events.heard.iter().any(|h| h.event == event && h.frame == *f) {
            self.events.told.push_back(Event { frame: f.clone(), event, value, text: text.into(), ..Event::default() });
        }
    }

    /// `BlzFrameClick` (`mouse`: the player's click).
    pub(super) fn click(&mut self, f: &Key, mouse: bool) {
        let f = self.same(f);
        let kind = self.kind(&f);
        if kind.as_deref().is_some_and(|k| !control(k)) {
            return;
        }
        if mouse {
            self.tell(&f, UP, 0.0, "");
        }
        if self.got("BlzFrameGetEnable", &[Some(Val::Frame(f.clone()))]) == Some(Val::Bool(false)) {
            return;
        }
        if kind.is_some_and(|k| is_a(&k, "CHECKBOX")) {
            let on = !self.events.checked.remove(&f);
            if on {
                self.events.checked.insert(f.clone());
            }
            self.put_by_player(&f, Set::Checked(on));
            return self.tell(&f, if on { CHECKED } else { UNCHECKED }, 0.0, "");
        }
        self.tell(&f, CLICK, 0.0, "");
    }

    /// What's said of a frame by no line of the code.
    fn put_by_player(&mut self, f: &Key, set: Set) {
        self.out.ops.push(Op { frame: f.clone(), what: What::Set(set), line: 0, name: String::new(), top: self.top, by: None, said: Vec::new() });
    }

    /// What's told of a value changed by the code: the number or the text
    /// there was before.
    pub(super) fn now_of(&self, f: &Key, name: &str) -> Option<Val> {
        let kind = self.kind(&self.same(f))?;
        let is = |k: &str| is_a(&kind, k);
        match name {
            "BlzFrameSetValue" | "BlzFrameSetMinMaxValue" if is("SLIDER") || is("POPUPMENU") => Some(self.got("BlzFrameGetValue", &[Some(Val::Frame(f.clone()))]).unwrap_or(Val::Null)),
            "BlzFrameSetText" if is("EDITBOX") => self.got("BlzFrameGetText", &[Some(Val::Frame(f.clone()))]),
            _ => None,
        }
    }

    /// Told, if it's another now.
    pub(super) fn changed(&mut self, f: &Key, name: &str, was: Option<Val>) {
        let Some(was) = was else { return };
        let f = self.same(f);
        match self.now_of(&f, name) {
            Some(now) if now == was => {}
            Some(Val::Real(v)) if self.kind(&f).is_some_and(|k| is_a(&k, "SLIDER")) => self.tell(&f, VALUE_CHANGED, v, ""),
            Some(Val::Real(v)) => self.tell(&f, ITEM_CHANGED, v, ""),
            Some(Val::Text(t)) => self.tell(&f, TEXT_CHANGED, 0.0, &t),
            _ => {}
        }
    }

    /// The frames gone with one destroyed: theirs not told any more.
    pub(super) fn unheard(&mut self) {
        let heard = std::mem::take(&mut self.events.heard);
        self.events.heard = heard.into_iter().filter(|h| self.there(&h.frame)).collect();
    }

    /// The frame an [`Act`] is of.
    fn frame_of(&self, id: &str) -> Option<Key> {
        if id.starts_with("BlzGet") {
            return Some(self.same(&id.to_string()));
        }
        let (name, at) = id.rsplit_once('#')?;
        let (nth, part) = at.split_at(at.find('.').unwrap_or(at.len()));
        let root = ids(&self.out.ops).into_iter().find(|(_, i)| *i == format!("{name}#{nth}"))?.0;
        Some(format!("{root}{part}")).filter(|f| self.there(f))
    }

    /// What the player did, after the function, one by one: what's told
    /// run, its calls put after the function's. The timers of 0 are run
    /// before any.
    pub(super) fn play(&mut self, acts: &[Act], line: usize) {
        self.events.playing = true;
        if !self.own_waits() {
            self.top = self.out.top.len().saturating_sub(1);
        }
        let own = std::mem::take(&mut self.out.runs);
        // (What the function itself told.)
        self.turns(line);
        self.at_once(line);
        let runs = std::mem::take(&mut self.out.played);
        if !runs.is_empty() {
            self.out.played.push(json!({"act": "start", "why": null, "ran": runs}));
        }
        for a in acts {
            let label = a.frame.split('#').next().filter(|n| !n.is_empty()).unwrap_or(&a.frame).to_string();
            let ran = self.out.played.len();
            let mut why = None;
            if a.act == "time" {
                self.until(self.timers.clock + a.value, line);
            } else if let Some(did) = self.did(a) {
                self.events.by = Some((did.clone(), did));
                why = self.asked(a);
                self.turns(line);
                self.events.by = None;
            } else {
                why = match self.frame_of(&a.frame) {
                    None => Some("it isn't there"),
                    Some(f) => self.played(a, &f),
                };
                self.events.by = Some((format!("{label}'s {}", a.act), format!("{} {}", a.frame, a.act)));
                self.turns(line);
                self.events.by = None;
            }
            let runs = self.out.played.split_off(ran);
            self.out.played.push(json!({"frame": label, "did": self.did(a), "act": a.act, "value": a.value, "text": a.text, "why": why, "ran": runs}));
        }
        self.out.runs = own;
        for (l, n) in std::mem::take(&mut self.events.runs).into_values().flatten() {
            *self.out.runs.entry(l).or_default() += n;
        }
        let heard: Vec<Heard> = self.events.heard.iter().filter(|h| !self.events.triggers[h.trigger].gone).cloned().collect();
        self.out.waits = heard.into_iter().map(|h| (h.frame, h.event, h.line, self.names(h.trigger))).collect();
        let mut timers = self.pending();
        timers.extend(self.waiting());
        timers.sort_by(|a, b| a["in"].as_f64().partial_cmp(&b["in"].as_f64()).expect("a time"));
        self.out.timers = timers;
        self.out.time = self.timers.clock;
        self.out.hour = self.hour_set();
        self.out.mends = self.mends();
        self.out.events = self.heard();
        self.out.dialogs = self.dialogs();
    }

    /// What's run now is run by this.
    pub(super) fn begin(&mut self, by: &str) {
        self.steps = 0;
        self.cause = Some(by.into());
    }

    /// Done. A line is run as many times as by what ran it: the same click
    /// again, the same timer's function, isn't another time.
    pub(super) fn ended(&mut self, by: &str) {
        self.cause = None;
        let of = self.events.runs.entry(by.into()).or_default();
        for (l, n) in std::mem::take(&mut self.out.runs) {
            let most = of.entry(l).or_default();
            *most = n.max(*most);
        }
    }

    /// Functions run, for the page: the same again is counted.
    pub(super) fn ran(&mut self, event: &str, functions: Vec<Value>, why: Option<&str>) {
        let of = json!({"event": event, "functions": functions, "why": why});
        let same = |p: &&mut Value| ["event", "functions", "why"].iter().all(|k| p[*k] == of[*k]);
        // (What's done before has no event of its own.)
        match self.out.played.iter_mut().rev().take_while(|p| p["event"].is_string()).find(same).filter(|_| matches!(event, "a timer" | "a wait")) {
            Some(p) => p["times"] = json!(p["times"].as_u64().unwrap_or(1) + 1),
            None => self.out.played.push(of),
        }
    }

    /// One: what it changes, what's told; why nothing is.
    fn played(&mut self, a: &Act, f: &Key) -> Option<&'static str> {
        let me = [Some(Val::Frame(f.clone()))];
        let off = self.got("BlzFrameGetEnable", &me) == Some(Val::Bool(false));
        match a.act.as_str() {
            "over" => self.tell(f, ENTER, 0.0, ""),
            "away" => self.tell(f, LEAVE, 0.0, ""),
            "wheel" => self.tell(f, WHEEL, a.value, ""),
            "click" => {
                self.click(f, true);
                return off.then_some("disabled: not clicked");
            }
            _ if off => return Some("disabled"),
            "value" => {
                let now = self.got("BlzFrameGetValue", &me).and_then(|v| v.real());
                if a.was.is_some_and(|w| now.is_some_and(|n| (n - w).abs() > 1e-6)) {
                    return Some("the code says another value now");
                }
                let was = self.now_of(f, "BlzFrameSetValue");
                self.put_by_player(f, Set::Value(a.value));
                self.changed(f, "BlzFrameSetValue", was);
            }
            "item" => {
                self.put_by_player(f, Set::Value(a.value));
                self.tell(f, ITEM_CHANGED, a.value, "");
            }
            "text" => {
                let was = self.now_of(f, "BlzFrameSetText");
                self.put_by_player(f, Set::Text(a.text.clone()));
                self.changed(f, "BlzFrameSetText", was);
            }
            "enter" => {
                let text = if let Some(Val::Text(t)) = self.got("BlzFrameGetText", &me) { t } else { String::new() };
                self.tell(f, TEXT_ENTER, 0.0, &text);
            }
            "cancel" => self.tell(f, CANCEL, 0.0, ""),
            "accept" => self.tell(f, ACCEPT, 0.0, ""),
            _ => {}
        }
        None
    }

    /// A function, for the page.
    pub(super) fn name(&self, f: usize) -> Value {
        let f = &self.functions[f];
        json!({"name": f.name, "line": f.file.is_none().then_some(f.f.sig.line)})
    }

    /// A trigger's functions.
    pub(super) fn names(&self, t: usize) -> Vec<Value> {
        let t = &self.events.triggers[t];
        t.actions.iter().chain(&t.conditions).map(|f| self.name(*f)).collect()
    }

    /// A trigger run, if it's on and its conditions hold: `event`'s, a
    /// frame's `told`; registered at `line`.
    pub(super) fn run_trigger(&mut self, event: &str, t: usize, line: usize, told: Option<&Event>) {
        if self.events.triggers[t].gone || self.events.triggers[t].off {
            return;
        }
        let names = self.names(t);
        let (by, key) = match (&self.events.by, told) {
            (Some(by), _) => by.clone(),
            (None, Some(e)) => (format!("{event} told by the code"), format!("{} {event}", e.frame)),
            (None, None) => ("a timer's trigger".into(), format!("trigger {t}")),
        };
        self.begin(&by);
        if let Some(e) = told {
            self.events.now.push(e.clone());
        }
        match self.holds(t, line) {
            Some(true) => {
                self.act(t, line);
                self.ran(event, names, None);
            }
            Some(false) => self.ran(event, names, Some("its condition is false")),
            None if told.is_some_and(|e| e.made) => {
                self.note(line, "its trigger's condition isn't known without the game: taken as true");
                self.act(t, line);
                self.ran(event, names, None);
            }
            None => self.note(line, "its trigger's condition isn't known without the game: not run here"),
        }
        if told.is_some() {
            self.events.now.pop();
        }
        self.ended(&key);
    }

    /// A trigger run within what runs, where that is (a variable set).
    pub(super) fn run_within(&mut self, event: &str, t: usize, line: usize, told: Event) {
        if self.events.triggers[t].gone || self.events.triggers[t].off {
            return;
        }
        let names = self.names(t);
        self.events.now.push(told);
        match self.holds(t, line) {
            Some(true) => {
                self.act(t, line);
                self.ran(event, names, None);
            }
            Some(false) => self.ran(event, names, Some("its condition is false")),
            None => self.note(line, "its trigger's condition isn't known without the game: not run here"),
        }
        self.events.now.pop();
    }

    /// What the code run now asks of what it's run by: the event told,
    /// the trigger, the timer expired.
    pub(super) fn data(&self) -> (Option<Event>, Option<usize>, Option<usize>) {
        (self.events.now.last().cloned(), self.events.running.last().copied(), self.timers.expired.last().copied())
    }

    /// These put for it; what was is given.
    pub(super) fn put_data(&mut self, (now, trigger, expired): (Option<Event>, Option<usize>, Option<usize>)) -> (Option<Event>, Option<usize>, Option<usize>) {
        let was = self.data();
        self.events.now = now.into_iter().collect();
        self.events.running = trigger.into_iter().collect();
        self.timers.expired = expired.into_iter().collect();
        was
    }

    /// The triggers of what's told run, and of what they tell.
    pub(super) fn turns(&mut self, line: usize) {
        let mut turns = 0;
        while let Some(e) = self.events.told.pop_front() {
            turns += 1;
            if turns > 1000 {
                self.events.told.clear();
                self.note(line, "its triggers tell each other without end: stopped here");
                break;
            }
            if e.asks {
                self.asked_of();
                continue;
            }
            if let Some(of) = e.to {
                let (name, trigger, line) = self.told.one(of);
                self.run_trigger(&name, trigger, line, Some(&e));
                continue;
            }
            let all: Vec<Heard> = self.events.heard.iter().filter(|h| h.event == e.event && h.frame == e.frame).cloned().collect();
            for h in all {
                self.run_trigger(&name_of(e.event), h.trigger, h.line, Some(&e));
            }
        }
    }
}
