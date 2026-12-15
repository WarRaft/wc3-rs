//! The server loop. The editor only reports what happens to documents
//! (opened, edited, language changed, closed) and its workspace folders;
//! the project model (`workspace`) does the rest, the loop feeds it these
//! reports and the disk watcher's events, and sends back one `File`
//! message per changed file (see `protocol`).
//!
//! Synchronous on purpose: the work is CPU-bound parsing (a 440 KB
//! `Blizzard.j` takes ~15 ms), so one thread fed by a channel is enough.
//! What doesn't need the model, the maps' file system and textures, is
//! answered on a thread of its own ([`serve_files`]), so the Explorer
//! isn't kept waiting while the projects load. AngelScript's compiler runs
//! in a process of its own (`as_worker`), its results an
//! [`Event::Background`].

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use crate::document::{Language, Position};
use crate::index::{self, QueryKind};
use crate::project;
use crate::status::{self, busy};
use crate::protocol::{read_frame, ClientMsg, ServerMsg};
use crate::workspace::Workspace;

/// Everything the loop reacts to.
#[derive(Debug)]
pub enum Event {
    Client(ClientMsg),
    /// Files changed on disk (from the watcher).
    Disk(Vec<PathBuf>),
    /// Work done beside the loop (AngelScript's compiler, `as_worker`):
    /// its results taken and the files they change reported.
    Background,
    /// The editor is gone: input closed or unreadable.
    Exit,
}

/// Turns the editor's input into events until it ends, then sends
/// `Exit`. A malformed or unknown message is skipped, never fatal.
/// Runs the server over this process's stdin and stdout until stdin
/// closes, i.e. until the editor goes away: what `wc3 server` does.
pub fn run_stdio() {
    let (events, inbox) = std::sync::mpsc::channel();
    let (files, files_inbox) = std::sync::mpsc::channel();
    let reader = events.clone();
    std::thread::spawn(move || read_events_routed(std::io::stdin().lock(), &reader, Some(&files)));
    let out = SharedOut(Arc::new(Mutex::new(std::io::BufWriter::new(std::io::stdout()))));
    let status = out.clone();
    std::thread::spawn(move || send_status(status));
    let (file_out, changed) = (out.clone(), events.clone());
    std::thread::spawn(move || serve_files(files_inbox, file_out, changed));
    let mut server = Server::new(out, Some(events));
    // AngelScript's compiler in a process of its own: this binary's
    // `as-worker` (`wc3 as-worker`, `wc3-server as-worker`).
    if let Ok(me) = std::env::current_exe() {
        server.workspace.compiler_process(me);
    }
    if let Err(err) = server.run(inbox) {
        // Most likely the editor stopped reading: nothing left to do.
        eprintln!("wc3 server: {err}");
    }
}

/// Answers the maps' file system (`Fs`) and texture decoding on a thread
/// of their own, each answer sent at once: neither needs the project
/// model, so the Explorer shows a map's folder and a texture opens while
/// the loop loads the projects or analyzes. A map changed through it is
/// told to the loop as a change on disk.
pub(crate) fn serve_files(inbox: Receiver<ClientMsg>, mut out: impl Write, changed: Sender<Event>) {
    let mut mapfs = crate::mapfs::MapFs::default();
    while let Ok(msg) = inbox.recv() {
        let (answer, archives) = match msg {
            ClientMsg::Fs { request, op, path, to, flags, data } => fs_answer(&mut mapfs, request, op, path, to, flags, data),
            ClientMsg::Texture { request, name, data } => (ServerMsg::Texture { request, texture: crate::texture::decode_file(&name, &data) }, Vec::new()),
            ClientMsg::Convert { request, name, to, quality, mips, data } => (converted(request, &name, &to, quality, mips, &data), Vec::new()),
            ClientMsg::Icons { request, name, settings, data } => (ServerMsg::Icons { request, json: crate::icons::preview(Path::new(&name), &data, &settings).to_string() }, Vec::new()),
            _ => continue,
        };
        if out.write_all(&answer.encode()).and_then(|()| out.flush()).is_err() {
            return;
        }
        if !archives.is_empty() && changed.send(Event::Disk(archives)).is_err() {
            return;
        }
    }
}

/// A picture written as another format (`ClientMsg::Convert`).
fn converted(request: u32, name: &str, to: &str, quality: u8, mips: u8, data: &[u8]) -> ServerMsg {
    let result = crate::texture::Target::of(to, quality, mips).ok_or_else(|| format!("can't write a .{to}: BLP, PNG, JPEG or TGA")).and_then(|t| crate::texture::convert(name, data, t));
    match result {
        Ok(data) => ServerMsg::Converted { request, error: String::new(), data },
        Err(error) => ServerMsg::Converted { request, error, data: Vec::new() },
    }
}

/// A map file system request answered, and the maps it changed.
fn fs_answer(mapfs: &mut crate::mapfs::MapFs, request: u32, op: Option<crate::protocol::FsOp>, path: String, to: String, flags: u8, data: Vec<u8>) -> (ServerMsg, Vec<PathBuf>) {
    let path = PathBuf::from(path);
    let _busy = busy(match op {
        Some(op) => format!("Map file system: {op:?} {}", path.display()),
        None => format!("Map file system: {}", path.display()),
    });
    let answer = crate::mapfs::answer(mapfs, op, &path, Path::new(&to), flags, data);
    let archives = if answer.changed {
        [crate::mapfs::locate(&path), crate::mapfs::locate(Path::new(&to))].into_iter().flatten().map(|(a, _)| a).collect()
    } else {
        Vec::new()
    };
    let msg = ServerMsg::Fs { request, error: answer.error, stat: answer.stat, entries: answer.entries, data: answer.data };
    (msg, archives)
}

/// The output, shared by the loop and the status thread. Each write is
/// a whole frame (`write_all` of an encoded message), written under the
/// lock, so frames never interleave.
#[derive(Clone)]
struct SharedOut(Arc<Mutex<std::io::BufWriter<std::io::Stdout>>>);

impl Write for SharedOut {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).flush()
    }
}

/// Sends what the loop is busy with (`status`) whenever it changes,
/// looking a few times a second: the loop itself can't while it works.
fn send_status(mut out: SharedOut) {
    let mut last: Vec<String> = Vec::new();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let steps = crate::status::current();
        if steps == last {
            continue;
        }
        let frame = ServerMsg::Status { steps: steps.clone() }.encode();
        if out.write_all(&frame).and_then(|()| out.flush()).is_err() {
            return;
        }
        last = steps;
    }
}

pub fn read_events(input: impl Read, events: &Sender<Event>) {
    read_events_routed(input, events, None)
}

/// [`read_events`], the maps' file system and textures sent to `files`
/// when given (see [`serve_files`]).
pub(crate) fn read_events_routed(mut input: impl Read, events: &Sender<Event>, files: Option<&Sender<ClientMsg>>) {
    loop {
        match read_frame(&mut input) {
            Ok(Some((kind, body))) => match ClientMsg::decode(kind, &body) {
                Ok(Some(msg @ (ClientMsg::Fs { .. } | ClientMsg::Texture { .. } | ClientMsg::Convert { .. } | ClientMsg::Icons { .. }))) if files.is_some() => {
                    if files.is_some_and(|f| f.send(msg).is_err()) {
                        return;
                    }
                }
                Ok(Some(msg)) => {
                    if events.send(Event::Client(msg)).is_err() {
                        return;
                    }
                }
                Ok(None) => {}
                Err(err) => eprintln!("wc3-server: {err}"),
            },
            Ok(None) => break,
            Err(err) => {
                eprintln!("wc3-server: {err}");
                break;
            }
        }
    }
    let _ = events.send(Event::Exit);
}

/// Folders watched, as the system names them and as we do: macOS tells of
/// a file by its real path, whatever links the folder was named through.
#[derive(Default, Clone)]
pub struct Watched(std::sync::Arc<std::sync::Mutex<Vec<(PathBuf, PathBuf)>>>);

impl Watched {
    /// `given` is watched from now.
    pub fn add(&self, given: &Path) {
        if let Ok(real) = std::fs::canonicalize(given)
            && real != given
            && let Ok(mut all) = self.0.lock()
        {
            all.push((real, given.to_path_buf()));
        }
    }

    /// The path the system told, through the folder as it was named.
    pub fn as_given(&self, told: PathBuf) -> PathBuf {
        let Ok(all) = self.0.lock() else { return told };
        let named = all.iter().find_map(|(real, given)| match told.strip_prefix(real).ok()? {
            rest if rest.as_os_str().is_empty() => Some(given.clone()),
            rest => Some(given.join(rest)),
        });
        named.unwrap_or(told)
    }
}

/// A file as it's on disk: when it was written and its size.
fn stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

pub struct Server<W: Write> {
    out: W,
    workspace: Workspace,
    /// Where the disk watcher sends its events; `None` disables watching
    /// (tests inject `Event::Disk` themselves).
    watch_events: Option<Sender<Event>>,
    watcher: Option<notify::RecommendedWatcher>,
    watched: HashSet<PathBuf>,
    named: Watched,
    /// Files whose change was taken in, as they were then (`None`: gone).
    told: std::collections::HashMap<PathBuf, Option<(std::time::SystemTime, u64)>>,
    /// Queries waiting for the changes before them to be analyzed.
    queries: Vec<Query>,
    /// Maps as folders, for `Fs` messages.
    mapfs: crate::mapfs::MapFs,
    /// Answers to send that don't wait for analysis: `Fs`, `Texture`, `Converted`,
    /// `Objects`.
    answers: Vec<ServerMsg>,
}

struct Query {
    request: u32,
    kind: Option<QueryKind>,
    id: String,
    pos: Position,
    text: String,
}

impl<W: Write> Server<W> {
    pub fn new(out: W, watch_events: Option<Sender<Event>>) -> Server<W> {
        let mut workspace = Workspace::default();
        if let Some(events) = watch_events.clone() {
            let events = Mutex::new(events);
            workspace.on_background(Arc::new(move || {
                let _ = events.lock().unwrap_or_else(|e| e.into_inner()).send(Event::Background);
            }));
        }
        Server {
            out,
            workspace,
            watch_events,
            watcher: None,
            watched: HashSet::new(),
            named: Watched::default(),
            told: Default::default(),
            queries: Vec::new(),
            mapfs: Default::default(),
            answers: Vec::new(),
        }
    }

    /// Sends the legend, then handles every event that has arrived and
    /// answers once. While the user types faster than we analyze, a burst
    /// of edits costs one analysis instead of one per keystroke. Ends on
    /// `Exit` or when the editor stops reading our output.
    pub fn run(mut self, events: Receiver<Event>) -> io::Result<()> {
        let (types, modifiers) = parser_rs::semantic::legend();
        let legend = ServerMsg::Legend {
            types: types.into_iter().map(String::from).collect(),
            modifiers: modifiers.into_iter().map(String::from).collect(),
        };
        self.out.write_all(&legend.encode())?;
        self.out.flush()?;

        while let Ok(event) = events.recv() {
            // The disk's that came together: one change of them all.
            let mut disk: Vec<PathBuf> = Vec::new();
            for event in std::iter::once(event).chain(events.try_iter()) {
                if let Event::Disk(paths) = event {
                    disk.extend(paths);
                    continue;
                }
                if !disk.is_empty() {
                    self.handle(Event::Disk(std::mem::take(&mut disk)));
                }
                if !self.handle(event) {
                    return self.flush();
                }
            }
            if !disk.is_empty() {
                self.handle(Event::Disk(disk));
            }
            self.flush()?;
        }
        self.flush()
    }

    /// `false` on `Exit`.
    fn handle(&mut self, event: Event) -> bool {
        match event {
            Event::Client(msg) => self.on_client(msg),
            Event::Disk(paths) => {
                let paths = self.unknown(paths);
                if paths.is_empty() {
                    return true;
                }
                let _busy = busy(match paths.as_slice() {
                    [one] => format!("Reading {} (changed on disk)", status::name(one)),
                    many => format!("Reading {} files changed on disk", many.len()),
                });
                self.workspace.disk_changed(&paths)
            }
            Event::Background => self.workspace.poll_background(),
            Event::Exit => return false,
        }
        // Loading a project may have brought folders to watch.
        let _busy = busy("Watching the projects' folders");
        self.update_watch();
        true
    }

    /// The changes not taken in yet, each path once: the system may tell of
    /// one write twice, and a map we've written is told right away and by
    /// the watcher after. A file gone is taken in as long as the model has
    /// it: one made and deleted at once may have been read in between (its
    /// text closed, a project loaded).
    fn unknown(&mut self, mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
        paths.sort();
        paths.dedup();
        paths.retain(|p| {
            let now = stamp(p);
            self.told.insert(p.clone(), now) != Some(now) || now.is_none() && self.workspace.holds(p)
        });
        paths
    }

    fn on_client(&mut self, msg: ClientMsg) {
        let ws = &mut self.workspace;
        match msg {
            ClientMsg::Init { roots } => {
                let _busy = busy("Loading the workspace's projects");
                ws.set_roots(roots.into_iter().map(PathBuf::from).collect())
            }
            ClientMsg::Open { id, path, lang, version, text } => {
                let _busy = busy(format!("Opening {}", status::name(Path::new(&id))));
                if let Some(language) = Language::from_id(&lang) {
                    let path = (!path.is_empty()).then(|| PathBuf::from(path));
                    ws.open(id, path, language, version, text);
                }
            }
            ClientMsg::Edit { id, version, changes } => ws.edit(&id, version, &changes),
            ClientMsg::Lang { id, lang } => ws.set_language(&id, Language::from_id(&lang)),
            ClientMsg::Close { id } => ws.close(&id),
            ClientMsg::Query { request, kind, id, pos, text } => {
                self.queries.push(Query { request, kind, id, pos, text })
            }
            ClientMsg::Fs { request, op, path, to, flags, data } => {
                let (answer, archives) = fs_answer(&mut self.mapfs, request, op, path, to, flags, data);
                // A change to a map is a change to the model's files in it,
                // right away rather than when the watcher notices.
                if !archives.is_empty() {
                    let archives = self.unknown(archives);
                    self.workspace.disk_changed(&archives);
                }
                self.answers.push(answer);
            }
            ClientMsg::Texture { request, name, data } => {
                let _busy = busy(format!("Decoding {}", status::name(Path::new(&name))));
                self.answers.push(ServerMsg::Texture { request, texture: crate::texture::decode_file(&name, &data) });
            }
            ClientMsg::Declarations { site, json } => {
                let _busy = busy("Reading the game's declarations");
                if let Some(changed) = crate::declarations::add(&site, &json) {
                    ws.declarations_changed(&changed);
                }
            }
            ClientMsg::Icons { request, name, settings, data } => {
                self.answers.push(ServerMsg::Icons { request, json: crate::icons::preview(Path::new(&name), &data, &settings).to_string() });
            }
            ClientMsg::Convert { request, name, to, quality, mips, data } => {
                let _busy = busy(format!("Converting {}", status::name(Path::new(&name))));
                self.answers.push(converted(request, &name, &to, quality, mips, &data));
            }
            ClientMsg::Objects { request, op, name, data } => {
                let _busy = busy(format!("Converting {}", status::name(Path::new(&name))));
                let converted = if crate::models::is_model_file(Path::new(&name)) {
                    crate::models::convert(op, &name, &data)
                } else if crate::cameras::is_camera_file(Path::new(&name)) {
                    crate::cameras::convert(op, &name, &data)
                } else if crate::terrain::is_terrain_file(Path::new(&name)) {
                    crate::terrain::convert(op, &name, &data)
                } else if crate::mapinfo::is_info_file(Path::new(&name)) {
                    crate::mapinfo::convert(op, &name, &data)
                } else if crate::regions::is_region_file(Path::new(&name)) {
                    crate::regions::convert(op, &name, &data)
                } else if crate::sounds::is_sound_file(Path::new(&name)) {
                    crate::sounds::convert(op, &name, &data)
                } else if crate::ai::is_ai_file(Path::new(&name)) {
                    let names = ws.names(Path::new(&name));
                    crate::ai::convert(op, &name, &data, &names.ai_functions)
                } else if crate::imports::is_import_file(Path::new(&name)) {
                    crate::imports::convert(op, &name, &data)
                } else if crate::minimap::is_minimap_file(Path::new(&name)) {
                    crate::minimap::convert(op, &name, &data)
                } else if crate::replays::is_replay_file(Path::new(&name)) {
                    crate::replays::convert(op, &name, &data)
                } else if crate::placement::is_placement_file(Path::new(&name)) {
                    crate::placement::convert(op, &name, &data)
                } else if crate::triggers::is_trigger_file(Path::new(&name)) {
                    let names = ws.names(Path::new(&name));
                    crate::triggers::convert(op, &name, &data, &names.triggers)
                } else if crate::customtext::is_custom_text_file(Path::new(&name)) {
                    crate::customtext::convert(op, &name, &data)
                } else {
                    let meta = ws.object_metadata(Path::new(&name)).unwrap_or_default();
                    if crate::objects::is_collection_file(Path::new(&name)) {
                        crate::objects::convert_collection(op, &name, &data, &meta)
                    } else {
                        crate::objects::convert(op, &name, &data, meta.single())
                    }
                };
                let (error, data) = match converted {
                    Ok(data) => (String::new(), data),
                    Err(error) => (error, Vec::new()),
                };
                self.answers.push(ServerMsg::Objects { request, error, data });
            }
        }
    }

    /// Watches every folder the model cares about (see
    /// `Workspace::watch_paths`) that isn't watched yet. Only manifests,
    /// source files, maps, the game's archives and its metadata tables
    /// (`objects::is_game_file_name`) are passed on, so a build writing thousands of
    /// other files doesn't wake the loop.
    fn update_watch(&mut self) {
        use notify::Watcher;
        let Some(events) = self.watch_events.clone() else {
            return;
        };
        let wanted: Vec<PathBuf> = self
            .workspace
            .watch_paths()
            .into_iter()
            .filter(|p| !self.watched.iter().any(|w| p.starts_with(w)))
            .collect();
        if wanted.is_empty() {
            return;
        }
        if self.watcher.is_none() {
            let named = self.named.clone();
            let handler = move |result: notify::Result<notify::Event>| {
                let Ok(event) = result else { return };
                // A folder made or removed: one a project names may be it.
                let folder = matches!(event.kind, notify::EventKind::Create(notify::event::CreateKind::Folder) | notify::EventKind::Remove(notify::event::RemoveKind::Folder));
                let paths: Vec<PathBuf> = event
                    .paths
                    .into_iter()
                    .map(|p| named.as_given(p))
                    .filter(|p| {
                        folder
                            || p.is_dir()
                            || project::is_manifest(p)
                            || Language::from_path(p).is_some()
                            || crate::map::is_map_name(p)
                            || crate::game::is_archive_name(p)
                            || crate::objects::is_game_file_name(p)
                    })
                    .collect();
                if !paths.is_empty() {
                    let _ = events.send(Event::Disk(paths));
                }
            };
            match notify::recommended_watcher(handler) {
                Ok(w) => self.watcher = Some(w),
                Err(err) => {
                    eprintln!("wc3-server: can't watch files: {err}");
                    self.watch_events = None;
                    return;
                }
            }
        }
        let watcher = self.watcher.as_mut().expect("created above");
        for path in wanted {
            self.named.add(&path);
            match watcher.watch(&path, notify::RecursiveMode::Recursive) {
                Ok(()) => {
                    self.watched.insert(path);
                }
                Err(err) => eprintln!("wc3-server: can't watch {}: {err}", path.display()),
            }
        }
    }

    /// Sends the reports of everything changed, then answers the waiting
    /// queries against that up-to-date model.
    fn flush(&mut self) -> io::Result<()> {
        if self.workspace.is_idle() && self.queries.is_empty() && self.answers.is_empty() {
            return Ok(());
        }
        for msg in std::mem::take(&mut self.answers) {
            self.out.write_all(&msg.encode())?;
        }
        let reports = {
            let _busy = busy("Analyzing");
            self.workspace.take_reports()
        };
        for msg in reports {
            self.out.write_all(&msg.encode())?;
        }
        self.send_wanted()?;
        for q in std::mem::take(&mut self.queries) {
            let _busy = busy(match q.kind {
                Some(kind) => format!("Answering {kind:?} in {}", status::name(Path::new(&q.id))),
                None => "Answering".to_string(),
            });
            // A rawcode where a function's doc comment says an object's id
            // goes: its object, by the project's objects' names.
            let rawcode = (q.kind == Some(index::QueryKind::Hover)).then(|| index::rawcode_argument(&self.workspace, &q.id, q.pos)).flatten().map(|arg| {
                let names = self.workspace.names(Path::new(&q.id));
                index::rawcode_hover(&arg, &names)
            });
            // An object's id being typed there: the objects.
            let typed = (q.kind == Some(index::QueryKind::Completion)).then(|| index::rawcode_typed(&self.workspace, &q.id, q.pos)).flatten().map(|(arg, range)| {
                let names = self.workspace.names(Path::new(&q.id));
                index::rawcode_completion(&arg, range, &names)
            });
            // Objects' names: the project's.
            let named = matches!(q.kind, Some(index::QueryKind::ObjectNames | index::QueryKind::AiCondition)).then(|| {
                // A text form's document (a URI): the file it's of.
                let path = self.workspace.file(&q.id).and_then(|(d, _)| d.path.clone()).unwrap_or_else(|| std::path::PathBuf::from(&q.id));
                let names = self.workspace.names(&path);
                let text = if q.kind == Some(index::QueryKind::AiCondition) { crate::ai::condition(q.pos.character, &q.text, &names) } else { index::object_names(&q.text, &names) };
                index::Answer { locations: Vec::new(), text }
            });
            let answer = match q.kind {
                _ if named.is_some() => named.unwrap_or_default(),
                _ if rawcode.is_some() => index::Answer { locations: Vec::new(), text: rawcode.unwrap_or_default() },
                _ if typed.is_some() => typed.unwrap_or_default(),
                Some(kind) => index::answer(&self.workspace, kind, &q.id, q.pos, &q.text),
                None => index::Answer::default(),
            };
            // What the answer wanted first: the editor, getting it, may ask again.
            self.send_wanted()?;
            let msg = ServerMsg::Answer { request: q.request, text: answer.text, locations: answer.locations };
            self.out.write_all(&msg.encode())?;
        }
        self.out.flush()
    }

    /// The game's names looked up and not known (`declarations::wanted`).
    fn send_wanted(&mut self) -> io::Result<()> {
        let names = crate::declarations::wanted();
        if names.is_empty() { Ok(()) } else { self.out.write_all(&ServerMsg::Wanted { names }.encode()) }
    }
}

#[cfg(test)]
#[path = "server.test.rs"]
mod tests;
