//! The World Editor's backend (see docs/world-editor.md):
//! one process per project, `wc3 editor --project <root>`, holding the
//! project's map open and answering the editor's page over stdio in the
//! editor protocol ([`protocol`]). The page draws; this does the work.
//!
//! - [`lock`]: one editor per project, across VS Code windows;
//! - [`session`]: the map open, read through the project's lookup;
//! - [`tileset`]: the game's tables a terrain is drawn with;
//! - [`terrain`]: what the page draws of the terrain;
//! - [`textures`]: the ground's and the water's pictures, decoded;
//! - [`protocol`]: the frames.

/// The animation baked, particles: mdx-rs `view`'s (WarRaft's viewer draws with them too).
pub use mdx_rs::view::anim;
pub mod check_we;
pub mod cliffs;
pub mod commands;
pub mod constants;
pub mod edit;
pub mod extents;
pub mod console;
pub mod frames;
pub mod gallery;
pub mod groups;
pub mod block;
pub mod brushes;
pub mod symmetry;
pub mod light;
pub mod lock;
pub mod minimap;
mod made;
pub mod moves;
pub mod objdata;
pub mod overlays;
pub mod pathing;
pub use mdx_rs::view::particles;
pub mod picture;
pub mod placed;
pub mod png;
pub mod capture;
pub mod classic;
pub mod gltf;
pub mod newmap;
pub mod protocol;
pub mod resize;
pub mod session;
pub mod shades;
pub mod shadows;
pub mod sky;
pub mod specials;
pub mod spread;
pub mod sprites;
pub mod terrain;
pub mod textures;
pub mod tiles;
pub mod tileset;
pub mod types;
pub mod viewer;

use std::io::{self, Write};
use std::path::Path;

use protocol::{ClientMsg, ServerMsg};

/// The exit code when another editor has the project open.
pub const EXIT_LOCKED: i32 = 3;

/// Runs the editor of the project at `root` on stdio until stdin closes;
/// the process's exit code: 0, [`EXIT_LOCKED`], or 1 when stdio fails.
/// What World Editor makes of a map on save that the build makes when
/// none of the project's roots has it (`wc3_server::build::DERIVED`):
/// the minimap's picture (`war3mapMap.blp`) and icons (`war3map.mmp`) and
/// the shadows (`war3map.shd`) of the map of the project at `root`, those
/// of `names` asked.
pub fn derived(root: &Path, names: &[&str]) -> Vec<(String, Result<Vec<u8>, String>)> {
    let mut s = match session::Session::open(root) {
        Ok(s) => s,
        Err(e) => return names.iter().map(|n| (n.to_string(), Err(e.clone()))).collect(),
    };
    // The ground's pictures the minimap is painted of.
    s.draw();
    names
        .iter()
        .map(|n| {
            let made = match *n {
                "war3mapMap.blp" => s.minimap_blp(),
                "war3map.mmp" => s.minimap_icons(),
                wc3_server::build::SHADOWS => Ok(s.made_shadows().to_bytes()),
                _ => Err("not one the editor makes".to_string()),
            };
            (n.to_string(), made)
        })
        .collect()
}

pub fn run(root: &Path) -> i32 {
    // Absolute: it's said to the page and in messages.
    let root = std::path::absolute(root).map_or_else(|_| root.to_path_buf(), |p| wc3_server::project::normalize(&p));
    let root = root.as_path();
    let _lock = match lock::Lock::take(root) {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("wc3 editor: {e}");
            return EXIT_LOCKED;
        }
    };
    // The page's frames and the disk's changes, one after another.
    let (tx, rx) = std::sync::mpsc::channel::<Event>();
    let frames = tx.clone();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let mut input = stdin.lock();
        loop {
            let event = match protocol::read_frame(&mut input) {
                Ok(Some((kind, body))) => Event::Frame(kind, body),
                Ok(None) => Event::End,
                Err(e) => Event::Failed(e),
            };
            let end = !matches!(event, Event::Frame(..));
            if frames.send(event).is_err() || end {
                return;
            }
        }
    });
    let _watcher = watch(root, tx);
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let mut editor = Editor { root: root.to_path_buf(), session: None };
    let result = (|| -> io::Result<()> {
        // An event that came while the disk's were gathered: next.
        let mut next: Option<Event> = None;
        while let Some(event) = next.take().or_else(|| rx.recv().ok()) {
            match event {
                Event::Frame(kind, body) => {
                    // The brush's steps that came meanwhile, of one stroke
                    // or many: laid together, shown once.
                    let mut run = vec![(kind, body)];
                    while run.last().is_some_and(|(k, _)| matches!(*k, protocol::kind::BRUSH | protocol::kind::STROKE_END)) {
                        match rx.try_recv() {
                            Ok(Event::Frame(kind, body)) if matches!(kind, protocol::kind::BRUSH | protocol::kind::STROKE_END) => run.push((kind, body)),
                            Ok(other) => {
                                next = Some(other);
                                break;
                            }
                            Err(_) => break,
                        }
                    }
                    editor.frames(&run, &mut output)?;
                }
                Event::Disk(mut paths) => {
                    // A save writes several files: the rest of them first.
                    loop {
                        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
                            Ok(Event::Disk(more)) => paths.extend(more),
                            Ok(other) => {
                                next = Some(other);
                                break;
                            }
                            Err(_) => break,
                        }
                    }
                    editor.disk(&paths, &mut output)?;
                }
                Event::End => return Ok(()),
                Event::Failed(e) => return Err(e),
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("wc3 editor: {e}");
            1
        }
    }
}

/// What the editor answers: a frame of the page's, a change on disk.
enum Event {
    Frame(u8, Vec<u8>),
    Disk(Vec<std::path::PathBuf>),
    End,
    Failed(io::Error),
}

/// Watches the project's roots (a folder and what's in it; a map, its
/// file) and its `wc3.bni`; `None` when the system can't.
fn watch(root: &Path, tx: std::sync::mpsc::Sender<Event>) -> Option<notify::RecommendedWatcher> {
    use notify::Watcher;
    let src = std::fs::read_to_string(root.join("wc3.bni")).ok()?;
    let (project, _) = wc3_server::project::load(root, &src);
    let named = wc3_server::server::Watched::default();
    let given = named.clone();
    let mut watcher = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
        if let Ok(e) = e
            && !matches!(e.kind, notify::EventKind::Access(_))
        {
            let _ = tx.send(Event::Disk(e.paths.into_iter().map(|p| given.as_given(p)).collect()));
        }
    })
    .ok()?;
    // `tiles.bni`, beside `wc3.bni`.
    if !project.roots.iter().any(|r| r.is_dir() && root.starts_with(r)) {
        named.add(root);
        if let Err(e) = watcher.watch(root, notify::RecursiveMode::NonRecursive) {
            eprintln!("wc3 editor: can't watch {}: {e}", root.display());
        }
    }
    for r in &project.roots {
        let (at, mode) = if r.is_dir() { (r.as_path(), notify::RecursiveMode::Recursive) } else { (r.parent()?, notify::RecursiveMode::NonRecursive) };
        named.add(at);
        if let Err(e) = watcher.watch(at, mode) {
            eprintln!("wc3 editor: can't watch {}: {e}", at.display());
        }
    }
    Some(watcher)
}

/// Answers frames from `input` on `output` until `input` ends (no disk
/// watched: for tests).
pub fn serve(input: &mut impl io::Read, output: &mut impl Write, root: &Path) -> io::Result<()> {
    let mut editor = Editor { root: root.to_path_buf(), session: None };
    while let Some((kind, body)) = protocol::read_frame(input)? {
        editor.frame(kind, &body, output)?;
    }
    Ok(())
}

/// The project's map open, or not yet.
pub struct Editor {
    root: std::path::PathBuf,
    session: Option<session::Session>,
}

impl Editor {
    /// Files of the project changed on disk: the map's pieces read again
    /// (`Session::disk_changed`).
    pub fn disk(&mut self, paths: &[std::path::PathBuf], output: &mut impl Write) -> io::Result<()> {
        let Some(s) = self.session.as_mut() else { return Ok(()) };
        for msg in s.disk_changed(paths) {
            write(output, &msg)?;
        }
        Ok(())
    }

    /// Answers a run of the brush's frames (or one of any kind): all laid,
    /// the last one's answer shows them.
    pub fn frames(&mut self, run: &[(u8, Vec<u8>)], output: &mut impl Write) -> io::Result<()> {
        let Some(((kind, body), before)) = run.split_last() else { return Ok(()) };
        if let Some(s) = self.session.as_mut() {
            for (kind, body) in before {
                match ClientMsg::decode(*kind, body) {
                    Ok(Some(msg @ ClientMsg::Brush { .. })) => {
                        s.edits.label = label_of(&msg);
                        let ClientMsg::Brush { start, origin, dir, brush } = msg else { unreachable!() };
                        s.lay(origin, dir, &brush, start);
                    }
                    Ok(Some(ClientMsg::StrokeEnd)) => s.stroke_done(),
                    Ok(_) => {}
                    Err(e) => write(output, &ServerMsg::Error { message: e.to_string() })?,
                }
            }
        }
        self.frame(*kind, body, output)
    }

    /// Answers one frame.
    pub fn frame(&mut self, kind: u8, body: &[u8], output: &mut impl Write) -> io::Result<()> {
        let (root, session) = (&self.root, &mut self.session);
        let root = root.as_path();
        let msg = match ClientMsg::decode(kind, body) {
            Ok(Some(msg)) => msg,
            // A kind this side doesn't know yet: skipped.
            Ok(None) => return Ok(()),
            Err(e) => {
                write(output, &ServerMsg::Error { message: e.to_string() })?;
                return Ok(());
            }
        };
        match msg {
            ClientMsg::NewMap { root: into, width, height, tileset, fill } => {
                // A new map's files in the root, then the map opened: its
                // tileset's ground tiles and cliffs the game's.
                let made = newmap::make(root, std::path::Path::new(&into), width, height, tileset.chars().next().unwrap_or('L'), &fill);
                if let Err(message) = made {
                    write(output, &ServerMsg::Error { message: format!("The new map wasn't made: {message}") })?;
                    return Ok(());
                }
                *session = None;
                return self.frame(crate::protocol::kind::RELOAD, &[], output);
            }
            ClientMsg::Hello | ClientMsg::Reload => {
                // The page (re)loaded: the map open, with its changes
                // (unsaved ones too); the first time, or to drop them,
                // read.
                let reload = matches!(msg, ClientMsg::Reload);
                let opened = match session.take() {
                    Some(s) if !reload => Ok(s),
                    _ => session::Session::open(root),
                };
                match opened {
                    Ok(mut s) => {
                        // The map's name first, for the page to show
                        // while the rest is worked out.
                        write(output, &s.map_msg())?;
                        for msg in s.draw() {
                            write(output, &msg)?;
                        }
                        // The history window's list (kept over a page's reload).
                        write(output, &s.history_msg())?;
                        write(output, &s.symmetry_msg())?;
                        write(output, &s.brushes_msg())?;
                        *session = Some(s);
                    }
                    Err(message) => {
                        // No root, or no terrain in them: the editor asks
                        // for one.
                        let missing = if message == session::NO_ROOT {
                            Some(vec![])
                        } else if message == session::NO_TERRAIN {
                            Some(vec!["war3map.w3e".to_string()])
                        } else {
                            None
                        };
                        write(output, &ServerMsg::Error { message })?;
                        if let Some(names) = missing
                            && let Ok(src) = std::fs::read_to_string(root.join("wc3.bni"))
                        {
                            let (project, _) = wc3_server::project::load(root, &src);
                            let ServerMsg::Missing(mut rows) = session::missing_msg(&project, "open", &names) else { unreachable!() };
                            // The tilesets a new map may be of.
                            let (game, _) = wc3_server::game::Lookup::of(&project).open();
                            for t in newmap::tilesets(&game) {
                                let ground: Vec<String> = t.ground.iter().map(|(id, name)| format!("{id}\t{name}")).collect();
                                rows.push(("tileset".into(), format!("{}\t{}\t{}", t.letter, t.name, ground.join("\t"))));
                            }
                            write(output, &ServerMsg::Missing(rows))?;
                        }
                    }
                }
            }
            ClientMsg::Pick { origin, dir, helpers, after, pose, kinds } => {
                let picked = session.as_ref().map(|s| s.pick(origin, dir, &pose, helpers, after, kinds)).unwrap_or_default();
                write(output, &ServerMsg::Picked(picked))?;
            }
            ClientMsg::PlaceSpot { meet, kind, id, spread, origin, dir } => {
                let spot = session.as_mut().map(|s| s.place_spot(meet, kind, &id, &spread, origin, dir)).unwrap_or_default();
                write(output, &ServerMsg::Spot(spot))?;
            }
            edit => {
                let Some(s) = session.as_mut() else {
                    // Commands wait for an answer: no map open is one.
                    if let ClientMsg::Command { id, .. } = edit {
                        write(output, &ServerMsg::Answer { id, json: serde_json::json!([{"error": "no map open in the editor"}]).to_string() })?;
                    }
                    return Ok(());
                };
                // The name of the step it records, for the history.
                s.edits.label = label_of(&edit);
                let generation = s.edits.generation;
                let answers = match edit {
                    ClientMsg::Brush { start, origin, dir, brush } => s.brush(origin, dir, &brush, start),
                    ClientMsg::StrokeEnd => s.stroke_end(),
                    ClientMsg::Undo => s.undo(false),
                    ClientMsg::HistoryGo { redo, steps } => s.history_go(redo, steps),
                    ClientMsg::GhostAsk { kind, id, player, spread } => s.ghost(kind, &id, player, &spread),
                    ClientMsg::ModelAsk { path } => s.model_shown(&path),
                    ClientMsg::BrushEdit { op, index, name, fields } => s.brush_edit(op, index, &name, fields),
                    ClientMsg::SymmetryEdit { op, index, name, kind, on, cells } => s.symmetry_edit(op, index, &name, kind, on, cells),
                    ClientMsg::Redo => s.undo(true),
                    ClientMsg::Save => s.save(),
                    ClientMsg::SaveInto { root } => s.save_into(std::path::PathBuf::from(root)),
                    // Answered above.
                    ClientMsg::NewMap { .. } => Vec::new(),
                    ClientMsg::Place { start, meet, kind, id, player, random, spread, origin, dir } => s.place_step(start, meet, kind, &id, player, crate::session::Random::from_byte(random), &spread, origin, dir),
                    ClientMsg::Move { start, file, index, origin, dir } => s.move_thing(file, index, origin, dir, start),
                    ClientMsg::Rotate { file, index, delta } => s.rotate(file, index, delta),
                    ClientMsg::Delete { file, index } => s.delete(file, index),
                    ClientMsg::Icons(wanted) => vec![ServerMsg::Icons(s.icons(&wanted))],
                    ClientMsg::Region { start, mode, index, from, to } => s.region_drag(start, mode, index, from, to),
                    ClientMsg::RegionRename { index, name } => s.region_rename(index, &name),
                    ClientMsg::RegionDelete { index } => s.region_delete(index),
                    ClientMsg::Camera { start, index, origin, dir } => s.camera_drag(start, index, origin, dir),
                    ClientMsg::CameraView { index, view } => s.camera_view(index, view),
                    ClientMsg::CameraRename { index, name } => s.camera_rename(index, &name),
                    ClientMsg::CameraDelete { index } => s.camera_delete(index),
                    ClientMsg::CameraSet { index, field, value } => s.camera_set(index, &field, value),
                    ClientMsg::ObjectList { kind } => s.object_list_first(kind),
                    ClientMsg::ObjectAsk { kind, id } => vec![s.object_fields(kind, &id)],
                    ClientMsg::ObjectSet { kind, id, field, level, column, value } => s.object_set(kind, &id, &field, level, column, &value),
                    ClientMsg::ObjectNew { kind, base } => s.object_new(kind, &base),
                    ClientMsg::ObjectDelete { kind, id } => s.object_delete(kind, &id),
                    ClientMsg::SoundNew { file } => s.sound_new(&file),
                    ClientMsg::SoundSet { index, field, value } => s.sound_set(index, &field, &value),
                    ClientMsg::SoundDelete { index } => s.sound_delete(index),
                    ClientMsg::SoundPlay { file } => vec![s.sound_data(&file)],
                    ClientMsg::MapFind { name } => vec![s.map_find(&name)],
                    ClientMsg::Copy { things, area } => s.copy(&things, area),
                    ClientMsg::GroupMove { start, things, origin, dir, meet, snap } => s.group_move(start, &things, origin, dir, meet, snap),
                    ClientMsg::GroupShift { start, things, by, turn, around, scale, one } => s.group_shift(start, &things, by, turn, around, scale, one),
                    ClientMsg::GroupDelete { things } => s.group_delete(&things),
                    ClientMsg::GroupEdit { op, group, name, things } => s.group_edit_named(op, group, &name, &things),
                    ClientMsg::Command { id, json } => {
                        let commands = serde_json::from_str(&json).unwrap_or_else(|e| serde_json::json!({"do": format!("(not JSON: {e})")}));
                        let (answers, mut msgs) = crate::commands::run(s, &commands);
                        msgs.push(ServerMsg::Answer { id, json: answers.to_string() });
                        msgs
                    }
                    ClientMsg::ObjectExport { kind, path } => s.objects_export(kind, &path),
                    ClientMsg::ObjectImport { kind, path } => s.objects_import(kind, &path),
                    ClientMsg::PathingExport { path } => s.pathing_export(&path),
                    ClientMsg::PathingImport { path } => s.pathing_import(&path),
                    ClientMsg::ConstantsAsk { book } => crate::constants::Book::of(book).map(|b| vec![s.constants_msg(b)]).unwrap_or_default(),
                    ClientMsg::ConstantSet { book, id, value } => crate::constants::Book::of(book).map(|b| s.constant_set(b, &id, &value)).unwrap_or_default(),
                    ClientMsg::Paste { origin, dir, meet, turn } => s.paste(origin, dir, meet, turn),
                    ClientMsg::MapName { kind, index, origin, dir, pose } => vec![s.map_name(&kind, index, origin, dir, &pose)],
                    ClientMsg::SoundFiles => vec![ServerMsg::SoundFiles(s.sound_files())],
                    ClientMsg::InfoAsk => vec![s.info_msg()],
                    ClientMsg::InfoSet { field, value } => s.info_set(&field, &value),
                    ClientMsg::ThingSetText { things, field, value } => s.thing_set_text(&things, &field, &value),
                    ClientMsg::ThingAsk { things } => s.things_asked(&things).map(ServerMsg::Thing).into_iter().collect(),
                    ClientMsg::ThingSet { things, field, value } => s.thing_set(&things, &field, value),
                    ClientMsg::Text { path, text } => s.text_changed(&path, &text),
                    ClientMsg::MapAsk => vec![ServerMsg::MapSettings(s.map_settings())],
                    ClientMsg::Resize { sides, margins } => s.resize(sides, margins),
                    ClientMsg::Tiles { ids, to, tileset } => s.set_tiles(&ids, &to, tileset),
                    ClientMsg::TilePathing { index, forbids } => s.tile_pathing(index, forbids),
                    ClientMsg::TextClosed { path } => {
                        s.text_closed(&path);
                        Vec::new()
                    }
                    ClientMsg::Hello | ClientMsg::Reload | ClientMsg::Pick { .. } | ClientMsg::PlaceSpot { .. } => unreachable!("answered above"),
                };
                // What changed of the pieces with a text form open, to
                // them, before the state (which says who has it unsaved).
                let synced = s.sync_docs();
                let (state, rest): (Vec<_>, Vec<_>) = answers.into_iter().partition(|m| matches!(m, ServerMsg::State(_)));
                // A command's answer the last: the page has all it changed by then.
                let (answer, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|m| matches!(m, ServerMsg::Answer { .. }));
                let covered = s.footprints_msg();
                // The history told again when it changed.
                s.edits.label.clear();
                let history = (s.edits.generation != generation).then(|| s.history_msg());
                for msg in rest.iter().chain(&covered).chain(&synced).chain(&history).chain(&state).chain(&answer) {
                    write(output, msg)?;
                }
            }
        }
        Ok(())
    }
}

/// The name in the history of the step `msg` records (empty: by what
/// it changes; commands name their own).
fn label_of(msg: &ClientMsg) -> String {
    let things = |n: usize, what: &str| if n == 1 { format!("{what} a thing") } else { format!("{what} {n} things") };
    match msg {
        ClientMsg::Brush { brush, .. } => {
            // RaiseLower → "Raise lower": the tool's name, said.
            let name = format!("{:?}", brush.tool);
            let mut said = String::new();
            for (i, c) in name.chars().enumerate() {
                if c.is_uppercase() && i > 0 {
                    said.push(' ');
                    said.extend(c.to_lowercase());
                } else {
                    said.push(c);
                }
            }
            match brush.texture {
                Some(t) if brush.tool == crate::edit::Tool::Texture => format!("Texture {t}"),
                _ => said,
            }
        }
        ClientMsg::Place { id, .. } => format!("Place {id}"),
        ClientMsg::Move { .. } => "Move a thing".into(),
        ClientMsg::Rotate { .. } => "Turn a thing".into(),
        ClientMsg::Delete { .. } => "Delete a thing".into(),
        ClientMsg::Paste { turn, .. } if *turn != 0.0 => format!("Paste turned {:.0}°", turn.to_degrees()),
        ClientMsg::Paste { .. } => "Paste".into(),
        ClientMsg::GroupMove { things: t, .. } => things(t.len(), "Move"),
        ClientMsg::GroupShift { things: t, turn, scale, .. } => {
            let what = if *turn != 0.0 { "Turn" } else if *scale != [1.0; 3] && *scale != [0.0; 3] { "Scale" } else { "Move" };
            things(t.len(), what)
        }
        ClientMsg::GroupDelete { things: t } => things(t.len(), "Delete"),
        ClientMsg::ThingSet { things: t, field, .. } | ClientMsg::ThingSetText { things: t, field, .. } => format!("{} of {}", field, things(t.len(), "").trim_start()),
        ClientMsg::Region { .. } => "Region".into(),
        ClientMsg::RegionRename { name, .. } => format!("Rename a region {name}"),
        ClientMsg::RegionDelete { .. } => "Delete a region".into(),
        ClientMsg::Camera { .. } | ClientMsg::CameraView { .. } | ClientMsg::CameraSet { .. } => "Camera".into(),
        ClientMsg::CameraRename { name, .. } => format!("Rename a camera {name}"),
        ClientMsg::CameraDelete { .. } => "Delete a camera".into(),
        ClientMsg::ObjectSet { id, field, .. } => format!("{id}: {field}"),
        ClientMsg::ObjectNew { base, .. } => format!("New object of {base}"),
        ClientMsg::ObjectDelete { id, .. } => format!("Delete object {id}"),
        ClientMsg::ObjectImport { .. } => "Import object data".into(),
        ClientMsg::SoundNew { file } => format!("New sound {file}"),
        ClientMsg::SoundSet { field, .. } => format!("Sound: {field}"),
        ClientMsg::SoundDelete { .. } => "Delete a sound".into(),
        ClientMsg::InfoSet { field, .. } => format!("Map: {field}"),
        ClientMsg::ConstantSet { id, .. } => format!("Constant {id}"),
        ClientMsg::Text { path, .. } => format!("Text of {}", std::path::Path::new(path).file_name().map_or(path.as_str(), |n| n.to_str().unwrap_or(path))),
        ClientMsg::Resize { .. } => "Resize the map".into(),
        ClientMsg::Tiles { .. } => "Tile setter".into(),
        ClientMsg::TilePathing { .. } => "Tile pathing".into(),
        ClientMsg::PathingImport { .. } => "Import pathing".into(),
        _ => String::new(),
    }
}

fn write(output: &mut impl Write, msg: &ServerMsg) -> io::Result<()> {
    output.write_all(&msg.encode())?;
    output.flush()
}

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;

#[cfg(test)]
mod testdir;
