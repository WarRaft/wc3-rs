//! What the code's triggers are told by others than its frames, for the
//! Console view: the player's keys and chat, a dialog's buttons, a
//! variable set; the rest (units, regions, the game's end) comes when
//! it's made to, what it's about not known without the game. As 1.26a has
//! them (wc3-run's `tests/maps/code-player`): a variable's triggers run
//! where it's set, each time it's another and the limit holds; a
//! message's letters may be of any case, what's waited for anywhere in it
//! (exact: all of it); a dialog's triggers run before its button's, and
//! those aren't told of either (null). What's told is kept after a wait.
//! A dialog's window is a frame of the game's `ScriptDialog.fdf`
//! (`tests/maps/code-dialog`): made as it's first given a message or a
//! button, its buttons as it's shown, all gone as it's hidden (a click,
//! another shown), each with the next context there is.

use super::events::{Act, Event};
use super::*;

/// The events' numbers (common.j's).
const VARIABLE: i64 = 2;
const STATE: i64 = 11;
const CHAT: i64 = 16;
const END_CINEMATIC: i64 = 17;
const DIALOG_BUTTON: i64 = 90;
const DIALOG: i64 = 91;

pub(super) const WIDGET_DEATH: i64 = 89;
/// The player's keys, by their events.
const KEYS: [(i64, &str); 9] = [
    (END_CINEMATIC, "Esc"),
    (261, "Left arrow"),
    (262, "Left arrow let go"),
    (263, "Right arrow"),
    (264, "Right arrow let go"),
    (265, "Down arrow"),
    (266, "Down arrow let go"),
    (267, "Up arrow"),
    (268, "Up arrow let go"),
];

fn key(event: i64) -> Option<&'static str> {
    KEYS.iter().find(|k| k.0 == event).map(|k| k.1)
}

#[derive(Debug, Clone, PartialEq)]
enum By {
    Key(i64),
    Chat(String, bool),
    Dialog(usize),
    Button(usize),
    /// Its name as `globals` has it, `limitop`, the limit.
    Variable(String, i64, f64),
    /// A player's state: whose, which, `limitop`, the limit.
    State(i64, i64, i64, f64),
    /// Any other: what it's of, the same of the same (None: one of a kind).
    Any(Option<String>, Option<i64>),
}

#[derive(Debug, Clone)]
struct Other {
    trigger: usize,
    by: By,
    /// Whose it is; None: no player's, or not known whose.
    player: Option<i64>,
    unit: Option<usize>,
    /// The event's name.
    name: String,
    line: usize,
    /// Which of them it is.
    nth: usize,
}

#[derive(Debug, Default)]
struct Dialog {
    message: String,
    buttons: Vec<usize>,
    shown: bool,
    /// Its window's frame, as there's one, and its context.
    frame: Option<(Key, i64)>,
}

#[derive(Debug, Default)]
pub(super) struct Told {
    others: Vec<Other>,
    dialogs: Vec<Dialog>,
    /// The buttons: whose, what they say.
    buttons: Vec<(usize, String)>,
    /// How many windows, buttons' frames were made.
    windows: i64,
    frames: i64,
}

impl Told {
    pub(super) fn count(&self) -> usize {
        self.others.len()
    }

    pub(super) fn trigger_of(&self, of: usize) -> usize {
        self.others[of].trigger
    }

    pub(super) fn line_of(&self, of: usize) -> usize {
        self.others[of].line
    }

    /// One's name, its trigger, where it's registered.
    pub(super) fn one(&self, of: usize) -> (String, usize, usize) {
        let o = &self.others[of];
        (o.name.clone(), o.trigger, o.line)
    }

    /// Does anything wait for a player's state?
    pub(super) fn hears_states(&self) -> bool {
        self.others.iter().any(|o| matches!(o.by, By::State(..)))
    }
}

/// `limitop`, by its number.
pub(super) fn holds(op: i64, v: f64, limit: f64) -> bool {
    match op {
        0 => v < limit,
        1 => v <= limit,
        2 => v == limit,
        3 => v >= limit,
        4 => v > limit,
        _ => v != limit,
    }
}

impl Run<'_> {
    /// A native of these; None: it's none.
    pub(super) fn told(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        let dialog = if let Some(Val::Dialog(d)) = first { Some(d) } else { None };
        let text = |i: usize| if let Some(Some(Val::Text(t))) = v.get(i) { Some(t.clone()) } else { None };
        Some(match name {
            _ if name == "ConvertLimitOp" || name.starts_with("Convert") && name.ends_with("Event") => if let Some(Val::Int(i)) = first { Some(Val::Const(i)) } else { None },
            "GetTriggerEventId" | "GetEventPlayerChatString" | "GetEventPlayerChatStringMatched" | "GetClickedButton" | "GetClickedDialog" | "GetEventPlayerState" | "GetEventUnitState" | "GetTriggeringRegion" => {
                let now = self.events.now();
                let none = if name.contains("String") { Val::Text(String::new()) } else { Val::Null };
                match now.and_then(|n| n.data.iter().find(|d| d.0 == name)) {
                    Some((_, v)) => Some(v.clone()),
                    // (A frame's event is the jvm's own.)
                    None if name == "GetTriggerEventId" || !self.events.playing => None,
                    None => Some(none),
                }
            }
            // (Of one made to come, whose it isn't known.)
            _ if super::units::subject(name) => match self.events.now() {
                Some(e) => match e.data.iter().find(|d| d.0 == name) {
                    Some((_, v)) => Some(v.clone()),
                    None if e.made || e.picked.is_some() && name != "GetTriggerUnit" => None,
                    None => Some(Val::Null),
                },
                None if self.events.playing => Some(Val::Null),
                None => None,
            },
            "DialogCreate" => {
                self.told.dialogs.push(Dialog::default());
                Some(Val::Dialog(self.told.dialogs.len() - 1))
            }
            "DialogAddButton" | "DialogAddQuitButton" => {
                let Some(d) = dialog else {
                    self.note(line, "which dialog isn't known without the game");
                    return Some(None);
                };
                let says = text(if name == "DialogAddButton" { 1 } else { 2 }).unwrap_or_else(|| "?".into());
                self.told.buttons.push((d, says));
                let b = self.told.buttons.len() - 1;
                self.told.dialogs[d].buttons.push(b);
                self.window(d, line);
                Some(Val::Button(b))
            }
            "DialogSetMessage" | "DialogClear" | "DialogDestroy" | "DialogDisplay" => {
                let of = if name == "DialogDisplay" { v.get(1).cloned().flatten() } else { first };
                let Some(Val::Dialog(d)) = of else {
                    if of.is_none() {
                        self.note(line, "which dialog isn't known without the game");
                    }
                    return Some(None);
                };
                let viewer = self.defs.viewer().unwrap_or(0);
                match name {
                    "DialogSetMessage" => {
                        self.told.dialogs[d].message = text(1).unwrap_or_else(|| "?".into());
                        let (_, context) = self.window(d, line);
                        self.says(context, self.told.dialogs[d].message.clone(), line);
                    }
                    "DialogDisplay" => match (v.first(), v.get(2)) {
                        (Some(Some(Val::Player(p))), _) if *p != viewer => {}
                        (Some(Some(Val::Player(_))), Some(Some(Val::Bool(true)))) => self.display(d, line),
                        (Some(Some(Val::Player(_))), Some(Some(Val::Bool(false)))) => self.hide(d),
                        _ => self.note(line, "whose dialog isn't known without the game: not shown here"),
                    },
                    _ => {
                        self.hide(d);
                        self.told.dialogs[d] = Dialog::default();
                    }
                }
                None
            }
            _ if name.starts_with("TriggerRegister") => return Some(self.register(name, v, line)),
            _ => return None,
        })
    }

    fn op(&mut self, frame: &Key, what: What, line: usize) {
        self.out.ops.push(Op { frame: frame.clone(), what, line: self.here(line), name: "DialogDisplay".into(), top: self.top, by: self.cause.clone(), said: Vec::new() });
    }

    fn says(&mut self, context: i64, text: String, line: usize) {
        let of = self.same(&by_name("ScriptDialogText", context));
        self.op(&of, What::Set(Set::Text(text)), line);
    }

    fn frame_made(&mut self, name: &str, parent: Key, context: i64, line: usize) -> Key {
        self.made += 1;
        let key = format!("#{}", self.made);
        self.op(&key, What::Made(Of::Named(name.into(), false), name.into(), Some(parent), context), line);
        key
    }

    /// A dialog's window, made if there's none: its frame, its context.
    fn window(&mut self, d: usize, line: usize) -> (Key, i64) {
        if let Some(w) = &self.told.dialogs[d].frame {
            return w.clone();
        }
        let context = self.told.windows;
        self.told.windows += 1;
        let key = self.frame_made("ScriptDialog", frames::GAME_UI.into(), context, line);
        self.op(&key, What::Visible(false), line);
        let says = self.told.dialogs[d].message.clone();
        self.says(context, says, line);
        self.told.dialogs[d].frame = Some((key.clone(), context));
        (key, context)
    }

    /// Shown, its buttons made; another shown before is gone.
    fn display(&mut self, d: usize, line: usize) {
        if self.told.dialogs[d].shown {
            return;
        }
        for other in (0..self.told.dialogs.len()).filter(|o| *o != d && self.told.dialogs[*o].shown).collect::<Vec<_>>() {
            self.hide(other);
        }
        let (key, _) = self.window(d, line);
        let mut all = Vec::new();
        for b in self.told.dialogs[d].buttons.clone() {
            // (The buttons' are counted from 1.)
            self.told.frames += 1;
            let context = self.told.frames;
            let frame = self.frame_made("ScriptDialogButton", key.clone(), context, line);
            let of = self.same(&by_name("ScriptDialogButtonText", context));
            self.op(&of, What::Set(Set::Text(self.told.buttons[b].1.clone())), line);
            all.push((frame, b));
        }
        self.op(&key, What::Dialog(all), line);
        self.told.dialogs[d].shown = true;
    }

    fn hide(&mut self, d: usize) {
        if !std::mem::take(&mut self.told.dialogs[d].shown) {
            return;
        }
        if let Some((key, _)) = self.told.dialogs[d].frame.take() {
            self.op(&key, What::Destroyed, 0);
        }
    }

    fn register(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Val> {
        let trigger = match v.first() {
            Some(Some(Val::Trigger(t))) => *t,
            Some(Some(Val::Null)) => return Some(Val::Null),
            _ => {
                self.note(line, "which trigger isn't known without the game");
                return None;
            }
        };
        let event = v.iter().flatten().find_map(|v| if let Val::Const(i) = v { Some(*i) } else { None });
        let player = v.iter().flatten().find_map(|v| if let Val::Player(p) = v { Some(*p) } else { None });
        let unit = v.iter().flatten().find_map(|v| if let Val::Unit(u) = v { Some(*u) } else { None });
        let mut called = name.trim_start_matches("TriggerRegister").to_string();
        let by = match (name, v) {
            ("TriggerRegisterPlayerEvent", _) if event.and_then(key).is_some() => {
                let event = event?;
                called = key(event)?.into();
                By::Key(event)
            }
            ("TriggerRegisterPlayerChatEvent", [_, _, Some(Val::Text(t)), Some(Val::Bool(exact))]) => {
                called = format!("chat {}{}", if t.is_empty() { "anything".into() } else { format!("\"{t}\"") }, if *exact { " exactly" } else { "" });
                By::Chat(t.clone(), *exact)
            }
            ("TriggerRegisterDialogEvent", [_, Some(Val::Dialog(d))]) => {
                called = "a dialog's button".into();
                By::Dialog(*d)
            }
            ("TriggerRegisterDialogButtonEvent", [_, Some(Val::Button(b))]) => {
                called = format!("the button \"{}\"", self.told.buttons[*b].1);
                By::Button(*b)
            }
            ("TriggerRegisterVariableEvent", [_, Some(Val::Text(var)), Some(Val::Const(op)), Some(limit)]) if limit.real().is_some() => {
                // (A library's private one as the build has it.)
                let var = var.replace("__", ".");
                if self.declared.get(&var).is_none_or(|d| d.1.type_name != "real" || d.1.is_array) {
                    self.note(line, &format!("{var} isn't a real variable: its trigger never runs"));
                    return Some(Val::Null);
                }
                called = format!("{var} set");
                By::Variable(var, *op, limit.real()?)
            }
            ("TriggerRegisterPlayerStateEvent", [_, Some(Val::Player(p)), Some(Val::Const(state)), Some(Val::Const(op)), Some(limit)]) if limit.real().is_some() => {
                let limit = limit.real()?;
                let named = self.globals.iter().filter(|(n, v)| n.starts_with("PLAYER_STATE_") && **v == Some(Val::Const(*state))).map(|(n, _)| n).min();
                let is = ["<", "<=", "=", ">=", ">", "!="].get(*op as usize).unwrap_or(&"?");
                called = format!("{} {is} {limit}", named.map_or("a player's state", |n| n.trim_start_matches("PLAYER_STATE_")));
                By::State(*p, *state, *op, limit)
            }
            ("TriggerRegisterDeathEvent", [_, Some(of @ Val::Tree(_))]) => By::Any(Some(format!("{of:?}")), Some(WIDGET_DEATH)),
            _ => {
                // A filter's nothing of what it's of.
                let of: Option<Vec<String>> = v[1..].iter().filter(|v| !matches!(v, Some(Val::Code(_)))).map(|v| Some(format!("{:?}", v.as_ref()?))).collect();
                let plain = matches!(name, "TriggerRegisterPlayerUnitEvent" | "TriggerRegisterGameEvent" | "TriggerRegisterPlayerEvent");
                if let Some(e) = event.filter(|_| name != "TriggerRegisterPlayerStateEvent" && name != "TriggerRegisterGameStateEvent" && name != "TriggerRegisterUnitStateEvent") {
                    let named = self.globals.iter().filter(|(n, v)| n.starts_with("EVENT_") && **v == Some(Val::Const(e))).map(|(n, _)| n).min();
                    called = named.cloned().unwrap_or_else(|| format!("{called} {e}"));
                }
                // Units aren't known: one's event isn't another's.
                let same = if plain { player.map_or(Some(String::new()), |p| Some(p.to_string())) } else { of.map(|of| of.join(" ")) };
                let placed = self.region_heard(name, v).or_else(|| self.limit_heard(name, v, line));
                if placed.is_some() && v.get(1) == Some(&Some(Val::Null)) {
                    return Some(Val::Null);
                }
                By::Any(same, event.or(placed))
            }
        };
        let line = self.here(line);
        let nth = self.told.others.len();
        self.told.others.push(Other { trigger, by, player, unit, name: called, line, nth });
        Some(Val::Event(0))
    }

    /// Those told, in the order they're registered.
    fn who(&self, is: impl Fn(&Other) -> bool) -> Vec<Other> {
        let there = |o: &&Other| !self.events.gone(o.trigger);
        self.told.others.iter().filter(there).filter(|o| is(o)).cloned().collect()
    }

    fn event(&self, id: Option<i64>, player: Option<i64>, data: Vec<(&'static str, Val)>) -> Event {
        let mut data = data;
        data.extend(id.map(|i| ("GetTriggerEventId", Val::Const(i))));
        data.extend(player.map(|p| ("GetTriggerPlayer", Val::Player(p))));
        let mut e = Event::default();
        e.data = data;
        e
    }

    /// A global set: its triggers run here, if it's another now.
    pub(super) fn varied(&mut self, name: &str, was: Option<Val>, line: usize) {
        let name = self.global(name);
        let (Some(Some(now)), was) = (self.globals.get(&name).map(|v| v.as_ref().and_then(Val::real)), was.and_then(|v| v.real())) else { return };
        if Some(now) == was {
            return;
        }
        for o in self.who(|o| matches!(&o.by, By::Variable(n, op, limit) if *n == name && holds(*op, now, *limit))) {
            let e = self.event(Some(VARIABLE), None, vec![("GetTriggerPlayer", Val::Null)]);
            self.run_within(&o.name, o.trigger, line, e);
            self.line = line;
        }
    }

    /// A player's state set: its triggers whose limit holds run here.
    pub(super) fn state_is(&mut self, player: i64, state: i64, is: &dyn Fn(i64, f64) -> bool, line: usize) {
        for o in self.who(|o| matches!(&o.by, By::State(p, s, op, limit) if (*p, *s) == (player, state) && is(*op, *limit))) {
            let e = self.event(Some(STATE), Some(player), vec![("GetEventPlayerState", Val::Const(state))]);
            self.run_within(&o.name, o.trigger, line, e);
            self.line = line;
        }
    }

    /// Has a global triggers of its own?
    pub(super) fn varies(&self, name: &str) -> bool {
        let name = self.global(name);
        !self.scopes.last().is_some_and(|s| s.vars.contains_key(&name)) && self.told.others.iter().any(|o| matches!(&o.by, By::Variable(n, ..) if *n == name))
    }

    /// What the player did with no frame, its triggers run; why nothing is.
    pub(super) fn asked(&mut self, a: &Act) -> Option<&'static str> {
        let me = self.defs.viewer().unwrap_or(0);
        let mut told = Vec::new();
        match a.act.as_str() {
            "key" => {
                let event = a.value as i64;
                for o in self.who(|o| o.by == By::Key(event) && o.player == Some(me)) {
                    told.push((o, self.event(Some(event), Some(me), Vec::new())));
                }
            }
            "chat" => {
                let said = a.text.to_ascii_lowercase();
                let hears = |o: &Other| match &o.by {
                    By::Chat(t, true) => said == t.to_ascii_lowercase(),
                    By::Chat(t, false) => said.contains(&t.to_ascii_lowercase()),
                    _ => false,
                };
                for o in self.who(|o| o.player == Some(me) && hears(o)) {
                    let By::Chat(matched, _) = &o.by else { continue };
                    let data = vec![("GetEventPlayerChatString", Val::Text(a.text.clone())), ("GetEventPlayerChatStringMatched", Val::Text(matched.clone()))];
                    told.push((o.clone(), self.event(Some(CHAT), Some(me), data)));
                }
            }
            "select" => {
                let u = a.value as usize;
                if !self.there_is(u) {
                    return Some("it isn't there");
                }
                self.click_unit(u);
            }
            // With those there are, or no more of them (Shift and a click).
            "add" => {
                let u = a.value as usize;
                if !self.there_is(u) {
                    return Some("it isn't there");
                }
                self.first_too();
                let on = !self.units.has(u);
                if !self.ask(u, on) {
                    return Some(if on { "twelve are selected, or it's not the player's" } else { "it isn't selected" });
                }
            }
            // Its button in the panel: its kind's turn, then it alone.
            "turn" => {
                let u = a.value as usize;
                if !self.units.has(u) {
                    return Some("it isn't selected");
                }
                if !self.turn_to(u) {
                    self.click_unit(u);
                }
            }
            // A button of the card, pointed at something or not.
            "command" => return self.commanded(&a.text),
            // A button of the inventory.
            "slot" => return self.handled(&a.text),
            // Tab.
            "next" => self.next_turn(),
            "button" => {
                let b = a.value as usize;
                let Some((d, _)) = self.told.buttons.get(b).cloned() else { return Some("it isn't there") };
                if !self.told.dialogs[d].shown || !self.told.dialogs[d].buttons.contains(&b) {
                    return Some("its dialog isn't shown");
                }
                self.hide(d);
                for o in self.who(|o| o.by == By::Dialog(d)) {
                    let data = vec![("GetClickedButton", Val::Button(b)), ("GetClickedDialog", Val::Dialog(d))];
                    told.push((o, self.event(Some(DIALOG), Some(me), data)));
                }
                for o in self.who(|o| o.by == By::Button(b)) {
                    told.push((o, self.event(Some(DIALOG_BUTTON), Some(me), Vec::new())));
                }
            }
            _ => {
                let Some(of) = self.rows().into_iter().find(|r| id(r) == a.text).map(|r| r.1) else { return Some("the code registers it no more") };
                let all = match &of.by {
                    By::Any(Some(_), _) => self.who(|o| o.name == of.name && o.by == of.by),
                    _ => vec![of],
                };
                for o in all {
                    let By::Any(_, event) = o.by else { continue };
                    // The unit's it's of, else the one selected (a player's
                    // units': if it's one of them).
                    let mine = |u: &usize| matches!(event, Some(24 | 25)) || o.player.is_none() || self.owner(*u) == o.player;
                    // (One come in a unit's range isn't it.)
                    let near = o.name == "UnitInRange";
                    let unit = o.unit.filter(|_| !near).or(self.focused().filter(mine).filter(|u| !near || o.unit != Some(*u)));
                    let mut e = self.event(event, o.player, unit.map(|u| super::units::of_unit(event, &o.name, u)).unwrap_or_default());
                    e.made = true;
                    e.data.extend(self.region_of(o.nth).map(|r| ("GetTriggeringRegion", r)));
                    told.push((o, e));
                }
            }
        }
        for (o, e) in told {
            self.run_trigger(&o.name, o.trigger, o.line, Some(&e));
        }
        None
    }

    /// What's told of a unit: its player's triggers, its own run here.
    pub(super) fn tell_of_unit(&mut self, any: i64, own: i64, u: usize, e: Event, line: usize) {
        let owner = self.owner(u);
        let is = |o: &Other| match o.by {
            By::Any(_, Some(event)) => event == any && o.player == owner || event == own && o.unit == Some(u),
            _ => false,
        };
        for o in self.who(is) {
            let By::Any(_, Some(id)) = o.by else { continue };
            let mut e = e.clone();
            e.data.push(("GetTriggerEventId", Val::Const(id)));
            self.run_within(&o.name, o.trigger, line, e);
            self.line = line;
        }
    }

    /// What's told of a destructable: its own triggers run here.
    pub(super) fn tell_widget(&mut self, t: usize, event: i64, line: usize) {
        let is = Val::Tree(t);
        let of = format!("{is:?}");
        for o in self.who(|o| matches!(&o.by, By::Any(Some(w), Some(e)) if *e == event && *w == of)) {
            let e = self.event(Some(event), None, vec![("GetTriggerWidget", is.clone()), ("GetTriggerDestructable", is.clone())]);
            self.run_within(&o.name, o.trigger, line, e);
            self.line = line;
        }
    }

    /// A unit selected or let go: its triggers run.
    pub(super) fn tell_picked(&mut self, picked: (usize, bool), e: &Event) {
        let of = |o: &Other| if let By::Any(_, event) = o.by { Self::selects(picked, event, o.unit) } else { None };
        let me = self.defs.viewer();
        for o in self.who(|o| of(o).is_some() && (o.player.is_none() || o.player == me)) {
            let mut e = e.clone();
            e.data.iter_mut().filter(|d| d.0 == "GetTriggerEventId").for_each(|d| d.1 = of(&o).map_or(Val::Null, Val::Const));
            self.run_trigger(&o.name, o.trigger, o.line, Some(&e));
        }
    }

    /// The events registered, the same of other players (or none's) as
    /// one: which of its name, the viewer's if it's there, how many.
    fn rows(&self) -> Vec<(usize, Other, usize)> {
        let me = self.defs.viewer().unwrap_or(0);
        let mut out: Vec<(usize, Other, usize)> = Vec::new();
        for o in self.who(|_| true) {
            let same = |r: &(usize, Other, usize)| r.1.trigger == o.trigger && r.1.line == o.line && r.1.name == o.name && r.1.player.is_some() && o.player.is_some() && r.1.player != o.player;
            if let Some(r) = out.iter_mut().find(|r| same(r)) {
                r.2 += 1;
                if o.player == Some(me) {
                    r.1 = o;
                }
                continue;
            }
            let nth = out.iter().filter(|r| r.1.name == o.name).count();
            out.push((nth, o, 1));
        }
        out
    }

    /// They, for the page: what makes each come.
    pub(super) fn heard(&self) -> Vec<Value> {
        let me = self.defs.viewer().unwrap_or(0);
        let of = |r: (usize, Other, usize)| {
            let act = match &r.1.by {
                By::Key(_) | By::Chat(..) if r.1.player != Some(me) => Value::Null,
                By::Key(e) => json!({"act": "key", "value": e}),
                By::Chat(t, _) => json!({"act": "chat", "text": t}),
                By::Any(..) => json!({"act": "event", "text": id(&r)}),
                _ => Value::Null,
            };
            json!({"name": r.1.name, "line": r.1.line, "functions": self.names(r.1.trigger), "player": r.1.player, "players": r.2, "act": act})
        };
        self.rows().into_iter().map(of).collect()
    }

    /// The dialogs shown, for the page.
    pub(super) fn dialogs(&self) -> Vec<Value> {
        let button = |b: &usize| json!({"text": self.told.buttons[*b].1, "act": {"act": "button", "value": b}});
        self.told.dialogs.iter().filter(|d| d.shown).map(|d| json!({"message": d.message, "buttons": d.buttons.iter().map(button).collect::<Vec<_>>()})).collect()
    }

    /// What was done, for the page.
    pub(super) fn did(&self, a: &Act) -> Option<String> {
        Some(match a.act.as_str() {
            "key" => key(a.value as i64)?.into(),
            "chat" => format!("said \"{}\"", a.text),
            "button" => format!("the button \"{}\"", self.told.buttons.get(a.value as usize)?.1),
            "select" => format!("{} selected", self.unit_name(a.value as usize)),
            "add" => format!("{} with Shift", self.unit_name(a.value as usize)),
            "turn" => format!("{}'s button", self.unit_name(a.value as usize)),
            "next" => "Tab".into(),
            "command" | "slot" => self.defs.map()?.said_of(&a.text),
            "event" => a.text.split('#').next()?.into(),
            _ => return None,
        })
    }
}

/// What an event made to come is named by between one run and another.
fn id(r: &(usize, Other, usize)) -> String {
    format!("{}#{}", r.1.name, r.0 + 1)
}
