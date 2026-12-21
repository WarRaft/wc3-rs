//! Maps as folders: the file system the editor shows under the `wc3map:`
//! scheme. A path is `<archive>/<inner path>`, the archive (a map, or a
//! game `.mpq`) a folder and the files in it files, so the editor can
//! list, open, copy, add, rename and delete them like any others.
//!
//! - **Which files.** The names [`map::names_with`] finds: the archive's
//!   `(listfile)`, the files a map keeps at its top, the game's own file
//!   names, and every name its project's layers know (their archives'
//!   listfiles and their folders' files, as one listfile: a file moved
//!   out of the map into a root folder keeps naming its twin left in it). Folders are what those names have in common (`UI\a.fdf`
//!   makes `UI`); an MPQ has none of its own, so a folder made empty here
//!   lives only until the server stops.
//! - **Case** doesn't matter, as in MPQ itself; a file keeps the spelling
//!   it was found under.
//! - **Writing** goes through `storm-rs`'s in-place writer on a copy of the
//!   archive next to it. The copy replaces the archive only once it reads
//!   back right: every byte of the old files where it was, every file
//!   written readable and equal, every file kept still there. The writer
//!   appends after the files and moves the tables to the end, so an
//!   archive whose tables aren't already after its files (some protectors
//!   put them first) is read-only, as is every `.mpq`: those are the
//!   game's. Then it's compacted (`storm_rs::archive::compact`): what a
//!   file replaced or removed took is given back.
//! - **Times.** A file's time is the archive's when it was first read,
//!   or when this file was last written here; writing one file doesn't
//!   make the others look changed. A change to the archive from outside
//!   makes them all new.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use storm_rs::archive::{AddFileOptions, MpqArchiveWriter};
use storm_rs::MpqArchive;

use crate::map;
use crate::protocol::{fs_flags, FsOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
}

/// Why an operation failed; the editor shows each as its own
/// `FileSystemError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsError {
    NotFound,
    Exists,
    NotADirectory,
    IsADirectory,
    NoPermissions(String),
    Other(String),
}

pub type FsResult<T> = Result<T, FsError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    pub kind: Kind,
    pub size: u64,
    /// Milliseconds since 1970.
    pub mtime: u64,
    pub readonly: bool,
    /// Something to show next to the file: why it doesn't count.
    pub note: String,
}

/// What's known about one archive.
struct Listing {
    /// The archive file's size and time when read, to see changes made
    /// from outside.
    stamp: (u64, SystemTime),
    /// The time every file has unless written here since.
    base: u64,
    /// Files, in the spelling found, and their sizes, by lowercase name.
    names: Vec<String>,
    sizes: HashMap<String, u64>,
    /// Lowercase name → time written here.
    written: HashMap<String, u64>,
    /// Why it can't be written, if it can't.
    readonly: Option<String>,
    /// How many of its files no name opens.
    unnamed: usize,
    /// Those files, under `_unknown\` (`UNKNOWN`): a name made of the
    /// block and what the data looks like, the block, the size. Made
    /// when first asked for (each one read to tell its kind).
    unknown: Option<Vec<(String, u32, u64)>>,
}

/// The folder at the top of a map's tree that shows the files no name
/// opens: `_unknown\File00000123.blp` (its block, its kind by its
/// data). Read-only: without its name a file can't be written back.
pub const UNKNOWN: &str = "_unknown";

/// Is `inner` (lowercase or not) `_unknown` or in it?
fn in_unknown(inner: &str) -> bool {
    let l = lower(inner);
    l == UNKNOWN || under(&l, UNKNOWN)
}

/// The extension a file's data looks like it has.
fn kind_of(data: &[u8]) -> &'static str {
    let starts = |p: &[u8]| data.starts_with(p);
    if starts(b"MDLX") {
        "mdx"
    } else if starts(b"BLP0") || starts(b"BLP1") || starts(b"BLP2") {
        "blp"
    } else if starts(b"DDS ") {
        "dds"
    } else if starts(b"\x89PNG") {
        "png"
    } else if starts(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if starts(b"RIFF") && data.get(8..12) == Some(b"WAVE") {
        "wav"
    } else if starts(b"ID3") || (data.len() > 1 && data[0] == 0xFF && data[1] & 0xE0 == 0xE0) {
        "mp3"
    } else if starts(b"OggS") {
        "ogg"
    } else if starts(b"fLaC") {
        "flac"
    } else if starts(b"MPQ\x1a") {
        "mpq"
    } else if starts(b"W3do") {
        "doo"
    } else if starts(b"W3E!") {
        "w3e"
    } else if starts(b"MP3W") {
        "wpm"
    } else if data.len() >= 18 && data[1] <= 1 && matches!(data[2], 2 | 3 | 10 | 11) && matches!(data[16], 8 | 16 | 24 | 32) {
        "tga"
    } else if let Ok(text) = std::str::from_utf8(&data[..data.len().min(4096)]) {
        let t = text.trim_start();
        if t.contains("endfunction") || t.starts_with("globals") || t.starts_with("function ") || t.starts_with("library ") || t.starts_with("//!") {
            "j"
        } else if t.starts_with("ID;") {
            "slk"
        } else if t.contains("Frame \"") || t.contains("IncludeFile") {
            "fdf"
        } else if t.starts_with("Version ") && t.contains("Model ") {
            "mdl"
        } else {
            "txt"
        }
    } else {
        "bin"
    }
}

/// One change to an archive.
enum Change {
    Put(String, Vec<u8>),
    Remove(String),
}

#[derive(Default)]
pub struct MapFs {
    listings: HashMap<PathBuf, Listing>,
    projects: crate::project::Projects,
    /// The names a project's layers know, by its layers.
    layer_names: HashMap<crate::game::Lookup, std::sync::Arc<Vec<String>>>,
    /// Folders made here that hold no file yet: archive → lowercase
    /// inner path → spelling.
    empty_dirs: HashMap<PathBuf, HashMap<String, String>>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn stamp(archive: &Path) -> FsResult<(u64, SystemTime)> {
    let meta = std::fs::metadata(archive).map_err(|_| FsError::NotFound)?;
    Ok((meta.len(), meta.modified().unwrap_or(UNIX_EPOCH)))
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// `inner`'s parent, `""` at the top.
fn parent(inner: &str) -> &str {
    inner.rfind('\\').map_or("", |i| &inner[..i])
}

/// Is `name` inside the folder `dir` (lowercase both), at any depth?
fn under(name: &str, dir: &str) -> bool {
    dir.is_empty() || (name.len() > dir.len() && name.starts_with(dir) && name.as_bytes()[dir.len()] == b'\\')
}

/// The archive `path` is in and the path inside it (`\`-separated, `""`
/// for the archive itself).
pub fn locate(path: &Path) -> Option<(PathBuf, String)> {
    if map::is_archive(path) {
        return Some((path.to_path_buf(), String::new()));
    }
    let (archive, name) = map::split(path)?;
    Some((archive.to_path_buf(), name))
}

/// Why the archive can't be written, if it can't.
fn readonly_reason(archive: &Path, mpq: &MpqArchive) -> Option<String> {
    let is_mpq = archive.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("mpq"));
    if is_mpq {
        return Some("the game's archives are read-only".into());
    }
    if mpq.het_table.is_some() || mpq.bet_table.is_some() || !mpq.hi_block_table.is_empty() {
        return Some("this archive's format can't be written".into());
    }
    let end = data_end(mpq);
    if (mpq.header.hash_table_pos as u64) < end || (mpq.header.block_table_pos as u64) < end {
        return Some("this map's tables come before its files (a protected map?), so it can't be written".into());
    }
    None
}

/// Why the archive at `archive` can't be written, if it can't (or can't
/// be read).
pub fn readonly(archive: &Path) -> Option<String> {
    match MpqArchive::open(archive) {
        Ok(mpq) => readonly_reason(archive, &mpq),
        Err(e) => Some(format!("it can't be read: {e}")),
    }
}

/// How many of the files the archive's hash table leads to none of
/// `names` (nor `(listfile)`, `(attributes)`, `(signature)`) opens.
fn unnamed(mpq: &MpqArchive, names: &[String]) -> usize {
    let named: HashSet<u32> = names.iter().map(|n| n.as_str()).chain(map::SPECIAL).filter_map(|n| mpq.block_of(n)).collect();
    mpq.pointed_blocks().into_iter().filter(|b| !named.contains(b)).count()
}

/// Where the archive's file data ends, relative to the MPQ start.
fn data_end(mpq: &MpqArchive) -> u64 {
    mpq.block_table
        .iter()
        .filter(|b| b.flags & storm_rs::constants::MPQ_FILE_EXISTS != 0)
        .map(|b| b.file_pos as u64 + b.compressed_size as u64)
        .max()
        .unwrap_or(0)
}

impl MapFs {
    /// Every name the layers of `archive`'s project know (none outside a
    /// project), read once per set of layers.
    fn layer_names(&mut self, archive: &Path) -> std::sync::Arc<Vec<String>> {
        let Some(project) = self.projects.for_file(archive) else { return Default::default() };
        let lookup = crate::game::Lookup::of(&project);
        if lookup.is_empty() {
            return Default::default();
        }
        self.layer_names.entry(lookup.clone()).or_insert_with(|| std::sync::Arc::new(lookup.open().0.names())).clone()
    }

    /// The archive's listing, read again if the archive changed.
    fn listing(&mut self, archive: &Path) -> FsResult<&mut Listing> {
        let now = stamp(archive)?;
        let fresh = self.listings.get(archive).is_some_and(|l| l.stamp == now);
        if !fresh {
            let mpq = MpqArchive::open(archive).map_err(|e| FsError::Other(format!("can't read {}: {e}", archive.display())))?;
            let known = self.layer_names(archive);
            let names = map::names_with(&mpq, &known);
            let sizes = names
                .iter()
                .map(|n| (lower(n), mpq.get_file_size(n).unwrap_or(0) as u64))
                .collect();
            let readonly = readonly_reason(archive, &mpq);
            let unnamed = unnamed(&mpq, &names);
            self.listings.insert(
                archive.to_path_buf(),
                Listing { stamp: now, base: ms(now.1), names, sizes, written: HashMap::new(), readonly, unnamed, unknown: None },
            );
        }
        Ok(self.listings.get_mut(archive).expect("just inserted"))
    }

    /// The files no name opens, as `_unknown` shows them (see `UNKNOWN`).
    fn unknown(&mut self, archive: &Path) -> FsResult<Vec<(String, u32, u64)>> {
        if let Some(u) = &self.listing(archive)?.unknown {
            return Ok(u.clone());
        }
        let names = self.listing(archive)?.names.clone();
        let mpq = MpqArchive::open(archive).map_err(|e| FsError::Other(format!("can't read {}: {e}", archive.display())))?;
        let named: HashSet<u32> = names.iter().map(|n| n.as_str()).chain(map::SPECIAL).filter_map(|n| mpq.block_of(n)).collect();
        let list: Vec<(String, u32, u64)> = mpq
            .pointed_blocks()
            .into_iter()
            .filter(|b| !named.contains(b))
            .map(|b| {
                let data = mpq.read_block(b, None).unwrap_or_default();
                let size = mpq.block_table.get(b as usize).map_or(0, |e| e.file_size as u64);
                (format!("File{b:08}.{}", if data.is_empty() { "bin" } else { kind_of(&data) }), b, size)
            })
            .collect();
        self.listing(archive)?.unknown = Some(list.clone());
        Ok(list)
    }

    /// `_unknown\<name>`'s block and size, if `inner` is one.
    fn unknown_file(&mut self, archive: &Path, inner: &str) -> FsResult<Option<(u32, u64)>> {
        let l = lower(inner);
        let Some(rest) = l.strip_prefix(&format!("{UNKNOWN}\\")) else { return Ok(None) };
        Ok(self.unknown(archive)?.into_iter().find(|(n, _, _)| lower(n) == rest).map(|(_, b, s)| (b, s)))
    }

    /// The spelling of the file `inner` (any case), if it's a file.
    fn file(&mut self, archive: &Path, inner: &str) -> FsResult<Option<String>> {
        let key = lower(inner);
        Ok(self.listing(archive)?.names.iter().find(|n| lower(n) == key).cloned())
    }

    /// Is `inner` a folder: the archive itself, a folder some file is in,
    /// or one made here?
    fn is_dir(&mut self, archive: &Path, inner: &str) -> FsResult<bool> {
        let key = lower(inner);
        if key.is_empty() {
            return Ok(true);
        }
        if self.listing(archive)?.names.iter().any(|n| under(&lower(n), &key)) {
            return Ok(true);
        }
        Ok(self
            .empty_dirs
            .get(archive)
            .is_some_and(|dirs| dirs.keys().any(|d| *d == key || under(d, &key))))
    }

    pub fn stat(&mut self, path: &Path) -> FsResult<Stat> {
        let (archive, inner) = locate(path).ok_or(FsError::NotFound)?;
        if in_unknown(&inner) && self.listing(&archive)?.unnamed > 0 {
            let base = self.listing(&archive)?.base;
            const NOTE: &str = "a file no name opens: read-only (Restore (listfile) may find its name)";
            if lower(&inner) == UNKNOWN {
                return Ok(Stat { kind: Kind::Dir, size: 0, mtime: base, readonly: true, note: NOTE.into() });
            }
            if let Some((_, size)) = self.unknown_file(&archive, &inner)? {
                return Ok(Stat { kind: Kind::File, size, mtime: base, readonly: true, note: NOTE.into() });
            }
            return Err(FsError::NotFound);
        }
        if let Some(name) = self.file(&archive, &inner)? {
            let listing = self.listing(&archive)?;
            let key = lower(&name);
            let note = if map::is_unused_script(&listing.names, &name) {
                "unused: the game runs Scripts\\war3map.j".to_string()
            } else {
                String::new()
            };
            return Ok(Stat {
                kind: Kind::File,
                size: listing.sizes.get(&key).copied().unwrap_or(0),
                mtime: listing.written.get(&key).copied().unwrap_or(listing.base),
                readonly: listing.readonly.is_some(),
                note,
            });
        }
        if self.is_dir(&archive, &inner)? {
            let listing = self.listing(&archive)?;
            return Ok(Stat {
                kind: Kind::Dir,
                size: 0,
                mtime: listing.base,
                readonly: listing.readonly.is_some(),
                note: listing.readonly.clone().unwrap_or_default(),
            });
        }
        Err(FsError::NotFound)
    }

    /// What's directly in the folder `path`: names and kinds, folders
    /// first, then by name.
    pub fn read_dir(&mut self, path: &Path) -> FsResult<Vec<(String, Kind)>> {
        let (archive, inner) = locate(path).ok_or(FsError::NotFound)?;
        if lower(&inner) == UNKNOWN && self.listing(&archive)?.unnamed > 0 {
            return Ok(self.unknown(&archive)?.into_iter().map(|(n, _, _)| (n, Kind::File)).collect());
        }
        if !self.is_dir(&archive, &inner)? {
            return Err(if self.file(&archive, &inner)?.is_some() { FsError::NotADirectory } else { FsError::NotFound });
        }
        let dir = lower(&inner);
        let prefix_len = if dir.is_empty() { 0 } else { dir.len() + 1 };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut add = |rest: &str, is_file: bool, out: &mut Vec<(String, Kind)>| {
            let (name, kind) = match rest.find('\\') {
                Some(i) => (&rest[..i], Kind::Dir),
                None if is_file => (rest, Kind::File),
                None => (rest, Kind::Dir),
            };
            if !name.is_empty() && seen.insert(lower(name)) {
                out.push((name.to_string(), kind));
            }
        };
        let names = self.listing(&archive)?.names.clone();
        for n in &names {
            if under(&lower(n), &dir) {
                add(&n[prefix_len..], true, &mut out);
            }
        }
        if let Some(dirs) = self.empty_dirs.get(&archive) {
            for (key, spelling) in dirs {
                if under(key, &dir) {
                    add(&spelling[prefix_len..], false, &mut out);
                }
            }
        }
        // The files no name opens, at the top.
        if dir.is_empty() && self.listing(&archive)?.unnamed > 0 && seen.insert(UNKNOWN.into()) {
            out.push((UNKNOWN.to_string(), Kind::Dir));
        }
        out.sort_by(|a, b| (a.1 == Kind::File).cmp(&(b.1 == Kind::File)).then_with(|| (a.0 != UNKNOWN).cmp(&(b.0 != UNKNOWN))).then_with(|| lower(&a.0).cmp(&lower(&b.0))));
        Ok(out)
    }

    /// What the map at `path` is (see `FsOp::Info`), as JSON: its
    /// `HM3W` header (`header`: what the lobby shows, `null` without
    /// one), how many files it has named and not (`files`, `unnamed`),
    /// why it can't be written (`readonly`).
    pub fn info(&mut self, path: &Path) -> FsResult<Vec<u8>> {
        let (archive, _) = locate(path).ok_or(FsError::NotFound)?;
        let mpq = MpqArchive::open(&archive).map_err(|e| FsError::Other(format!("can't read {}: {e}", archive.display())))?;
        let header = mpq.map_header().map(|h| serde_json::json!({"name": h.name, "flags": h.flags, "flagNames": w3i_rs::flag_names(h.flags), "players": h.players}));
        let listing = self.listing(&archive)?;
        Ok(serde_json::json!({
            "header": header,
            "files": listing.names.len(),
            "unnamed": listing.unnamed,
            "readonly": listing.readonly,
        })
        .to_string()
        .into_bytes())
    }

    /// The names of the map's files found again (`storm_rs::archive::names`)
    /// that it doesn't list yet, as JSON (`found`, sorted; `unnamed`: the
    /// files still without one); with `deep`, its every string tried with
    /// every extension too (`storm_rs::archive::names::deep`: slower);
    /// with `write`, the names found added to the project's `(listfile)`
    /// root (`project::listfile_root`: made right under the map; the
    /// layers merge every `(listfile)`), the map itself never changed.
    pub fn restore_names(&mut self, path: &Path, write: bool, deep: bool) -> FsResult<Vec<u8>> {
        let (archive, _) = locate(path).ok_or(FsError::NotFound)?;
        let mpq = MpqArchive::open(&archive).map_err(|e| FsError::Other(format!("can't read {}: {e}", archive.display())))?;
        let mut dictionary = map::dictionary();
        dictionary.extend(self.layer_names(&archive).iter().cloned());
        let mut recovered = storm_rs::archive::names::recover(&mpq, &dictionary);
        if deep {
            let more = storm_rs::archive::names::deep(&mpq, &recovered.names);
            recovered.unnamed.retain(|b| !more.values().any(|m| m == b));
            recovered.names.extend(more);
        }
        drop(mpq);
        let listing = self.listing(&archive)?;
        let known: HashSet<String> = listing.names.iter().map(|n| lower(n)).collect();
        let found: Vec<String> = recovered
            .names
            .keys()
            .filter(|n| !known.contains(&lower(n)) && !map::is_special(n))
            .cloned()
            .collect();
        let mut written = false;
        // Into the project's listfile root (made, `root=listfile` under the
        // map), merged with what it has: the map itself stays as it is.
        let mut listfile = None;
        if write && !found.is_empty() {
            let project = self.projects.for_file(&archive).ok_or_else(|| FsError::Other("the map is in no project: the names found go into the project's (listfile), a root under the map; make a project first".into()))?;
            let file = crate::project::listfile_root(&project, &archive).map_err(FsError::Other)?;
            let mut all: Vec<String> = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
            all.extend(found.iter().cloned());
            let mut seen = HashSet::new();
            all.retain(|n| seen.insert(lower(n)));
            all.sort_by_key(|n| lower(n));
            std::fs::write(&file, all.join("\r\n") + "\r\n").map_err(|e| FsError::Other(format!("{}: {e}", file.display())))?;
            self.listings.remove(&archive);
            self.layer_names.clear();
            self.projects = Default::default();
            listfile = Some(file);
            written = true;
        }
        Ok(serde_json::json!({
            "found": found,
            "unnamed": recovered.unnamed.len(),
            "written": written,
            "listfile": listfile,
        })
        .to_string()
        .into_bytes())
    }

    /// The map's named files (its listing, see the module docs) written
    /// into `folder` at their paths (`Units\a.txt` as `Units/a.txt`), as
    /// JSON: how many (`written`) and their names (`taken`), how many of its files have no name and
    /// stay only in it (`unnamed`). Taken out: while some have no name the
    /// written ones leave the map; with none, the map is left as it is, for
    /// its caller to remove (it has nothing the folder hasn't). A folder that isn't empty only with
    /// `overwrite` (its files of the same names replaced, the rest kept).
    pub fn extract(&mut self, path: &Path, folder: &Path, overwrite: bool) -> FsResult<Vec<u8>> {
        self.extract_skipping(path, folder, overwrite, &[])
    }

    /// The map's named files `folder` has already (a file at its path), as
    /// JSON: `conflicts` (sorted), how many named (`files`) and not
    /// (`unnamed`). Nothing written.
    pub fn conflicts(&mut self, path: &Path, folder: &Path) -> FsResult<Vec<u8>> {
        let (archive, _) = locate(path).ok_or(FsError::NotFound)?;
        let listing = self.listing(&archive)?;
        let conflicts: Vec<&String> = listing.names.iter().filter(|n| storm_rs::archive::extract_path(folder, n).is_some_and(|to| to.exists())).collect();
        Ok(serde_json::json!({"conflicts": conflicts, "files": listing.names.len(), "unnamed": listing.unnamed}).to_string().into_bytes())
    }

    /// [`extract`](Self::extract), the files named in `skip` (any case)
    /// not written over the folder's: the folder's kept, still taken out
    /// of the map (the folder's copy is over it; the map's is in its
    /// backup), counted as `skipped`.
    pub fn extract_skipping(&mut self, path: &Path, folder: &Path, overwrite: bool, skip: &[String]) -> FsResult<Vec<u8>> {
        let skip: HashSet<String> = skip.iter().map(|n| lower(&n.replace('/', "\\"))).collect();
        let mut skipped = 0;
        let (archive, _) = locate(path).ok_or(FsError::NotFound)?;
        let busy = std::fs::read_dir(folder).map(|mut d| d.next().is_some()).unwrap_or(false);
        if busy && !overwrite {
            return Err(FsError::Exists);
        }
        let listing = self.listing(&archive)?;
        let names = listing.names.clone();
        let unnamed = listing.unnamed;
        let mpq = MpqArchive::open(&archive).map_err(|e| FsError::Other(format!("can't read {}: {e}", archive.display())))?;
        let mut taken = Vec::new();
        for name in &names {
            // A name that would leave the folder isn't written.
            let Some(to) = storm_rs::archive::extract_path(folder, name) else { continue };
            if skip.contains(&lower(name)) {
                skipped += 1;
                taken.push(name.clone());
                continue;
            }
            let bytes = mpq.read_file(name).map_err(|e| FsError::Other(format!("can't read {name}: {e}")))?;
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| FsError::Other(format!("{}: {e}", parent.display())))?;
            }
            std::fs::write(&to, bytes).map_err(|e| FsError::Other(format!("{}: {e}", to.display())))?;
            taken.push(name.clone());
        }
        drop(mpq);
        let written = taken.len() - skipped;
        // Taken out: what the folder has now leaves the map (one safe
        // write, see the module docs), the files without a name staying.
        // With none left the map is empty: its caller removes it.
        if unnamed > 0 && !taken.is_empty() {
            self.apply(&archive, taken.iter().cloned().map(Change::Remove).collect())?;
        }
        Ok(serde_json::json!({"written": written, "skipped": skipped, "unnamed": unnamed, "taken": taken}).to_string().into_bytes())
    }

    pub fn read(&mut self, path: &Path) -> FsResult<Vec<u8>> {
        let (archive, inner) = locate(path).ok_or(FsError::NotFound)?;
        if in_unknown(&inner) && self.listing(&archive)?.unnamed > 0 {
            let Some((block, _)) = self.unknown_file(&archive, &inner)? else {
                return Err(if lower(&inner) == UNKNOWN { FsError::IsADirectory } else { FsError::NotFound });
            };
            let mpq = MpqArchive::open(&archive).map_err(|e| FsError::Other(e.to_string()))?;
            return mpq.read_block(block, None).map_err(|e| FsError::Other(format!("can't read {inner}: {e}")));
        }
        let Some(name) = self.file(&archive, &inner)? else {
            return Err(if self.is_dir(&archive, &inner)? { FsError::IsADirectory } else { FsError::NotFound });
        };
        let mpq = MpqArchive::open(&archive).map_err(|e| FsError::Other(e.to_string()))?;
        mpq.read_file(&name).map_err(|e| FsError::Other(format!("can't read {name}: {e}")))
    }

    /// Fails unless every folder above `inner` is a folder (or missing).
    fn check_parents(&mut self, archive: &Path, inner: &str) -> FsResult<()> {
        let mut p = parent(inner);
        while !p.is_empty() {
            if self.file(archive, p)?.is_some() {
                return Err(FsError::NotADirectory);
            }
            p = parent(p);
        }
        Ok(())
    }

    pub fn write(&mut self, path: &Path, data: Vec<u8>, create: bool, overwrite: bool) -> FsResult<()> {
        let (archive, inner) = locate(path).ok_or(FsError::NotFound)?;
        if in_unknown(&inner) {
            return Err(FsError::NoPermissions("_unknown holds the files no name opens: read-only (without its name a file can't be written back)".into()));
        }
        if inner.is_empty() {
            return Err(FsError::IsADirectory);
        }
        let existing = self.file(&archive, &inner)?;
        if existing.is_none() && self.is_dir(&archive, &inner)? {
            return Err(FsError::IsADirectory);
        }
        match existing {
            Some(_) if !overwrite => return Err(FsError::Exists),
            None if !create => return Err(FsError::NotFound),
            _ => {}
        }
        self.check_parents(&archive, &inner)?;
        let name = existing.unwrap_or(inner);
        self.apply(&archive, vec![Change::Put(name, data)])
    }

    pub fn create_dir(&mut self, path: &Path) -> FsResult<()> {
        let (archive, inner) = locate(path).ok_or(FsError::NotFound)?;
        if in_unknown(&inner) {
            return Err(FsError::NoPermissions("_unknown holds the files no name opens: read-only (without its name a file can't be written back)".into()));
        }
        if self.file(&archive, &inner)?.is_some() || self.is_dir(&archive, &inner)? {
            return Err(FsError::Exists);
        }
        self.check_parents(&archive, &inner)?;
        if let Some(reason) = &self.listing(&archive)?.readonly {
            return Err(FsError::NoPermissions(reason.clone()));
        }
        self.empty_dirs.entry(archive).or_default().insert(lower(&inner), inner);
        Ok(())
    }

    pub fn delete(&mut self, path: &Path, recursive: bool) -> FsResult<()> {
        let (archive, inner) = locate(path).ok_or(FsError::NotFound)?;
        if in_unknown(&inner) {
            return Err(FsError::NoPermissions("_unknown holds the files no name opens: read-only (without its name a file can't be written back)".into()));
        }
        if inner.is_empty() {
            return Err(FsError::NoPermissions("delete the map file itself to remove the map".into()));
        }
        if let Some(name) = self.file(&archive, &inner)? {
            return self.apply(&archive, vec![Change::Remove(name)]);
        }
        if !self.is_dir(&archive, &inner)? {
            return Err(FsError::NotFound);
        }
        let key = lower(&inner);
        let files: Vec<String> = self.listing(&archive)?.names.iter().filter(|n| under(&lower(n), &key)).cloned().collect();
        if !files.is_empty() && !recursive {
            return Err(FsError::Other(format!("{inner} isn't empty")));
        }
        if !files.is_empty() {
            self.apply(&archive, files.into_iter().map(Change::Remove).collect())?;
        }
        if let Some(dirs) = self.empty_dirs.get_mut(&archive) {
            dirs.retain(|d, _| *d != key && !under(d, &key));
        }
        Ok(())
    }

    pub fn rename(&mut self, from: &Path, to: &Path, overwrite: bool) -> FsResult<()> {
        let (src, src_inner) = locate(from).ok_or(FsError::NotFound)?;
        let (dst, dst_inner) = locate(to).ok_or(FsError::NotFound)?;
        if in_unknown(&src_inner) || in_unknown(&dst_inner) {
            return Err(FsError::NoPermissions("_unknown holds the files no name opens: read-only (without its name a file can't be written back)".into()));
        }
        if src_inner.is_empty() || dst_inner.is_empty() {
            return Err(FsError::NoPermissions("a map is renamed as a file on disk".into()));
        }
        let same = src == dst;
        // Each file to move: (old name, new name).
        let moves: Vec<(String, String)> = if let Some(name) = self.file(&src, &src_inner)? {
            vec![(name, dst_inner.clone())]
        } else if self.is_dir(&src, &src_inner)? {
            let key = lower(&src_inner);
            if same && under(&lower(&dst_inner), &key) {
                return Err(FsError::Other("can't move a folder into itself".into()));
            }
            let names = self.listing(&src)?.names.clone();
            names
                .into_iter()
                .filter(|n| under(&lower(n), &key))
                .map(|n| {
                    let rest = n[src_inner.len()..].to_string();
                    (n, format!("{dst_inner}{rest}"))
                })
                .collect()
        } else {
            return Err(FsError::NotFound);
        };
        // Only a different spelling of the same name: nothing is in the way.
        let case_only = same && lower(&src_inner) == lower(&dst_inner);
        if !case_only {
            if self.file(&dst, &dst_inner)?.is_some() {
                if !overwrite {
                    return Err(FsError::Exists);
                }
                if moves.len() > 1 || self.is_dir(&src, &src_inner)? {
                    return Err(FsError::NotADirectory);
                }
            } else if self.is_dir(&dst, &dst_inner)? {
                if !overwrite {
                    return Err(FsError::Exists);
                }
                return Err(FsError::IsADirectory);
            }
            self.check_parents(&dst, &dst_inner)?;
        }

        let mpq = MpqArchive::open(&src).map_err(|e| FsError::Other(e.to_string()))?;
        let mut puts = Vec::new();
        let mut removes = Vec::new();
        for (old, new) in &moves {
            let data = mpq.read_file(old).map_err(|e| FsError::Other(format!("can't read {old}: {e}")))?;
            removes.push(Change::Remove(old.clone()));
            puts.push(Change::Put(new.clone(), data));
        }
        drop(mpq);
        if same {
            // Removing first lets a new spelling of the same name in.
            removes.extend(puts);
            self.apply(&src, removes)?;
        } else {
            self.apply(&dst, puts)?;
            self.apply(&src, removes)?;
        }
        // An empty folder moved along.
        if let Some(dirs) = self.empty_dirs.get_mut(&src) {
            let key = lower(&src_inner);
            let moved: Vec<(String, String)> = dirs
                .iter()
                .filter(|(d, _)| **d == key || under(d, &key))
                .map(|(d, s)| (d.clone(), format!("{dst_inner}{}", &s[src_inner.len()..])))
                .collect();
            for (d, _) in &moved {
                dirs.remove(d);
            }
            let target = self.empty_dirs.entry(dst).or_default();
            for (_, s) in moved {
                target.insert(lower(&s), s);
            }
        }
        Ok(())
    }

    /// Makes the changes to `archive`, safely (see the module docs).
    fn apply(&mut self, archive: &Path, changes: Vec<Change>) -> FsResult<()> {
        let listing = self.listing(archive)?;
        if let Some(reason) = &listing.readonly {
            return Err(FsError::NoPermissions(reason.clone()));
        }
        let kept: Vec<String> = listing
            .names
            .iter()
            .filter(|n| {
                !changes.iter().any(|c| match c {
                    Change::Put(name, _) | Change::Remove(name) => name.eq_ignore_ascii_case(n),
                })
            })
            .cloned()
            .collect();
        let file_name = archive.file_name().and_then(|n| n.to_str()).unwrap_or("map");
        let temp = archive.with_file_name(format!(".{file_name}.wc3-saving"));
        let result = write_copy(archive, &temp, &changes, &kept).and_then(|()| {
            std::fs::rename(&temp, archive).map_err(|e| FsError::Other(format!("can't replace {}: {e}", archive.display())))
        });
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result?;

        // The archive is read again next time; what was written here keeps
        // its own time, the rest the time they had.
        let old = self.listings.remove(archive).expect("listed above");
        let listing = self.listing(archive)?;
        listing.base = old.base;
        listing.written = old.written;
        let now = now_ms();
        for change in &changes {
            match change {
                Change::Put(name, _) => listing.written.insert(lower(name), now),
                Change::Remove(name) => listing.written.remove(&lower(name)),
            };
        }
        // A folder that now holds a file isn't an empty one any more.
        if let Some(dirs) = self.empty_dirs.get_mut(archive) {
            for change in &changes {
                if let Change::Put(name, _) = change {
                    let name = lower(name);
                    dirs.retain(|d, _| !under(&name, d));
                }
            }
        }
        Ok(())
    }
}

/// Copies `archive` to `temp`, makes the changes there and checks the
/// result (see the module docs).
fn write_copy(archive: &Path, temp: &Path, changes: &[Change], kept: &[String]) -> FsResult<()> {
    let fail = |what: &str, e: &dyn std::fmt::Display| FsError::Other(format!("{what}: {e}"));
    let before = MpqArchive::open(archive).map_err(|e| fail("can't read the map", &e))?;
    let start = before.mpq_offset + before.header.header_size as u64;
    let end = before.mpq_offset + data_end(&before);
    drop(before);
    std::fs::copy(archive, temp).map_err(|e| fail("can't copy the map", &e))?;

    let mut writer = MpqArchiveWriter::open(temp).map_err(|e| fail("can't open the map for writing", &e))?;
    for change in changes {
        match change {
            Change::Put(name, data) => writer.add_file(name, data, &AddFileOptions::default()),
            Change::Remove(name) => writer.remove_file(name),
        }
        .map_err(|e| fail("can't change the map", &e))?;
    }
    writer.finish().map_err(|e| fail("can't finish writing the map", &e))?;

    // The old files' bytes are where they were...
    let old = std::fs::read(archive).map_err(|e| fail("can't check the map", &e))?;
    let new = std::fs::read(temp).map_err(|e| fail("can't check the map", &e))?;
    let range = start as usize..end as usize;
    if new.len() < range.end || old.get(range.clone()) != new.get(range) {
        return Err(FsError::Other("writing would have damaged the map's files; nothing was changed".into()));
    }
    // ...and moved together, what's replaced or removed leaving no room (a
    // map without its textures stayed as big). One that can't be compacted
    // (a file of an unknown key) stays as it was written.
    let written = MpqArchive::open(temp).map_err(|e| fail("the written map doesn't open", &e))?;
    let blocks = written.block_table.clone();
    drop(written);
    if storm_rs::archive::compact::compact_archive(temp).is_ok() {
        same_files(&new, &blocks, temp)?;
    }
    // ...the new ones read back, the removed ones are gone, the rest are there.
    let after = MpqArchive::open(temp).map_err(|e| fail("the written map doesn't open", &e))?;
    let mut put: HashMap<String, &[u8]> = HashMap::new();
    let mut removed = HashSet::new();
    for change in changes {
        match change {
            Change::Put(name, data) => {
                removed.remove(&lower(name));
                put.insert(lower(name), data);
            }
            Change::Remove(name) => {
                put.remove(&lower(name));
                removed.insert(lower(name));
            }
        }
    }
    for change in changes {
        if let Change::Put(name, _) = change
            && let Some(data) = put.get(&lower(name))
            && after.read_file(name).ok().as_deref() != Some(*data)
        {
            return Err(FsError::Other(format!("{name} didn't read back as written; nothing was changed")));
        }
    }
    if let Some(name) = removed.iter().find(|n| after.has_file(n)) {
        return Err(FsError::Other(format!("{name} is still there after removing it; nothing was changed")));
    }
    if let Some(name) = kept.iter().find(|n| !after.has_file(n)) {
        return Err(FsError::Other(format!("{name} went missing; nothing was changed")));
    }
    Ok(())
}

/// Whether the archive compacted at `temp` has every file of `before` (its
/// bytes, its files' places `blocks`) as it was stored; those encrypted with a key of their place
/// (stored anew) aside.
fn same_files(before: &[u8], blocks: &[storm_rs::MpqBlock], temp: &Path) -> FsResult<()> {
    let bad = || FsError::Other("compacting would have damaged the map's files; nothing was changed".into());
    let bytes = std::fs::read(temp).map_err(|_| bad())?;
    let after = MpqArchive::open(temp).map_err(|_| bad())?;
    let at = after.mpq_offset as usize;
    for hash in after.hash_table.iter().filter(|h| (h.block_index as usize) < after.block_table.len()) {
        let i = hash.block_index as usize;
        let (new, was) = (&after.block_table[i], blocks.get(i).ok_or_else(bad)?);
        let data = |b: &[u8], pos: u32| b.get(at + pos as usize..).and_then(|b| b.get(..new.compressed_size as usize)).map(<[u8]>::to_vec);
        if (new.compressed_size, new.file_size, new.flags) != (was.compressed_size, was.file_size, was.flags)
            || (new.flags & storm_rs::MPQ_FILE_KEY_V2 == 0 && data(&bytes, new.file_pos) != data(before, was.file_pos))
        {
            return Err(bad());
        }
    }
    Ok(())
}

/// The outcome of one `Fs` message.
#[derive(Default)]
pub struct Answer {
    pub error: Option<FsError>,
    pub stat: Option<Stat>,
    pub entries: Vec<(String, Kind)>,
    pub data: Vec<u8>,
    /// Did an archive change?
    pub changed: bool,
}

/// Runs one `Fs` message (see `protocol::ClientMsg::Fs`).
pub fn answer(fs: &mut MapFs, op: Option<FsOp>, path: &Path, to: &Path, flags: u8, data: Vec<u8>) -> Answer {
    let flag = |f: u8| flags & f != 0;
    let mut out = Answer::default();
    let done: FsResult<()> = match op {
        None => Err(FsError::Other("unknown operation".into())),
        Some(FsOp::Stat) => fs.stat(path).map(|s| out.stat = Some(s)),
        Some(FsOp::ReadDir) => fs.read_dir(path).map(|e| out.entries = e),
        Some(FsOp::Read) => fs.read(path).map(|d| out.data = d),
        Some(FsOp::Write) => fs.write(path, data, flag(fs_flags::CREATE), flag(fs_flags::OVERWRITE)),
        Some(FsOp::Delete) => fs.delete(path, flag(fs_flags::RECURSIVE)),
        Some(FsOp::Rename) => fs.rename(path, to, flag(fs_flags::OVERWRITE)),
        Some(FsOp::CreateDir) => fs.create_dir(path),
        Some(FsOp::Info) => fs.info(path).map(|d| out.data = d),
        Some(FsOp::Extract) => {
            let skip: Vec<String> = String::from_utf8_lossy(&data).lines().map(str::to_string).filter(|l| !l.is_empty()).collect();
            if flag(fs_flags::DRY) { fs.conflicts(path, to) } else { fs.extract_skipping(path, to, flag(fs_flags::OVERWRITE), &skip) }.map(|d| out.data = d)
        }
        Some(FsOp::RestoreNames) => fs.restore_names(path, flag(fs_flags::CREATE), flag(fs_flags::DEEP)).map(|d| out.data = d),
    };
    out.changed = done.is_ok() && (matches!(op, Some(FsOp::Write | FsOp::Delete | FsOp::Rename)) || (op == Some(FsOp::RestoreNames) && flag(fs_flags::CREATE)));
    out.error = done.err();
    out
}

#[cfg(test)]
#[path = "mapfs.test.rs"]
mod tests;
