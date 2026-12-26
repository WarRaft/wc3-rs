//! Our tools checked against the original World Editor (`wc3 check-we`,
//! MCP's `map_check_we`): it opens a map and saves it (`../wc3-we`:
//! worldedit.exe itself, no window), and of what it saved,
//!
//! - each file we read is read, made text, and written back from the
//!   text: its bytes must be World Editor's;
//! - the pathing and the minimap's icons are made anew, as our World
//!   Editor makes them on a save; the shadows too when asked (World
//!   Editor bakes them for minutes in the emulator), but for what
//!   billboards cast: it has no camera there for them to face;
//! - the map is built: the script must do what World Editor's does,
//!   function by function ([`wc3_build::compare`]).
//!
//! The map itself isn't changed.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};
use storm_rs::MpqArchive;
use wc3_build::compare::{Compared, modules};
use wc3_build::from_jass::{Source, module, module_strict};
use wc3_server::objects::{TO_BYTES, TO_TEXT};

/// How a map's check went.
#[derive(Debug, Default)]
pub struct Checked {
    pub map: PathBuf,
    /// Why it couldn't be checked: World Editor didn't open it ...
    pub failed: Option<String>,
    /// The files read and written as they were.
    pub files: Vec<String>,
    /// What differs: the file, and how.
    pub differ: Vec<(String, String)>,
    /// The script's comparison; `Err`: why there's none.
    pub script: Option<Result<Compared, String>>,
    /// The map's code is for a preprocessor: only World Editor's own part
    /// of the script is compared.
    pub processed: bool,
    pub seconds: f32,
}

/// Our shadows against World Editor's: how many cells differ.
fn shadows(ours: &[u8], theirs: &[u8]) -> Result<(), String> {
    if ours.len() != theirs.len() {
        return Err(format!("{} cells, World Editor's {}", ours.len(), theirs.len()));
    }
    let [mut more, mut less] = [0, 0];
    for (o, t) in ours.iter().zip(theirs) {
        more += usize::from(*o != 0 && *t == 0);
        less += usize::from(*o == 0 && *t != 0);
    }
    if more + less == 0 { Ok(()) } else { Err(format!("{more} cells in shadow World Editor's aren't in, {less} the other way, of {}", ours.len())) }
}

impl Checked {
    /// Nothing differs.
    pub fn same(&self) -> bool {
        self.failed.is_none() && self.differ.is_empty() && matches!(&self.script, None | Some(Ok(_))) && self.script.as_ref().is_none_or(|s| s.as_ref().is_ok_and(Compared::same))
    }

    /// A line, and under it each thing that differs (`most` functions).
    pub fn text(&self, most: usize) -> String {
        let name = self.map.file_name().unwrap_or_default().to_string_lossy();
        if let Some(e) = &self.failed {
            return format!("{name}: not checked: {e}");
        }
        let functions = match &self.script {
            Some(Ok(c)) => format!(", {} functions ({} numbers one off in the last digit)", c.alike, c.near),
            _ => String::new(),
        };
        let mut out = format!("{name}: {}, {} files{functions} as World Editor's, {:.0} s", if self.same() { "the same" } else { "DIFFERS" }, self.files.len(), self.seconds);
        for (file, how) in &self.differ {
            out += &format!("\n  {file}: {how}");
        }
        match &self.script {
            Some(Err(e)) => out += &format!("\n  war3map.j: not compared: {e}"),
            Some(Ok(c)) => {
                if self.processed {
                    out += "\n  war3map.j: the map's code is vJASS or the like, which World Editor leaves as it is: only what it makes itself compared";
                }
                if !c.apart.is_empty() {
                    out += &format!("\n  war3map.j: {} triggers with blocks World Editor makes functions, a build loops: not compared", c.apart.len());
                }
                if c.durations > 0 {
                    out += &format!("\n  war3map.j: {} sounds' lengths only ours (wc3-we plays none): not compared", c.durations);
                }
                for (what, names) in [("functions only ours", &c.only_ours), ("functions only World Editor's", &c.only_theirs), ("globals only ours", &c.globals_ours), ("globals only World Editor's", &c.globals_theirs)] {
                    if !names.is_empty() {
                        let more = if names.len() > most { " ..." } else { "" };
                        out += &format!("\n  war3map.j: {} {what}: {}{more}", names.len(), names[..names.len().min(most)].join(", "));
                    }
                }
                if !c.differ.is_empty() {
                    out += &format!("\n  war3map.j: {} functions differ", c.differ.len());
                }
                for d in c.differ.iter().take(most) {
                    out += &format!("\n    {} at {}:\n      ours:         {}\n      World Editor: {}", d.name, d.at, d.ours.join(" | "), d.theirs.join(" | "));
                }
            }
            None => {}
        }
        out
    }

    pub fn json(&self, most: usize) -> Value {
        let script = self.script.as_ref().map(|s| match s {
            Err(e) => json!({"not_compared": e}),
            Ok(c) => json!({
                "alike": c.alike, "last_digit": c.near, "map_part_only": self.processed, "blocks_not_compared": c.apart, "sound_lengths_not_compared": c.durations,
                "only_ours": c.only_ours, "only_we": c.only_theirs, "globals_only_ours": c.globals_ours, "globals_only_we": c.globals_theirs,
                "differ": c.differ.len(),
                "first": c.differ.iter().take(most).map(|d| json!({"function": d.name, "at": d.at, "ours": d.ours, "we": d.theirs})).collect::<Vec<_>>(),
            }),
        });
        json!({
            "map": self.map, "same": self.same(), "failed": self.failed, "files_same": self.files,
            "files_differ": self.differ.iter().map(|(f, h)| json!({"file": f, "how": h})).collect::<Vec<_>>(),
            "script": script, "seconds": self.seconds.round(),
        })
    }
}

/// A folder of its own in the temp folder, gone once done with.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let at = std::env::temp_dir().join(format!("wc3-check-we-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&at).map_err(|e| format!("{}: {e}", at.display()))?;
        Ok(Scratch(at))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The game's folder: `given`, else one with worldedit.exe of the
/// project's `at` is in.
pub fn game_for(given: Option<&Path>, at: &Path) -> Result<PathBuf, String> {
    let has = |g: &Path| g.join("worldedit.exe").is_file();
    if let Some(g) = given {
        return Ok(g.to_path_buf());
    }
    let root = wc3_server::project::find_manifest(&at.join("wc3.bni")).ok_or("the game's folder (1.26a, worldedit.exe in it) isn't given, and there's no project here to say it")?;
    let text = std::fs::read(&root).map(wc3_server::document::decode).map_err(|e| format!("{}: {e}", root.display()))?;
    let (project, _) = wc3_server::project::load(root.parent().unwrap_or(at), &text);
    project.game.iter().rev().find(|g| has(g)).cloned().ok_or_else(|| format!("{}: no [project] game= folder has worldedit.exe: give the game's (1.26a)", root.display()))
}

/// Checks `maps` with the game in `game` (1.26a's folder, worldedit.exe
/// in it): a map (`.w3x`, `.w3m`), the maps of a folder and the folders
/// in it, or of an archive of the game's (`War3.mpq`). `jobs` at a time;
/// `done` told each as it's ready. With `keep`, each map as World Editor
/// saved it goes there; with `shadows`, World Editor bakes the map's
/// shadows before the save (minutes a map), and ours are compared.
pub fn check(game: &Path, maps: &[PathBuf], shadows: bool, jobs: usize, keep: Option<&Path>, done: &(dyn Fn(&Checked) + Sync)) -> Result<Vec<Checked>, String> {
    let we = wc3_server::test_map::find_wc3_we().ok_or("wc3-we isn't found: WC3_WE, the PATH, or wc3-run's folder (build ../wc3-we)")?;
    if let Some(k) = keep {
        std::fs::create_dir_all(k).map_err(|e| format!("{}: {e}", k.display()))?;
    }
    let game = game.canonicalize().map_err(|e| format!("{}: {e}", game.display()))?;
    let taken = Scratch::new()?;
    let mut list = Vec::new();
    for m in maps {
        find(m, &taken.0, &mut list)?;
    }
    if list.is_empty() {
        return Err("no maps there".into());
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.clamp(1, list.len()) {
            // A big script's reading recurses deep.
            let _ = std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || {
                while let Some(map) = list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let begun = std::time::Instant::now();
                    let mut c = std::panic::catch_unwind(|| one(&we, &game, map, shadows, keep)).unwrap_or_else(|_| Err("our tools panicked (above)".into())).unwrap_or_else(|e| Checked { failed: Some(e), ..Default::default() });
                    c.map = map.clone();
                    c.seconds = begun.elapsed().as_secs_f32();
                    done(&c);
                    out.lock().unwrap_or_else(|e| e.into_inner()).push(c);
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap_or_else(|e| e.into_inner());
    out.sort_by(|a, b| a.map.cmp(&b.map));
    Ok(out)
}

/// The maps of `at`; an archive's taken out into `taken`.
fn find(at: &Path, taken: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if at.is_dir() {
        let mut inside: Vec<PathBuf> = std::fs::read_dir(at).map_err(|e| format!("{}: {e}", at.display()))?.flatten().map(|e| e.path()).collect();
        inside.sort();
        for p in inside.iter().filter(|p| p.is_dir() || wc3_server::map::is_map(p)) {
            find(p, taken, out)?;
        }
    } else if at.extension().is_some_and(|e| e.eq_ignore_ascii_case("mpq")) {
        let archive = MpqArchive::open(at).map_err(|e| format!("{}: {e}", at.display()))?;
        for name in wc3_server::map::names_in(&archive).iter().filter(|n| wc3_server::map::is_map_name(Path::new(n))) {
            let to = taken.join(at.file_stem().unwrap_or_default()).join(name.replace('\\', "/"));
            let bytes = archive.read_file(name).map_err(|e| format!("{}: {name}: {e}", at.display()))?;
            std::fs::create_dir_all(to.parent().unwrap_or(taken)).and_then(|_| std::fs::write(&to, bytes)).map_err(|e| format!("{}: {e}", to.display()))?;
            out.push(to);
        }
    } else if at.is_file() {
        out.push(at.to_path_buf());
    } else {
        return Err(format!("{}: no such map or folder", at.display()));
    }
    Ok(())
}

fn one(we: &Path, game: &Path, map: &Path, shadows: bool, keep: Option<&Path>) -> Result<Checked, String> {
    let dir = Scratch::new()?;
    let saved = dir.0.join(format!("we.{}", map.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()));
    let over = editor_files(map, &dir.0)?;
    let mut run = std::process::Command::new(we);
    run.arg("save");
    if shadows {
        run.arg("--shadows");
        if std::env::var_os("WC3WE_TIMEOUT").is_none() {
            run.env("WC3WE_TIMEOUT", "3600");
        }
    }
    if let Some(o) = &over {
        run.arg("--over").arg(o);
    }
    let run = run.args([game, map, &saved]).output().map_err(|e| format!("{}: {e}", we.display()))?;
    if !run.status.success() || !saved.is_file() {
        let said = String::from_utf8_lossy(&run.stderr);
        let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
        return Err(lines[lines.len().saturating_sub(4)..].join("; "));
    }
    if let Some(k) = keep {
        let to = k.join(map.file_name().unwrap_or_default());
        std::fs::copy(&saved, &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    saved_by_we(game, &saved, &dir.0, shadows)
}

/// Where in a check's project the editor's files its map's project
/// patches are ([`editor_files`]).
const EDITOR: &str = "editor";

/// The editor's files the project of `map` patches (a changed editor's
/// `UI\\TriggerData.patch.txt`), whole: in `dir`'s [`EDITOR`] for our
/// build, and an archive of them for World Editor. `None`: it patches
/// none.
fn editor_files(map: &Path, dir: &Path) -> Result<Option<PathBuf>, String> {
    let Some(manifest) = wc3_server::project::find_manifest(map) else { return Ok(None) };
    let text = std::fs::read(&manifest).map(wc3_server::document::decode).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let (project, _) = wc3_server::project::load(manifest.parent().unwrap_or(dir), &text);
    // The map's own project, not another's it lies in.
    if !project.roots.iter().any(|r| r == map) {
        return Ok(None);
    }
    let (game, _) = wc3_server::game::Lookup::of(&project).open();
    let to = dir.join("over.mpq");
    let mut archive = storm_rs::archive::MpqArchiveBuilder::new(&to);
    let mut any = false;
    for name in wc3_server::names::PATCHED {
        if game.find(&wc3_server::game::patch_name(name)).is_none() {
            continue;
        }
        let Some(text) = game.read_patched(name) else { continue };
        let file = dir.join(EDITOR).join(name.replace('\\', "/"));
        std::fs::create_dir_all(file.parent().unwrap_or(dir)).and_then(|_| std::fs::write(&file, &text)).map_err(|e| format!("{}: {e}", file.display()))?;
        archive = archive.add_file(name, text.into_bytes());
        any = true;
    }
    if !any {
        return Ok(None);
    }
    archive.build().map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(Some(to))
}

/// Checks the map `saved` by World Editor; its project is made in `dir`.
fn saved_by_we(game: &Path, saved: &Path, dir: &Path, baked: bool) -> Result<Checked, String> {
    let editor = if dir.join(EDITOR).is_dir() { format!("root={EDITOR}\n") } else { String::new() };
    let manifest = format!("[project]\ngame={}\n[map]\nroot={}\n{editor}[build]\nout=built.w3x\n", bni_rs::string::quote(&game.to_string_lossy()), bni_rs::string::quote(&saved.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(dir.join("wc3.bni"), manifest).map_err(|e| e.to_string())?;
    let archive = MpqArchive::open(saved).map_err(|e| format!("World Editor's map: {e}"))?;
    let read = |n: &str| archive.read_file(n).ok();
    let mut out = Checked::default();

    files(&mut out, saved, &archive);
    match crate::session::Session::open(dir) {
        Ok(mut s) => {
            s.draw();
            if let Some(b) = read("war3map.wpm") {
                let made = s.made_pathing();
                out.say("war3map.wpm made anew", pathing(&made, &b));
            }
            if let Some(b) = read("war3map.mmp") {
                out.say("war3map.mmp made anew", s.minimap_icons().and_then(|made| bytes(&made, &b)));
            }
            if baked && let Some(b) = read("war3map.shd") {
                out.say("war3map.shd made anew", shadows(&s.shadows_made(false).cells, &b));
            }
        }
        Err(e) => out.differ.push(("the map in our World Editor".into(), e)),
    }
    if let Some(theirs) = read("war3map.j") {
        let r = script(dir, &String::from_utf8_lossy(&theirs));
        out.processed = r.as_ref().is_ok_and(|r| r.1);
        out.script = Some(r.map(|r| r.0));
    }
    Ok(out)
}

impl Checked {
    fn say(&mut self, what: &str, r: Result<(), String>) {
        match r {
            Ok(()) => self.files.push(what.into()),
            Err(e) => self.differ.push((what.into(), e)),
        }
    }
}

/// Each file we have a text form of, through it and back.
fn files(out: &mut Checked, saved: &Path, archive: &MpqArchive) {
    let mut ws = wc3_server::workspace::Workspace::default();
    for name in wc3_server::map::names_in(archive) {
        let lower = name.to_ascii_lowercase();
        let known = lower.starts_with("war3map") && !lower.contains('\\') && [".w3i", ".w3e", ".w3r", ".w3c", ".w3s", ".wtg", ".wct", ".doo", ".imp", ".mmp", ".w3u", ".w3t", ".w3a", ".w3b", ".w3d", ".w3h", ".w3q"].iter().any(|e| lower.ends_with(e));
        let raw = [".wpm", ".shd"].iter().any(|e| lower.ends_with(e));
        if !known && !raw {
            continue;
        }
        let Ok(b) = archive.read_file(&name) else { continue };
        let path = wc3_server::map::inner_path(saved, &name);
        let again = if known {
            let at = path.to_string_lossy();
            ws.convert(TO_TEXT, &at, &b).and_then(|t| ws.convert(TO_BYTES, &at, &t))
        } else if lower.ends_with(".wpm") {
            wpm_rs::parse(&b).and_then(|p| p.to_bytes()).map_err(|e| e.to_string())
        } else {
            // Its size is the terrain's.
            let Some(t) = archive.read_file("war3map.w3e").ok().and_then(|b| w3e_rs::parse(&b).ok()) else { continue };
            let (w, h) = shd_rs::size_for_terrain(t.width, t.height);
            shd_rs::parse(&b, w, h).map(|s| s.to_bytes()).map_err(|e| e.to_string())
        };
        out.say(&name, again.and_then(|a| bytes(&a, &as_text_keeps(&name, b))));
    }
}

/// World Editor's file less what its text form leaves out on purpose:
/// the id after each field of object data (nothing reads it), and the
/// odd line breaks of custom text (made `\r\n`).
fn as_text_keeps(name: &str, b: Vec<u8>) -> Vec<u8> {
    let again = if let Some(kind) = w3abdhqtu_rs::Kind::from_path(name) {
        w3abdhqtu_rs::parse(&b, kind).ok().and_then(|mut d| {
            d.clear_ends();
            d.to_bytes().ok()
        })
    } else if name.to_ascii_lowercase().ends_with(".wct") {
        wct_rs::parse(&b).ok().and_then(|mut f| {
            for c in std::iter::once(&mut f.header).chain(&mut f.triggers) {
                if let Some(t) = &mut c.0 {
                    *t = String::from_utf8_lossy(t).replace("\r\n", "\n").replace('\n', "\r\n").into_bytes();
                }
            }
            f.to_bytes().ok()
        })
    } else {
        None
    };
    again.unwrap_or(b)
}

/// The first byte ours and World Editor's part at.
fn bytes(ours: &[u8], theirs: &[u8]) -> Result<(), String> {
    if ours == theirs {
        return Ok(());
    }
    let at = ours.iter().zip(theirs).take_while(|(a, b)| a == b).count();
    let n = ours.iter().zip(theirs).filter(|(a, b)| a != b).count();
    let part = |b: &[u8]| b[at.min(b.len())..(at + 8).min(b.len())].iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ");
    Err(format!("{} bytes of ours, {} of World Editor's, {n} differ, the first at {at:#x}: {} / {}", ours.len(), theirs.len(), part(ours), part(theirs)))
}

fn pathing(ours: &wpm_rs::Pathing, theirs: &[u8]) -> Result<(), String> {
    let theirs = wpm_rs::parse(theirs).map_err(|e| e.to_string())?;
    if (ours.width, ours.height) != (theirs.width, theirs.height) {
        return Err(format!("{}x{}, World Editor's {}x{}", ours.width, ours.height, theirs.width, theirs.height));
    }
    let differ: Vec<usize> = (0..ours.cells.len()).filter(|i| ours.cells[*i] != theirs.cells[*i]).collect();
    let Some(first) = differ.first() else { return Ok(()) };
    let w = ours.width.max(1) as usize;
    Err(format!("{} of {} cells differ, the first at {}, {}: {:#04x} / {:#04x}", differ.len(), ours.cells.len(), first % w, first / w, ours.cells[*first], theirs.cells[*first]))
}

/// A script's triggers, each condition World Editor makes a function of
/// (`if Trig_X_Func001C() then`) put where it's asked, as a build writes
/// it: the editor's Fix's `condition-chain` and `inline-function`.
fn conditions(text: &str) -> String {
    let dialect = jass_rs::Dialect::JassVm;
    let text = jass_rs::fix::fix(text, dialect, |k| k.name == "condition-chain").text;
    let Ok(program) = jass_rs::parse_with(&text, dialect) else { return text };
    let names = jass_rs::inline::inlinable(&program).into_iter().filter(|n| n.starts_with("Trig_")).collect();
    jass_rs::inline::apply(&text, dialect, &names, &Default::default()).0
}

/// The map built, its script against World Editor's (`theirs`).
fn script(dir: &Path, theirs: &str) -> Result<(Compared, bool), String> {
    let some = |e: Vec<String>| format!("{}{}", e[..e.len().min(3)].join("; "), if e.len() > 3 { format!(" (and {} more)", e.len() - 3) } else { String::new() });
    let built = wc3_server::build::build_at(dir, None).map_err(|e| format!("the build: {}", some(e)))?;
    let ours = MpqArchive::open(&built.out).and_then(|a| a.read_file("war3map.j")).map_err(|e| e.to_string())?;
    let ours = String::from_utf8_lossy(&ours).into_owned();
    let said = |e: Vec<wc3_build::ir::Error>| some(e.iter().map(|e| format!("line {}: {}", e.origin.line, e.message)).collect());
    let strict = |text: &str| module_strict(&[Source { name: "war3map.j", text: &conditions(text) }]);
    let ours = strict(&ours).map_err(said).map_err(|e| format!("ours isn't read: {e}"))?;
    // vJASS and the like in the map's code: World Editor leaves it as it
    // is (JassHelper's work), ours is built.
    // World Editor glues its own line to a trigger's last.
    let theirs = &theirs.replace("//! endzinc//=", "//! endzinc\n//=");
    let directive = theirs.lines().any(|l| l.trim_start().starts_with("//!"));
    let (theirs, processed) = match strict(theirs) {
        Ok(m) => (m, directive),
        Err(_) => (module(&[Source { name: "war3map.j", text: theirs }]).map_err(said).map_err(|e| format!("World Editor's isn't read: {e}"))?, true),
    };
    Ok((modules(&ours, &theirs, processed), processed))
}
