//! The frames a map's code makes, for the Console view: what its calls
//! ([`crate::moves`]: `BlzCreateFrame`, `BlzCreateFrameByType` ...) make
//! of the game's FDF files and those of the TOCs it reads, and how they
//! look as it sets them (texts, textures, models, scales, lights), as
//! Game.dll 1.26a with wc3-run's jvm has them (its
//! `tests/maps/code-frames`, the rules: `../UI/README.md`, "Frames made
//! by code").

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use fdf_rs::ast::ValueKind;
use fdf_rs::defs::{Frame, Library, Prop, is_a};
use fdf_rs::layout::{self, Node, POINTS, To, What as Is};
use fdf_rs::Span;
use serde_json::{Value, json};
use wc3_server::game::Game;

use crate::frames::{Fonts, Models, Skin, drawn, measure};
use crate::moves::{Key, Of, Set, by_code, by_name};

/// A frame made, as its definition and the code have it.
struct Look {
    node: Node,
    /// Its names are the skin's (`DecorateFileNames`, its parent's too).
    decorated: bool,
    /// Its text as the code gave it (no `StringList`'s name).
    text: Option<String>,
    /// A bar's least, most and value; a text area's: how many lines are
    /// under those seen.
    bar: [f64; 3],
    /// A slider's value is put by the mouse at its multiples, at any with
    /// none (an FDF's 0 is a step: all it puts is 0).
    step: Option<f64>,
    color: Option<u32>,
    enabled: bool,
    checked: bool,
}

pub(crate) struct Made<'a> {
    game: &'a Game,
    lib: Library,
    /// The FDF files and TOCs as they're typed ([`crate::moves::Moves`]).
    typed: HashMap<String, String>,
    skin: &'a Skin,
    fonts: &'a mut Fonts,
    textures: &'a mut BTreeSet<String>,
    models: Models,
    looks: HashMap<usize, Look>,
    /// The lights set, by their frames.
    lights: HashMap<usize, Value>,
    /// What's wrong, by the code's line.
    pub(crate) notes: Vec<(usize, String)>,
}

fn prop(name: &str, values: Vec<ValueKind>) -> Prop {
    Prop { name: name.into(), values, file: usize::MAX, span: Span::new(0, 0, 0, 0), inherited: false }
}

/// A statement said of a node: over what's said before.
fn say(n: &mut Node, name: &str, values: Vec<ValueKind>) {
    let p = prop(name, values);
    match &mut n.what {
        Is::Frame(f) => {
            let f = Rc::make_mut(f);
            f.props.retain(|q| q.name != p.name);
            f.props.push(p);
        }
        Is::Art(a) => {
            a.props.retain(|q| q.name != p.name);
            a.props.push(p);
        }
    }
}

fn text(s: &str) -> Vec<ValueKind> {
    vec![ValueKind::Str(s.into())]
}

/// A colour's parts, 0 to 1: red, green, blue, opaque.
fn rgba(c: u32) -> [f64; 4] {
    [16, 8, 0, 24].map(|s| f64::from(c >> s & 0xFF) / 255.0)
}

/// A TOC's files read, as they're typed or the game has them; false:
/// there's no such TOC.
pub(crate) fn read_toc(lib: &mut Library, game: &Game, typed: &HashMap<String, String>, path: &str) -> bool {
    let read = |p: &str| typed.get(&p.replace('/', "\\").to_lowercase()).cloned().or_else(|| game.read(p).map(|(b, _)| wc3_server::document::decode(b)));
    let Some(toc) = read(path) else { return false };
    lib.read_toc(&toc, &mut |p| read(p));
    true
}

/// What a frame's made of (None: the game makes nothing), and what's wrong.
pub(crate) fn definition(lib: &mut Library, of: &Of) -> (Option<Frame>, Option<String>) {
    match of {
        Of::Named(name, simple) => {
            let Some(f) = lib.frame(name).cloned() else {
                return (None, Some(format!("no frame \"{name}\" in the TOCs read (BlzLoadTOCFile): nothing is made")));
            };
            if is_a(&f.kind, "SIMPLEFRAME") != *simple {
                return (None, Some(format!("\"{name}\" is a {}: {} makes it, this makes nothing", f.kind, if *simple { "BlzCreateFrame" } else { "BlzCreateSimpleFrame" })));
            }
            (Some((*f).clone()), None)
        }
        // (The game's own has no frame of it: it would fall.)
        Of::Type(kind, _) if kind.eq_ignore_ascii_case("CONTROL") => (None, Some("CONTROL is what others are made of, no frame itself: nothing is made".into())),
        Of::Type(kind, from) => {
            if !from.is_empty() && lib.frame(from).is_none() {
                return (None, Some(format!("no frame \"{from}\" in the TOCs read to inherit: nothing is made")));
            }
            let name = format!("made:{kind}:{from}");
            let before = lib.problems.len();
            let inherits = if from.is_empty() { String::new() } else { format!(" INHERITS WITHCHILDREN \"{from}\"") };
            let file = format!("Frame \"{kind}\" \"{name}\"{inherits} {{\n}}\n");
            lib.read_file(&format!("{name}.fdf"), &mut |_| Some(file.clone()));
            let said = lib.problems.get(before).map(|p| p.message.clone());
            (lib.frame(&name).map(|f| (**f).clone()), said)
        }
    }
}

/// A bar's least, most and value at first ([`Look::bar`]).
pub(crate) fn bar_of(n: &Node) -> [f64; 3] {
    let said = |p: &str, or: f64| n.prop(p).and_then(|p| p.numbers().first().copied()).map_or(or, f64::from);
    match &n.what {
        Is::Frame(f) if is_a(&f.kind, "SLIDER") => [said("SliderMinValue", 0.0), said("SliderMaxValue", 1.0), said("SliderInitialValue", 0.0)],
        Is::Frame(f) if is_a(&f.kind, "TEXTAREA") => [0.0; 3],
        _ => [0.0, 100.0, 50.0],
    }
}

impl<'a> Made<'a> {
    pub(crate) fn new(game: &'a Game, lib: &Library, typed: HashMap<String, String>, skin: &'a Skin, fonts: &'a mut Fonts, textures: &'a mut BTreeSet<String>) -> Made<'a> {
        Made { game, lib: lib.clone(), typed, skin, fonts, textures, models: Models::default(), looks: HashMap::new(), lights: HashMap::new(), notes: Vec::new() }
    }

    /// Said of a line of the code (0: none of it, other code's).
    pub(crate) fn note(&mut self, line: usize, text: String) {
        if line > 0 && !self.notes.iter().any(|n| n.0 == line && n.1 == text) {
            self.notes.push((line, text));
        }
    }

    /// `BlzLoadTOCFile`.
    pub(crate) fn toc(&mut self, path: &str, line: usize) {
        let before = self.lib.problems.len();
        if !read_toc(&mut self.lib, self.game, &self.typed, path) {
            return self.note(line, format!("no file \"{path}\""));
        }
        let said: Vec<String> = self.lib.problems[before..].iter().map(|p| format!("{} line {}: {}", self.lib.files[p.file], p.span.start_line, p.message)).collect();
        said.into_iter().for_each(|s| self.note(line, s));
    }

    /// What it's made of; None: the game makes nothing.
    fn definition(&mut self, of: &Of, line: usize) -> Option<Frame> {
        let (f, said) = definition(&mut self.lib, of);
        if let Some(said) = said {
            self.note(line, said);
        }
        f
    }

    /// A frame made, put at the nodes' end: its place among them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make(&mut self, nodes: &mut Vec<Value>, key: &Key, of: &Of, name: &str, parent: usize, context: i64, line: usize) -> Option<usize> {
        let mut def = self.definition(of, line)?;
        let simple = is_a(&def.kind, "SIMPLEFRAME");
        def.name = name.into();
        let says = |p: &str| def.prop(p).is_some();
        // All of its parent when nothing says: what the game gives a
        // simple frame of nothing, what `SetAllPoints` says of any.
        let over = says("SetAllPoints") && !says("SetPoint") || simple && !["SetPoint", "Width", "Height"].into_iter().any(says);
        let made = layout::layout(&self.lib, &Rc::new(def), None, &|_, _, _| [0.0; 2]);
        let at = nodes.len();
        let scale = nodes[parent]["scale"].as_f64().unwrap_or(1.0);
        for (i, n) in made.iter().enumerate() {
            let code = n.name().filter(|n| !n.is_empty()).map(|n| by_name(n, context));
            let mut v = crate::console::node(n, &made, at, n.shown, Value::Null, code);
            // What its `SetPoint` names is looked for in context 0.
            let here = n.prop("UseActiveContext").is_some() || context == 0;
            let known = by_code(nodes);
            for (p, q) in n.points.iter().zip(v["points"].as_array_mut().into_iter().flatten()) {
                let named = match &p.to {
                    To::Node(t, _) if !here && p.said.is_some() => made[*t].name(),
                    To::Missing(t, _) => Some(t.as_str()),
                    _ => None,
                };
                if let Some(name) = named {
                    q["to"] = json!(name);
                    q["node"] = json!(known.get(&by_name(name, if here { context } else { 0 })));
                }
            }
            v["key"] = json!(crate::moves::part_key(key, i));
            if i == 0 {
                v["parent"] = json!(parent);
                if over {
                    v["points"] = json!([0, 8].map(|p: usize| json!({"point": POINTS[p], "to": nodes[parent]["name"], "node": parent, "toPoint": POINTS[p], "x": 0.0, "y": 0.0, "own": false, "said": false})));
                }
            }
            v["made"] = json!(true);
            v["cut"] = json!(matches!(&n.what, Is::Frame(f) if !is_a(&f.kind, "SIMPLEFRAME")));
            v["scale"] = json!(scale);
            v["set"] = v["size"].clone();
            nodes.push(v);
            let decorated = n.prop("DecorateFileNames").is_some() || matches!(&n.what, Is::Art(_)) && n.parent.is_some_and(|p| made[p].prop("DecorateFileNames").is_some());
            let bar = bar_of(n);
            // (A scroll bar's is there with none said.)
            let step = n.prop("SliderStepSize").and_then(|p| p.numbers().first().copied()).map(|v| f64::from(v.abs()));
            let step = step.or(matches!(&n.what, Is::Frame(f) if is_a(&f.kind, "SCROLLBAR")).then_some(SCROLL_STEP));
            self.looks.insert(at + i, Look { node: n.clone(), decorated, text: None, bar, step, color: None, enabled: true, checked: false });
        }
        for i in (at..nodes.len()).filter(|i| self.is(*i, "POPUPMENU")).collect::<Vec<_>>() {
            let Some(menu) = self.part(nodes, i, "PopupMenuFrame") else { continue };
            let Some(Is::Frame(m)) = self.looks.get(&menu).map(|l| &l.node.what) else { continue };
            let items: Vec<&str> = m.props.iter().filter(|p| p.name.eq_ignore_ascii_case("MenuItem")).filter_map(|p| p.text()).map(|t| self.lib.text(t)).collect();
            nodes[i]["items"] = json!(items);
        }
        crate::console::levels(nodes);
        Some(at)
    }

    fn is(&self, i: usize, kind: &str) -> bool {
        self.looks.get(&i).is_some_and(|l| matches!(&l.node.what, Is::Frame(f) if is_a(&f.kind, kind)))
    }

    /// A control's part by its statement (`ButtonText`).
    fn part(&self, nodes: &[Value], i: usize, part: &str) -> Option<usize> {
        (i + 1..nodes.len()).find(|k| nodes[*k]["parent"].as_u64() == Some(i as u64) && nodes[*k]["part"] == part)
    }

    /// The texts a frame's is: its own, its button's, its edit box's.
    fn texts(&mut self, nodes: &mut Vec<Value>, i: usize) -> Vec<usize> {
        let string = self.looks.get(&i).is_some_and(|l| matches!(&l.node.what, Is::Art(a) if a.string));
        if string || self.is(i, "TEXT") {
            return vec![i];
        }
        if self.is(i, "SIMPLEBUTTON") {
            return ["NormalText", "DisabledText", "HighlightText"].iter().filter_map(|p| self.part(nodes, i, p)).collect();
        }
        let edit = self.is(i, "EDITBOX");
        if !edit && !self.is(i, "TEXTBUTTON") {
            return Vec::new();
        }
        let part = if edit { "EditTextFrame" } else { "ButtonText" };
        if let Some(t) = self.part(nodes, i, part) {
            return vec![t];
        }
        // One with none: the game's own, from its top left (an edit box's
        // in its border).
        let by = if edit { self.looks[&i].node.prop("EditBorderSize").and_then(|p| p.numbers().first().copied()).map_or(0.0, f64::from) } else { 0.0 };
        let Some(t) = self.make(nodes, &String::new(), &Of::Type("TEXT".into(), String::new()), "", i, 0, 0) else { return Vec::new() };
        nodes[t]["key"] = Value::Null;
        nodes[t]["part"] = json!(part);
        nodes[t]["points"] = json!([{"point": "TOPLEFT", "to": "", "node": i, "toPoint": "TOPLEFT", "x": by, "y": -by, "own": false, "said": false}]);
        vec![t]
    }

    /// A dialog's window as the game puts it (measured on 1.26a: wc3-run's
    /// `tests/maps/code-dialog`): as high as its message, its buttons and
    /// its margins take, in whole tiles of its border; what's in it in the
    /// middle of that.
    pub(crate) fn dialog(&mut self, nodes: &mut [Value], i: usize, buttons: &[(usize, usize)]) {
        const TILE: f64 = 0.048;
        const MARGIN: f64 = 0.03;
        // From the message to the first button, from one to the next.
        const FIRST: f64 = 0.011;
        const NEXT: f64 = 0.003;
        // With no message: from the window's top to the first.
        const ALONE: f64 = 0.027;
        let point = |p: &str, to: usize, q: &str, y: f64| json!([{"point": p, "to": null, "node": to, "toPoint": q, "x": 0.0, "y": -y, "own": false, "said": false}]);
        let message = (i + 1..nodes.len()).find(|k| nodes[*k]["parent"] == i && nodes[*k]["kind"] == "TEXT");
        let says = message.and_then(|m| self.looks[&m].text.clone()).unwrap_or_default();
        let mut high = 0.0;
        if let Some(m) = message.filter(|_| !says.is_empty()) {
            let l = &self.looks[&m];
            let (file, height) = self.skin.font(self.game, &l.node, l.decorated);
            self.fonts.read(self.game, &file);
            high = f64::from(self.fonts.size(&file, &says, height, 0.0)[1]);
        }
        let mut all = high;
        for (k, (b, which)) in buttons.iter().enumerate() {
            nodes[*b]["button"] = json!(which);
            all += nodes[*b]["size"][1].as_f64().unwrap_or(0.0);
            nodes[*b]["points"] = match (k, message) {
                (0, Some(m)) if !says.is_empty() => {
                    all += FIRST;
                    point("TOP", m, "BOTTOM", FIRST)
                }
                (0, _) => point("TOP", i, "TOP", ALONE),
                _ => {
                    all += NEXT;
                    point("TOP", buttons[k - 1].0, "BOTTOM", NEXT)
                }
            };
        }
        let tiles = ((all + 2.0 * MARGIN) / TILE - 1e-6).ceil().max(2.0);
        let size = [nodes[i]["size"][0].as_f64().unwrap_or(0.0), tiles * TILE];
        nodes[i]["size"] = json!(size);
        nodes[i]["set"] = json!(size);
        let least = if buttons.is_empty() && !says.is_empty() { all + FIRST } else { all };
        let world = nodes.iter().position(|n| n["kind"] == "CWorldFrameWar3").unwrap_or(0);
        nodes[i]["points"] = point("CENTER", world, "CENTER", 0.0);
        if let Some(m) = message {
            nodes[m]["points"] = point("TOP", i, "TOP", if tiles > 2.0 { (size[1] - all) / 2.0 } else { MARGIN.min((size[1] - least) / 2.0) });
        }
        nodes[i]["shown"] = json!(true);
    }

    /// A frame's and all in it.
    fn within(nodes: &[Value], i: usize) -> Vec<usize> {
        let mut out = vec![i];
        let mut at = 0;
        while at < out.len() {
            let of = out[at] as u64;
            out.extend((0..nodes.len()).filter(|k| nodes[*k]["parent"].as_u64() == Some(of)));
            at += 1;
        }
        out
    }

    pub(crate) fn destroy(&mut self, nodes: &mut [Value], i: usize, line: usize) {
        if nodes[i]["made"] != true {
            return self.note(line, "the game's own frame: not destroyed here".into());
        }
        for k in Self::within(nodes, i) {
            nodes[k]["gone"] = json!(true);
            nodes[k]["shown"] = json!(false);
        }
    }

    /// Put under another parent.
    pub(crate) fn put_under(&mut self, nodes: &mut [Value], i: usize, parent: usize, line: usize, turn: usize) {
        if Self::within(nodes, i).contains(&parent) {
            return self.note(line, "its parent is in it: the game leaves it as it is".into());
        }
        // There already: it changes nothing.
        if nodes[i]["parent"].as_u64() == Some(parent as u64) {
            return;
        }
        nodes[i]["parent"] = json!(parent);
        // Over those there.
        nodes[i]["turn"] = json!(turn + 1);
        // A simple frame's level from its parent's, its children's left.
        if nodes[i]["simple"] == true {
            let up = if nodes[parent]["simple"] == true { nodes[parent]["level"].as_i64().unwrap_or(1) } else { 1 };
            Self::level(nodes, i, up + 1);
        }
    }

    /// A simple frame's level, its Strings' and Textures'.
    fn level(nodes: &mut [Value], i: usize, level: i64) {
        nodes[i]["level"] = json!(level);
        for n in nodes.iter_mut().filter(|n| n["parent"].as_u64() == Some(i as u64) && matches!(n["kind"].as_str(), Some("String" | "Texture"))) {
            n["level"] = json!(level);
        }
    }

    /// Simple frames' textures over each other with nothing to say which
    /// is on top: said of the last made.
    fn ties(&mut self, nodes: &[Value]) {
        let shown = |i: usize| {
            let mut at = Some(i);
            while let Some(k) = at.filter(|k| nodes[*k]["shown"] == true) {
                at = nodes[k]["parent"].as_u64().map(|p| p as usize);
            }
            at.is_none()
        };
        // A String's or a Texture's frame.
        let frame = |i: usize| if nodes[i]["kind"] == "Texture" { nodes[i]["parent"].as_u64().map_or(i, |p| p as usize) } else { i };
        let layer = |i: usize| nodes[i]["layer"].as_str().unwrap_or("ARTWORK").to_string();
        let all: Vec<(usize, [f64; 4])> = (0..nodes.len())
            .filter(|i| nodes[*i]["simple"] == true && nodes[*i]["draw"]["kind"] == "texture" && shown(*i))
            .filter_map(|i| Some((i, [nodes[i]["rect"][0].as_f64()?, nodes[i]["rect"][1].as_f64()?, nodes[i]["rect"][2].as_f64()?, nodes[i]["rect"][3].as_f64()?])))
            .collect();
        for (at, &(i, a)) in all.iter().enumerate().filter(|(_, (i, _))| nodes[*i]["made"] == true) {
            let over = |b: &[f64; 4]| a[0].max(b[0]) + 1e-4 < a[2].min(b[2]) && a[1].max(b[1]) + 1e-4 < a[3].min(b[3]);
            let tie = all[..at].iter().find(|(k, b)| frame(*k) != frame(i) && nodes[*k]["level"] == nodes[i]["level"] && layer(*k) == layer(i) && nodes[*k]["draw"]["file"] != nodes[i]["draw"]["file"] && over(b));
            if let Some(&(k, _)) = tie {
                let n = &nodes[frame(i)];
                let called = |n: &Value| n["name"].as_str().filter(|n| !n.is_empty()).or(n["kind"].as_str()).unwrap_or_default().to_string();
                let line = n["moved"].as_array().and_then(|m| m.last()).and_then(Value::as_u64).unwrap_or(0) as usize;
                let (me, name) = (called(n), called(&nodes[frame(k)]));
                self.note(line, format!("{me} and {name} over each other, of one level: the game draws either on top (BlzFrameSetLevel says which)"));
            }
        }
    }

    /// `BlzFrameSetLevel` of a simple frame: one of ten, 0 to 9, its
    /// children moved as far.
    fn set_level(nodes: &mut [Value], i: usize, level: i64) {
        let of = |n: &Value| n["level"].as_i64().unwrap_or(1);
        let by = level.clamp(0, 9) - of(&nodes[i]);
        for k in Self::within(nodes, i) {
            if nodes[k]["simple"] == true && !matches!(nodes[k]["kind"].as_str(), Some("String" | "Texture")) {
                let to = (of(&nodes[k]) + by).clamp(0, 9);
                Self::level(nodes, k, to);
            }
        }
    }

    /// A check box's mark, if it's checked.
    fn mark(&self, nodes: &mut [Value], i: usize) {
        let l = &self.looks[&i];
        for (part, on) in [("CheckBoxCheckHighlight", l.enabled), ("CheckBoxDisabledCheckHighlight", !l.enabled)] {
            if let Some(p) = self.part(nodes, i, part) {
                nodes[p]["shown"] = json!(l.checked && on);
            }
        }
    }

    /// How it looks changed, by the native `name`; `tip`: the frame a
    /// tooltip is; `turn`: the call's place among the function's.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set(&mut self, nodes: &mut Vec<Value>, i: usize, set: &Set, tip: Option<usize>, name: &str, line: usize, turn: usize) {
        if let Set::Light(l) = set {
            match l {
                Some((along, color, ambient)) => {
                    let colors = [color, ambient].map(|c| rgba(*c)[..3].to_vec());
                    self.lights.insert(i, json!({"along": along, "color": colors[0], "ambient": colors[1]}));
                }
                None => {
                    self.lights.remove(&i);
                }
            }
            return;
        }
        if let (Set::Level(level), true) = (set, nodes[i]["simple"] == true) {
            let kind = nodes[i]["kind"].as_str().unwrap_or_default();
            if matches!(kind, "String" | "Texture") {
                return self.note(line, format!("a {kind} has no level of its own (its frame has)"));
            }
            return Self::set_level(nodes, i, *level);
        }
        if nodes[i]["made"] != true {
            return self.note(line, format!("{name} of the game's own frame isn't shown here"));
        }
        let kind = nodes[i]["kind"].as_str().unwrap_or_default().to_string();
        let mut texts = |me: &mut Self, f: &mut dyn FnMut(&mut Look)| {
            let all = me.texts(nodes, i);
            if all.is_empty() {
                me.note(line, format!("a {kind} has no text"));
            }
            all.iter().for_each(|t| f(me.looks.get_mut(t).expect("made")));
        };
        match set {
            Set::Light(_) => {}
            Set::Text(t) if self.is(i, "TEXTAREA") => self.looks.get_mut(&i).expect("made").text = Some(t.clone()),
            Set::Add(t) => {
                if !self.is(i, "TEXTAREA") {
                    return self.note(line, format!("a {kind} isn't a text area"));
                }
                let l = self.looks.get_mut(&i).expect("made");
                l.text = Some(match l.text.take() {
                    Some(before) if !before.is_empty() => format!("{before}\n{t}"),
                    _ => t.clone(),
                });
            }
            Set::Level(level) => {
                nodes[i]["level"] = json!(level);
                nodes[i]["turn"] = json!(turn + 1);
                if *level < 0 && nodes[i]["parent"] == 0 {
                    nodes[i]["shown"] = json!(false);
                    self.note(line, "under the world: the game doesn't show it".into());
                }
            }
            Set::Text(t) => texts(self, &mut |l| {
                l.text = Some(t.clone());
                say(&mut l.node, "Text", text(t));
            }),
            Set::TextColor(c) => {
                let mut c = rgba(*c);
                // A text with no part opaque said is seen whole.
                c[3] = if c[3] == 0.0 { 1.0 } else { c[3] };
                texts(self, &mut |l| say(&mut l.node, "FontColor", c.map(ValueKind::Number).to_vec()));
            }
            Set::Font(file, height) => {
                if self.game.find(file).is_none() {
                    return self.note(line, format!("no font \"{file}\": the one before stays"));
                }
                texts(self, &mut |l| {
                    let font = vec![ValueKind::Str(file.clone()), ValueKind::Number(*height)];
                    for s in ["FrameFont", "Font", "FontHeight"] {
                        let v = if s == "FontHeight" { vec![ValueKind::Number(*height)] } else { font.clone() };
                        say(&mut l.node, s, v);
                    }
                });
            }
            Set::Align(v, h) => {
                let name = |a: u8| vec![ValueKind::Name(format!("JUSTIFY{}", crate::moves::ALIGNS[usize::from(a)]))];
                texts(self, &mut |l| {
                    say(&mut l.node, "FontJustificationV", name(*v));
                    say(&mut l.node, "FontJustificationH", name(*h));
                });
            }
            Set::Texture(file) => {
                let (at, statement) = if self.is(i, "BACKDROP") {
                    (Some(i), "BackdropBackground")
                } else if self.is(i, "SIMPLESTATUSBAR") {
                    (Some(i), "BarTexture")
                } else if self.is(i, "SIMPLEBUTTON") {
                    (self.part(nodes, i, "NormalTexture"), "File")
                } else {
                    (Some(i).filter(|i| matches!(&self.looks[i].node.what, Is::Art(a) if !a.string)), "File")
                };
                let Some(l) = at.and_then(|i| self.looks.get_mut(&i)) else { return self.note(line, format!("a {kind} has no texture of its own")) };
                say(&mut l.node, statement, text(file));
            }
            Set::Model(file, camera) => {
                if !self.is(i, "SPRITE") {
                    return self.note(line, format!("a {kind} has no model"));
                }
                let statement = if self.is(i, "STATUSBAR") {
                    "StatusBarSprite"
                } else if self.is(i, "CONTROL") {
                    "ControlArt"
                } else {
                    "BackgroundArt"
                };
                let l = self.looks.get_mut(&i).expect("made");
                say(&mut l.node, statement, text(file));
                say(&mut l.node, "SpriteCamera", vec![ValueKind::Number(*camera as f64)]);
            }
            Set::Color(c) => {
                let model = self.is(i, "SPRITE");
                let art: Vec<usize> = Self::within(nodes, i).into_iter().filter(|k| matches!(&self.looks[k].node.what, Is::Art(_))).collect();
                if !model && art.is_empty() {
                    return self.note(line, format!("a {kind} isn't coloured: a model is, a simple frame's String and Texture"));
                }
                for k in if model { vec![i] } else { art } {
                    self.looks.get_mut(&k).expect("made").color = Some(*c);
                }
            }
            // Its children's too, as they are now.
            Set::Alpha(a) => {
                for k in Self::within(nodes, i) {
                    nodes[k]["alpha"] = json!((*a).clamp(0, 255) as f64 / 255.0);
                }
            }
            Set::Scale(s) => {
                if *s <= 0.0 {
                    return self.note(line, "a scale is over 0".into());
                }
                for k in Self::within(nodes, i) {
                    nodes[k]["scale"] = json!(s);
                }
            }
            Set::Enable(on) => {
                self.looks.get_mut(&i).expect("made").enabled = *on;
                self.mark(nodes, i);
                let parts = [("ControlBackdrop", "ControlDisabledBackdrop"), ("NormalTexture", "DisabledTexture"), ("NormalText", "DisabledText")];
                for (normal, disabled) in parts {
                    if let (Some(n), Some(d)) = (self.part(nodes, i, normal), self.part(nodes, i, disabled)) {
                        nodes[n]["shown"] = json!(on);
                        nodes[d]["shown"] = json!(!on);
                    }
                }
            }
            // As the game keeps it when its lines are counted (`area`).
            Set::Value(v) if self.is(i, "TEXTAREA") => self.looks.get_mut(&i).expect("made").bar[2] = v.max(0.0),
            // A menu's item by its place: its title's text.
            Set::Value(v) if self.is(i, "POPUPMENU") => {
                let item = nodes[i]["items"].get(*v as usize).and_then(Value::as_str).map(str::to_string);
                if let (Some(t), Some(title)) = (item, self.part(nodes, i, "PopupTitleFrame")) {
                    self.set(nodes, title, &Set::Text(t), None, name, line, turn);
                }
            }
            Set::Value(_) | Set::Range(..) if !["SIMPLESTATUSBAR", "STATUSBAR", "SLIDER"].iter().any(|k| self.is(i, k)) => self.note(line, format!("a {kind}'s value isn't shown here")),
            Set::Value(v) => {
                let b = &mut self.looks.get_mut(&i).expect("made").bar;
                b[2] = v.max(b[0].min(b[1])).min(b[1]);
            }
            Set::Range(least, most) => {
                let b = &mut self.looks.get_mut(&i).expect("made").bar;
                *b = [*least, *most, b[2].max(least.min(*most)).min(*most)];
            }
            Set::Step(v) if self.is(i, "SLIDER") => self.looks.get_mut(&i).expect("made").step = Some(*v).filter(|v| *v > 0.0),
            Set::Step(_) => self.note(line, format!("a {kind} has no step")),
            Set::Checked(on) => {
                self.looks.get_mut(&i).expect("made").checked = *on;
                self.mark(nodes, i);
            }
            Set::Tip(_) => {
                if let Some(t) = tip {
                    nodes[t]["shown"] = json!(false);
                    nodes[t]["tip"] = json!(true);
                }
            }
        }
    }

    /// Everything set: the frames' own sizes (a text's, a model's), then
    /// as they're laid out, what each draws.
    pub(crate) fn finish(&mut self, nodes: &mut [Value]) {
        let of: Vec<usize> = (0..nodes.len()).filter(|i| self.looks.contains_key(i) && nodes[*i]["gone"] != true).collect();
        for &i in &of {
            let l = &self.looks[&i];
            if layout::shown_text(&self.lib, &l.node).is_some() {
                let file = self.skin.font(self.game, &l.node, l.decorated).0;
                self.fonts.read(self.game, &file);
            } else if let Some((name, _)) = layout::shown_model(&l.node) {
                self.models.read(self.game, &self.skin.file(&l.node, name, l.decorated));
            }
        }
        for &i in &of {
            let l = &self.looks[&i];
            let model = layout::shown_model(&l.node).map(|m| m.0);
            let Some(shown) = l.text.as_deref().or_else(|| layout::shown_text(&self.lib, &l.node)).or(model) else { continue };
            let size = [0, 1].map(|k| nodes[i]["size"][k].as_f64().unwrap_or(0.0));
            let own = if model.is_none() {
                let (file, height) = self.skin.font(self.game, &l.node, l.decorated);
                self.fonts.size(&file, shown, height, size[0] as f32)
            } else {
                measure(self.skin, self.fonts, &self.models)(shown, &l.node, 0.0)
            };
            // A model's only where its points don't say the size.
            let sides = |along: usize| nodes[i]["points"].as_array().into_iter().flatten().filter_map(|p| POINTS.iter().position(|q| p["point"] == *q)).map(|p| if along == 0 { p % 3 } else { p / 3 }).collect::<BTreeSet<_>>().len();
            let whole = [0, 1].map(|k| if size[k] > 0.0 || model.is_some() && sides(k) > 1 { size[k] } else { f64::from(own[k]) });
            nodes[i]["size"] = json!(whole);
        }
        crate::moves::lay(nodes);
        // What a slider and a text area put by their own sizes.
        let mut put = false;
        for &i in &of {
            if self.is(i, "SLIDER") {
                put |= self.thumb(nodes, i);
            } else if self.is(i, "TEXTAREA") {
                put |= self.area(nodes, i);
            }
        }
        if put {
            crate::moves::lay(nodes);
            // An area's bar is as tall as it only now.
            for &i in of.iter().filter(|i| self.is(**i, "SLIDER")) {
                self.thumb(nodes, i);
            }
            crate::moves::lay(nodes);
        }
        for &i in &of {
            let draw = self.drawing(nodes, i);
            nodes[i]["draw"] = draw;
            if let Some(b) = self.mouse_bar(nodes, i) {
                nodes[i]["bar"] = b;
            }
        }
        self.ties(nodes);
        // The game's own lit ones.
        for (&i, l) in &self.lights {
            if nodes[i]["draw"]["kind"] == "model" && nodes[i]["made"] != true {
                nodes[i]["draw"]["light"] = l.clone();
            }
        }
    }

    /// A text area's lines, those seen of them.
    fn drawn_lines(&mut self, nodes: &[Value], i: usize) -> Value {
        let l = &self.looks[&i];
        let Some((text, (inset, high, wide, seen))) = l.text.as_ref().filter(|t| !t.is_empty()).zip(self.lines(nodes, i)) else { return Value::Null };
        let (file, height) = self.skin.font(self.game, &l.node, l.decorated);
        let scale = nodes[i]["scale"].as_f64().unwrap_or(1.0);
        // How many aren't seen, how many of them are under.
        let [_, under, v] = l.bar;
        let most = seen.min(self.most_lines(i));
        let mut d = json!({
            "kind": "text", "text": text, "font": file, "height": f64::from(height) * scale, "color": [1.0, 1.0, 1.0, 1.0], "h": "JUSTIFYLEFT", "v": "JUSTIFYTOP",
            "offset": [0.0, 0.0], "lines": {"most": most, "under": v.trunc(), "more": under, "high": high * scale, "inset": inset * scale, "wide": wide * scale},
        });
        if let Some(a) = nodes[i]["alpha"].as_f64().filter(|a| *a < 1.0) {
            d["alpha"] = json!(a);
        }
        d
    }

    /// What the mouse changes in the view: a slider's value (its thumb's
    /// node), a text area's by its bar. `whole`: the value's the mouse's
    /// part of all the bar's length, a scroll bar's; a slider's of as much
    /// as its thumb goes.
    fn mouse_bar(&self, nodes: &[Value], i: usize) -> Option<Value> {
        let area = self.is(i, "TEXTAREA");
        if !area && (!self.is(i, "SLIDER") || nodes[i]["part"] == "TextAreaScrollBar" || !self.looks[&i].enabled) {
            return None;
        }
        let bar = if area { self.part(nodes, i, "TextAreaScrollBar")? } else { i };
        let l = &self.looks[&i];
        let [least, most, value] = l.bar;
        Some(json!({
            "least": least, "most": most, "value": value, "step": if area { Some(1.0) } else { l.step }, "thumb": self.part(nodes, bar, "SliderThumbButtonFrame")?,
            "upright": self.looks[&bar].node.prop("SliderLayoutVertical").is_some(), "whole": self.is(bar, "SCROLLBAR"),
        }))
    }

    /// A slider's thumb, along it at its value: from its left, its bottom.
    fn thumb(&self, nodes: &mut [Value], i: usize) -> bool {
        let Some(c) = self.part(nodes, i, "SliderThumbButtonFrame") else { return false };
        let Some([long, high]) = sides(&nodes[i]) else { return false };
        let [least, most, v] = self.looks[&i].bar;
        let part = if most > least { ((v - least) / (most - least)).clamp(0.0, 1.0) } else { 0.0 };
        let upright = self.looks[&i].node.prop("SliderLayoutVertical").is_some();
        let own = |k: usize| nodes[c]["size"][k].as_f64().unwrap_or(0.0);
        let (at, [x, y]) = if upright { ("BOTTOM", [0.0, part * (high - own(1)).max(0.0)]) } else { ("LEFT", [part * (long - own(0)).max(0.0), 0.0]) };
        nodes[c]["points"] = json!([{"point": at, "to": nodes[i]["name"], "node": i, "toPoint": at, "x": x, "y": y, "own": false, "said": false}]);
        true
    }

    /// A text area's numbers: its inset, its lines' height and gap, how
    /// wide they are (by its bar, seen or not, and 0.0165 more), how many
    /// are seen.
    fn lines(&self, nodes: &[Value], i: usize) -> Option<(f64, f64, f64, usize)> {
        let said = |p: &str, or: f64| self.looks[&i].node.prop(p).and_then(|p| p.numbers().first().copied()).map_or(or, f64::from);
        let (inset, high) = (said("TextAreaInset", 0.01), said("TextAreaLineHeight", 0.015) + said("TextAreaLineGap", 0.0));
        let [wide, tall] = sides(&nodes[i])?;
        let bar = self.part(nodes, i, "TextAreaScrollBar").map_or(0.03, |c| nodes[c]["size"][0].as_f64().unwrap_or(0.0));
        // Whole lines of its height are one less in the game's floats
        // (0.06 of 0.015: 3, in both areas looked at).
        let seen = (tall - inset * 2.0) / high - 1e-4;
        Some((inset, high, (wide - 2.0 * inset - bar - 0.0165).max(0.0), seen.max(0.0) as usize))
    }

    /// The most lines a text area keeps: the last ones.
    fn most_lines(&self, i: usize) -> usize {
        self.looks[&i].node.prop("TextAreaMaxLines").and_then(|p| p.numbers().first().copied()).filter(|n| *n > 0.0).map_or(usize::MAX, |n| n as usize)
    }

    /// Its scroll bar: as tall as it, seen when not all its lines are, at
    /// the last of them or as many lines up as the code says.
    fn area(&mut self, nodes: &mut [Value], i: usize) -> bool {
        let Some((inset, _, wide, seen)) = self.lines(nodes, i) else { return false };
        let Some(c) = self.part(nodes, i, "TextAreaScrollBar") else { return false };
        let l = &self.looks[&i];
        let (file, height) = self.skin.font(self.game, &l.node, l.decorated);
        self.fonts.read(self.game, &file);
        let all = l.text.as_deref().map_or(0.0, |t| self.fonts.size(&file, t, height, wide as f32)[1] / height).round() as usize;
        let under = all.min(self.most_lines(i)).saturating_sub(seen) as f64;
        let bar = &mut self.looks.get_mut(&i).expect("made").bar;
        *bar = [0.0, under, bar[2].min(under)];
        let at = bar[2];
        nodes[c]["shown"] = json!(under > 0.0);
        nodes[c]["size"][1] = json!((sides(&nodes[i]).map_or(0.0, |s| s[1]) - 2.0 * inset).max(0.0));
        self.looks.get_mut(&c).expect("made").bar = [0.0, under.max(1.0), at];
        true
    }

    fn drawing(&mut self, nodes: &[Value], i: usize) -> Value {
        if self.is(i, "TEXTAREA") {
            return self.drawn_lines(nodes, i);
        }
        let l = &self.looks[&i];
        let mut d = drawn(&self.lib, self.skin, &l.node, l.decorated, self.textures);
        if d.is_null() {
            return d;
        }
        let scale = nodes[i]["scale"].as_f64().unwrap_or(1.0);
        let alpha = nodes[i]["alpha"].as_f64().unwrap_or(1.0);
        let times = |v: &Value| if let Some(a) = v.as_array() { a.iter().map(|v| v.as_f64().unwrap_or(0.0) * scale).collect() } else { v.as_f64().map_or(Value::Null, |v| json!(v * scale)) };
        if alpha < 1.0 && d["kind"] != "model" {
            d["alpha"] = json!(alpha);
        }
        match d["kind"].as_str() {
            // (A backdrop's corners, insets and tiles stay as they are.)
            Some("text") => {
                let (file, height) = self.skin.font(self.game, &l.node, l.decorated);
                d["font"] = json!(file);
                d["height"] = json!(f64::from(height) * scale);
                for k in ["shadowOffset", "offset"] {
                    d[k] = times(&d[k]);
                }
                if let Some(t) = &l.text {
                    d["text"] = json!(t);
                }
                if let Some(c) = l.color {
                    d["color"] = json!(rgba(c));
                }
                // A disabled button's.
                let up = nodes[i]["parent"].as_u64().map(|p| p as usize).filter(|_| nodes[i]["part"] == "ButtonText");
                let off = up.is_some_and(|p| self.looks.get(&p).is_some_and(|l| !l.enabled));
                if let Some(c) = l.node.prop("FontDisabledColor").filter(|_| off).map(|p| p.numbers()).filter(|c| c.len() >= 3) {
                    d["color"] = json!(c);
                }
            }
            Some("texture") => {
                if let Some(c) = l.color {
                    d["color"] = json!(rgba(c));
                }
                if self.is(i, "SIMPLESTATUSBAR") {
                    let [least, most, v] = l.bar;
                    d["part"] = json!(if most > least { (v - least) / (most - least) } else { 0.0 });
                }
            }
            Some("model") if d["sprite"].is_string() => {
                d["scale"] = json!(d["scale"].as_f64().unwrap_or(1.0) * scale);
                d["alpha"] = json!(d["alpha"].as_f64().unwrap_or(1.0) * alpha);
                if let Some(c) = l.color {
                    d["tint"] = json!(rgba(c)[..3]);
                }
                if d["part"].is_number() {
                    let [least, most, v] = l.bar;
                    d["part"] = json!(if most > least { (v - least) / (most - least) } else { 0.0 });
                }
                d["key"] = json!(format!("code {i}"));
                let style = |k: usize, what: &str| self.looks.get(&k).is_some_and(|l| crate::frames::styled(&l.node, what));
                let above = |yes: &dyn Fn(usize) -> bool| {
                    let mut at = Some(i);
                    while let Some(k) = at.filter(|k| !yes(*k)) {
                        at = nodes[k]["parent"].as_u64().map(|p| p as usize);
                    }
                    at
                };
                d["view"] = above(&|k| style(k, "SETSVIEWPORT")).map_or(Value::Null, |k| nodes[k]["rect"].clone());
                // The nearest light, on all that's in its frame.
                if !style(i, "NOSHADING")
                    && let Some(k) = above(&|k| self.lights.contains_key(&k))
                {
                    d["light"] = self.lights[&k].clone();
                }
            }
            _ => {}
        }
        d
    }
}

/// CScrollBar's step (its constructor's).
const SCROLL_STEP: f64 = 0.01;

/// How long and high a frame is, by its own numbers (its scale out).
fn sides(n: &Value) -> Option<[f64; 2]> {
    let r = |k: usize| n["rect"][k].as_f64();
    let scale = n["scale"].as_f64().unwrap_or(1.0);
    Some([(r(2)? - r(0)?) / scale, (r(3)? - r(1)?) / scale])
}

#[cfg(test)]
#[path = "made.test.rs"]
pub(crate) mod tests;
