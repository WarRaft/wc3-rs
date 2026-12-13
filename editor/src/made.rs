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
    /// A bar's least, most and value.
    bar: [f64; 3],
    color: Option<u32>,
    enabled: bool,
}

pub(crate) struct Made<'a> {
    game: &'a Game,
    lib: Library,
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

impl<'a> Made<'a> {
    pub(crate) fn new(game: &'a Game, lib: &Library, skin: &'a Skin, fonts: &'a mut Fonts, textures: &'a mut BTreeSet<String>) -> Made<'a> {
        Made { game, lib: lib.clone(), skin, fonts, textures, models: Models::default(), looks: HashMap::new(), lights: HashMap::new(), notes: Vec::new() }
    }

    /// Said of a line of the code (0: none of it, other code's).
    fn note(&mut self, line: usize, text: String) {
        if line > 0 && !self.notes.iter().any(|n| n.0 == line && n.1 == text) {
            self.notes.push((line, text));
        }
    }

    /// `BlzLoadTOCFile`.
    pub(crate) fn toc(&mut self, path: &str, line: usize) {
        let game = self.game;
        let Some((bytes, _)) = game.read(path) else { return self.note(line, format!("no file \"{path}\"")) };
        let before = self.lib.problems.len();
        self.lib.read_toc(&wc3_server::document::decode(bytes), &mut |p| game.read(p).map(|(b, _)| wc3_server::document::decode(b)));
        let said: Vec<String> = self.lib.problems[before..].iter().map(|p| format!("{} line {}: {}", self.lib.files[p.file], p.span.start_line, p.message)).collect();
        said.into_iter().for_each(|s| self.note(line, s));
    }

    /// What it's made of; None: the game makes nothing.
    fn definition(&mut self, of: &Of, line: usize) -> Option<Frame> {
        match of {
            Of::Named(name, simple) => {
                let Some(f) = self.lib.frame(name).cloned() else {
                    self.note(line, format!("no frame \"{name}\" in the TOCs read (BlzLoadTOCFile): nothing is made"));
                    return None;
                };
                if is_a(&f.kind, "SIMPLEFRAME") != *simple {
                    self.note(line, format!("\"{name}\" is a {}: {} makes it, this makes nothing", f.kind, if *simple { "BlzCreateFrame" } else { "BlzCreateSimpleFrame" }));
                    return None;
                }
                Some((*f).clone())
            }
            Of::Type(kind, from) => {
                if !from.is_empty() && self.lib.frame(from).is_none() {
                    self.note(line, format!("no frame \"{from}\" in the TOCs read to inherit: nothing is made"));
                    return None;
                }
                let name = format!("made:{kind}:{from}");
                let before = self.lib.problems.len();
                let inherits = if from.is_empty() { String::new() } else { format!(" INHERITS WITHCHILDREN \"{from}\"") };
                let file = format!("Frame \"{kind}\" \"{name}\"{inherits} {{\n}}\n");
                self.lib.read_file(&format!("{name}.fdf"), &mut |_| Some(file.clone()));
                if let Some(p) = self.lib.problems.get(before) {
                    let said = p.message.clone();
                    self.note(line, said);
                }
                self.lib.frame(&name).map(|f| (**f).clone())
            }
        }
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
            if i == 0 {
                v["parent"] = json!(parent);
                v["key"] = json!(key);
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
            self.looks.insert(at + i, Look { node: n.clone(), decorated, text: None, bar: [0.0, 100.0, 50.0], color: None, enabled: true });
        }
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
        if self.is(i, "EDITBOX") {
            return self.part(nodes, i, "EditTextFrame").into_iter().collect();
        }
        if !self.is(i, "TEXTBUTTON") {
            return Vec::new();
        }
        if let Some(t) = self.part(nodes, i, "ButtonText") {
            return vec![t];
        }
        // One with no ButtonText: the game's own, from its top left.
        let Some(t) = self.make(nodes, &String::new(), &Of::Type("TEXT".into(), String::new()), "", i, 0, 0) else { return Vec::new() };
        nodes[t]["key"] = Value::Null;
        nodes[t]["part"] = json!("ButtonText");
        nodes[t]["points"] = json!([{"point": "TOPLEFT", "to": "", "node": i, "toPoint": "TOPLEFT", "x": 0.0, "y": 0.0, "own": false, "said": false}]);
        vec![t]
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
    pub(crate) fn put_under(&mut self, nodes: &mut [Value], i: usize, parent: usize, line: usize) {
        if Self::within(nodes, i).contains(&parent) {
            return self.note(line, "its parent is in it: the game leaves it as it is".into());
        }
        nodes[i]["parent"] = json!(parent);
    }

    /// How it looks changed, by the native `name`; `tip`: the frame a
    /// tooltip is.
    pub(crate) fn set(&mut self, nodes: &mut Vec<Value>, i: usize, set: &Set, tip: Option<usize>, name: &str, line: usize) {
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
                let parts = [("ControlBackdrop", "ControlDisabledBackdrop"), ("NormalTexture", "DisabledTexture"), ("NormalText", "DisabledText")];
                for (normal, disabled) in parts {
                    if let (Some(n), Some(d)) = (self.part(nodes, i, normal), self.part(nodes, i, disabled)) {
                        nodes[n]["shown"] = json!(on);
                        nodes[d]["shown"] = json!(!on);
                    }
                }
            }
            Set::Value(_) | Set::Range(..) if !self.is(i, "SIMPLESTATUSBAR") && !self.is(i, "STATUSBAR") => self.note(line, format!("a {kind}'s value isn't shown here")),
            Set::Value(v) => {
                let b = &mut self.looks.get_mut(&i).expect("made").bar;
                b[2] = v.max(b[0].min(b[1])).min(b[1]);
            }
            Set::Range(least, most) => {
                let b = &mut self.looks.get_mut(&i).expect("made").bar;
                *b = [*least, *most, b[2].max(least.min(*most)).min(*most)];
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
        for &i in &of {
            let draw = self.drawing(nodes, i);
            nodes[i]["draw"] = draw;
        }
        // The game's own lit ones.
        for (&i, l) in &self.lights {
            if nodes[i]["draw"]["kind"] == "model" && nodes[i]["made"] != true {
                nodes[i]["draw"]["light"] = l.clone();
            }
        }
    }

    fn drawing(&mut self, nodes: &[Value], i: usize) -> Value {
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

#[cfg(test)]
#[path = "made.test.rs"]
mod tests;
