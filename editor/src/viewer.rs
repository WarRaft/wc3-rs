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
use std::path::{Path, PathBuf};

use wc3_server::game::{Game, Lookup};

use crate::protocol::{ObjectsMsg, ServerMsg};

/// A view's question (the page's): strings `id`, the file, the animation
/// (its index, `-1` for Stand), the largest texture side, the model's
/// bytes, the frame to show still (empty: the animation played), the
/// tileset whose light it's in (its letter; `L` without it), then the
/// animations played over it (JSON: `[{"sequence": 4, "weight": 1,
/// "root": "Bone_Chest", "looping": true}]`, `anim::Layer`; none empty),
/// then the graphics: empty the file as it is, `sd` or `hd` the game's
/// model of its name (`Units\\Human\\Footman\\Footman.mdx`) of Reforged's
/// SD or HD files, its textures too; `game:` and a project's folder that
/// project's game alone ([`Viewer::drawn_with`]).
pub const VIEW: u8 = 1;
/// The answer's first frame: strings `id` and the model's JSON; an
/// `OBJECTS` frame follows.
pub const INFO: u8 = 2;
/// An edit's question: strings `id`, the file, the operations (a JSON
/// list, `mdx_rs::edit::json`), then the model's text.
pub const EDIT: u8 = 3;
/// Its answer: strings `id`, `1` and the model's new text (MDL), or `0`
/// and why not; then what each did (a JSON list of strings).
pub const EDITED: u8 = 4;
/// How often a played animation is sampled (frames a second, the most
/// frames): finer than the World Editor's, one model being drawn.
pub const RATE: crate::anim::Rate = crate::anim::Rate::Play(60.0, 1800);
/// An export's question: strings `id`, the file, the format (`gltf`:
/// `gltf::export`; `classic`: `classic::export`, a `.mdx` and its
/// textures as BLP; `reforged`: `mdx_rs::convert::to_reforged`), the model's text, then where it's written (its
/// textures' paths from the map's root folder it's in).
pub const EXPORT: u8 = 5;
/// Its answer: strings `id`, `1` and the file's bytes, or `0` and why
/// not; what was left out (a JSON list of strings); then each texture
/// written with it, its path in the model and its bytes.
pub const EXPORTED: u8 = 6;
/// A sound's question: strings `id`, the model's file (its game's files
/// looked through), the sound's path (`Units\\Human\\Footman\\FootmanDeath.wav`).
pub const SOUND: u8 = 7;
/// Its answer: strings `id`, `1` and its bytes (as the game has it:
/// `.flac`, `.wav` ...), or `0` and why not.
pub const SOUNDED: u8 = 8;
/// Frames to write: strings `id`, the files' base name, the format (`png`,
/// `sheet`, `gif`, `webp`), frames a second, `1` to cut them to what they
/// draw, the angles, a WebP's quality (`1` lossless); then each frame: its width and height (`u32`s) and its
/// pixels (RGBA, top to bottom).
pub const PACK: u8 = 9;
/// Its answer: strings `id`, `1` and what was done (JSON), or `0` and why
/// not; then each file, its name and its bytes.
pub const PACKED: u8 = 10;
/// The game's files (the storage explorer): strings `id`, a file of the
/// project (its `wc3.bni` ...), the graphics (empty the project's, `sd`,
/// `hd`). Its answer ([`LISTED`]): `id`, every file's name (`\\n` apart).
pub const LIST: u8 = 11;
pub const LISTED: u8 = 12;
/// A file of the game's: `id`, a file of the project (a model: its
/// folder looked in too), the graphics, its
/// name, `mdl` for a model as its text form (MDL). Its answer ([`READ_ANSWER`]): `id`, `1`, its bytes and the
/// map's file it is ([`own_file`]; empty: the game's), or `0`
/// and why not.
/// (a model named without its variation: the ones there are, a line each,
/// after why: [`variations`]).
pub const READ: u8 = 13;
pub const READ_ANSWER: u8 = 14;
/// A texture's picture, small: `id`, a file of the project, the graphics,
/// its name, its largest side. Its answer ([`THUMBED`]): `id`, `1` and a
/// PNG, or `0` and why not.
pub const THUMB: u8 = 15;
pub const THUMBED: u8 = 16;
/// An FDF file's frames (the Frames view, [`crate::frames`]): `id`, the
/// file, its text, the frame to show (empty: the first), the race whose
/// skin; then, when it's an edit, the change (JSON, `frames::place`). Its
/// answer ([`FRAMED`]): `id`, `1` and the JSON, or `0` and why not.
pub const FRAMES: u8 = 17;
pub const FRAMED: u8 = 18;
/// The game's console as a unit of the project's map picked has it (the
/// Console view, [`crate::console`]): `id`, the project's `wc3.bni`, the
/// unit's index (empty: the viewer's first), its card, the race whose
/// skin, `1` to read the map anew, the function that moves its frames
/// (its file, the file's text, its name: [`crate::moves`]; empty: none),
/// and a frame's change (JSON: the answer is the text's edits then), the
/// project's other files typed and not saved (JSON: `[[path, text]]`), what
/// the player did with its frames (JSON: [`crate::moves::Act`]s). Its answer ([`CONSOLED`]): `id`, `1` and the JSON, or `0` and why not.
pub const CONSOLE: u8 = 19;
pub const CONSOLED: u8 = 20;
/// A model the game's interface draws (the Console view's and the Frames
/// view's, [`crate::sprites`]): `id`, the project's `wc3.bni` (or a file of
/// it), `portrait`, `clock` or `model` (an FDF's), the model's file, the
/// owner (a player's number), a portrait's animation tokens (by commas;
/// `still`: a MODEL frame's), which of its animations (a number; an FDF's
/// camera's, or nothing), the clock's hour (a status bar's part, or
/// nothing), the largest texture side. Its answer ([`SPRITED`]): `id`,
/// `1`, the JSON and the model (an `Objects` frame's body), or `0` and why
/// not.
pub const SPRITE: u8 = 21;
pub const SPRITED: u8 = 22;
/// The project's functions that move frames: `id`, the project's
/// `wc3.bni`, and nothing (their list: `[{"file", "name", "line"}]`), or a
/// file (in the project), its text and a new function's name (the text
/// with it, and its line). Its answer ([`MOVERED`]): `id`, `1` and the
/// JSON, or `0` and why not.
pub const MOVERS: u8 = 23;
pub const MOVERED: u8 = 24;
/// The game whose files a model in no project is read with (the viewer's
/// Game line): its folder, empty none. From then on; no answer.
pub const OUTSIDE: u8 = 25;
/// The animation that's none: the model as its file has it, every
/// geoset shown, nothing moving (where it's edited).
pub const BIND_POSE: i64 = -2;

/// Runs until stdin closes: 0, or 1 when stdio fails.
pub fn run() -> i32 {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let mut viewer = Viewer::default();
    loop {
        match crate::protocol::read_frame(&mut input) {
            Ok(Some((kind @ (VIEW | EDIT | EXPORT | SOUND | PACK | LIST | READ | THUMB | FRAMES | CONSOLE | SPRITE | MOVERS), body))) => {
                let frames = match kind {
                    LIST | READ | THUMB => vec![viewer.storage_answer(kind, &body)],
                    VIEW => viewer.answer(&body),
                    FRAMES => vec![viewer.frames_answer(&body)],
                    CONSOLE => vec![viewer.console_answer(&body)],
                    MOVERS => vec![movers_answer(&body)],
                    SPRITE => vec![viewer.sprite_answer(&body)],
                    EDIT => vec![viewer.edit_answer(&body)],
                    SOUND => vec![viewer.sound_answer(&body)],
                    PACK => vec![pack_answer(&body)],
                    _ => vec![viewer.export_answer(&body)],
                };
                for f in frames {
                    if output.write_all(&f).is_err() {
                        return 1;
                    }
                }
                if output.flush().is_err() {
                    return 1;
                }
            }
            Ok(Some((OUTSIDE, body))) => viewer.outside(&body),
            Ok(Some(_)) => {}
            Ok(None) => return 0,
            Err(e) => {
                eprintln!("wc3 model: {e}");
                return 1;
            }
        }
    }
}

/// The project of a `wc3.bni`.
fn project_at(manifest: &Path) -> Result<wc3_server::project::Project, String> {
    let src = std::fs::read_to_string(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    Ok(wc3_server::project::load(manifest.parent().unwrap_or(Path::new("")), &src).0)
}

/// The dialect a code file of the project is read in.
fn dialect_of(manifest: &Path, file: &Path, text: &str) -> jass_rs::Dialect {
    let doc = wc3_server::document::Document::new(wc3_server::document::Language::Jass, 0, text.into(), Some(file.into()));
    wc3_server::analysis::jass_dialect(&doc, project_at(manifest).ok().as_ref())
}

/// The answer to a [`MOVERS`] body.
pub fn movers_answer(body: &[u8]) -> Vec<u8> {
    let p = parts(body);
    let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let (manifest, file) = (text(1), text(2));
    let manifest = Path::new(&manifest);
    let made = (|| -> Result<serde_json::Value, String> {
        let project = project_at(manifest)?;
        if file.is_empty() {
            let files = wc3_server::build::code_files(&project, &["j"]).into_iter().filter_map(|f| {
                let text = wc3_server::document::decode(std::fs::read(&f).ok()?);
                let found = crate::moves::list(&text, dialect_of(manifest, &f, &text));
                Some(found.into_iter().map(move |(name, line)| serde_json::json!({"file": f, "name": name, "line": line})))
            });
            return Ok(files.flatten().collect());
        }
        let path = Path::new(&file);
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("j")) || !wc3_server::build::is_code(&project, path) {
            return Err(format!("{file} isn't the project's code: a .j file that [code] sources= in wc3.bni has"));
        }
        let (text, line) = crate::moves::new_function(&text(3), dialect_of(manifest, path, &text(3)), &text(4))?;
        Ok(serde_json::json!({"text": text, "line": line}))
    })();
    match made {
        Ok(v) => frame(MOVERED, &[text(0).as_bytes(), b"1", v.to_string().as_bytes()]),
        Err(e) => frame(MOVERED, &[text(0).as_bytes(), b"0", e.as_bytes()]),
    }
}

/// The answer to a [`PACK`] body.
pub fn pack_answer(body: &[u8]) -> Vec<u8> {
    let p = parts(body);
    let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let id = text(0);
    let answer = (|| -> Result<(Vec<(String, Vec<u8>)>, Vec<String>), String> {
        let format = crate::capture::Format::of(&text(2)).ok_or(format!("no format {:?}: png, sheet, gif, webp", text(2)))?;
        let o = crate::capture::Options { format, fps: text(3).parse().unwrap_or(15.0), crop: text(4) == "1", angles: text(5).parse().unwrap_or(1), quality: text(6).parse().unwrap_or(1.0) };
        let frames = p[7.min(p.len())..]
            .iter()
            .map(|f| {
                let u = |i: usize| f.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().expect("4"))).ok_or("a frame's size");
                Ok(crate::capture::Frame { width: u(0)?, height: u(4)?, rgba: f.get(8..).ok_or("a frame's pixels")?.to_vec() })
            })
            .collect::<Result<Vec<_>, String>>()?;
        crate::capture::pack(frames, &text(1), o)
    })();
    match answer {
        Ok((files, notes)) => {
            let notes = serde_json::Value::from(notes).to_string();
            let mut out: Vec<&[u8]> = vec![id.as_bytes(), b"1", notes.as_bytes()];
            for (name, b) in &files {
                out.push(name.as_bytes());
                out.push(b);
            }
            frame(PACKED, &out)
        }
        Err(e) => frame(PACKED, &[id.as_bytes(), b"0", e.as_bytes()]),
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
    /// Each project's map as the game reads it, for its console.
    consoles: HashMap<Lookup, (Game, crate::console::Map)>,
    /// The projects' code as the Console view's functions call it, by
    /// file: when it was written, what's in it.
    code: HashMap<PathBuf, (Option<std::time::SystemTime>, crate::moves::Code)>,
    /// Each project's tilesets: letter and name (`UI\\WorldEditData.txt`
    /// `[TileSets]`, the editor's strings).
    tilesets: HashMap<Lookup, Vec<(char, String)>>,
    /// The things' light through the day, by tileset (`light::load`).
    lights: HashMap<(Lookup, char), Vec<f32>>,
    /// While a view is made: the game's SD (`false`) or HD files (`true`)
    /// over the project's `hd=` (View's Graphics).
    hd: Option<bool>,
    /// While a view is made: read with this project's game alone (`game:`,
    /// a preview's for the site: the map's own files would be in it).
    alone: Option<PathBuf>,
    /// The game whose files those in no project are read with ([`OUTSIDE`]).
    outside: Option<PathBuf>,
    /// Each file's model in the game's files (its name there), once found.
    game_names: HashMap<(std::path::PathBuf, Lookup), Option<String>>,
}

impl Viewer {
    /// An [`OUTSIDE`] body.
    pub fn outside(&mut self, body: &[u8]) {
        self.outside = parts(body).first().filter(|f| !f.is_empty()).map(|f| PathBuf::from(String::from_utf8_lossy(f).into_owned()));
    }

    /// The graphics a question says ([`VIEW`], [`LIST`]), till it's
    /// answered (then empty): `sd`, `hd`, or `game:` and the folder of a
    /// project: the files of the game it names (the first that is one)
    /// and nothing over them: no map (nor its tileset's archive, nor its
    /// data's), no folder put over the game, no icons made.
    fn drawn_with(&mut self, graphics: &str) {
        self.hd = match graphics {
            "sd" => Some(false),
            "hd" => Some(true),
            _ => None,
        };
        self.alone = graphics.strip_prefix("game:").map(PathBuf::from);
    }

    /// The answer to a [`VIEW`] body: its two frames.
    pub fn answer(&mut self, body: &[u8]) -> Vec<Vec<u8>> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file) = (text(0), text(1));
        let sequence: i64 = text(2).parse().unwrap_or(-1);
        let cap: u32 = text(3).parse().unwrap_or(1024);
        let bytes = p.get(4).copied().unwrap_or_default();
        let at = text(5).parse::<u32>().ok();
        let tileset = text(6).chars().next().unwrap_or('L');
        let layers = text(7);
        self.drawn_with(&text(8));
        let (info, objects) = self.view_layered(Path::new(&file), bytes, sequence, cap, at, tileset, &layers);
        self.drawn_with("");
        vec![frame(INFO, &[id.as_bytes(), info.as_bytes()]), ServerMsg::Objects(objects).encode()]
    }

    /// The answer to an [`EDIT`] body.
    pub fn edit_answer(&mut self, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file, ops) = (text(0), text(1), text(2));
        match self.edit(Path::new(&file), &ops, p.get(3).copied().unwrap_or_default()) {
            Ok((text, said)) => frame(EDITED, &[id.as_bytes(), b"1", text.as_bytes(), said.as_bytes()]),
            Err(e) => frame(EDITED, &[id.as_bytes(), b"0", e.as_bytes(), b"[]"]),
        }
    }

    /// The answer to a [`LIST`], [`READ`] or [`THUMB`] body: the game's
    /// files of the project, its SD or HD ones when said.
    pub fn storage_answer(&mut self, kind: u8, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file) = (text(0), text(1));
        self.drawn_with(&text(2));
        let mut own = self.lookup_of(Path::new(&file)).roots;
        // Asked by a model rather than the project: its folder too.
        let beside = Path::new(&file).parent().filter(|_| wc3_build::resource::Kind::of(&file).is_some());
        own.extend(beside.map(Path::to_path_buf));
        let (game, _) = self.game(Path::new(&file));
        let out = match kind {
            LIST => {
                let mut names = game.names();
                names.sort_unstable_by_key(|n| n.to_ascii_lowercase());
                names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
                frame(LISTED, &[id.as_bytes(), names.join("\n").as_bytes()])
            }
            // As the game finds it: a model named `.mdl` is read as its `.mdx` ...
            READ => match read_beside(game, &text(3), beside).map(|(n, b, s)| (b, own_file(&own, &n, &s))) {
                Some((bytes, own)) if text(4) == "mdl" => match mdx_rs::parse_file(&bytes).map_err(|e| e.to_string()).and_then(|m| mdx_rs::mdl::to_mdl(&m)) {
                    Ok(t) => frame(READ_ANSWER, &[id.as_bytes(), b"1", t.as_bytes(), own.as_bytes()]),
                    Err(e) => frame(READ_ANSWER, &[id.as_bytes(), b"0", format!("{}: {e}", text(3)).as_bytes()]),
                },
                Some((bytes, own)) => frame(READ_ANSWER, &[id.as_bytes(), b"1", &bytes, own.as_bytes()]),
                None => frame(READ_ANSWER, &[id.as_bytes(), b"0", format!("{} isn't in the game's files", text(3)).as_bytes(), variations(game, &text(3)).join("\n").as_bytes()]),
            },
            _ => {
                let size: u32 = text(4).parse().unwrap_or(96);
                match crate::textures::capped(game, &text(3), size) {
                    Ok((w, h, rgba)) => {
                        // Down to `size` at most (the mip under it may be bigger than asked when it's the smallest).
                        let k = (w.max(h) as f32 / size as f32).ceil().max(1.0) as u32;
                        let (sw, sh) = ((w / k).max(1), (h / k).max(1));
                        let mut small = Vec::with_capacity((sw * sh * 4) as usize);
                        for y in 0..sh {
                            for x in 0..sw {
                                let at = (((y * k) * w + x * k) * 4) as usize;
                                small.extend_from_slice(&rgba[at..at + 4]);
                            }
                        }
                        frame(THUMBED, &[id.as_bytes(), b"1", &crate::png::encode(sw, sh, &small)])
                    }
                    Err(e) => frame(THUMBED, &[id.as_bytes(), b"0", e.as_bytes()]),
                }
            }
        };
        self.drawn_with("");
        out
    }

    /// The answer to a [`CONSOLE`] body.
    pub fn console_answer(&mut self, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let lookup = self.lookup_of(Path::new(&text(1)));
        if text(5) == "1" {
            self.consoles.remove(&lookup);
            // Its textures too: the map's own may have changed.
            self.games.remove(&lookup);
        }
        let (game, map) = self.consoles.entry(lookup.clone()).or_insert_with(|| {
            let game = lookup.open().0;
            let map = crate::console::Map::read(&game);
            (game, map)
        });
        let failed = |why: String| frame(CONSOLED, &[text(0).as_bytes(), b"0", why.as_bytes()]);
        let moves = match text(6) {
            f if f.is_empty() => None,
            f => {
                let file = Path::new(&f);
                let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let manifest = text(1);
                let manifest = Path::new(&manifest);
                let project = project_at(manifest).ok();
                // Files as they're typed, not saved.
                let typed: Vec<(PathBuf, String)> = serde_json::from_str(&text(10)).unwrap_or_default();
                let others = project.as_ref().map(|p| wc3_server::build::code_files(p, &["j"])).unwrap_or_default();
                let others: Vec<PathBuf> = others.into_iter().filter(|o| o != file).collect();
                let mut unsaved = HashMap::new();
                for o in &others {
                    let name = o.file_name().unwrap_or_default().to_string_lossy();
                    if let Some((_, text)) = typed.iter().find(|t| t.0 == *o) {
                        unsaved.insert(o, crate::moves::Code::read(&name, text, dialect_of(manifest, o, text)));
                        continue;
                    }
                    let when = std::fs::metadata(o).and_then(|m| m.modified()).ok();
                    if self.code.get(o).is_none_or(|c| c.0 != when) {
                        let text = std::fs::read(o).map(wc3_server::document::decode).unwrap_or_default();
                        self.code.insert(o.clone(), (when, crate::moves::Code::read(&name, &text, dialect_of(manifest, o, &text))));
                    }
                }
                let code: Vec<&crate::moves::Code> = others.iter().filter_map(|o| unsaved.get(o).or_else(|| self.code.get(o).map(|c| &c.1))).collect();
                let typed = typed.iter().flat_map(|(path, text)| lookup.roots.iter().filter_map(move |r| Some((path, path.strip_prefix(r).ok()?.to_string_lossy().replace('/', "\\"), text))));
                // Not one under another of its name.
                let typed = typed.filter(|(path, name, _)| game.find(name).is_none_or(|s| matches!(s, wc3_server::game::Source::File(f) if f == **path)));
                let typed = typed.map(|(_, name, text)| (name.to_lowercase(), text.clone())).collect::<HashMap<_, _>>();
                match crate::moves::read(&text(7), dialect_of(manifest, file, &text(7)), &text(8), &code, Some(crate::moves::Files { game, map, typed: &typed, unit: text(2).parse().ok() }), &crate::moves::Act::read(&text(11))) {
                    Ok(m) => Some(m.with_hold(project.is_some_and(|p| wc3_server::jvm::wanted(&p)))),
                    Err(e) => return failed(format!("{name}: {e}")),
                }
            }
        };
        let said = crate::console::view(game, map, text(2).parse().ok(), &text(3), &text(4), moves.as_ref());
        if let Some(moves) = moves.filter(|_| !text(9).is_empty()) {
            let change = serde_json::from_str(&text(9)).unwrap_or_default();
            return match moves.place(said["nodes"].as_array().map_or(&[][..], Vec::as_slice), &change) {
                Ok(edits) => frame(CONSOLED, &[text(0).as_bytes(), b"1", edits.to_string().as_bytes()]),
                Err(e) => failed(e),
            };
        }
        match said["nodes"].as_array() {
            Some(n) if !n.is_empty() && map.has_frames() => frame(CONSOLED, &[text(0).as_bytes(), b"1", said.to_string().as_bytes()]),
            _ => frame(CONSOLED, &[text(0).as_bytes(), b"0", b"the game's files aren't found: [project] game= in wc3.bni says where it is"]),
        }
    }

    /// The answer to a [`SPRITE`] body.
    pub fn sprite_answer(&mut self, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, project, name) = (text(0), text(1), text(3));
        let sprite = match text(2).as_str() {
            "clock" => crate::sprites::Sprite::Clock { hour: text(7).parse::<f32>().unwrap_or(12.0).rem_euclid(24.0) },
            "model" => crate::sprites::Sprite::Model(crate::sprites::Named { still: text(5) == "still", camera: text(6).parse().ok(), part: text(7).parse().ok() }),
            _ => crate::sprites::Sprite::Portrait { props: text(5).split(',').map(str::to_string).collect(), variant: text(6).parse().unwrap_or(0) },
        };
        let failed = |why: String| frame(SPRITED, &[id.as_bytes(), b"0", why.as_bytes()]);
        let file = Path::new(&project);
        let (game, _) = self.game(file);
        let found = match sprite {
            crate::sprites::Sprite::Portrait { .. } => crate::sprites::portrait_of(game, &name),
            crate::sprites::Sprite::Clock { .. } | crate::sprites::Sprite::Model(_) => crate::placed::read_model(game, &name),
        };
        let Some((path, bytes)) = found else { return failed(format!("{name}: not in the game's files or the roots")) };
        let m = match mdx_rs::parse_file(&bytes) {
            Ok(m) => m,
            Err(e) => return failed(format!("{path}: {e}")),
        };
        let ids: Vec<u32> = m.textures().iter().map(|t| t.replaceable_id).filter(|id| *id > 2).collect();
        let replaceable = self.replaceables(file, 'L', &ids);
        let (game, _) = self.game(file);
        let team = crate::textures::average(game, &format!("ReplaceableTextures\\TeamColor\\TeamColor{:02}.blp", text(4).parse::<u32>().unwrap_or(0))).map_or([0.5; 3], |c| c.map(|v| v as f32 / 255.0));
        // An FDF's frame has no owner: no texture there, white.
        let team = if matches!(sprite, crate::sprites::Sprite::Model(_)) { [1.0; 3] } else { team };
        let (said, objects) = crate::sprites::sprite(game, &path, &m, &sprite, &replaceable, team, text(8).parse().unwrap_or(1024));
        // The frame's body alone: its length and kind are this frame's.
        frame(SPRITED, &[id.as_bytes(), b"1", said.to_string().as_bytes(), &ServerMsg::Objects(objects).encode()[5..]])
    }

    /// The answer to a [`FRAMES`] body.
    pub fn frames_answer(&mut self, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file) = (text(0), text(1));
        let said = match text(5) {
            change if !change.is_empty() => serde_json::from_str(&change).map_err(|e| e.to_string()).and_then(|c| crate::frames::place(&text(2), &c)),
            _ => Ok(crate::frames::view(self.game(Path::new(&file)).0, Path::new(&file), &text(2), &text(3), &text(4))),
        };
        match said {
            Ok(v) => frame(FRAMED, &[id.as_bytes(), b"1", v.to_string().as_bytes()]),
            Err(e) => frame(FRAMED, &[id.as_bytes(), b"0", e.as_bytes()]),
        }
    }

    /// The answer to a [`SOUND`] body.
    pub fn sound_answer(&mut self, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file, sound) = (text(0), text(1), text(2));
        let (game, _) = self.game(Path::new(&file));
        match game.find_resource(&sound, wc3_build::resource::Kind::Sound) {
            Some((_, bytes, _)) => frame(SOUNDED, &[id.as_bytes(), b"1", &bytes]),
            None => frame(SOUNDED, &[id.as_bytes(), b"0", format!("{sound} isn't in the game's files (as .flac, .wav, .ogg)").as_bytes()]),
        }
    }

    /// Each event's sound (`SNDx` and its code: `UI\\SoundInfo\\AnimLookups.slk`
    /// gives its label, `AnimSounds.slk` its files, volume, pitch), by the
    /// event's name.
    fn event_sounds(&mut self, file: &Path, events: &[String]) -> HashMap<String, String> {
        let (game, _) = self.game(file);
        let (Some(lookups), Some(sounds)) = (crate::tileset::Slk::read(game, "UI\\SoundInfo\\AnimLookups.slk"), crate::tileset::Slk::read(game, "UI\\SoundInfo\\AnimSounds.slk")) else {
            return HashMap::new();
        };
        let mut out = HashMap::new();
        for name in events {
            if name.len() != 8 || !name[..3].eq_ignore_ascii_case("SND") {
                continue;
            }
            let code = &name[4..];
            let Some(label) = lookups.rows().find(|(id, _)| id.eq_ignore_ascii_case(code)).and_then(|(_, r)| r.get("soundlabel")).cloned() else { continue };
            let Some((_, row)) = sounds.rows().find(|(id, _)| id.eq_ignore_ascii_case(&label)) else { continue };
            let get = |k: &str| row.get(k).map(|v| v.trim_matches('"').to_string()).unwrap_or_default();
            let dir = get("directorybase");
            let files: Vec<String> = get("filenames").split(',').map(str::trim).filter(|f| !f.is_empty()).map(|f| format!("{dir}{f}")).collect();
            if files.is_empty() {
                continue;
            }
            let num = |k: &str, d: f32| get(k).parse::<f32>().unwrap_or(d);
            out.insert(
                name.clone(),
                format!("{{\"label\":{},\"files\":[{}],\"volume\":{},\"pitch\":{},\"variance\":{}}}", json(&label), files.iter().map(|f| json(f)).collect::<Vec<_>>().join(","), num("volume", 127.0) / 127.0, num("pitch", 1.0), num("pitchvariance", 0.0)),
            );
        }
        out
    }

    /// The answer to an [`EXPORT`] body.
    pub fn export_answer(&mut self, body: &[u8]) -> Vec<u8> {
        let p = parts(body);
        let text = |i: usize| p.get(i).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let (id, file, format, to) = (text(0), text(1), text(2), text(4));
        match self.export_to(Path::new(&file), &format, p.get(3).copied().unwrap_or_default(), Path::new(&to)) {
            Ok((bytes, notes, textures)) => {
                let notes = serde_json::Value::from(notes).to_string();
                let mut parts: Vec<&[u8]> = vec![id.as_bytes(), b"1", &bytes, notes.as_bytes()];
                for (path, b) in &textures {
                    parts.push(path.as_bytes());
                    parts.push(b);
                }
                frame(EXPORTED, &parts)
            }
            Err(e) => frame(EXPORTED, &[id.as_bytes(), b"0", e.as_bytes(), b"[]"]),
        }
    }

    /// The model `bytes` of `file` as `format` (`gltf`, `classic`,
    /// `reforged`; `mdx`: as it is, the sanity test's): the file's bytes
    /// and what was left out.
    pub fn export(&mut self, file: &Path, format: &str, bytes: &[u8]) -> Result<(Vec<u8>, Vec<String>), String> {
        let m = mdx_rs::parse_file(bytes).map_err(|e| e.to_string())?;
        if format == "mdx" {
            return Ok((m.to_bytes().map_err(|e| e.to_string())?, Vec::new()));
        }
        if format == "classic" {
            let (c, notes) = mdx_rs::convert::to_classic(&m)?;
            return Ok((c.to_bytes().map_err(|e| e.to_string())?, notes));
        }
        if format == "reforged" {
            let (r, notes) = mdx_rs::convert::to_reforged(&m)?;
            return Ok((r.to_bytes().map_err(|e| e.to_string())?, notes));
        }
        match format {
            "gltf" => {
                let (game, _) = self.game(file);
                crate::gltf::export(&m, game)
            }
            "classic" => {
                let (c, notes) = mdx_rs::convert::to_classic(&m)?;
                Ok((c.to_bytes().map_err(|e| e.to_string())?, notes))
            }
            other => Err(format!("no format {other:?}: gltf, classic, reforged, mdx")),
        }
    }

    /// As [`export`](Self::export), to be written at `to`: classic with its
    /// textures (`classic::export`, their paths from the map's root folder
    /// `to` is in); each texture's path and bytes.
    #[allow(clippy::type_complexity)]
    pub fn export_to(&mut self, file: &Path, format: &str, bytes: &[u8], to: &Path) -> Result<(Vec<u8>, Vec<String>, Vec<(String, Vec<u8>)>), String> {
        if format != "classic" {
            return self.export(file, format, bytes).map(|(b, n)| (b, n, Vec::new()));
        }
        let m = mdx_rs::parse_file(bytes).map_err(|e| e.to_string())?;
        let folder = crate::classic::folder_in_map(to);
        let (game, _) = self.game(file);
        let c = crate::classic::export(&m, game, &folder)?;
        Ok((c.model, c.notes, c.textures))
    }

    /// The operations `ops` (JSON) done on the model `bytes` of `file`:
    /// its text then (MDL), and what each did (JSON); or why not.
    pub fn edit(&mut self, file: &Path, ops: &str, bytes: &[u8]) -> Result<(String, String), String> {
        let list: serde_json::Value = serde_json::from_str(ops).map_err(|e| format!("the operations: {e}"))?;
        let list = list.as_array().ok_or("the operations: a list")?;
        let mut m = mdx_rs::parse_file(bytes).map_err(|e| e.to_string())?;
        let game = self.game(file).0;
        // An import's other model: on disk (beside the file too), or the game's.
        let other = |o: &serde_json::Value| -> Result<Box<mdx_rs::Model>, String> {
            let from = mdx_rs::edit::json::string(o, "from")?.ok_or("`from` is needed: the model to import from")?;
            let near = file.parent().map(|d| d.join(&from));
            let bytes = match std::fs::read(&from).or_else(|e| near.as_ref().map_or(Err(e), std::fs::read)) {
                Ok(b) => b,
                Err(_) => crate::placed::read_model(game, &from).map(|(_, b)| b).ok_or(format!("{from}: not on disk, nor in the game's files"))?,
            };
            mdx_rs::parse_file(&bytes).map(Box::new).map_err(|e| format!("{from}: {e}"))
        };
        let mut said = Vec::new();
        for (i, o) in list.iter().enumerate() {
            // The extents measured from the frames: the editor's.
            if o.get("op").and_then(serde_json::Value::as_str) == Some("measure_extents") {
                let only = mdx_rs::edit::json::index(o, "sequence").map_err(|e| format!("operation {i}: {e}"))?.map(|i| i as usize);
                said.push(serde_json::Value::String(crate::extents::measure(&mut m, only).map_err(|e| format!("operation {i}: {e}"))?));
                continue;
            }
            let ops = match o.get("op").and_then(serde_json::Value::as_str) {
                Some("key_move" | "key_turn" | "key_scale") => pose_key(&m, o).map(|op| vec![op]),
                Some("key_delete") => keys_at(&m, o),
                _ => mdx_rs::edit::json::op(o, &other).map(|op| vec![op]),
            }
            .map_err(|e| format!("operation {i}: {e}"))?;
            for op in ops {
                said.push(serde_json::Value::String(mdx_rs::edit::apply(&mut m, &op).map_err(|e| format!("operation {i}: {e}"))?));
            }
        }
        let text = mdx_rs::mdl::to_mdl(&m)?;
        Ok((text, serde_json::Value::Array(said).to_string()))
    }

    /// The game's files `file` is read with.
    pub(crate) fn game(&mut self, file: &Path) -> (&Game, String) {
        let (lookup, project) = self.lookup_and_project(file);
        let game = self.games.entry(lookup.clone()).or_insert_with(|| lookup.open().0);
        (game, project)
    }

    /// The tilesets of `file`'s game, and the things' light through the
    /// day of `letter`'s (none when the game hasn't it).
    fn light(&mut self, file: &Path, letter: char) -> (Vec<(char, String)>, Vec<f32>) {
        let lookup = self.lookup_of(file);
        let game = self.games.entry(lookup.clone()).or_insert_with(|| lookup.open().0);
        let tilesets = self
            .tilesets
            .entry(lookup.clone())
            .or_insert_with(|| {
                let strings = wc3_server::names::Names::load(game).strings;
                let data = game.read_patched("UI\\WorldEditData.txt").map(|t| bni_rs::parse(&t));
                let mut out = Vec::new();
                if let Some(section) = data.as_ref().and_then(|d| d.section("TileSets")) {
                    for item in &section.items {
                        let Some(letter) = item.key.as_ref().and_then(|k| k.text.trim().chars().next()) else { continue };
                        let first = item.value_text().split(',').next().unwrap_or_default().trim().trim_matches('"').to_string();
                        out.push((letter, strings.get(&first).cloned().unwrap_or(first)));
                    }
                }
                out
            })
            .clone();
        let light = self.lights.entry((lookup, letter)).or_insert_with(|| crate::light::load(game, letter).1.samples).clone();
        (tilesets, light)
    }

    /// The files of the replaceable textures `ids` on the tileset `letter`
    /// (as the World Editor has them): a cliff's (11) its tileset's first
    /// cliff type's (`TerrainArt\\CliffTypes.slk`: `C` and the letter,
    /// `texDir\\texFile`); a tree's (31 on) a destructable's of that
    /// `texID` (`Units\\DestructableData.slk`: `texFile`), of this tileset
    /// alone first, else of it among others, else of any; each by its id
    /// among equals.
    fn replaceables(&mut self, file: &Path, letter: char, ids: &[u32]) -> Vec<(u32, String)> {
        if ids.is_empty() {
            return Vec::new();
        }
        let (game, _) = self.game(file);
        let mut out = Vec::new();
        let cliffs = crate::tileset::Slk::read(game, "TerrainArt\\CliffTypes.slk");
        let destructables = crate::tileset::Slk::read(game, "Units\\DestructableData.slk");
        for id in ids {
            let found = if *id == 11 {
                cliffs.as_ref().and_then(|c| {
                    let mut rows: Vec<_> = c.rows().filter(|(cid, _)| cid.len() == 4 && cid.chars().nth(1).is_some_and(|l| l.eq_ignore_ascii_case(&letter))).collect();
                    rows.sort_by_key(|(cid, _)| cid.to_string());
                    let (_, r) = rows.first()?;
                    Some(format!("{}\\{}", r.get("texdir")?.trim_end_matches('\\'), r.get("texfile")?))
                })
            } else {
                destructables.as_ref().and_then(|d| {
                    let mut rows: Vec<(u8, &String, &String)> = d
                        .rows()
                        .filter(|(_, r)| r.get("texid").and_then(|t| t.parse::<u32>().ok()) == Some(*id))
                        .filter_map(|(did, r)| {
                            let sets = r.get("tilesets")?;
                            let rank = if sets.eq_ignore_ascii_case(&letter.to_string()) {
                                0
                            } else if sets.split(',').any(|t| t.trim().eq_ignore_ascii_case(&letter.to_string())) {
                                1
                            } else {
                                2
                            };
                            Some((rank, did, r.get("texfile")?))
                        })
                        .collect();
                    rows.sort();
                    rows.first().map(|(_, _, f)| f.to_string())
                })
            };
            if let Some(f) = found.filter(|f| !f.is_empty() && f != "_") {
                out.push((*id, f));
            }
        }
        out
    }

    /// Where `file`'s files are looked up.
    fn lookup_of(&self, file: &Path) -> Lookup {
        self.lookup_and_project(file).0
    }

    /// Where `file`'s files are looked up (the game's SD or HD files when
    /// a view says), and its project's folder.
    fn lookup_and_project(&self, file: &Path) -> (Lookup, String) {
        if let Some(root) = &self.alone {
            let games = std::fs::read_to_string(root.join("wc3.bni")).map(|src| wc3_server::project::load(root, &src).0.game).unwrap_or_default();
            let game = games.iter().find(|g| wc3_server::game_folder::is_game(g)).or(games.first());
            return (Lookup { game: game.cloned().into_iter().collect(), ..Default::default() }, root.display().to_string());
        }
        let (mut lookup, project) = wc3_server::project::find_manifest(file)
            .and_then(|m| {
                let src = std::fs::read_to_string(&m).ok()?;
                let root = m.parent()?.to_path_buf();
                Some((Lookup::for_file(&wc3_server::project::load(&root, &src).0, file), root.display().to_string()))
            })
            .unwrap_or_else(|| {
                // In no project: the game chosen for such files.
                let lookup = Lookup::for_file(&wc3_server::project::Project::of_game(self.outside.as_deref()), file);
                (Lookup { icons: None, ..lookup }, String::new())
            });
        if let Some(hd) = self.hd {
            lookup.hd = hd;
        }
        (lookup, project)
    }

    /// `file`'s model in the game's files: the longest end of its path the
    /// game has as a model (`...\\Units\\Human\\Footman\\Footman.mdx`), or none.
    fn game_name(&mut self, file: &Path) -> Option<String> {
        let lookup = self.lookup_of(file);
        let key = (file.to_path_buf(), lookup.clone());
        if let Some(n) = self.game_names.get(&key) {
            return n.clone();
        }
        let (game, _) = self.game(file);
        let parts: Vec<String> = file.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let found = (parts.len().saturating_sub(6)..parts.len()).map(|i| parts[i..].join("\\")).find(|name| crate::placed::read_model(game, name).is_some());
        self.game_names.insert(key, found.clone());
        found
    }

    /// Does `file`'s game have Reforged's storage (its SD and HD files)?
    fn reforged(&self, file: &Path) -> bool {
        self.lookup_of(file).game.iter().any(|f| wc3_server::casc::is_storage(f))
    }

    /// What a model is (JSON) and how it's drawn, its animation played.
    pub fn view(&mut self, file: &Path, bytes: &[u8], sequence: i64, cap: u32) -> (String, ObjectsMsg) {
        self.view_at(file, bytes, sequence, cap, None)
    }

    /// As [`view`](Self::view); with `at`, the animation's frame `at`
    /// exactly, still (where its keys are set), rather than played.
    pub fn view_at(&mut self, file: &Path, bytes: &[u8], sequence: i64, cap: u32, at: Option<u32>) -> (String, ObjectsMsg) {
        self.view_with(file, bytes, sequence, cap, at, 'L')
    }

    /// As [`view_at`](Self::view_at), in the light of the tileset `tileset`
    /// (its letter: the game's light of the day for things there).
    pub fn view_with(&mut self, file: &Path, bytes: &[u8], sequence: i64, cap: u32, at: Option<u32>, tileset: char) -> (String, ObjectsMsg) {
        self.view_layered(file, bytes, sequence, cap, at, tileset, "")
    }

    /// As [`view_with`](Self::view_with), the animations `layers` (JSON)
    /// played over the one shown.
    #[allow(clippy::too_many_arguments)]
    pub fn view_layered(&mut self, file: &Path, bytes: &[u8], sequence: i64, cap: u32, at: Option<u32>, tileset: char, layers: &str) -> (String, ObjectsMsg) {
        let path = file.display().to_string();
        // The game's SD or HD model of its name (View's Graphics), else the file.
        let graphics = self.hd;
        let reforged = self.reforged(file);
        let game_name = self.game_name(file);
        let game_bytes = match (graphics, &game_name) {
            (Some(_), Some(name)) => {
                let (game, _) = self.game(file);
                crate::placed::read_model(game, name).map(|(_, b)| b)
            }
            _ => None,
        };
        let bytes = game_bytes.as_deref().unwrap_or(bytes);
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
        let bind = sequence == BIND_POSE;
        // The frame within the animation, when one's asked for.
        let at = at.filter(|_| !bind).and_then(|f| chosen.and_then(|c| seqs.get(c)).map(|s| f.clamp(s.start, s.end)));
        let shown = if bind { mdx_rs::view::still(&m) } else { mdx_rs::view::only(&m, chosen) };
        // Still: that frame alone, its keys about it in the animation.
        let rate = at.map_or(RATE, crate::anim::Rate::At);
        // Played over it: each its sequence's frames, its root node.
        let layers: Vec<crate::anim::Layer> = if bind {
            Vec::new()
        } else {
            serde_json::from_str::<serde_json::Value>(layers)
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|l| {
                    let q = seqs.get(l.get("sequence")?.as_u64()? as usize)?;
                    let root = match l.get("root").and_then(serde_json::Value::as_str) {
                        Some(name) => Some(m.bones().iter().map(|b| &b.node).chain(m.helpers()).find(|n| n.name.text() == name)?.object_id),
                        None => None,
                    };
                    let weight = l.get("weight").and_then(serde_json::Value::as_f64).unwrap_or(1.0).clamp(0.0, 1.0) as f32;
                    let looping = l.get("looping").and_then(serde_json::Value::as_bool).unwrap_or(q.flags & 1 == 0);
                    Some(crate::anim::Layer { start: q.start, end: q.end, weight, root, looping })
                })
                .collect()
        };
        let (tilesets, light) = self.light(file, tileset);
        // Its replaceable textures (a tree's, a cliff's): the tileset's.
        let ids: Vec<u32> = m.textures().iter().map(|t| t.replaceable_id).filter(|id| *id > 2).collect();
        let replaceable = self.replaceables(file, tileset, &ids);
        let (game, project) = self.game(file);
        let (mut textures, mut texture_of) = (Vec::new(), HashMap::new());
        let mut model = crate::placed::load_parsed(&path, &shown, &replaceable, game, &mut textures, &mut texture_of, cap, rate, file.parent().filter(|d| d.is_dir()), &layers);
        if bind {
            // As the file has it: nothing baked, no particles.
            model.anim = None;
            model.emitters.clear();
            model.ribbons.clear();
            model.lights.clear();
            for g in &mut model.geosets {
                g.skin.clear();
            }
        }
        // One, where the model is, as it is: red's team colour.
        let mut one = vec![0.0f32; crate::placed::INSTANCE];
        one[4..7].copy_from_slice(&[1.0, 1.0, 1.0]);
        one[7..10].copy_from_slice(&[1.0, 1.0, 1.0]);
        one[10..13].copy_from_slice(&[1.0, 0.012, 0.012]);
        model.instances = one;
        let list = |v: &[String]| format!("[{}]", v.join(","));
        let sequences: Vec<String> = seqs
            .iter()
            .map(|s| format!("{{\"name\":{},\"start\":{},\"end\":{},\"looping\":{},\"moveSpeed\":{},\"rarity\":{},\"radius\":{}}}", json(&s.name.text()), s.start, s.end, s.flags & 1 == 0, s.move_speed, s.rarity, s.extent.radius))
            .collect();
        let texs: Vec<String> = m
            .textures()
            .iter()
            .map(|t| {
                let file = t.path.text();
                let error = textures.iter().find(|x| x.path.eq_ignore_ascii_case(&file)).map(|x| x.error.clone()).unwrap_or_default();
                format!("{{\"path\":{},\"replaceableId\":{},\"flags\":{},\"error\":{}}}", json(&file), t.replaceable_id, t.flags, json(&error))
            })
            .collect();
        let geosets = m.geosets();
        let vertices: usize = geosets.iter().map(|g| g.vertices.len()).sum();
        let triangles: usize = geosets.iter().map(|g| g.faces.len() / 3).sum();
        let nodes = m.bones().len() + m.helpers().len();
        let pivots = m.pivots();
        let named = |id: u32| m.bones().iter().map(|b| &b.node).chain(m.helpers()).find(|n| n.object_id == id).map(|n| n.name.text());
        let bones: Vec<String> = m
            .bones()
            .iter()
            .map(|b| (&b.node, "bone"))
            .chain(m.helpers().iter().map(|n| (n, "helper")))
            .map(|(n, kind)| {
                let pivot = pivots.get(n.object_id as usize).copied().unwrap_or_default();
                let parent = if n.parent_id == u32::MAX { "null".to_string() } else { named(n.parent_id).map_or("null".into(), |p| json(&p)) };
                format!("{{\"name\":{},\"kind\":\"{kind}\",\"id\":{},\"parent\":{parent},\"pivot\":{:?}}}", json(&n.name.text()), n.object_id, pivot)
            })
            .collect();
        let extras = m.extras();
        // Where each bone and helper is at each frame baked (the
        // animation's), in the list's order: x, y, z each.
        let skeleton = match (bind, chosen) {
            (false, Some(_)) => {
                let sk = crate::anim::Skeleton::of(&shown);
                let tl = crate::anim::Timeline::of_rate(&shown, rate);
                let order: Vec<&mdx_rs::Node> = m.bones().iter().map(|b| &b.node).chain(m.helpers()).collect();
                let mut points = Vec::with_capacity(tl.frames * order.len() * 3);
                let mut mats = Vec::new();
                let under = worn(geosets, &order, m.version());
                let mut hidden = Vec::with_capacity(tl.frames);
                for f in 0..tl.frames {
                    let world = sk.world_with(&shown, &tl, f, &layers);
                    let colors = crate::anim::geoset_colors(&shown, &tl, f);
                    let seen: Vec<bool> = (0..geosets.len()).map(|g| colors.get(g * 4 + 3).is_none_or(|a| *a > 0.001)).collect();
                    hidden.push(format!("[{}]", unseen(&order, &under, &seen).iter().map(usize::to_string).collect::<Vec<_>>().join(",")));
                    // The extras' parents' matrices (rows of four).
                    for e in &extras {
                        let w = (e.node.parent_id != u32::MAX).then(|| world.get(&e.node.parent_id).copied()).flatten().unwrap_or_else(crate::anim::identity);
                        for r in 0..3 {
                            for c in 0..4 {
                                mats.push(format!("{}", w[c * 4 + r]));
                            }
                        }
                    }
                    for n in &order {
                        let p = pivots.get(n.object_id as usize).copied().unwrap_or_default();
                        let w = world.get(&n.object_id).copied().unwrap_or_else(crate::anim::identity);
                        for k in 0..3 {
                            points.push(format!("{}", w[k] * p[0] + w[4 + k] * p[1] + w[8 + k] * p[2] + w[12 + k]));
                        }
                    }
                }
                format!("{{\"frames\":{},\"start\":{},\"end\":{},\"step\":{},\"offset\":{},\"points\":[{}],\"extras\":[{}],\"hidden\":[{}]}}", tl.frames, tl.start, tl.end, tl.step, tl.offset, points.join(","), mats.join(","), hidden.join(","))
            }
            _ => "null".to_string(),
        };
        let materials: Vec<String> = m
            .materials()
            .iter()
            .map(|mat| {
                let layers: Vec<String> = mat
                    .layers
                    .iter()
                    .map(|l| format!("{{\"filterMode\":{},\"texture\":{},\"alpha\":{},\"shading\":{},\"hd\":{},\"textureAnimation\":{}}}", l.filter_mode, l.texture_id, l.alpha, l.shading, l.textures(m.version()).is_some_and(|t| t.len() > 1), if l.texture_animation_id == u32::MAX { -1 } else { l.texture_animation_id as i64 }))
                    .collect();
                format!("{{\"priorityPlane\":{},\"layers\":{}}}", mat.priority_plane, list(&layers))
            })
            .collect();
        // The texture animations (`TXAN`): each track's keys (a rotation's
        // as degrees about Z), interpolation, global sequence.
        let texture_animations: Vec<String> = m
            .texture_animations()
            .iter()
            .map(|a| {
                fn track<T: Copy>(t: &Option<mdx_rs::Track<T>>, v: impl Fn(T) -> serde_json::Value) -> serde_json::Value {
                    match t {
                        None => serde_json::Value::Null,
                        Some(t) => serde_json::json!({
                            "interpolation": t.interpolation,
                            "global": t.global_sequence,
                            "keys": t.keys.iter().map(|k| serde_json::json!({"frame": k.frame, "value": v(k.value)})).collect::<Vec<_>>(),
                        }),
                    }
                }
                serde_json::json!({
                    "translation": track(&a.translation, |v| serde_json::json!(v)),
                    "rotation": track(&a.rotation, |q: [f32; 4]| serde_json::json!((2.0 * q[2].atan2(q[3])).to_degrees())),
                    "scaling": track(&a.scaling, |v| serde_json::json!(v)),
                })
                .to_string()
            })
            .collect();
        let global_sequences: Vec<String> = m.global_sequences().iter().map(|g| g.to_string()).collect();
        let geoset_materials: Vec<String> = geosets.iter().map(|g| g.material_id.to_string()).collect();
        // Each geoset's visibility: its alpha at the frame shown (the
        // animation's start when it's played), the frames of its alpha
        // keys in the animation, whether a global sequence's.
        let seq = chosen.and_then(|c| seqs.get(c)).filter(|_| !bind);
        let visibility: Vec<String> = (0..geosets.len())
            .map(|gi| {
                let a = m.geoset_animations().iter().find(|a| a.geoset_id == gi as u32);
                let track = a.and_then(|a| a.alpha_track());
                let alpha = match (a, seq) {
                    (Some(a), Some(s)) => a.alpha_at(at.unwrap_or(s.start), s.start, s.end),
                    (Some(a), None) => a.alpha,
                    (None, _) => 1.0,
                };
                let keys: Vec<String> = match (&track, seq) {
                    (Some(t), Some(s)) => t.keys.iter().filter(|k| k.frame >= s.start as i32 && k.frame <= s.end as i32).map(|k| k.frame.to_string()).collect(),
                    _ => Vec::new(),
                };
                format!("{{\"alpha\":{alpha},\"keys\":[{}],\"global\":{}}}", keys.join(","), track.is_some_and(|t| t.global_sequence >= 0))
            })
            .collect();
        let event_names: Vec<String> = extras.iter().filter(|e| matches!(e.kind, mdx_rs::ExtraKind::Event { .. })).map(|e| e.node.name.text()).collect();
        let sounds = self.event_sounds(file, &event_names);
        let extras_json: Vec<String> = extras
            .iter()
            .map(|e| {
                let pivot = pivots.get(e.node.object_id as usize).copied().unwrap_or_default();
                let parent = if e.node.parent_id == u32::MAX { "null".to_string() } else { named(e.node.parent_id).map_or("null".into(), |p| json(&p)) };
                let kind = match &e.kind {
                    mdx_rs::ExtraKind::Attachment { path, id } => format!("\"kind\":\"attachment\",\"path\":{},\"id\":{id}", json(path)),
                    mdx_rs::ExtraKind::Event { frames, global_sequence } => format!(
                        "\"kind\":\"event\",\"frames\":{frames:?},\"global\":{},\"sound\":{}",
                        *global_sequence >= 0,
                        sounds.get(&e.node.name.text()).map_or("null", String::as_str)
                    ),
                    mdx_rs::ExtraKind::Collision { shape, vertices, radius } => format!("\"kind\":\"collision\",\"shape\":{shape},\"vertices\":{vertices:?},\"radius\":{radius}"),
                };
                format!("{{\"name\":{},\"parent\":{parent},\"pivot\":{pivot:?},{kind}}}", json(&e.node.name.text()))
            })
            .collect();
        let cameras: Vec<String> = m
            .cameras()
            .iter()
            .map(|c| format!("{{\"name\":{},\"position\":{:?},\"target\":{:?},\"fov\":{},\"near\":{},\"far\":{}}}", json(&c.name), c.position, c.target, c.field_of_view, c.near, c.far))
            .collect();
        let tilesets_json: Vec<String> = tilesets.iter().map(|(l, n)| format!("[{},{}]", json(&l.to_string()), json(n))).collect();
        let light_json: Vec<String> = light.iter().map(|v| format!("{v}")).collect();
        // The particle emitters, every field (`set_emitter`'s names).
        let emitters: Vec<String> = m
            .emitters2()
            .iter()
            .map(|e| {
                let keyed: Vec<&str> = e.tracks.iter().filter_map(|(t, _)| match t {
                    b"KP2S" => Some("speed"),
                    b"KP2R" => Some("variation"),
                    b"KP2L" => Some("latitude"),
                    b"KP2G" => Some("gravity"),
                    b"KP2E" => Some("emission_rate"),
                    b"KP2W" => Some("width"),
                    b"KP2N" => Some("length"),
                    b"KP2V" => Some("visibility"),
                    _ => None,
                }).collect();
                serde_json::json!({
                    "name": e.node.name.text(),
                    "parent": (e.node.parent_id != u32::MAX).then(|| named(e.node.parent_id)).flatten(),
                    "pivot": pivots.get(e.node.object_id as usize).copied().unwrap_or_default(),
                    "speed": e.speed, "variation": e.variation, "latitude": e.latitude, "gravity": e.gravity,
                    "life_span": e.life_span, "emission_rate": e.emission_rate, "width": e.width, "length": e.length,
                    "filter_mode": e.filter_mode, "rows": e.rows, "columns": e.columns, "head_or_tail": e.head_or_tail,
                    "tail_length": e.tail_length, "time_middle": e.time_middle,
                    "colors": e.segment_colors, "alphas": e.segment_alphas, "scaling": e.segment_scaling,
                    "head_intervals": e.head_intervals, "head_decay_intervals": e.head_decay_intervals,
                    "tail_intervals": e.tail_intervals, "tail_decay_intervals": e.tail_decay_intervals,
                    "texture": e.texture_id, "squirt": e.squirt != 0, "priority_plane": e.priority_plane, "replaceable_id": e.replaceable_id,
                    "unshaded": e.node.flags & 0x8000 != 0, "sort_far_z": e.node.flags & 0x10000 != 0, "line_emitter": e.node.flags & 0x20000 != 0,
                    "unfogged": e.node.flags & 0x40000 != 0, "model_space": e.node.flags & 0x80000 != 0, "xy_quad": e.node.flags & 0x100000 != 0,
                    "keyed": keyed,
                })
                .to_string()
            })
            .collect();
        // The lights, every field (`set_light`'s names; static colours red, green, blue as the file's).
        let lights: Vec<String> = m
            .lights()
            .iter()
            .map(|l| {
                let keyed: Vec<&str> = l.tracks.iter().filter_map(|(t, _)| match t {
                    b"KLAS" => Some("attenuation_start"),
                    b"KLAE" => Some("attenuation_end"),
                    b"KLAC" => Some("color"),
                    b"KLAI" => Some("intensity"),
                    b"KLBC" => Some("ambient_color"),
                    b"KLBI" => Some("ambient_intensity"),
                    b"KLAV" => Some("visibility"),
                    b"KLSS" => Some("shadow_start"),
                    b"KLSE" => Some("shadow_end"),
                    b"KLSI" => Some("shadow_intensity"),
                    _ => None,
                }).collect();
                serde_json::json!({
                    "name": l.node.name.text(),
                    "parent": (l.node.parent_id != u32::MAX).then(|| named(l.node.parent_id)).flatten(),
                    "pivot": pivots.get(l.node.object_id as usize).copied().unwrap_or_default(),
                    "kind": l.kind, "attenuation_start": l.attenuation_start, "attenuation_end": l.attenuation_end,
                    "color": l.color, "intensity": l.intensity, "ambient_color": l.ambient_color, "ambient_intensity": l.ambient_intensity,
                    "shadows": l.shadows != 0, "shadow_intensity": l.shadow_intensity, "shadow_start": l.shadow_start, "shadow_end": l.shadow_end, "falloff": l.falloff,
                    "keyed": keyed,
                })
                .to_string()
            })
            .collect();
        // The ribbon emitters, every field (`set_ribbon`'s names).
        let ribbons: Vec<String> = m
            .ribbons()
            .iter()
            .map(|r| {
                let keyed: Vec<&str> = r.tracks.iter().filter_map(|(t, _)| match t {
                    b"KRHA" => Some("height_above"),
                    b"KRHB" => Some("height_below"),
                    b"KRAL" => Some("alpha"),
                    b"KRCO" => Some("color"),
                    b"KRTX" => Some("texture_slot"),
                    b"KRVS" => Some("visibility"),
                    _ => None,
                }).collect();
                serde_json::json!({
                    "name": r.node.name.text(),
                    "parent": (r.node.parent_id != u32::MAX).then(|| named(r.node.parent_id)).flatten(),
                    "pivot": pivots.get(r.node.object_id as usize).copied().unwrap_or_default(),
                    "height_above": r.height_above, "height_below": r.height_below, "alpha": r.alpha, "color": r.color,
                    "life_span": r.life_span, "texture_slot": r.texture_slot, "emission_rate": r.emission_rate,
                    "rows": r.rows, "columns": r.columns, "material": r.material_id, "gravity": r.gravity,
                    "keyed": keyed,
                })
                .to_string()
            })
            .collect();
        let (min, max) = if model.geosets.is_empty() { ([-50.0; 3], [50.0; 3]) } else { (model.min, model.max) };
        let info = format!(
            "{{\"path\":{},\"project\":{},\"name\":{},\"version\":{},\"sequence\":{},\"sequences\":{},\"geosets\":{},\"vertices\":{vertices},\"triangles\":{triangles},\"nodes\":{nodes},\"bones\":{},\"skeleton\":{skeleton},\"at\":{},\"layers\":{},\"materials\":{},\"textureAnimations\":{},\"globalSequences\":{},\"geosetMaterials\":{},\"visibility\":{},\"emitters\":{},\"ribbons\":{},\"lights\":{},\"extras\":{},\"cameras\":{},\"tilesets\":{},\"tileset\":{},\"graphics\":{},\"gameModel\":{},\"shown\":{},\"reforged\":{reforged},\"replaceable\":{},\"light\":[{}],\"textures\":{},\"min\":{:?},\"max\":{:?},\"error\":{}}}",
            json(&path),
            json(&project),
            json(&m.info().map(|i| i.name.text()).unwrap_or_default()),
            m.version(),
            if bind { BIND_POSE } else { chosen.map_or(-1, |c| c as i64) },
            list(&sequences),
            geosets.len(),
            list(&bones),
            at.map_or("null".to_string(), |f| f.to_string()),
            layers.len(),
            list(&materials),
            list(&texture_animations),
            list(&global_sequences),
            list(&geoset_materials),
            list(&visibility),
            list(&emitters),
            list(&ribbons),
            list(&lights),
            list(&extras_json),
            list(&cameras),
            list(&tilesets_json),
            json(&tileset.to_string()),
            json(match graphics {
                Some(true) => "hd",
                Some(false) => "sd",
                None => "",
            }),
            game_name.as_deref().map_or("null".to_string(), json),
            json(if game_bytes.is_some() { "game" } else { "file" }),
            list(&replaceable.iter().map(|(id, f)| format!("{{\"id\":{id},\"file\":{}}}", json(f))).collect::<Vec<_>>()),
            light_json.join(","),
            list(&texs),
            min,
            max,
            json(&model.error),
        );
        (info, ObjectsMsg { first_texture: 0, first_model: 0, textures, models: vec![model], notes: Vec::new() })
    }
}


/// A key set by a drag in the view (the viewer's own operations, made
/// `set_key`s here): `node` at `frame` of the animation it's in, its
/// translation moved by `by` (`key_move`: the world's x, y, z), its
/// rotation turned about `axis` (the world's) by `angle` degrees
/// (`key_turn`), its scaling times `factor` (`key_scale`); each from its
/// value there, in its parent's space as the frame has it.
fn pose_key(m: &mdx_rs::Model, o: &serde_json::Value) -> Result<mdx_rs::edit::Op, String> {
    use mdx_rs::edit::json::{number, numbers, string};
    use mdx_rs::edit::{Op, TrackKind};
    let name = string(o, "node")?.ok_or("`node` is needed")?;
    let frame = number(o, "frame")?.ok_or("`frame` is needed")?.round() as u32;
    let seq = m.sequences().iter().find(|s| s.start <= frame && frame <= s.end).ok_or(format!("frame {frame} is in no animation"))?;
    let node = m.bones().iter().map(|b| &b.node).chain(m.helpers()).find(|n| n.name.text() == name).ok_or(format!("no bone or helper named {name:?}"))?;
    let globals = m.global_sequences();
    let since = frame - seq.start;
    // Its parent's matrix at the frame.
    let only = mdx_rs::view::only(m, m.sequences().iter().position(|s| std::ptr::eq(s, seq)));
    let sk = crate::anim::Skeleton::of(&only);
    let tl = crate::anim::Timeline::of(&only);
    let world = sk.world_at(&only, &tl, frame, since);
    let parent = node.parent().and_then(|p| world.get(&p)).copied().unwrap_or_else(crate::anim::identity);
    let inv = inverse3(&parent);
    let to_parent = |v: [f32; 3]| -> [f32; 3] { std::array::from_fn(|r| inv[r][0] * v[0] + inv[r][1] * v[1] + inv[r][2] * v[2]) };
    let at = |track: TrackKind| -> Result<(), String> {
        let global = match track {
            TrackKind::Translation => node.translation().is_some_and(|t| t.global_sequence >= 0),
            TrackKind::Rotation => node.rotation().is_some_and(|t| t.global_sequence >= 0),
            TrackKind::Scaling => node.scaling().is_some_and(|t| t.global_sequence >= 0),
        };
        if global { Err(format!("{name:?}'s keys of it are a global sequence's: not set in an animation")) } else { Ok(()) }
    };
    let (track, value) = match o.get("op").and_then(serde_json::Value::as_str) {
        Some("key_move") => {
            at(TrackKind::Translation)?;
            let by = numbers(o, "by")?.filter(|v| v.len() == 3).ok_or("`by`: [x, y, z]")?;
            let t = crate::anim::value_at(node.translation(), [0.0; 3], frame, seq.start, seq.end, since, globals);
            let d = to_parent([by[0], by[1], by[2]]);
            (TrackKind::Translation, vec![t[0] + d[0], t[1] + d[1], t[2] + d[2]])
        }
        Some("key_turn") => {
            at(TrackKind::Rotation)?;
            let axis = numbers(o, "axis")?.filter(|v| v.len() == 3).ok_or("`axis`: [x, y, z]")?;
            let angle = number(o, "angle")?.ok_or("`angle` is needed (degrees)")? as f32;
            let a = to_parent([axis[0], axis[1], axis[2]]);
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            if l == 0.0 {
                return Err("`axis`: not [0, 0, 0]".into());
            }
            let (s, c) = (angle.to_radians() / 2.0).sin_cos();
            let d = [a[0] / l * s, a[1] / l * s, a[2] / l * s, c];
            let q = crate::anim::value_at(node.rotation(), [0.0, 0.0, 0.0, 1.0], frame, seq.start, seq.end, since, globals);
            // d · q: turned in the parent's space after its own turn.
            let r = [
                d[3] * q[0] + d[0] * q[3] + d[1] * q[2] - d[2] * q[1],
                d[3] * q[1] - d[0] * q[2] + d[1] * q[3] + d[2] * q[0],
                d[3] * q[2] + d[0] * q[1] - d[1] * q[0] + d[2] * q[3],
                d[3] * q[3] - d[0] * q[0] - d[1] * q[1] - d[2] * q[2],
            ];
            let n = r.iter().map(|x| x * x).sum::<f32>().sqrt();
            (TrackKind::Rotation, r.iter().map(|x| x / n).collect())
        }
        _ => {
            at(TrackKind::Scaling)?;
            let f = number(o, "factor")?.ok_or("`factor` is needed")? as f32;
            if !(f.is_finite() && f > 0.0) {
                return Err(format!("the factor {f}: above 0"));
            }
            let s = crate::anim::value_at(node.scaling(), [1.0; 3], frame, seq.start, seq.end, since, globals);
            (TrackKind::Scaling, s.iter().map(|x| x * f).collect())
        }
    };
    Ok(Op::SetKey { node: name, track, frame: frame as i32, value, in_tan: None, out_tan: None })
}

/// `key_delete`: `node`'s keys at `frame`, of whichever tracks have one
/// there; an error when none has.
fn keys_at(m: &mdx_rs::Model, o: &serde_json::Value) -> Result<Vec<mdx_rs::edit::Op>, String> {
    use mdx_rs::edit::json::{number, string};
    use mdx_rs::edit::{Op, TrackKind};
    let name = string(o, "node")?.ok_or("`node` is needed")?;
    let frame = number(o, "frame")?.ok_or("`frame` is needed")?.round() as i32;
    let node = m.bones().iter().map(|b| &b.node).chain(m.helpers()).find(|n| n.name.text() == name).ok_or(format!("no bone or helper named {name:?}"))?;
    let has = |keys: Option<Vec<i32>>| keys.is_some_and(|k| k.contains(&frame));
    let ops: Vec<Op> = [
        (TrackKind::Translation, has(node.translation().map(|t| t.keys.iter().map(|k| k.frame).collect()))),
        (TrackKind::Rotation, has(node.rotation().map(|t| t.keys.iter().map(|k| k.frame).collect()))),
        (TrackKind::Scaling, has(node.scaling().map(|t| t.keys.iter().map(|k| k.frame).collect()))),
    ]
    .into_iter()
    .filter(|(_, has)| *has)
    .map(|(track, _)| Op::DeleteKey { node: name.clone(), track, frame })
    .collect();
    if ops.is_empty() {
        return Err(format!("{name:?} has no key at {frame}"));
    }
    Ok(ops)
}

/// The inverse of a matrix's 3 by 3 part (rows); the identity when it has none.
fn inverse3(m: &crate::anim::Mat) -> [[f32; 3]; 3] {
    let a = |r: usize, c: usize| m[c * 4 + r];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-12 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let i = 1.0 / det;
    [
        [(a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) * i, (a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2)) * i, (a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1)) * i],
        [(a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2)) * i, (a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0)) * i, (a(0, 2) * a(1, 0) - a(0, 0) * a(1, 2)) * i],
        [(a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0)) * i, (a(0, 1) * a(2, 0) - a(0, 0) * a(2, 1)) * i, (a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0)) * i],
    ]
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

/// The file `name` as [`Game::read_resource`] has it, or of those kept with
/// a model ([`Game::find_beside`]).
fn read_beside(game: &Game, name: &str, beside: Option<&Path>) -> Option<(String, Vec<u8>, wc3_server::game::Source)> {
    beside
        .and_then(|dir| game.find_beside(name, wc3_build::resource::Kind::of(name)?, Some(dir)))
        .or_else(|| game.read_resource(name))
}

/// The file on disk, or inside a map, that `name`, found at `source`, is
/// when it's of `own` (the map's roots, a model's folder); empty for the
/// game's.
fn own_file(roots: &[PathBuf], name: &str, source: &wc3_server::game::Source) -> String {
    use wc3_server::game::Source;
    let path = match source {
        Source::File(f) if roots.iter().any(|r| f.starts_with(r)) => f.clone(),
        Source::Archive(a) if roots.contains(a) => wc3_server::map::inner_path(a, name),
        _ => return String::new(),
    };
    path.display().to_string()
}

/// The models of variations of `path` (`Ruins_Flower.mdx`:
/// `Ruins_Flower0.mdx`, `Ruins_Flower1.mdx` ...): a doodad's or
/// destructable's data has its model's name without the number. None for
/// what isn't a model or has none.
fn variations(game: &Game, path: &str) -> Vec<String> {
    use wc3_build::resource::{Kind, stem};
    if Kind::of(path) != Some(Kind::Model) {
        return Vec::new();
    }
    (0..).map_while(|n| game.find_resource(&format!("{}{n}.mdx", stem(path)), Kind::Model).map(|(name, ..)| name)).collect()
}


/// The geosets that hang on each of `nodes` or on what's under it, by
/// their places in the lists.
fn worn(geosets: &[mdx_rs::Geoset], nodes: &[&mdx_rs::Node], version: u32) -> Vec<Vec<usize>> {
    let at: std::collections::HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, n)| (n.object_id, i)).collect();
    let mut out = vec![Vec::new(); nodes.len()];
    for (g, geoset) in geosets.iter().enumerate() {
        // Every node's id as its slot: the skin's own are then ids.
        let mut on: std::collections::BTreeSet<u32> = geoset.matrix_indices.iter().copied().collect();
        if version > 800
            && let Some(skin) = &geoset.skin
        {
            on.extend(skin.chunks_exact(8).flat_map(|e| (0..4).filter(|k| e[4 + k] > 0).map(|k| e[k] as u32)));
        }
        for id in on {
            let mut next = at.get(&id).copied();
            // (Once a geoset's up a chain, the rest of it has it: a loop ends too.)
            while let Some(i) = next.filter(|i| out[*i].last() != Some(&g)) {
                out[i].push(g);
                next = at.get(&nodes[i].parent_id).copied();
            }
        }
    }
    out
}

/// The `nodes` nothing seen hangs on, by their places: every geoset on one
/// or under it (`under`, [`worn`]) hidden now (`seen`); one with none goes
/// with its parent.
fn unseen(nodes: &[&mdx_rs::Node], under: &[Vec<usize>], seen: &[bool]) -> Vec<usize> {
    let at: std::collections::HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, n)| (n.object_id, i)).collect();
    let hidden = |i: usize| {
        let (mut i, mut steps) = (i, 0);
        loop {
            if !under[i].is_empty() {
                return !under[i].iter().any(|g| seen[*g]);
            }
            steps += 1;
            match at.get(&nodes[i].parent_id) {
                Some(p) if steps <= nodes.len() => i = *p,
                _ => return false,
            }
        }
    };
    (0..nodes.len()).filter(|i| hidden(*i)).collect()
}

#[cfg(test)]
#[path = "viewer.test.rs"]
mod tests;
