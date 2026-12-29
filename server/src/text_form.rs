//! A map's binary kept on disk as its text, for version control (docs/
//! map-files.md, "Text forms on disk"): `war3map.w3u.bni` is
//! `war3map.w3u`. The one home of it: the name, the text read as the
//! game's file ([`crate::game::Game`]'s layers, so the build, the editor
//! and the checks have it by the binary's name), written with only the
//! lines that change ([`updated`]), converted ([`convert`], a file or a
//! folder, by the person's command alone). Object data so far.
//!
//! What a text gives back is the same file but the `end` id of each
//! field, which the game doesn't read (`ObjectData::clear_ends`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use w3abdhqtu_rs::{Kind, Metadata};

use crate::objects::{TO_BYTES, TO_TEXT};

const SUFFIX: &str = ".bni";

/// Has the binary `name` (a file's name or path) a text form on disk?
pub fn has_form(name: &str) -> bool {
    Kind::from_path(name).is_some()
}

/// The binary the text form `name` is of (`war3map.w3u.bni`:
/// `war3map.w3u`); `None` when it's no text form.
pub fn binary_of(name: &str) -> Option<&str> {
    let at = name.len().checked_sub(SUFFIX.len())?;
    let (binary, end) = (name.get(..at)?, name.get(at..)?);
    (end.eq_ignore_ascii_case(SUFFIX) && has_form(binary)).then_some(binary)
}

/// The text form on disk to read and write for `path`: itself, or the
/// one there in place of the binary `path` names.
pub fn at(path: &str) -> Option<PathBuf> {
    if binary_of(path).is_some() {
        return Some(PathBuf::from(path));
    }
    let text = PathBuf::from(text_of(path));
    (has_form(path) && !Path::new(path).exists() && text.is_file()).then_some(text)
}

/// The text form's name of the binary `name`.
pub fn text_of(name: &str) -> String {
    format!("{name}{SUFFIX}")
}

/// The object data `path` holds: a binary's, or its text form's.
pub fn kind_of(path: &str) -> Option<Kind> {
    Kind::from_path(binary_of(path).unwrap_or(path))
}

/// The text form `text` (of the file `name`) as the game's file.
pub fn to_bytes(name: &str, text: &[u8], meta: &Metadata) -> Result<Vec<u8>, String> {
    if meta.is_empty() {
        return Err(format!("{name}: its fields are named by the game's tables, and there are none: the project has no [project] game="));
    }
    let text = crate::document::decode(text.to_vec());
    crate::objects::convert(TO_BYTES, name, text.as_bytes(), meta).map_err(|e| {
        // `Can't save war3map.w3u.bni: line 40: why`: the place as a build says it.
        let at = e.split_once(": line ").and_then(|(_, r)| r.split_once(": ")).filter(|(n, _)| n.parse::<u32>().is_ok());
        at.map_or(format!("{name}: {e}"), |(line, why)| format!("{name}:{line}: {why}"))
    })
}

/// The binary `bytes` (of the file `name`) as its text form, one that
/// gives the same back (but the `end` ids); else what differs.
fn to_text(name: &str, bytes: &[u8], meta: &Metadata) -> Result<String, String> {
    if meta.is_empty() {
        return Err(format!("{name}: its fields are named by the game's tables, and there are none: the project has no [project] game="));
    }
    let text = crate::objects::convert(TO_TEXT, name, bytes, meta)?;
    let back = to_bytes(name, &text, meta)?;
    let was = plain(name, bytes)?;
    if back != was {
        let at = back.iter().zip(&was).position(|(a, b)| a != b).unwrap_or(back.len().min(was.len()));
        return Err(format!("{name}: its text doesn't give the same file back (byte {at}; {} bytes, {} from the text)", was.len(), back.len()));
    }
    let text = String::from_utf8(text).map_err(|_| format!("{name}: its text isn't UTF-8"))?;
    // The head says it's saved as a binary; this one is itself the file.
    Ok(match text.split_once('\n') {
        Some((head, rest)) if head.starts_with("//") => format!("{}\n{rest}", head.replace(" Saving writes the binary file back.", " Kept as text: the build makes the binary.")),
        _ => text,
    })
}

/// `bytes` without what the game doesn't read.
fn plain(name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let kind = kind_of(name).ok_or(format!("{name}: has no text form"))?;
    let mut data = w3abdhqtu_rs::parse(bytes, kind).map_err(|e| format!("{name}: {e}"))?;
    data.clear_ends();
    data.to_bytes().map_err(|e| format!("{name}: {e}"))
}

/// The text form `old` holding `bytes`: only the lines of what changed
/// are other, comments and the author's order stay. `old` that doesn't
/// read is an error: nothing of it is lost by a save.
pub fn updated(name: &str, old: &str, bytes: &[u8], meta: &Metadata) -> Result<String, String> {
    let was = to_bytes(name, old.as_bytes(), meta).map_err(|e| format!("{e} (the text is kept as it is: mend it first)"))?;
    let now = plain(name, bytes)?;
    if was == now {
        return Ok(old.to_string());
    }
    let (from, to) = (to_text(name, &was, meta)?, to_text(name, bytes, meta)?);
    let merged = merge(old, &from, &to);
    // An order of the objects the lines alone can't tell: as it's made.
    match to_bytes(name, merged.as_bytes(), meta) {
        Ok(b) if b == now => Ok(merged),
        _ => Ok(to),
    }
}

/// A section: what's right above its header (comments), the header, its
/// lines.
struct Block<'a> {
    above: Vec<&'a str>,
    header: &'a str,
    lines: Vec<&'a str>,
}

fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

/// `[A000] // Blink`: `[A000]`.
fn header(line: &str) -> &str {
    let l = line.trim();
    l.find(']').map_or(l, |i| &l[..=i])
}

/// A line's key; none in a comment or an empty line.
fn key(line: &str) -> Option<&str> {
    let l = line.trim_start();
    if l.starts_with("//") {
        return None;
    }
    l.split_once('=').map(|(k, _)| k.trim())
}

fn blocks(text: &str) -> (Vec<&str>, Vec<Block<'_>>) {
    let (mut top, mut out): (Vec<&str>, Vec<Block>) = (Vec::new(), Vec::new());
    for line in text.lines() {
        if is_header(line) {
            let lines = out.last_mut().map_or(&mut top, |b| &mut b.lines);
            // The comments with no line between them and the header are its.
            let n = lines.iter().rev().take_while(|l| l.trim_start().starts_with("//")).count();
            let above = lines.split_off(lines.len() - n);
            out.push(Block { above, header: header(line), lines: vec![line] });
        } else {
            out.last_mut().map_or(&mut top, |b| &mut b.lines).push(line);
        }
    }
    (top, out)
}

/// `old` with what's other in `to` than in `from` (both as they're made,
/// `from` what `old` says).
fn merge(old: &str, from: &str, to: &str) -> String {
    let (top, was) = blocks(old);
    let (from, to) = (blocks(from).1, blocks(to).1);
    let find = |l: &[Block], h: &str| l.iter().position(|b| b.header == h);
    let mut out: Vec<String> = top.iter().map(|l| l.to_string()).collect();
    // The new sections, each after the one it follows.
    let mut after: HashMap<Option<&str>, Vec<&Block>> = HashMap::new();
    let mut last = None;
    for b in &to {
        match find(&was, b.header) {
            Some(_) => last = Some(b.header),
            None => after.entry(last).or_default().push(b),
        }
    }
    let new = |out: &mut Vec<String>, h: Option<&str>| {
        for b in after.get(&h).into_iter().flatten() {
            if out.last().is_some_and(|l| !l.trim().is_empty()) {
                out.push(String::new());
            }
            out.extend(b.lines.iter().map(|l| l.to_string()));
        }
    };
    new(&mut out, None);
    for b in &was {
        let Some(t) = find(&to, b.header) else { continue };
        out.extend(b.above.iter().map(|l| l.to_string()));
        match find(&from, b.header).map(|f| &from[f]) {
            Some(f) if f.lines == to[t].lines => out.extend(b.lines.iter().map(|l| l.to_string())),
            f => out.extend(section(&b.lines, f.map_or(&[], |f| &f.lines), &to[t].lines)),
        }
        new(&mut out, Some(b.header));
    }
    let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
    out.join(end) + end
}

/// A section's lines `old` with what's other in `to` than in `from`.
fn section(old: &[&str], from: &[&str], to: &[&str]) -> Vec<String> {
    let value = |lines: &[&str], k: &str| lines.iter().find(|l| key(l) == Some(k)).and_then(|l| l.split_once('=')).map(|(_, v)| v.trim().to_string());
    // A key written another way (its id for its name) isn't told apart:
    // the fields as they're made, under the section's comments.
    let known = old.iter().skip(1).filter_map(|l| key(l)).all(|k| value(from, k).is_some());
    let comment = |l: &&&str| l.trim_start().starts_with("//");
    if !known {
        let mut out = vec![old[0].to_string()];
        out.extend(old.iter().skip(1).filter(comment).map(|l| l.to_string()));
        out.extend(to.iter().skip(1).map(|l| l.to_string()));
        return out;
    }
    let mut out: Vec<(Option<&str>, String)> = Vec::new();
    for (i, line) in old.iter().enumerate() {
        let k = if i == 0 { None } else { key(line) };
        let Some(k) = k else {
            out.push((None, line.to_string()));
            continue;
        };
        let (Some(was), Some(now)) = (value(from, k), value(to, k)) else { continue };
        if was == now {
            out.push((Some(k), line.to_string()));
            continue;
        }
        // The value alone, with the spaces and the comment about it.
        let eq = line.find('=').unwrap_or(0) + 1;
        let text = match line[eq..].find(&was) {
            Some(at) if !was.is_empty() => format!("{}{now}{}", &line[..eq + at], &line[eq + at + was.len()..]),
            _ => format!("{}{now}", &line[..eq]),
        };
        out.push((Some(k), text));
    }
    // The new fields, each after the one it follows.
    let mut at = 0;
    for line in to.iter().skip(1) {
        let Some(k) = key(line) else { continue };
        match out.iter().position(|(o, _)| *o == Some(k)) {
            Some(i) => at = i,
            None => {
                at += 1;
                out.insert(at, (Some(k), line.to_string()));
            }
        }
    }
    out.into_iter().map(|(_, l)| l).collect()
}

/// What [`convert`] did with a file, or why not.
pub struct Converted {
    pub from: PathBuf,
    pub to: PathBuf,
    pub error: Option<String>,
    /// Not done as the other form is there already.
    pub both: bool,
}

/// `path` (a file, or a folder: every one in it) put into its text form
/// (`text`) or back into the game's file, the other form gone once this
/// one is written and read back. Both there already: an error, unless
/// `replace` says this one is made of the other over the one there is.
pub fn convert(path: &Path, text: bool, replace: bool, meta: &mut dyn FnMut(&Path, Kind) -> std::sync::Arc<Metadata>) -> Result<Vec<Converted>, String> {
    if crate::map::is_map(path) || crate::map::split(path).is_some() {
        return Err(format!("{}: a map's archive holds the game's files alone: make a folder of it first (Convert Map to Folder)", path.display()));
    }
    let mut files = Vec::new();
    if path.is_dir() {
        each(path, &mut |p| {
            let name = p.to_string_lossy();
            if if text { has_form(&name) } else { binary_of(&name).is_some() } {
                files.push(p.to_path_buf());
            }
        });
        files.sort();
    } else if !path.is_file() {
        return Err(format!("{}: no such file", path.display()));
    } else {
        let name = path.to_string_lossy();
        if !(if text { has_form(&name) } else { binary_of(&name).is_some() }) {
            return Err(format!("{}: {}", path.display(), if text { "has no text form (object data has: .w3u .w3t .w3b .w3d .w3a .w3h .w3q)" } else { "isn't a text form (war3map.w3u.bni ...)" }));
        }
        files.push(path.to_path_buf());
    }
    Ok(files
        .into_iter()
        .map(|from| {
            let name = from.to_string_lossy().into_owned();
            let to = PathBuf::from(if text { text_of(&name) } else { binary_of(&name).unwrap_or(&name).to_string() });
            let both = to.exists() && !replace;
            let error = one(&from, &to, text, replace, meta).err();
            Converted { from, to, error, both }
        })
        .collect())
}

fn one(from: &Path, to: &Path, text: bool, replace: bool, meta: &mut dyn FnMut(&Path, Kind) -> std::sync::Arc<Metadata>) -> Result<(), String> {
    if to.exists() && !replace {
        return Err(both(from, to));
    }
    let kind = kind_of(&from.to_string_lossy()).ok_or("has no text form")?;
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let said = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let bytes = std::fs::read(from).map_err(|e| said(from, e))?;
    let meta = meta(from, kind);
    let made = if text { to_text(&name(from), &bytes, &meta)?.into_bytes() } else { to_bytes(&name(from), &bytes, &meta)? };
    write_whole(to, &made)?;
    if std::fs::read(to).map_err(|e| said(to, e))? != made {
        return Err(format!("{}: isn't on disk as it was written; {} stays", to.display(), name(from)));
    }
    std::fs::remove_file(from).map_err(|e| said(from, e))
}

/// Why two forms of one file are an error.
pub fn both(a: &Path, b: &Path) -> String {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    format!("{} and {} are one file in two forms, in {}: delete one", name(a), name(b), a.parent().unwrap_or(Path::new("")).display())
}

/// `bytes` into `path` at once: a temporary file beside it put in its place.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = path.with_file_name(format!(".{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(&part, bytes).and_then(|_| std::fs::rename(&part, path)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{}: {e}", path.display())
    })
}

/// Every file under `dir`, hidden folders (`.backup`, `.git`) aside.
fn each(dir: &Path, f: &mut impl FnMut(&Path)) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if crate::project::is_hidden(&e.file_name()) {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => each(&e.path(), f),
            Ok(t) if t.is_file() => f(&e.path()),
            _ => {}
        }
    }
}

/// Git told in `folder`'s `.gitattributes` which is text and which isn't
/// (the lines it lacks added): whether it changed.
pub fn attributes(folder: &Path) -> Result<bool, String> {
    let file = folder.join(".gitattributes");
    let was = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let wanted = std::iter::once(("*.bni".to_string(), "text")).chain(Kind::ALL.iter().map(|k| (format!("*.{}", k.extension()), "binary")));
    let has = |mask: &str| was.lines().any(|l| l.split_whitespace().next() == Some(mask));
    let lacks: String = wanted.filter(|(m, _)| !has(m)).map(|(m, a)| format!("{m} {a}\n")).collect();
    if lacks.is_empty() {
        return Ok(false);
    }
    let gap = if was.is_empty() || was.ends_with('\n') { "" } else { "\n" };
    std::fs::write(&file, format!("{was}{gap}{lacks}")).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(true)
}

#[cfg(test)]
#[path = "text_form.test.rs"]
mod tests;
