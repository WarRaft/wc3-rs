//! What a frame's asked (`BlzFrameGetWidth`, `BlzFrameGetText` ...): what
//! the code has set of it, what its definition says, what any has at
//! first. The game's own frames aren't looked at: None, as with whatever
//! else isn't known without the game. Checked against the game
//! (`made.test.rs`, the map's `AskDefinitions`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fdf_rs::defs::{Frame, Library, is_a};
use fdf_rs::layout::{self, Node, What as Is};
use wc3_server::game::Game;

use super::{DEEP, Key, Of, Op, Run, Set, Val, What, by_name};

/// What frames are made of is read from: the game's FDF files, the map's
/// by their TOCs, `typed` as they're typed (by the game's names for them).
#[derive(Clone, Copy)]
pub struct Files<'a> {
    pub game: &'a Game,
    pub map: &'a crate::console::Map,
    pub typed: &'a HashMap<String, String>,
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

    fn part(&self, part: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.parent == Some(self.at) && n.part.as_deref() == Some(part))
    }
}

impl Run<'_> {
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
        let Some(all) = self.frames().named.get(f).cloned() else { return f.clone() };
        all.iter().rev().find(|k| self.there(k)).unwrap_or(f).clone()
    }

    /// Is a frame not destroyed, nor one it's in?
    fn there(&self, f: &Key) -> bool {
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

    /// A frame's children, in the game's order: those of its family (the
    /// simple ones', the others'), the others' by their levels, one put
    /// after those of its level. None: not all known.
    fn children(&self, f: &Key) -> Option<Vec<Key>> {
        let place = self.place(f)?;
        let Is::Frame(def) = &place.node().what else { return Some(Vec::new()) };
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
        let mut all: Vec<(i64, Key)> = all.into_iter().map(|c| (c.0, c.2)).collect();
        let put = |all: &mut Vec<(i64, Key)>, level: i64, c: Key| {
            let at = if family { all.len() } else { all.iter().position(|a| a.0 > level).unwrap_or(all.len()) };
            all.insert(at, (level, c));
        };
        let mut levels: HashMap<Key, i64> = HashMap::new();
        for (at, o) in self.out.ops.iter().enumerate() {
            let c = || self.same(&o.frame);
            let after = at > place.op;
            match &o.what {
                What::Set(Set::Level(to)) => {
                    let c = c();
                    levels.insert(c.clone(), *to);
                    if let Some(i) = all.iter().position(|a| a.1 == c && !family) {
                        all.remove(i);
                        put(&mut all, *to, c);
                    }
                }
                What::Made(of, _, parent, _) if after => {
                    if self.same(parent.as_ref()?) != *f {
                        continue;
                    }
                    let nodes = self.defs.nodes(of);
                    let Some(n) = nodes.first() else {
                        // No definition: the game makes nothing.
                        self.defs.files?;
                        continue;
                    };
                    if simple(n) == family {
                        put(&mut all, 0, c());
                    }
                }
                What::Parent(p) if after => {
                    let (c, here) = (c(), self.same(p) == *f);
                    match all.iter().position(|a| a.1 == c) {
                        Some(i) if !here => {
                            all.remove(i);
                        }
                        None if here => {
                            let of = self.place(&c)?;
                            if simple(of.node()) == family {
                                let level = levels.get(&c).copied().unwrap_or(level(of.node()).0);
                                put(&mut all, level, c);
                            }
                        }
                        _ => {}
                    }
                }
                What::Destroyed => {
                    let c = c();
                    all.retain(|a| a.1 != c);
                }
                _ => {}
            }
        }
        Some(all.into_iter().map(|a| a.1).collect())
    }

    fn parent(&self, f: &Key) -> Option<Val> {
        let put = self.out.ops.iter().rev().find_map(|o| if let What::Parent(p) = &o.what && self.same(&o.frame) == *f { Some(p.clone()) } else { None });
        if let Some(p) = put {
            return Some(Val::Frame(p));
        }
        if let Some(o) = self.out.ops.iter().find(|o| o.frame == *f && matches!(o.what, What::Made(..))) {
            return if let What::Made(_, _, p, _) = &o.what { p.clone().map(Val::Frame) } else { None };
        }
        let p = self.place(f)?;
        // (A String's, a Texture's: the game gives none.)
        if matches!(p.node().what, Is::Art(_)) {
            return Some(Val::Null);
        }
        Some(Val::Frame(part_key(&self.out.ops[p.op].frame, p.node().parent?)))
    }

    /// Is a simple frame the code made shown, as [`crate::console::show`]
    /// has it.
    fn simple_shown(&self, f: &Key) -> bool {
        let simple = |k: &Key| self.place(k).filter(|p| matches!(&p.node().what, Is::Frame(f) if is_a(&f.kind, "SIMPLEFRAME"))).map(|p| p.node().shown);
        let up = |k: &Key| if let Some(Val::Frame(p)) = self.parent(k) { Some(self.same(&p)).filter(|p| simple(p).is_some()) } else { None };
        // It and those it's in, itself first.
        let chain: Vec<Key> = std::iter::successors(Some(f.clone()), up).take(DEEP).collect();
        let mut shown: Vec<bool> = chain.iter().map(|k| simple(k).unwrap_or(true)).collect();
        for o in &self.out.ops {
            let (key, to) = match &o.what {
                What::Visible(b) => (&o.frame, *b),
                What::Set(Set::Tip(t)) => (t, false),
                _ => continue,
            };
            let Some(k) = chain.iter().position(|c| *c == self.same(key)) else { continue };
            if shown[k + 1..].iter().any(|s| !s) {
                continue;
            }
            if to && !shown[k] {
                shown[..k].fill(true);
            }
            shown[k] = to;
        }
        shown.iter().all(|s| *s)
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
        let kind = |p: &Place, kind: &str| matches!(&p.node().what, Is::Frame(f) if is_a(&f.kind, kind));
        match name {
            "BlzFrameGetParent" => self.parent(&f),
            "BlzFrameGetChildrenCount" => Some(Val::Int(self.children(&f)?.len() as i64)),
            "BlzFrameGetChild" => {
                let Some(Some(Val::Int(i))) = v.get(1) else { return None };
                let all = self.children(&f)?;
                Some(usize::try_from(*i).ok().and_then(|i| all.get(i).cloned()).map_or(Val::Null, Val::Frame))
            }
            "BlzFrameGetName" if f.contains('.') && f.starts_with('#') => Some(Val::Text(place?.node().name().unwrap_or_default().into())),
            "BlzFrameGetName" => match ops.iter().find(|o| o.frame == f).map(|o| &o.what) {
                Some(What::Made(_, called, ..)) => Some(Val::Text(called.clone())),
                _ => f.strip_prefix("BlzGetFrameByName(\"").and_then(|f| f.split_once('"')).map(|f| Val::Text(f.0.into())),
            },
            "BlzFrameGetWidth" | "BlzFrameGetHeight" => {
                let k = usize::from(name.ends_with("Height"));
                last(&|w| if let What::Size(s) = w { Some(Val::Real(s[k])) } else { None }).or_else(|| {
                    let place = place?;
                    let n = place.node();
                    let itself = matches!(&n.what, Is::Frame(f) if f.name.is_empty());
                    let said = n.prop(["Width", "Height"][k]).and_then(|p| p.numbers().first().copied()).unwrap_or(if itself { n.size[k] } else { 0.0 });
                    Some(Val::Real((f64::from(said) * 1e6).round() / 1e6))
                })
            }
            "BlzFrameGetText" => {
                // (Lines added to a text area: its text with them.)
                let from = ops.iter().rposition(|o| on(o) && matches!(o.what, What::Set(Set::Text(_))));
                let text = match from.map(|i| &ops[i].what) {
                    Some(What::Set(Set::Text(t))) => Some(t.clone()),
                    // A button's is its text's frame's.
                    _ => place.as_ref().map(|p| self.defs.text(["ButtonText", "NormalText"].iter().find_map(|t| p.part(t)).filter(|_| kind(p, "CONTROL")).unwrap_or(p.node()))),
                };
                let added = ops[from.unwrap_or(0)..].iter().filter(|o| on(o)).filter_map(|o| if let What::Set(Set::Add(t)) = &o.what { Some(t.clone()) } else { None });
                let all: Vec<String> = text.iter().filter(|t| !t.is_empty()).cloned().chain(added).collect();
                (text.is_some() || !all.is_empty()).then(|| Val::Text(all.join("\n")))
            }
            "BlzFrameIsVisible" => {
                if place.as_ref().is_some_and(|p| matches!(p.node().what, Is::Art(_))) {
                    return Some(Val::Bool(true));
                }
                if place.as_ref().is_some_and(|p| kind(p, "SIMPLEFRAME")) {
                    return Some(Val::Bool(self.simple_shown(&f)));
                }
                let tip = ops.iter().rposition(|o| matches!(&o.what, What::Set(Set::Tip(t)) if self.same(t) == f));
                let said = ops.iter().rposition(|o| on(o) && matches!(o.what, What::Visible(_)));
                match said {
                    Some(i) if tip < Some(i) => if let What::Visible(b) = ops[i].what { Some(Val::Bool(b)) } else { None },
                    _ if tip.is_some() => Some(Val::Bool(false)),
                    _ => Some(Val::Bool(place?.node().shown)),
                }
            }
            "BlzFrameGetEnable" => last(&|w| if let What::Set(Set::Enable(b)) = w { Some(Val::Bool(*b)) } else { None }).or(place.map(|_| Val::Bool(true))),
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
                given.or(place.map(|_| Val::Int(255)))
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
