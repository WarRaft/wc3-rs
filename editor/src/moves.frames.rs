//! What a frame's asked (`BlzFrameGetWidth`, `BlzFrameGetText` ...): what
//! the code has set of it, what its definition says, what any has at
//! first; of the game's own frames, what they are as a map starts
//! ([`super::own`]). None: what isn't known without the game. Checked against the game
//! (`made.test.rs`, the map's `AskDefinitions`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fdf_rs::defs::{Frame, Library, is_a};
use fdf_rs::layout::{self, Node, What as Is};
use wc3_server::game::Game;

use super::own::{OWN, Own};
use super::{DEEP, Key, Of, Op, Run, Set, Val, What, by_name};

/// What frames are made of is read from: the game's FDF files, the map's
/// by their TOCs, `typed` as they're typed (by the game's names for them).
#[derive(Clone, Copy)]
pub struct Files<'a> {
    pub game: &'a Game,
    pub map: &'a crate::console::Map,
    pub typed: &'a HashMap<String, String>,
    /// The unit shown.
    pub unit: Option<usize>,
}

/// The definitions, read when one's first asked for.
pub(super) struct Defs<'a> {
    files: Option<Files<'a>>,
    tocs: Vec<String>,
    read: RefCell<Option<Library>>,
    /// What's made of each, its root first: as [`crate::made`] lays it out,
    /// then what the game makes itself.
    made: RefCell<HashMap<Of, Rc<Vec<Node>>>>,
    index: RefCell<Index>,
}

impl<'a> Defs<'a> {
    pub(super) fn new(files: Option<Files<'a>>, tocs: Vec<String>) -> Defs<'a> {
        Defs { files, tocs, read: RefCell::default(), made: RefCell::default(), index: RefCell::default() }
    }

    /// Whose screen it is.
    pub(super) fn viewer(&self) -> Option<i64> {
        self.files.map(|f| i64::from(f.map.viewer))
    }

    pub(super) fn map(&self) -> Option<&'a crate::console::Map> {
        self.files.map(|f| f.map)
    }

    /// Another TOC the code loads.
    pub(super) fn toc(&mut self, path: &str) {
        if !self.tocs.iter().any(|t| t.eq_ignore_ascii_case(path)) {
            self.tocs.push(path.into());
            (self.read, self.made, self.index) = Default::default();
        }
    }

    fn nodes(&self, of: &Of) -> Rc<Vec<Node>> {
        if let Some(n) = self.made.borrow().get(of) {
            return n.clone();
        }
        let mut read = self.read.borrow_mut();
        let lib = read.get_or_insert_with(|| {
            let mut lib = self.files.map(|f| f.map.lib.clone()).unwrap_or_default();
            if let Some(f) = self.files {
                self.tocs.iter().for_each(|t| {
                    crate::made::read_toc(&mut lib, f.game, f.typed, t);
                });
            }
            lib
        });
        let nodes = crate::made::definition(lib, of).0.map(|f| layout::layout(lib, &Rc::new(f), None, &|_, _, _| [0.0; 2]));
        let mut nodes = nodes.unwrap_or_default();
        let mut i = 0;
        while i < nodes.len() {
            let Is::Frame(f) = nodes[i].what.clone() else {
                i += 1;
                continue;
            };
            for (part, kind, shown) in own(&f.kind) {
                if part.is_empty() || f.prop(part).is_none() {
                    let what = Is::Frame(Rc::new(Frame { kind: (*kind).into(), name: String::new(), copied: true, inherits: None, chain: Vec::new(), props: Vec::new(), art: Vec::new(), children: Vec::new(), ..(*f).clone() }));
                    let part = (!part.is_empty()).then(|| (*part).to_string());
                    nodes.push(Node { parent: Some(i), what, part, shown: *shown, points: Vec::new(), size: if *kind == "SCROLLBAR" { [OWN_BAR, 0.0] } else { [0.0; 2] }, rect: None });
                }
            }
            i += 1;
        }
        let nodes = Rc::new(nodes);
        self.made.borrow_mut().insert(of.clone(), nodes.clone());
        nodes
    }

    /// One of the game's own in the definition it's made of: its, or the
    /// nearest's it's in.
    fn defined(&self, own: usize) -> Option<(Rc<Vec<Node>>, usize)> {
        let o = &OWN.0[own];
        let mut up = Some(own);
        while let Some(i) = up.filter(|_| !o.name.is_empty()) {
            let a: &Own = &OWN.0[i];
            if !a.name.is_empty() {
                let nodes = self.nodes(&Of::Named(a.name.into(), a.simple));
                if let Some(at) = nodes.iter().position(|n| n.name() == Some(o.name)) {
                    return Some((nodes, at));
                }
            }
            up = a.parent;
        }
        None
    }

    /// The text a definition's frame says: a button's, its text's frame's.
    fn said_text(&self, nodes: &[Node], at: usize) -> String {
        let part = |part: &str| nodes.iter().find(|n| n.parent == Some(at) && n.part.as_deref() == Some(part));
        let control = matches!(&nodes[at].what, Is::Frame(f) if is_a(&f.kind, "CONTROL"));
        self.text(["ButtonText", "NormalText"].into_iter().find_map(part).filter(|_| control).unwrap_or(&nodes[at]))
    }

    /// A text's words: by a `StringList`'s name, or as they are.
    fn text(&self, n: &Node) -> String {
        self.read.borrow().as_ref().and_then(|l| layout::shown_text(l, n)).unwrap_or_default().into()
    }
}

/// A frame made with another, by its place in it ([`Defs::nodes`]): of
/// what `#3` is made, `#3.2`.
pub(crate) fn part_key(made: &str, at: usize) -> Key {
    if at == 0 { made.into() } else { format!("{made}.{at}") }
}

/// The parts the game gives a level of their own, in the order it does:
/// under their control, over all in it.
const LEVELS: [(&str, i64); 8] = [
    ("ControlBackdrop", -1),
    ("ControlPushedBackdrop", -1),
    ("ControlDisabledBackdrop", -1),
    ("ControlDisabledPushedBackdrop", -1),
    ("ControlMouseOverHighlight", 9750),
    ("ControlFocusHighlight", 9750),
    ("CheckBoxCheckHighlight", 9750),
    ("CheckBoxDisabledCheckHighlight", 9750),
];

/// The width or height (`k` 1) a definition says.
fn said_side(n: &Node, k: usize) -> Option<f64> {
    let said = n.prop(["Width", "Height"][k])?.numbers().first().copied()?;
    Some((f64::from(said) * 1e6).round() / 1e6)
}

/// A frame's level as it's made, its place among those of it.
fn level(n: &Node) -> (i64, usize) {
    n.part.as_deref().and_then(|p| LEVELS.iter().position(|l| l.0 == p)).map_or((0, 0), |i| (LEVELS[i].1, i))
}

/// How wide a scroll bar the game makes itself is.
const OWN_BAR: f32 = 0.03;

/// What the game makes itself in a control with no such part said (or
/// always, ""): its kind, shown or not.
fn own(kind: &str) -> &'static [(&'static str, &'static str, bool)] {
    let of = |k: &str| is_a(kind, k);
    match () {
        () if of("TEXTBUTTON") => &[("ButtonText", "TEXT", true)],
        () if of("SCROLLBAR") => &[("SliderThumbButtonFrame", "BUTTON", true), ("ScrollBarIncButtonFrame", "BUTTON", true), ("ScrollBarDecButtonFrame", "BUTTON", true)],
        () if of("SLIDER") => &[("SliderThumbButtonFrame", "BUTTON", true)],
        () if of("TEXTAREA") => &[("TextAreaScrollBar", "SCROLLBAR", false)],
        () if of("LISTBOX") => &[("ListBoxScrollBar", "SCROLLBAR", false), ("", "LISTFRAME", true)],
        () if of("DIALOG") => &[("DialogBackdrop", "BACKDROP", true)],
        () if of("POPUPMENU") => &[("", "TEXTBUTTON", true), ("", "BUTTON", true)],
        // (Its text's, its selection's, its cursor's.)
        () if of("EDITBOX") => &[("", "SCROLLFRAME", true), ("", "TEXT", false), ("", "HIGHLIGHT", false), ("", "TEXT", false)],
        () if kind == "SCROLLFRAME" => &[("", "TEXT", true), ("", "TEXT", false), ("", "HIGHLIGHT", false), ("", "TEXT", false), ("", "HIGHLIGHT", false)],
        () => &[],
    }
}

/// A frame the code made, or one made with it: the call that made it, its
/// place in what's made.
struct Place {
    op: usize,
    nodes: Rc<Vec<Node>>,
    at: usize,
}

/// The frames made, by how code names them, and the calls that made them.
#[derive(Default)]
struct Index {
    upto: usize,
    /// In the order they were made.
    named: HashMap<Key, Vec<Key>>,
    made: HashMap<Key, usize>,
}

impl Place {
    fn node(&self) -> &Node {
        &self.nodes[self.at]
    }
}

/// The game's own root of the simple frames made in its UI.
const CONSOLE: &str = "BlzGetFrameByName(\"ConsoleUI\", 0)";
pub(super) const GAME_UI: &str = "BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)";

impl Run<'_> {
    /// One of the game's own that the map's initialization has none of.
    pub(super) fn late(&self, f: &Key) -> bool {
        self.of_game(f).is_some_and(|o| OWN.0[o].late)
    }

    /// One of the game's own frames, its place in [`OWN`].
    fn of_game(&self, f: &Key) -> Option<usize> {
        self.defs.files?;
        OWN.1.get(f).copied().filter(|_| !f.starts_with('#'))
    }

    /// A String or Texture of the game's own simple frames.
    fn own_art(&self, f: &Key) -> bool {
        let Some((name, context)) = f.strip_prefix("BlzGetFrameByName(\"").and_then(|f| f.strip_suffix(')')?.split_once("\", ")) else { return false };
        self.defs.files.is_some()
            && OWN.0.iter().filter(|o| o.simple && !o.name.is_empty() && o.context.is_some_and(|c| c.to_string() == context)).any(|o| {
                let nodes = self.defs.nodes(&Of::Named(o.name.into(), true));
                nodes.iter().any(|n| matches!(n.what, Is::Art(_)) && n.name() == Some(name))
            })
    }

    /// Is a frame a simple one, and its level as it's made.
    fn family(&self, f: &Key) -> Option<(bool, i64)> {
        if let Some(p) = self.place(f) {
            return Some((matches!(&p.node().what, Is::Frame(f) if is_a(&f.kind, "SIMPLEFRAME")), level(p.node()).0));
        }
        self.of_game(f).map(|o| (OWN.0[o].simple, OWN.0[o].level))
    }

    /// What a frame put in `to` is in: a simple one in the GameUI, ConsoleUI.
    fn put_in(&self, simple: bool, to: &Key) -> Key {
        let to = self.same(to);
        if simple && to == GAME_UI { CONSOLE.into() } else { to }
    }

    /// The names of the frames made, and the calls that made them, up to
    /// now.
    fn frames(&self) -> std::cell::RefMut<'_, Index> {
        let mut index = self.defs.index.borrow_mut();
        for (at, o) in self.out.ops.iter().enumerate().skip(index.upto) {
            let What::Made(of, name, _, context) = &o.what else { continue };
            index.made.insert(o.frame.clone(), at);
            for (i, n) in self.defs.nodes(of).iter().enumerate().skip(1) {
                if let Some(name) = n.name().filter(|n| !n.is_empty()) {
                    index.named.entry(by_name(name, *context)).or_default().push(part_key(&o.frame, i));
                }
            }
            index.named.entry(by_name(name, *context)).or_default().push(o.frame.clone());
        }
        index.upto = self.out.ops.len();
        index
    }

    /// A frame by one name: one the code made is by when it was, one made
    /// with it by its place in it; of those of a name the last there is.
    pub(super) fn same(&self, f: &Key) -> Key {
        if !f.starts_with("BlzGetFrameByName(") {
            return f.clone();
        }
        let Some(all) = self.frames().named.get(f).cloned() else {
            return self.of_game(f).map_or_else(|| f.clone(), |o| OWN.0[o].key.clone());
        };
        all.iter().rev().find(|k| self.there(k)).unwrap_or(f).clone()
    }

    /// Is a frame not destroyed, nor one it's in?
    pub(super) fn there(&self, f: &Key) -> bool {
        let gone: HashSet<&Key> = self.out.ops.iter().filter(|o| o.what == What::Destroyed).map(|o| &o.frame).collect();
        if gone.is_empty() {
            return true;
        }
        let mut up = Some(f.clone());
        for _ in 0..DEEP {
            let Some(f) = up else { break };
            if gone.contains(&f) {
                return false;
            }
            // (A String's or Texture's frame: the game gives none.)
            let art = self.place(&f).filter(|p| matches!(p.node().what, Is::Art(_)));
            up = match art {
                Some(p) => p.node().parent.map(|i| part_key(&self.out.ops[p.op].frame, i)),
                None => if let Some(Val::Frame(p)) = self.parent(&f) { Some(p) } else { None },
            };
        }
        true
    }

    /// Where a frame ([`Run::same`]) is in what the code made; None: the
    /// game's own, or of no definition read.
    fn place(&self, f: &Key) -> Option<Place> {
        let (root, at) = f.split_once('.').map_or((f.as_str(), 0), |(r, i)| (r, i.parse().unwrap_or(0)));
        let op = *self.frames().made.get(root).filter(|_| f.starts_with('#'))?;
        let What::Made(of, ..) = &self.out.ops[op].what else { return None };
        let nodes = self.defs.nodes(of);
        (at < nodes.len()).then_some(Place { op, nodes, at })
    }

    /// What a frame the code made, or one in it, is defined as.
    pub(super) fn definition_of(&self, f: &Key) -> Option<Is> {
        self.place(f).map(|p| p.node().what.clone())
    }

    /// A frame's children, in the game's order: those of its family (the
    /// simple ones', the others'), the others' by their levels, one put
    /// after those of its level; whether there may be more after. None:
    /// not all known.
    fn children(&self, f: &Key) -> Option<(Vec<Key>, bool)> {
        let place = self.place(f);
        let (family, mut all, more): (bool, Vec<(i64, Key)>, bool) = if let Some(place) = &place {
            let Is::Frame(def) = &place.node().what else { return Some((Vec::new(), false)) };
            // What the game makes in these of their parts isn't measured.
            let with = |p: &str| def.prop(p).is_some();
            if ["MENU", "CHATDISPLAY", "TIMERTEXT"].iter().any(|k| is_a(&def.kind, k)) || ["EditTextFrame", "PopupTitleFrame", "PopupArrowFrame", "PopupMenuFrame", "ListBoxBorder", "ListBoxScrollBar"].into_iter().any(with) {
                return None;
            }
            let simple = |n: &Node| matches!(&n.what, Is::Frame(f) if is_a(&f.kind, "SIMPLEFRAME"));
            let family = simple(place.node());
            let root = &self.out.ops[place.op].frame;
            let mut all: Vec<(i64, usize, Key)> = place.nodes.iter().enumerate().filter(|(_, n)| n.parent == Some(place.at) && matches!(n.what, Is::Frame(_)) && simple(n) == family).map(|(i, n)| (level(n).0, level(n).1, part_key(root, i))).collect();
            all.sort_by_key(|c| (c.0, c.1));
            (family, all.into_iter().map(|c| (c.0, c.2)).collect(), false)
        } else if self.own_art(f) {
            return Some((Vec::new(), false));
        } else {
            let o = &OWN.0[self.of_game(f)?];
            (o.simple, o.children.iter().filter(|c| !o.more || !OWN.0[**c].late).map(|c| (OWN.0[*c].level, OWN.0[*c].key.clone())).collect(), o.more)
        };
        // Those put among what the game puts after: their places not known.
        let mut after_all: Vec<Key> = Vec::new();
        let put = |all: &mut Vec<(i64, Key)>, after_all: &mut Vec<Key>, level: i64, c: Key| {
            let before = all.iter().position(|a| a.0 > level).filter(|_| !family);
            match before {
                None if more => after_all.push(c),
                at => all.insert(at.unwrap_or(all.len()), (level, c)),
            }
        };
        let mut levels: HashMap<Key, i64> = HashMap::new();
        for (at, o) in self.out.ops.iter().enumerate() {
            let c = || self.same(&o.frame);
            let after = place.as_ref().is_none_or(|p| at > p.op);
            match &o.what {
                What::Set(Set::Level(to)) => {
                    let c = c();
                    levels.insert(c.clone(), *to);
                    let here = all.len() + after_all.len();
                    if !family {
                        all.retain(|a| a.1 != c);
                        after_all.retain(|a| *a != c);
                    }
                    if all.len() + after_all.len() < here {
                        put(&mut all, &mut after_all, *to, c);
                    }
                }
                What::Made(of, _, parent, _) if after => {
                    let parent = parent.as_ref()?;
                    if ![false, true].iter().any(|s| self.put_in(*s, parent) == *f) {
                        continue;
                    }
                    let nodes = self.defs.nodes(of);
                    let Some(n) = nodes.first() else {
                        // No definition: the game makes nothing.
                        self.defs.files?;
                        continue;
                    };
                    let simple = matches!(&n.what, Is::Frame(f) if is_a(&f.kind, "SIMPLEFRAME"));
                    if simple == family && self.put_in(simple, parent) == *f {
                        put(&mut all, &mut after_all, 0, c());
                    }
                }
                What::Parent(p) if after => {
                    let c = c();
                    let here = self.put_in(family, p) == *f;
                    match all.iter().any(|a| a.1 == c) || after_all.contains(&c) {
                        true if !here => {
                            all.retain(|a| a.1 != c);
                            after_all.retain(|a| *a != c);
                        }
                        false if here => {
                            let (simple, level) = self.family(&c)?;
                            if simple == family {
                                let level = levels.get(&c).copied().unwrap_or(level);
                                put(&mut all, &mut after_all, level, c);
                            }
                        }
                        _ => {}
                    }
                }
                What::Destroyed => {
                    let c = c();
                    all.retain(|a| a.1 != c);
                    after_all.retain(|a| *a != c);
                }
                _ => {}
            }
        }
        Some((all.into_iter().map(|a| a.1).collect(), more))
    }

    fn parent(&self, f: &Key) -> Option<Val> {
        let simple = || self.family(f).is_some_and(|f| f.0);
        let put = self.out.ops.iter().rev().find_map(|o| if let What::Parent(p) = &o.what && self.same(&o.frame) == *f { Some(p.clone()) } else { None });
        if let Some(p) = put {
            return Some(Val::Frame(self.put_in(simple(), &p)));
        }
        if let Some(o) = self.out.ops.iter().find(|o| o.frame == *f && matches!(o.what, What::Made(..))) {
            return if let What::Made(_, _, p, _) = &o.what { p.as_ref().map(|p| Val::Frame(self.put_in(simple(), p))) } else { None };
        }
        if let Some(o) = self.of_game(f) {
            return Some(OWN.0[o].parent.map_or(Val::Null, |p| Val::Frame(OWN.0[p].key.clone())));
        }
        if self.own_art(f) {
            return Some(Val::Null);
        }
        let p = self.place(f)?;
        // (A String's, a Texture's: the game gives none.)
        if matches!(p.node().what, Is::Art(_)) {
            return Some(Val::Null);
        }
        Some(Val::Frame(part_key(&self.out.ops[p.op].frame, p.node().parent?)))
    }

    /// Is a simple frame shown, as [`crate::console::show`] has it.
    fn simple_shown(&self, f: &Key) -> Option<bool> {
        let simple = |k: &Key| self.family(k).is_some_and(|f| f.0);
        let up = |k: &Key| if let Some(Val::Frame(p)) = self.parent(k) { Some(self.same(&p)).filter(simple) } else { None };
        // It and those it's in, itself first; None: not known.
        let chain: Vec<Key> = std::iter::successors(Some(f.clone()), up).take(DEEP).collect();
        let mut shown: Vec<Option<bool>> = chain.iter().map(|k| self.place(k).map(|p| p.node().shown).or_else(|| OWN.0[self.of_game(k)?].shown)).collect();
        for o in &self.out.ops {
            let (key, to) = match &o.what {
                What::Visible(b) => (&o.frame, *b),
                What::Set(Set::Tip(t)) => (t, false),
                _ => continue,
            };
            let Some(k) = chain.iter().position(|c| *c == self.same(key)) else { continue };
            if shown[k + 1..].contains(&Some(false)) {
                continue;
            }
            if shown[k + 1..].contains(&None) {
                shown[k] = None;
                continue;
            }
            match shown[k] {
                _ if !to => {}
                Some(true) => {}
                Some(false) => shown[..k].fill(Some(true)),
                None => shown[..k].iter_mut().filter(|s| **s != Some(true)).for_each(|s| *s = None),
            }
            shown[k] = Some(to);
        }
        if shown.contains(&Some(false)) { Some(false) } else { shown.into_iter().collect::<Option<Vec<_>>>().map(|_| true) }
    }

    /// What `BlzFrameGet...` gives of a frame.
    pub(super) fn got(&self, name: &str, v: &[Option<Val>]) -> Option<Val> {
        let f = match v.first()?.as_ref()? {
            Val::Frame(f) => self.same(f),
            Val::Null => {
                return Some(match name {
                    "BlzFrameGetParent" | "BlzFrameGetChild" => Val::Null,
                    "BlzFrameGetName" | "BlzFrameGetText" => Val::Text(String::new()),
                    "BlzFrameGetWidth" | "BlzFrameGetHeight" | "BlzFrameGetValue" => Val::Real(0.0),
                    "BlzFrameGetAlpha" | "BlzFrameGetChildrenCount" => Val::Int(0),
                    "BlzFrameIsVisible" | "BlzFrameGetEnable" => Val::Bool(false),
                    _ => return None,
                });
            }
            _ => return None,
        };
        if !name.starts_with("BlzFrameGet") && name != "BlzFrameIsVisible" {
            return None;
        }
        let ops = &self.out.ops;
        let on = |o: &Op| self.same(&o.frame) == f;
        if ops.iter().any(|o| o.what == What::Destroyed && on(o)) {
            return None;
        }
        let last = |of: &dyn Fn(&What) -> Option<Val>| ops.iter().rev().filter(|o| on(o)).find_map(|o| of(&o.what));
        let place = self.place(&f);
        let own = if place.is_none() { self.of_game(&f).map(|i| (i, &OWN.0[i])) } else { None };
        let art = place.is_none() && own.is_none() && self.own_art(&f);
        let kind = |p: &Place, kind: &str| matches!(&p.node().what, Is::Frame(f) if is_a(&f.kind, kind));
        match name {
            "BlzFrameGetParent" => self.parent(&f),
            "BlzFrameGetChildrenCount" => self.children(&f).filter(|c| !c.1).map(|c| Val::Int(c.0.len() as i64)),
            "BlzFrameGetChild" => {
                let Some(Some(Val::Int(i))) = v.get(1) else { return None };
                let (all, more) = self.children(&f)?;
                match usize::try_from(*i).ok().map(|i| all.get(i).cloned()) {
                    Some(Some(c)) => Some(Val::Frame(c)),
                    Some(None) if more => None,
                    _ => Some(Val::Null),
                }
            }
            "BlzFrameGetName" if f.contains('.') && f.starts_with('#') => Some(Val::Text(place?.node().name().unwrap_or_default().into())),
            "BlzFrameGetName" if own.is_some() => own.map(|o| Val::Text(o.1.name.into())),
            "BlzFrameGetName" => match ops.iter().find(|o| o.frame == f).map(|o| &o.what) {
                Some(What::Made(_, called, ..)) => Some(Val::Text(called.clone())),
                _ => f.strip_prefix("BlzGetFrameByName(\"").and_then(|f| f.split_once('"')).map(|f| Val::Text(f.0.into())),
            },
            "BlzFrameGetWidth" | "BlzFrameGetHeight" => {
                let k = usize::from(name.ends_with("Height"));
                last(&|w| if let What::Size(s) = w { Some(Val::Real(s[k])) } else { None }).or_else(|| {
                    if let Some((i, o)) = own {
                        let (said, defined) = o.size[k];
                        let of = defined.then(|| self.defs.defined(i)).flatten().and_then(|(n, at)| said_side(&n[at], k));
                        return of.or(said).map(Val::Real);
                    }
                    let place = place?;
                    let n = place.node();
                    let itself = matches!(&n.what, Is::Frame(f) if f.name.is_empty());
                    Some(Val::Real(said_side(n, k).unwrap_or(if itself { f64::from(n.size[k]) } else { 0.0 })))
                })
            }
            "BlzFrameGetText" => {
                // (Lines added to a text area: its text with them.)
                let from = ops.iter().rposition(|o| on(o) && matches!(o.what, What::Set(Set::Text(_))));
                let text = match from.map(|i| &ops[i].what) {
                    Some(What::Set(Set::Text(t))) => Some(t.clone()),
                    _ => match own {
                        Some((i, o)) => match o.text {
                            Some((_, true)) => self.defs.defined(i).map(|(nodes, at)| self.defs.said_text(&nodes, at)),
                            t => t.map(|t| t.0.to_string()),
                        },
                        None => place.as_ref().map(|p| self.defs.said_text(&p.nodes, p.at)),
                    },
                };
                let added = ops[from.unwrap_or(0)..].iter().filter(|o| on(o)).filter_map(|o| if let What::Set(Set::Add(t)) = &o.what { Some(t.clone()) } else { None });
                let all: Vec<String> = text.iter().filter(|t| !t.is_empty()).cloned().chain(added).collect();
                (text.is_some() || !all.is_empty()).then(|| Val::Text(all.join("\n")))
            }
            "BlzFrameIsVisible" => {
                if place.as_ref().is_some_and(|p| matches!(p.node().what, Is::Art(_))) || art {
                    return Some(Val::Bool(true));
                }
                if self.family(&f).is_some_and(|f| f.0) {
                    return self.simple_shown(&f).map(Val::Bool);
                }
                let tip = ops.iter().rposition(|o| matches!(&o.what, What::Set(Set::Tip(t)) if self.same(t) == f));
                let said = ops.iter().rposition(|o| on(o) && matches!(o.what, What::Visible(_)));
                match said {
                    Some(i) if tip < Some(i) => if let What::Visible(b) = ops[i].what { Some(Val::Bool(b)) } else { None },
                    _ if tip.is_some() => Some(Val::Bool(false)),
                    _ => place.map(|p| p.node().shown).or(own.and_then(|o| o.1.shown)).map(Val::Bool),
                }
            }
            "BlzFrameGetEnable" => last(&|w| if let What::Set(Set::Enable(b)) = w { Some(Val::Bool(*b)) } else { None }).or(place.map(|_| Val::Bool(true))).or(own.and_then(|o| o.1.enabled).map(Val::Bool)),
            "BlzFrameGetAlpha" => {
                // Its own, or one it's in has been given since it's there.
                let mut up = vec![f.clone()];
                while let Some(Val::Frame(p)) = self.parent(&up[up.len() - 1]).filter(|_| up.len() < DEEP) {
                    up.push(self.same(&p));
                }
                let given = ops.iter().skip(place.as_ref().map_or(0, |p| p.op)).rev().find_map(|o| match &o.what {
                    What::Set(Set::Alpha(a)) if up.contains(&self.same(&o.frame)) => Some(Val::Int((*a).clamp(0, 255))),
                    _ => None,
                });
                given.or(place.map(|_| Val::Int(255))).or(own.map(|o| Val::Int(o.1.alpha)))
            }
            "BlzFrameGetValue" if own.is_some() => {
                // (Its least and most aren't known: one the code sets.)
                let set = ops.iter().any(|o| on(o) && matches!(o.what, What::Set(Set::Value(_) | Set::Range(..))));
                own.filter(|_| !set)?.1.value.map(Val::Real)
            }
            "BlzFrameGetValue" => {
                let place = place?;
                let area = kind(&place, "TEXTAREA");
                if kind(&place, "POPUPMENU") || kind(&place, "MENU") {
                    return None;
                }
                if !area && !["SIMPLESTATUSBAR", "STATUSBAR", "SLIDER"].iter().any(|k| kind(&place, k)) {
                    return Some(Val::Real(0.0));
                }
                // As it's set, kept between its least and most then.
                let [mut least, mut most, mut v] = crate::made::bar_of(place.node());
                for o in ops.iter().filter(|o| on(o)) {
                    match o.what {
                        What::Set(Set::Value(to)) if area => v = to,
                        What::Set(Set::Value(to)) => v = to.min(most).max(least),
                        What::Set(Set::Range(a, b)) if !area => ((least, most), v) = ((a, b), v.min(b).max(a)),
                        _ => {}
                    }
                }
                Some(Val::Real(v))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table as the game's definitions have it: `=` after a size one
    /// says, before a text one says. `GAME_FRAMES_RAW`: game-frames.py's,
    /// marked into the table.
    #[test]
    #[ignore = "needs the game and GAME_FRAMES_RAW"]
    fn the_games_frames_are_marked() {
        let raw = std::fs::read_to_string(std::env::var("GAME_FRAMES_RAW").expect("GAME_FRAMES_RAW")).unwrap();
        let (_, game, map) = crate::made::tests::code_frames().expect("wc3-run's code-frames");
        let typed = HashMap::new();
        let defs = Defs::new(Some(Files { game: &game, map: &map, typed: &typed, unit: None }), Vec::new());
        let mut out = String::new();
        for (i, line) in raw.lines().enumerate() {
            let mut c: Vec<String> = line.splitn(14, ';').map(str::to_string).collect();
            if let Some((nodes, at)) = defs.defined(i) {
                for k in [0, 1] {
                    if said_side(&nodes[at], k).is_some_and(|s| c[7 + k].parse::<f64>().is_ok_and(|v| (v - s).abs() < 2e-6)) {
                        c[7 + k].push('=');
                    }
                }
                let text = defs.said_text(&nodes, at);
                if !c[13].is_empty() && text.chars().take(40).eq(c[13].chars()) {
                    c[13].insert(0, '=');
                }
            }
            out += &(c.join(";") + "\n");
        }
        std::fs::write("src/game-frames.txt", out).unwrap();
    }
}
