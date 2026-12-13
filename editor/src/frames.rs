//! An FDF file's frames as the game draws them, without the game: what
//! the Frames view shows (`extension/fdf-view.js`). The definitions and
//! their layout are fdf-rs's (checked against Game.dll's); here the
//! files are found (the game's `FrameDef.toc`, then the toc beside the
//! file that lists it, the file's text as its editor has it), names made
//! files (`DecorateFileNames`: `UI\war3skins.txt`, the map's
//! `war3mapSkin.txt` over it), texts measured by their font.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use fdf_rs::defs::{Frame, Library, is_a};
use fdf_rs::layout::{self, Node, POINTS, To, What};
use serde_json::{Value, json};
use wc3_server::game::Game;

/// A text's width for its advances in ems and its height: the game's font
/// pictures' (Game.dll 1.26a's widths of its own texts in FRIZQT__, by
/// the heights it drew them of: 0.93 to 0.99, its advances whole pixels
/// of a picture 32 high at most, the font's hints' own).
const EM: f32 = 0.965;

/// The skin's names (`EscMenuBackground`) to files: the race's, the
/// default's under it, the map's over both.
pub struct Skin(HashMap<String, String>);

impl Skin {
    pub fn read(game: &Game, race: &str) -> Skin {
        let mut out = HashMap::new();
        let doc = |name: &str| game.read_patched(name).map(|t| bni_rs::parse(&t));
        let mut take = |doc: Option<&bni_rs::Document>, section: &str| {
            for item in doc.and_then(|d| d.section(section)).map_or(&[][..], |s| &s.items) {
                if let Some(k) = &item.key {
                    out.insert(k.text.trim().to_ascii_lowercase(), item.value_text().trim().trim_matches('"').to_string());
                }
            }
        };
        let skins = doc("UI\\war3skins.txt");
        take(skins.as_ref(), "Default");
        take(skins.as_ref(), race);
        let map = doc("war3mapSkin.txt");
        take(map.as_ref(), "CustomSkin");
        Skin(out)
    }

    /// The file of the skin's `name` (itself, when it's no name of its).
    pub(crate) fn named(&self, name: &str) -> String {
        self.0.get(&name.to_ascii_lowercase()).map_or(name, String::as_str).to_string()
    }

    pub(crate) fn file(&self, n: &Node, name: &str, decorated: bool) -> String {
        let file = if decorated || n.prop("DecorateFileNames").is_some() { self.0.get(&name.to_ascii_lowercase()).map_or(name, String::as_str) } else { name };
        file.to_string()
    }

    /// A text's font's file and height as the game has them: a name that's
    /// no file (a skin's, with no `DecorateFileNames`), or none said, its
    /// own.
    pub(crate) fn font(&self, game: &Game, n: &Node, decorated: bool) -> (String, f32) {
        let (name, height) = font(n);
        let file = self.file(n, &name, decorated);
        if game.find(&file).is_some() { (file, height) } else { (self.named("MasterFont"), 0.012) }
    }
}

/// The fonts' advances: by file, each character's in ems.
#[derive(Default)]
pub struct Fonts(HashMap<String, Option<Vec<u8>>>);

impl Fonts {
    /// The font's file read, if it isn't.
    pub(crate) fn read(&mut self, game: &Game, file: &str) {
        self.0.entry(file.to_ascii_lowercase()).or_insert_with(|| game.read(file).map(|(b, _)| b));
    }

    /// The files read.
    pub(crate) fn files(&self) -> Vec<&String> {
        self.0.keys().collect()
    }

    /// A text's size at `height`, broken at `width` (0: at its own ends).
    pub(crate) fn size(&self, font: &str, text: &str, height: f32, width: f32) -> [f32; 2] {
        let text = plain(text);
        let of = |t: &str| self.width(font, t) * height * EM;
        let widest = text.split('\n').map(of).fold(0.0, f32::max);
        [widest, if text.is_empty() { 0.0 } else { height * lines(&text, width, &of) as f32 }]
    }

    fn width(&self, font: &str, text: &str) -> f32 {
        let face = self.0.get(&font.to_ascii_lowercase()).and_then(Option::as_ref).and_then(|b| ttf_parser::Face::parse(b, 0).ok());
        let Some(face) = face else { return text.chars().count() as f32 * 0.5 };
        let em = f32::from(face.units_per_em());
        text.chars().filter_map(|c| face.glyph_hor_advance(face.glyph_index(c)?)).map(|a| f32::from(a) / em).sum()
    }
}

/// The models' own sizes: by file (lower case), what a frame with no size
/// of its own takes ([`layout::shown_model`]), as `Game.dll` does: the
/// model's extent's (`MODL`), across and up.
#[derive(Default)]
pub struct Models(HashMap<String, [f32; 2]>);

impl Models {
    pub(crate) fn read(&mut self, game: &Game, file: &str) {
        self.0.entry(file.to_ascii_lowercase()).or_insert_with(|| {
            let model = crate::placed::read_model(game, file).and_then(|(_, b)| mdx_rs::parse_file(&b).ok());
            model.as_ref().and_then(|m| m.info()).map_or([0.0; 2], |i| [0, 1].map(|k| (i.extent.max[k] - i.extent.min[k]).max(0.0)))
        });
    }
}

/// A text as it's shown: the game's colours and line breaks out of it.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('|') {
        out += &rest[..i];
        let after = &rest[i + 1..];
        match after.chars().next() {
            Some('c' | 'C') if after.len() >= 9 && after.is_char_boundary(9) => rest = &after[9..],
            Some('r' | 'R') => rest = &after[1..],
            Some('n' | 'N') => {
                out.push('\n');
                rest = &after[1..];
            }
            _ => {
                out.push('|');
                rest = after;
            }
        }
    }
    out + rest
}

/// A text's font (as said: its name or file) and height: `FrameFont`, a
/// string's `Font`, `FontHeight`.
fn font(n: &Node) -> (String, f32) {
    let p = n.prop("FrameFont").or_else(|| n.prop("Font"));
    let height = n.prop("FontHeight").or(p).and_then(|p| p.numbers().first().copied()).unwrap_or(0.011);
    (p.and_then(|p| p.text()).unwrap_or("MasterFont").to_string(), height)
}

/// A text broken into lines no wider than `width` (0: its own only).
fn lines(text: &str, width: f32, of: &dyn Fn(&str) -> f32) -> usize {
    let mut n = 0;
    for line in text.split('\n') {
        n += 1;
        let mut now = String::new();
        for word in line.split(' ').filter(|_| width > 0.0) {
            let next = if now.is_empty() { word.to_string() } else { format!("{now} {word}") };
            if !now.is_empty() && of(&next) > width {
                n += 1;
                now = word.to_string();
            } else {
                now = next;
            }
        }
    }
    n
}

fn flag(n: &Node, name: &str) -> bool {
    n.prop(name).is_some()
}

fn numbers(n: &Node, name: &str) -> Vec<f32> {
    n.prop(name).map(|p| p.numbers()).unwrap_or_default()
}

fn text_of<'a>(n: &'a Node, name: &str) -> Option<&'a str> {
    n.prop(name).and_then(|p| p.text()).filter(|t| !t.is_empty())
}

/// What a node draws, for the page (JSON), the textures it names told.
pub(crate) fn drawn(lib: &Library, skin: &Skin, n: &Node, frame_decorated: bool, textures: &mut BTreeSet<String>) -> Value {
    let mut file = |name: &str| {
        let f = skin.file(n, name, frame_decorated);
        textures.insert(f.clone());
        f
    };
    if let Some(t) = layout::shown_text(lib, n) {
        let (f, height) = font(n);
        let color = |name: &str, or: [f32; 4]| {
            let c = numbers(n, name);
            if c.len() < 3 { json!(or) } else { json!([c[0], c[1], c[2], c.get(3).copied().unwrap_or(1.0)]) }
        };
        return json!({
            "kind": "text", "text": t, "font": skin.file(n, &f, true), "height": height,
            "color": color("FontColor", [1.0; 4]),
            "shadow": n.prop("FontShadowColor").map(|_| color("FontShadowColor", [0.0; 4])), "shadowOffset": numbers(n, "FontShadowOffset"),
            "h": text_of(n, "FontJustificationH").unwrap_or("JUSTIFYLEFT"), "v": text_of(n, "FontJustificationV").unwrap_or("JUSTIFYMIDDLE"),
            "offset": numbers(n, "FontJustificationOffset"),
        });
    }
    if let Some((name, statement)) = layout::shown_model(n) {
        let model = matches!(&n.what, What::Frame(f) if f.kind.eq_ignore_ascii_case("MODEL"));
        // What the game does with each is measured: `../UI/README.md`,
        // "Models in an FDF".
        return json!({
            "kind": "model", "sprite": "model", "file": skin.file(n, name, frame_decorated), "statement": statement,
            "scale": if model { 1.0 } else { layout::sprite_scale(n) },
            "camera": if statement == "BackgroundArt" && !model { numbers(n, "SpriteCamera").first().filter(|c| **c >= 0.0).map(|c| *c as u32) } else { None },
            "alpha": numbers(n, "Alpha").first().map_or(1.0, |a| (a / 255.0).clamp(0.0, 1.0)),
            "still": model,
            "part": (statement == "StatusBarSprite").then(|| bar_part(&numbers(n, "Values"))),
        });
    }
    match &n.what {
        What::Art(a) => match a.prop("File").and_then(|p| p.text()) {
            Some(t) => json!({"kind": "texture", "file": file(t), "coords": numbers(n, "TexCoord"), "blend": text_of(n, "AlphaMode"), "color": numbers(n, "Color")}),
            None => Value::Null,
        },
        What::Frame(f) if is_a(&f.kind, "BACKDROP") => {
            let mut at = |name: &str| text_of(n, name).map(&mut file);
            json!({
                "kind": "backdrop", "background": at("BackdropBackground"), "edge": at("BackdropEdgeFile"),
                "corner": at("BackdropCornerFile"), "left": at("BackdropLeftFile"), "right": at("BackdropRightFile"), "top": at("BackdropTopFile"), "bottom": at("BackdropBottomFile"),
                "tile": flag(n, "BackdropTileBackground"), "size": numbers(n, "BackdropBackgroundSize").first(), "insets": numbers(n, "BackdropBackgroundInsets"),
                "corners": text_of(n, "BackdropCornerFlags").unwrap_or(""), "cornerSize": numbers(n, "BackdropCornerSize").first(),
                "mirrored": flag(n, "BackdropMirrored"), "half": flag(n, "BackdropHalfSides"),
            })
        }
        What::Frame(f) if is_a(&f.kind, "HIGHLIGHT") => match text_of(n, "HighlightAlphaFile") {
            Some(t) => json!({"kind": "highlight", "file": file(t), "add": text_of(n, "HighlightAlphaMode") == Some("ADD")}),
            None => Value::Null,
        },
        What::Frame(f) if is_a(&f.kind, "SIMPLESTATUSBAR") => match text_of(n, "BarTexture") {
            // At its value when it's made, 50 of 0 to 100.
            Some(t) => json!({"kind": "texture", "file": file(t), "part": 0.5}),
            None => Value::Null,
        },
        // Its model is said by code.
        What::Frame(f) if is_a(&f.kind, "SPRITE") && !is_a(&f.kind, "CONTROL") || f.kind.eq_ignore_ascii_case("MODEL") => json!({"kind": "model", "file": null}),
        What::Frame(_) => Value::Null,
    }
}

/// How much of its animation a status bar shows: its value (50 when it's
/// made) between its `Values`' two (0 and 100); past the end, round again.
fn bar_part(values: &[f32]) -> f32 {
    let (least, most) = (values.first().copied().unwrap_or(0.0), values.get(1).copied().unwrap_or(100.0));
    let part = if most == least { 0.0 } else { (50.0 - least) / (most - least) };
    if part > 1.0 { part.fract() } else { part.max(0.0) }
}

/// Has its `LayerStyle` this?
pub(crate) fn styled(n: &Node, what: &str) -> bool {
    n.props().iter().any(|p| p.name == "LayerStyle" && p.text().is_some_and(|t| t.split('|').any(|s| s.trim() == what)))
}

/// The part of the screen a frame's model is drawn in: the nearest frame's,
/// itself or above, whose `LayerStyle` has `SETSVIEWPORT` (None: all of it).
fn viewport(nodes: &[Node], i: usize) -> Option<[f32; 4]> {
    let mut at = Some(i);
    while let Some(k) = at {
        if styled(&nodes[k], "SETSVIEWPORT") {
            return nodes[k].rect;
        }
        at = nodes[k].parent;
    }
    None
}

/// Is `path` (as the game names it) `file` on the disk: its end?
fn names(file: &Path, path: &str) -> bool {
    let (file, path) = (file.to_string_lossy().replace('\\', "/").to_lowercase(), path.replace('\\', "/").to_lowercase());
    file == path || file.ends_with(&format!("/{path}"))
}

/// The library `file` is read in: the game's own files, then the toc
/// beside it that lists it, up to it; its text `text`. And its place in
/// the library's files.
pub fn library(game: &Game, file: &Path, text: &str) -> (Library, usize) {
    let mut lib = Library::default();
    let mut read = |p: &str| if names(file, p) { Some(text.to_string()) } else { game.read(p).map(|(b, _)| wc3_server::document::decode(b)) };
    if let Some((toc, _)) = game.read(wc3_server::game::FRAME_FILES) {
        lib.read_toc(&wc3_server::document::decode(toc), &mut read);
    }
    let mine = |lib: &Library| lib.files.iter().position(|f| names(file, f));
    let beside = file.parent().and_then(|d| std::fs::read_dir(d).ok());
    for toc in beside.into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("toc"))) {
        if mine(&lib).is_some() {
            break;
        }
        let Ok(bytes) = std::fs::read(&toc) else { continue };
        let list = fdf_rs::toc::parse(&wc3_server::document::decode(bytes)).files;
        if let Some(at) = list.iter().position(|f| names(file, &f.text)) {
            for f in &list[..=at] {
                lib.read_file(&f.text, &mut read);
            }
        }
    }
    let me = mine(&lib).unwrap_or_else(|| {
        // No toc lists it: read by its own name.
        let own = file.to_string_lossy().into_owned();
        lib.read_file(&own, &mut read);
        lib.files.len() - 1
    });
    (lib, me)
}

/// What the view shows of `file` (its text `text`): its frames, the one
/// named `want` (else the first with something in it) laid out in the
/// skin of `race`; JSON.
pub fn view(game: &Game, file: &Path, text: &str, want: &str, race: &str) -> Value {
    let (lib, me) = library(game, file, text);
    let at = |s: fdf_rs::Span| json!([s.start_line, s.start_col, s.end_line, s.end_col]);
    let mut all: Vec<_> = lib.all().into_iter().filter(|f| f.file == me).cloned().collect();
    all.sort_by_key(|f| f.span.start_line);
    let problems: Vec<Value> = lib.problems.iter().filter(|p| p.file == me).map(|p| json!({"span": at(p.span), "message": p.message})).collect();
    let list: Vec<Value> = all.iter().map(|f| json!({"name": f.name, "kind": f.kind, "span": at(f.span)})).collect();
    let shown = all.iter().find(|f| f.name == want).or_else(|| all.iter().find(|f| !f.children.is_empty() || !f.art.is_empty())).or(all.first());
    let Some(frame) = shown else { return json!({"frames": list, "problems": problems, "nodes": []}) };

    let skin = Skin::read(game, race);
    let mut fonts = Fonts::default();
    let mut models = Models::default();
    // The fonts its texts name and the models read first: the layout
    // measures by them.
    for n in layout::layout(&lib, frame, None, &|_, _, _| [0.0; 2]) {
        if layout::shown_text(&lib, &n).is_some() {
            let file = skin.file(&n, &font(&n).0, true);
            fonts.read(game, &file);
        } else if let Some((name, _)) = layout::shown_model(&n) {
            models.read(game, &skin.file(&n, name, false));
        }
    }
    let nodes = laid_out(&lib, frame, &skin, &fonts, &models);
    let mut textures = BTreeSet::new();
    let mut out: Vec<Value> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let decorated = matches!(&n.what, What::Art(_)) && n.parent.is_some_and(|p| nodes[p].prop("DecorateFileNames").is_some());
            let (kind, own, span, chain, layer) = match &n.what {
                What::Frame(f) => (f.kind.as_str(), f.file == me && !f.copied, f.span, f.chain.clone(), None),
                What::Art(a) => (if a.string { "String" } else { "Texture" }, a.file == me, a.span, Vec::new(), a.layer.clone()),
            };
            let points: Vec<Value> = n
                .points
                .iter()
                .map(|p| {
                    let (to, tp, node) = match &p.to {
                        To::Screen => (None, 0, None),
                        To::Node(t, tp) => (Some(nodes[*t].name().unwrap_or("").to_string()), *tp, Some(*t)),
                        To::Missing(t, tp) => (Some(t.clone()), *tp, None),
                    };
                    json!({"point": POINTS[p.point as usize], "to": to, "node": node, "toPoint": POINTS[tp as usize], "x": p.x, "y": p.y, "own": p.said.is_some_and(|s| s.0 == me && s.1.start_line >= span.start_line && s.1.end_line <= span.end_line), "said": p.said.is_some()})
                })
                .collect();
            let mut draw = drawn(&lib, &skin, n, decorated, &mut textures);
            if draw["sprite"].is_string() {
                // The page's name for it: the same as frames come and go around it.
                let name = n.name().unwrap_or_default();
                let before = nodes[..i].iter().filter(|o| o.name().unwrap_or_default() == name).count();
                draw["key"] = json!(format!("{name}#{before}"));
                draw["view"] = json!(viewport(&nodes, i));
            }
            json!({
                "parent": n.parent, "name": n.name(), "kind": kind, "part": n.part, "shown": n.shown, "rect": n.rect, "size": n.size, "points": points,
                "own": own, "span": at(span), "chain": chain, "layer": layer, "draw": draw,
                "cut": matches!(&n.what, What::Frame(f) if !is_a(&f.kind, "SIMPLEFRAME")),
            })
        })
        .collect();
    crate::console::levels(&mut out);
    json!({"frames": list, "shown": frame.name, "problems": problems, "nodes": out, "textures": textures, "fonts": fonts.files()})
}

/// Texts measured by the fonts of their nodes, models by their files.
pub(crate) fn measure<'a>(skin: &'a Skin, fonts: &'a Fonts, models: &'a Models) -> impl Fn(&str, &Node, f32) -> [f32; 2] + 'a {
    |text, n, width| {
        if layout::shown_model(n).is_some() {
            let own = models.0.get(&skin.file(n, text, false).to_ascii_lowercase()).copied().unwrap_or_default();
            return own.map(|s| s * layout::sprite_scale(n));
        }
        let (f, height) = font(n);
        fonts.size(&skin.file(n, &f, true), text, height, width)
    }
}

/// The frame laid out, its texts measured.
fn laid_out(lib: &Library, frame: &std::rc::Rc<Frame>, skin: &Skin, fonts: &Fonts, models: &Models) -> Vec<Node> {
    let measure = measure(skin, fonts, models);
    let nodes = layout::layout(lib, frame, None, &measure);
    if nodes[0].rect.is_some() {
        return nodes;
    }
    // Code says where it goes: the middle of the screen here.
    let [w, h] = nodes[0].size;
    layout::layout(lib, frame, Some([0.4 - w / 2.0, 0.3 + h / 2.0]), &measure)
}

/// The text's changes that give the frame at `at` (line, column) its new
/// place: `{"at": [line, col], "points": [{point, to, toPoint, x, y}],
/// "size": [w | null, h | null]}`; `[{"span", "text"}]`.
pub fn place(text: &str, change: &Value) -> Result<Value, String> {
    let n = |v: &Value| v.as_u64().map(|n| n as usize);
    let (Some(line), Some(col)) = (n(&change["at"][0]), n(&change["at"][1])) else { return Err("at: the frame's line and column".into()) };
    let points: Vec<_> = change["points"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|p| {
            let s = |k: &str| p[k].as_str().unwrap_or_default().to_string();
            fdf_rs::edit::Point { point: s("point"), to: s("to"), to_point: s("toPoint"), x: p["x"].as_f64().unwrap_or(0.0), y: p["y"].as_f64().unwrap_or(0.0) }
        })
        .collect();
    let changes = fdf_rs::edit::place(text, line, col, &points, [change["size"][0].as_f64(), change["size"][1].as_f64()]).ok_or(format!("no frame at line {line} (the text changed?)"))?;
    Ok(changes.iter().map(|c| json!({"span": [c.span.start_line, c.span.start_col, c.span.end_line, c.span.end_col], "text": c.text})).collect())
}

#[cfg(test)]
#[path = "frames.test.rs"]
mod tests;
