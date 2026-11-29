//! The model viewer's backend: `wc3 model`, one process for a window's
//! model views, answering each over stdio in frames as the editor's
//! ([`crate::protocol`]). A view asks with a model (its bytes, `.mdx`, or
//! its text, MDL: what its editor has now, saved or not), the file it's
//! of, the animation and how big a texture may be; the answer is what
//! it is ([`INFO`]: JSON) and the model as the World Editor's page draws
//! it ([`crate::protocol::ServerMsg::Objects`]: one model, its textures,
//! the animation baked). The textures are looked up as the game does,
//! through the project of the file (the nearest `wc3.bni` above it: its
//! game folders, its roots; a model inside a map, with that map), each
//! project's files opened once.

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;

use wc3_server::game::{Game, Lookup};

use crate::protocol::{ObjectsMsg, ServerMsg};

/// A view's question (the page's): strings `id`, the file, the animation
/// (its index, `-1` for Stand), the largest texture side, then the model's
/// bytes.
pub const VIEW: u8 = 1;
/// The answer's first frame: strings `id` and the model's JSON; an
/// `OBJECTS` frame follows.
pub const INFO: u8 = 2;

/// Runs until stdin closes: 0, or 1 when stdio fails.
pub fn run() -> i32 {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let mut viewer = Viewer::default();
    loop {
        match crate::protocol::read_frame(&mut input) {
            Ok(Some((VIEW, body))) => {
                let frames = viewer.answer(&body);
                for f in frames {
                    if output.write_all(&f).is_err() {
                        return 1;
                    }
                }
                if output.flush().is_err() {
                    return 1;
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => return 0,
            Err(e) => {
                eprintln!("wc3 model: {e}");
                return 1;
            }
        }
    }
}

/// The parts of a body: each a `u32` length and its bytes.
fn parts(body: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 4 <= body.len() {
        let len = u32::from_le_bytes(body[at..at + 4].try_into().expect("4")) as usize;
        let end = (at + 4 + len).min(body.len());
        out.push(&body[at + 4..end]);
        at = end;
    }
    out
}

/// A frame of `kind` with strings.
pub fn frame(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let len: usize = parts.iter().map(|p| 4 + p.len()).sum();
    let mut out = Vec::with_capacity(5 + len);
    out.extend_from_slice(&(len as u32).to_le_bytes());
    out.push(kind);
    for p in parts {
        out.extend_from_slice(&(p.len() as u32).to_le_bytes());
        out.extend_from_slice(p);
    }
    out
}

/// The game's files of each project (by its manifest and the map a file
/// is in), opened once.
#[derive(Default)]
pub struct Viewer {
    games: HashMap<Lookup, Game>,
}

impl Viewer {
    /// The answer to a [`VIEW`] body: its two frames.
    pub fn answer(&mut self, body: &[u8]) -> Vec<Vec<u8>> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file) = (text(0), text(1));
        let sequence: i64 = text(2).parse().unwrap_or(-1);
        let cap: u32 = text(3).parse().unwrap_or(1024);
        let bytes = p.get(4).copied().unwrap_or_default();
        let (info, objects) = self.view(Path::new(&file), bytes, sequence, cap);
        vec![frame(INFO, &[id.as_bytes(), info.as_bytes()]), ServerMsg::Objects(objects).encode()]
    }

    /// The game's files `file` is read with.
    fn game(&mut self, file: &Path) -> (&Game, String) {
        let found = wc3_server::project::find_manifest(file).and_then(|m| {
            let src = std::fs::read_to_string(&m).ok()?;
            let root = m.parent()?.to_path_buf();
            Some((wc3_server::project::load(&root, &src).0, m))
        });
        let (lookup, project) = match &found {
            Some((project, manifest)) => (Lookup::for_file(project, file), manifest.parent().map(|p| p.display().to_string()).unwrap_or_default()),
            None => (Lookup::default(), String::new()),
        };
        let game = self.games.entry(lookup.clone()).or_insert_with(|| lookup.open().0);
        (game, project)
    }

    /// What a model is (JSON) and how it's drawn.
    pub fn view(&mut self, file: &Path, bytes: &[u8], sequence: i64, cap: u32) -> (String, ObjectsMsg) {
        let path = file.display().to_string();
        let m = match mdx_rs::parse_file(bytes) {
            Ok(m) => m,
            Err(e) => {
                let info = format!("{{\"path\":{},\"error\":{}}}", json(&path), json(&e.to_string()));
                return (info, ObjectsMsg::default());
            }
        };
        let seqs = m.sequences();
        let chosen = if sequence >= 0 && (sequence as usize) < seqs.len() {
            Some(sequence as usize)
        } else {
            seqs.iter().position(|s| s.name.text().to_ascii_lowercase().starts_with("stand")).or((!seqs.is_empty()).then_some(0))
        };
        let shown = only(&m, chosen);
        let (game, project) = self.game(file);
        let (mut textures, mut texture_of) = (Vec::new(), HashMap::new());
        let mut model = crate::placed::load_parsed(&path, &shown, None, game, &mut textures, &mut texture_of, cap);
        // One, where the model is, as it is: red's team colour.
        let mut one = vec![0.0f32; crate::placed::INSTANCE];
        one[4..7].copy_from_slice(&[1.0, 1.0, 1.0]);
        one[7..10].copy_from_slice(&[1.0, 1.0, 1.0]);
        one[10..13].copy_from_slice(&[1.0, 0.012, 0.012]);
        model.instances = one;
        let list = |v: &[String]| format!("[{}]", v.join(","));
        let sequences: Vec<String> = seqs
            .iter()
            .map(|s| format!("{{\"name\":{},\"start\":{},\"end\":{},\"looping\":{},\"moveSpeed\":{}}}", json(&s.name.text()), s.start, s.end, s.flags & 1 == 0, s.move_speed))
            .collect();
        let texs: Vec<String> = m
            .textures()
            .iter()
            .map(|t| {
                let file = t.path.text();
                let error = textures.iter().find(|x| x.path.eq_ignore_ascii_case(&file)).map(|x| x.error.clone()).unwrap_or_default();
                format!("{{\"path\":{},\"replaceableId\":{},\"error\":{}}}", json(&file), t.replaceable_id, json(&error))
            })
            .collect();
        let geosets = m.geosets();
        let vertices: usize = geosets.iter().map(|g| g.vertices.len()).sum();
        let triangles: usize = geosets.iter().map(|g| g.faces.len() / 3).sum();
        let nodes = m.bones().len() + m.helpers().len();
        let (min, max) = if model.geosets.is_empty() { ([-50.0; 3], [50.0; 3]) } else { (model.min, model.max) };
        let info = format!(
            "{{\"path\":{},\"project\":{},\"name\":{},\"version\":{},\"sequence\":{},\"sequences\":{},\"geosets\":{},\"vertices\":{vertices},\"triangles\":{triangles},\"nodes\":{nodes},\"textures\":{},\"min\":{:?},\"max\":{:?},\"error\":{}}}",
            json(&path),
            json(&project),
            json(&m.info().map(|i| i.name.text()).unwrap_or_default()),
            m.version(),
            chosen.map_or(-1, |c| c as i64),
            list(&sequences),
            geosets.len(),
            list(&texs),
            min,
            max,
            json(&model.error),
        );
        (info, ObjectsMsg { first_texture: 0, first_model: 0, textures, models: vec![model], notes: Vec::new() })
    }
}

/// `m` with the animation `chosen` its only one, named `Stand` (what the
/// World Editor's drawing bakes and shows a geoset in).
fn only(m: &mdx_rs::Model, chosen: Option<usize>) -> mdx_rs::Model {
    let mut out = m.clone();
    for c in &mut out.chunks {
        if let mdx_rs::Chunk::Sequences(v) = c {
            let picked: Vec<mdx_rs::Sequence> = chosen.and_then(|i| v.get(i).cloned()).into_iter().collect();
            *v = picked;
            if let Some(s) = v.first_mut() {
                s.name = mdx_rs::Fixed::new("Stand", 80);
            }
        }
    }
    out
}

/// A JSON string.
fn json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
#[path = "viewer.test.rs"]
mod tests;

