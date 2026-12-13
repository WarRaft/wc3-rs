//! What a frame's asked (`BlzFrameGetWidth`, `BlzFrameGetText` ...): what
//! the code has set of it, what its definition says, what any has at
//! first. The game's own frames aren't looked at: None, as with whatever
//! else isn't known without the game. Checked against the game
//! (`made.test.rs`, the map's `AskDefinitions`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fdf_rs::defs::{Library, is_a};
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
    /// What's made of each, its root first.
    made: RefCell<HashMap<Of, Rc<Vec<Node>>>>,
}

impl<'a> Defs<'a> {
    pub(super) fn new(files: Option<Files<'a>>, tocs: Vec<String>) -> Defs<'a> {
        Defs { files, tocs, read: RefCell::default(), made: RefCell::default() }
    }

    /// Another TOC the code loads.
    pub(super) fn toc(&mut self, path: &str) {
        if !self.tocs.iter().any(|t| t.eq_ignore_ascii_case(path)) {
            self.tocs.push(path.into());
            (self.read, self.made) = Default::default();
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
        let nodes = Rc::new(nodes.unwrap_or_default());
        self.made.borrow_mut().insert(of.clone(), nodes.clone());
        nodes
    }

    /// A text's words: by a `StringList`'s name, or as they are.
    fn text(&self, n: &Node) -> String {
        self.read.borrow().as_ref().and_then(|l| layout::shown_text(l, n)).unwrap_or_default().into()
    }
}

/// A frame the code made, or one made with it: the call that made it, its
/// place in what's made, its context.
struct Place {
    op: usize,
    nodes: Rc<Vec<Node>>,
    at: usize,
    context: i64,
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
    /// A frame by one name: one the code made is by when it was.
    fn same(&self, f: &Key) -> Key {
        let Some(called) = f.strip_prefix("BlzGetFrameByName(\"") else { return f.clone() };
        let made = |o: &&Op| matches!(&o.what, What::Made(_, name, _, context) if called.starts_with(name.as_str()) && by_name(name, *context) == *f);
        self.out.ops.iter().rfind(made).map_or_else(|| f.clone(), |o| o.frame.clone())
    }

    /// Where a frame ([`Run::same`]) is in what the code made; None: the
    /// game's own, or of no definition read.
    fn place(&self, f: &Key) -> Option<Place> {
        for (op, o) in self.out.ops.iter().enumerate().rev() {
            let What::Made(of, _, _, context) = &o.what else { continue };
            let nodes = self.defs.nodes(of);
            let at = if o.frame == *f { (!nodes.is_empty()).then_some(0) } else { nodes.iter().skip(1).position(|n| n.name().is_some_and(|n| by_name(n, *context) == *f)).map(|i| i + 1) };
            if let Some(at) = at {
                return Some(Place { op, nodes, at, context: *context });
            }
        }
        None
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
        match p.node().parent? {
            0 => Some(Val::Frame(self.out.ops[p.op].frame.clone())),
            i => p.nodes[i].name().map(|n| Val::Frame(by_name(n, p.context))),
        }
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
    pub(super) fn got(&self, name: &str, f: &Val) -> Option<Val> {
        let f = match f {
            Val::Frame(f) => self.same(f),
            Val::Null => {
                return Some(match name {
                    "BlzFrameGetParent" => Val::Null,
                    "BlzFrameGetName" | "BlzFrameGetText" => Val::Text(String::new()),
                    "BlzFrameGetWidth" | "BlzFrameGetHeight" | "BlzFrameGetValue" => Val::Real(0.0),
                    "BlzFrameGetAlpha" => Val::Int(0),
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
            "BlzFrameGetName" => match ops.iter().find(|o| o.frame == f).map(|o| &o.what) {
                Some(What::Made(_, called, ..)) => Some(Val::Text(called.clone())),
                _ => f.strip_prefix("BlzGetFrameByName(\"").and_then(|f| f.split_once('"')).map(|f| Val::Text(f.0.into())),
            },
            "BlzFrameGetWidth" | "BlzFrameGetHeight" => {
                let k = usize::from(name.ends_with("Height"));
                last(&|w| if let What::Size(s) = w { Some(Val::Real(s[k])) } else { None }).or_else(|| Some(Val::Real(f64::from(place?.node().size[k]))))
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
