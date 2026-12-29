//! A map's binary kept on disk as its text, for version control (docs/
//! map-files.md, "Text forms on disk"): `war3map.w3u.bni` is
//! `war3map.w3u`. The one home of it: which files have one ([`Form`]), the
//! name, the text read as the game's file ([`crate::game::Game`]'s layers,
//! so the build, the editor and the checks have it by the binary's name),
//! written with only the lines that change ([`updated`]), converted
//! ([`convert`], a file or a folder, by the person's command alone). What a
//! text gives back is the same file, byte for byte.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use w3abdhqtu_rs::Kind;

use crate::game::Game;
use crate::objects::{TO_BYTES, TO_TEXT};

const SUFFIX: &str = ".bni";

/// A kind of file with a text form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Objects(Kind),
    Info,
    Regions,
    Cameras,
    Sounds,
    Imports,
    Ai,
    Placed,
}

/// The kinds but the object data's ([`Kind::ALL`]), by extension.
const OTHERS: [(&str, Form); 7] = [("w3i", Form::Info), ("w3r", Form::Regions), ("w3c", Form::Cameras), ("w3s", Form::Sounds), ("imp", Form::Imports), ("wai", Form::Ai), ("doo", Form::Placed)];

/// The extensions of the binaries that have a text form.
fn extensions() -> impl Iterator<Item = &'static str> {
    Kind::ALL.iter().map(|k| k.extension()).chain(OTHERS.iter().map(|(e, _)| *e))
}

/// The form of the binary `name`.
fn form(name: &str) -> Option<Form> {
    if let Some(kind) = Kind::from_path(name) {
        return Some(Form::Objects(kind));
    }
    let ext = name.rsplit(['.', '/', '\\']).next()?;
    name.len().checked_sub(ext.len() + 1).filter(|i| name.as_bytes()[*i] == b'.')?;
    OTHERS.iter().find(|(e, _)| ext.eq_ignore_ascii_case(e)).map(|(_, f)| *f)
}

/// Has the binary `name` (a file's name or path) a text form on disk?
pub fn has_form(name: &str) -> bool {
    form(name).is_some()
}

/// The binary the text form `name` is of (`war3map.w3u.bni`:
/// `war3map.w3u`); `None` when it's no text form.
pub fn binary_of(name: &str) -> Option<&str> {
    let at = name.len().checked_sub(SUFFIX.len())?;
    let (binary, end) = (name.get(..at)?, name.get(at..)?);
    (end.eq_ignore_ascii_case(SUFFIX) && has_form(binary)).then_some(binary)
}

/// The extension of the file `path` is, or is the text form of, in
/// lowercase.
pub fn extension(path: &Path) -> String {
    let name = path.to_string_lossy();
    Path::new(binary_of(&name).unwrap_or(&name)).extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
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

/// The file `path` on disk as the game's: read, or made of its text form
/// ([`at`]) by what `game` says (the fields' names, the layout). `None`:
/// neither is there.
pub fn read(path: &Path, game: &Game) -> Option<Result<Vec<u8>, String>> {
    let name = path.to_string_lossy();
    if let Some(text) = at(&name) {
        let bytes = std::fs::read(&text).map_err(|e| format!("{}: {e}", text.display()));
        return Some(bytes.and_then(|b| to_bytes(&text.to_string_lossy(), &b, game)));
    }
    path.is_file().then(|| std::fs::read(path).map_err(|e| format!("{name}: {e}")))
}

/// The `war3map.w3i` that says the layout of the file `name`, for a form
/// that has one: beside it, else the map's.
pub fn info(name: &str, game: &Game) -> Option<Vec<u8>> {
    let form = form(binary_of(name).unwrap_or(name))?;
    matches!(form, Form::Cameras | Form::Placed).then(|| crate::mapinfo::beside(Path::new(name)).or_else(|| game.read("war3map.w3i").map(|(b, _)| b)))?
}

/// `data` of the file `name` through its format's text form, `op` which
/// way.
fn through(op: u8, name: &str, data: &[u8], game: &Game) -> Result<Vec<u8>, String> {
    match form(binary_of(name).unwrap_or(name)).ok_or_else(|| format!("{name}: has no text form"))? {
        Form::Objects(kind) => {
            let meta = game.object_metadata(kind);
            if meta.is_empty() {
                return Err(format!("{name}: its fields are named by the game's tables, and there are none: the project has no [project] game="));
            }
            crate::objects::convert(op, name, data, &meta)
        }
        Form::Info => crate::mapinfo::convert(op, name, data),
        Form::Regions => crate::regions::convert(op, name, data),
        Form::Cameras => crate::cameras::convert_as(op, name, data, info(name, game).as_deref().and_then(w3c_rs::Layout::from_w3i).unwrap_or_default()),
        Form::Placed => crate::placement::convert_as(op, name, data, info(name, game).as_deref().and_then(doo_rs::Layout::from_w3i)),
        Form::Sounds => crate::sounds::convert(op, name, data),
        Form::Imports => crate::imports::text_form(op, name, data),
        // (How many parameters a function takes: only to read the binary.)
        Form::Ai if op == TO_TEXT => crate::ai::convert(op, name, data, &crate::names::ai_functions(game)),
        Form::Ai => crate::ai::convert(op, name, data, &Default::default()),
    }
}

/// The text form `text` (of the file `name`) as the game's file.
pub fn to_bytes(name: &str, text: &[u8], game: &Game) -> Result<Vec<u8>, String> {
    let text = crate::document::decode(text.to_vec());
    through(TO_BYTES, name, text.as_bytes(), game).map_err(|e| {
        // `Can't save war3map.w3u.bni: line 40: why`: the place as a build says it.
        let at = e.split_once(": line ").and_then(|(_, r)| r.split_once(": ")).filter(|(n, _)| n.parse::<u32>().is_ok());
        at.map_or(if e.starts_with(name) { e.clone() } else { format!("{name}: {e}") }, |(line, why)| format!("{name}:{line}: {why}"))
    })
}

/// The binary `bytes` (of the file `name`) as its text form.
fn made(name: &str, bytes: &[u8], game: &Game) -> Result<String, String> {
    let text = String::from_utf8(through(TO_TEXT, name, bytes, game)?).map_err(|_| format!("{name}: its text isn't UTF-8"))?;
    // The head says it's saved as a binary; this one is itself the file.
    Ok(match text.split_once('\n') {
        Some((head, rest)) if head.starts_with("//") => format!("{}\n{rest}", head.replace(" Saving writes the binary file back.", " Kept as text: the build makes the binary.")),
        _ => text,
    })
}

/// [`made`], one that gives the same back; else what differs.
fn to_text(name: &str, bytes: &[u8], game: &Game) -> Result<String, String> {
    let text = made(name, bytes, game)?;
    let back = to_bytes(name, text.as_bytes(), game)?;
    if back != bytes {
        let at = back.iter().zip(bytes).position(|(a, b)| a != b).unwrap_or(back.len().min(bytes.len()));
        return Err(format!("{name}: its text doesn't give the same file back (byte {at}; {} bytes, {} from the text)", bytes.len(), back.len()));
    }
    Ok(text)
}

/// The text form `old` holding `bytes`: only the lines of what changed
/// are other, comments and the author's order stay. `old` that doesn't
/// read is an error: nothing of it is lost by a save.
pub fn updated(name: &str, old: &str, bytes: &[u8], game: &Game) -> Result<String, String> {
    let was = to_bytes(name, old.as_bytes(), game).map_err(|e| format!("{e} (the text is kept as it is: mend it first)"))?;
    updated_from(name, old, &was, bytes, game)
}

/// [`updated`] for `old` known to read as `was`.
pub fn updated_from(name: &str, old: &str, was: &[u8], bytes: &[u8], game: &Game) -> Result<String, String> {
    if was == bytes {
        return Ok(old.to_string());
    }
    let (from, to) = (made(name, was, game)?, made(name, bytes, game)?);
    match closest(old, &from, &to, |t| to_bytes(name, t.as_bytes(), game).is_ok_and(|b| b == bytes)) {
        Some(text) => Ok(text),
        None => to_text(name, bytes, game),
    }
}

/// [`updated`] for an AI file's text `new` written whole (the AI editor's
/// page): what it changes in `old`; `new` when `old` doesn't read.
pub fn updated_ai(old: &str, new: &str) -> String {
    let read = |t: &str| wai_rs::text::from_text(t).ai;
    let made = |t: &str| wai_rs::text::to_text(&read(t)?).ok();
    let (Some(from), Some(to)) = (made(old), made(new)) else { return new.to_string() };
    if from == to {
        return old.to_string();
    }
    closest(old, &from, &to, |t| made(t).as_ref() == Some(&to)).unwrap_or_else(|| new.to_string())
}

/// The closest to the author's `old` that `reads` as `to`: their order of
/// the sections, else the file's; a changed section's lines one by one,
/// else its comments and then the lines as they're made.
fn closest(old: &str, from: &str, to: &str, reads: impl Fn(&str) -> bool) -> Option<String> {
    [(true, true), (true, false), (false, true), (false, false)].into_iter().map(|(order, lines)| merge(old, from, to, order, lines)).find(|t| reads(t))
}

/// A section: what's right above its header (comments), the header, its
/// lines.
struct Block<'a> {
    above: Vec<&'a str>,
    header: &'a str,
    /// What it's told by among the others: its header, and a placed
    /// thing's number.
    name: String,
    lines: Vec<&'a str>,
}

impl Block<'_> {
    /// What it says but its name: its lines with a key.
    fn says(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().skip(1).copied().filter(|l| key(l).is_some())
    }

    /// What it says but what it's told by.
    fn content(&self) -> Vec<&str> {
        self.says().filter(|l| !is_number(self.header, l)).collect()
    }

    fn same(&self, other: &Block) -> bool {
        self.says().eq(other.says())
    }
}

/// World Editor's number of a thing placed (`war3map.doo`,
/// `war3mapUnits.doo`), each its own.
fn is_number(header: &str, line: &str) -> bool {
    matches!(header, "[doodad]" | "[unit]") && key(line) == Some("number")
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

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

fn blocks(text: &str) -> (Vec<&str>, Vec<Block<'_>>) {
    let (mut top, mut out): (Vec<&str>, Vec<Block>) = (Vec::new(), Vec::new());
    for line in text.lines() {
        if is_header(line) {
            let lines = out.last_mut().map_or(&mut top, |b| &mut b.lines);
            // The comments with no line between them and the header are its.
            let n = lines.iter().rev().take_while(|l| is_comment(l)).count();
            let above = lines.split_off(lines.len() - n);
            out.push(Block { above, header: header(line), name: String::new(), lines: vec![line] });
        } else {
            out.last_mut().map_or(&mut top, |b| &mut b.lines).push(line);
        }
    }
    for b in &mut out {
        let number = b.says().find(|l| is_number(b.header, l)).map_or("", |l| &l[value_at(l)]);
        b.name = format!("{}{number}", b.header);
    }
    (top, out)
}

/// The most pairs compared one with each other ([`in_order`]).
const COMPARED: usize = 4_000_000;

/// How far ahead the same one is looked for, past [`COMPARED`].
const AHEAD: usize = 200;

/// The same ones (`same`) of `n` and `m` things, in the order of both: the
/// most there can be, or, of too many to compare, those not far apart.
fn in_order(n: usize, m: usize, same: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    if n * m > COMPARED {
        while i < n && j < m {
            // The nearest pair: `d` skipped of both together.
            let near = (0..AHEAD).find_map(|d| (0..=d).map(|x| (i + x, j + d - x)).find(|(x, y)| *x < n && *y < m && same(*x, *y)));
            (i, j) = match near {
                Some((x, y)) => {
                    out.push((x, y));
                    (x + 1, y + 1)
                }
                None => (i + 1, j + 1),
            };
        }
        return out;
    }
    let mut long = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            long[i][j] = if same(i, j) { long[i + 1][j + 1] + 1 } else { long[i + 1][j].max(long[i][j + 1]) };
        }
    }
    while i < n && j < m {
        if same(i, j) {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if long[i + 1][j] >= long[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Which of `b` each of `a` is, among those with its key: the same ones
/// (`same`) in order, and between them one after another (a changed one).
fn paired<T>(a: &[T], b: &[T], key: impl Fn(&T) -> &str, same: impl Fn(&T, &T) -> bool) -> Vec<Option<usize>> {
    let mut out = vec![None; a.len()];
    let mut theirs: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, x) in b.iter().enumerate() {
        theirs.entry(key(x)).or_default().push(j);
    }
    let mut ours: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, x) in a.iter().enumerate() {
        ours.entry(key(x)).or_default().push(i);
    }
    for (k, ours) in ours {
        let Some(theirs) = theirs.get(k) else { continue };
        let (mut f, mut t) = (&ours[..], &theirs[..]);
        let mut tail = Vec::new();
        while let (Some(i), Some(j)) = (f.first(), t.first())
            && same(&a[*i], &b[*j])
        {
            out[*i] = Some(*j);
            (f, t) = (&f[1..], &t[1..]);
        }
        while let (Some(i), Some(j)) = (f.last(), t.last())
            && same(&a[*i], &b[*j])
        {
            tail.push((*i, *j));
            (f, t) = (&f[..f.len() - 1], &t[..t.len() - 1]);
        }
        // The same ones of the middle that's left, in order; those between
        // them one after another.
        let (mut i, mut j) = (0, 0);
        for (x, y) in in_order(f.len(), t.len(), |i, j| same(&a[f[i]], &b[t[j]])).into_iter().chain([(f.len(), t.len())]) {
            for (x, y) in f[i..x].iter().zip(&t[j..y]) {
                out[*x] = Some(*y);
            }
            if x < f.len() {
                out[f[x]] = Some(t[y]);
            }
            (i, j) = (x + 1, y + 1);
        }
        for (x, y) in tail {
            out[x] = Some(y);
        }
    }
    out
}

/// `old` with what's other in `to` than in `from` (both as they're made,
/// `from` what `old` says): the sections in `old`'s order (`order`), else
/// in `to`'s; a changed one's `lines` one by one, else as they're made.
fn merge(old: &str, from: &str, to: &str, order: bool, lines: bool) -> String {
    let (top, was) = blocks(old);
    let (from, to) = (blocks(from).1, blocks(to).1);
    // Which of `from` each of the author's is: by its name, and one
    // written another way (`[0x68303030]`) in its turn.
    let mut made = paired(&was, &from, |b| &b.name, |_, _| true);
    let mut free = vec![true; from.len()];
    for j in made.iter().flatten() {
        free[*j] = false;
    }
    let mut left = (0..from.len()).filter(|j| free[*j]);
    for m in made.iter_mut().filter(|m| m.is_none()) {
        *m = left.next();
    }
    // Which of `to` each of `from` is: one with another name that says the
    // same is renamed.
    let mut now = paired(&from, &to, |b| &b.name, Block::same);
    let mut taken = vec![false; to.len()];
    for j in now.iter().flatten() {
        taken[*j] = true;
    }
    let mut left: HashMap<Vec<&str>, std::collections::VecDeque<usize>> = HashMap::new();
    for j in (0..to.len()).filter(|j| !taken[*j]) {
        left.entry(to[j].content()).or_default().push_back(j);
    }
    for i in 0..from.len() {
        if now[i].is_none() && from[i].says().next().is_some() {
            now[i] = left.get_mut(&from[i].content()).and_then(|l| l.pop_front());
        }
    }
    let kept: Vec<Option<(usize, usize)>> = made.iter().map(|m| m.and_then(|f| now[f].map(|t| (f, t)))).collect();
    let block = |out: &mut Vec<String>, w: usize, f: usize, t: usize| {
        let (w, f, t) = (&was[w], &from[f], &to[t]);
        out.extend(w.above.iter().map(|l| l.to_string()));
        let at = out.len();
        if f.same(t) {
            out.extend(w.lines.iter().map(|l| l.to_string()));
        } else {
            out.extend(lines.then(|| section(&w.lines, f, t)).flatten().unwrap_or_else(|| {
                let comments = w.lines.iter().skip(1).filter(|l| is_comment(l));
                let blank = w.lines.iter().rev().take_while(|l| l.trim().is_empty());
                [w.lines[0]].iter().chain(comments).map(|l| l.to_string()).chain(t.says().map(String::from)).chain(blank.map(|l| l.to_string())).collect()
            }));
        }
        if f.header != t.header {
            out[at] = out[at].replacen(w.header, t.header, 1);
        }
    };
    let new = |out: &mut Vec<String>, t: usize| {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.extend(to[t].lines.iter().map(|l| l.to_string()));
    };
    let gap = |out: &mut Vec<String>| {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
    };
    let mut out: Vec<String> = top.iter().map(|l| l.to_string()).collect();
    // Which of the author's each of `to` is, none a new one.
    let mut theirs: Vec<Option<(usize, usize)>> = vec![None; to.len()];
    for (w, (f, t)) in kept.iter().enumerate().filter_map(|(w, k)| k.map(|k| (w, k))) {
        theirs[t] = Some((w, f));
    }
    if order {
        // The new sections, each after the one it follows.
        let mut after: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
        let mut last = None;
        for t in 0..to.len() {
            if theirs[t].is_none() { after.entry(last).or_default().push(t) } else { last = Some(t) }
        }
        let follow = |out: &mut Vec<String>, t: Option<usize>| after.get(&t).into_iter().flatten().for_each(|t| new(out, *t));
        follow(&mut out, None);
        let mut added = false;
        for (w, k) in kept.iter().enumerate() {
            let Some((f, t)) = *k else { continue };
            if added {
                gap(&mut out);
            }
            block(&mut out, w, f, t);
            follow(&mut out, Some(t));
            added = after.contains_key(&Some(t));
        }
    } else {
        for t in 0..to.len() {
            match theirs[t] {
                Some((w, f)) => {
                    gap(&mut out);
                    block(&mut out, w, f, t);
                }
                None => new(&mut out, t),
            }
        }
    }
    let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
    out.join(end) + end
}

/// A line `key=value` as it's made.
fn field(line: &str) -> (&str, &str) {
    line.split_once('=').map_or((line.trim(), ""), |(k, v)| (k.trim(), v.trim()))
}

/// Where the value is in an author's line `key = value // why`.
fn value_at(line: &str) -> std::ops::Range<usize> {
    let from = line.find('=').map_or(line.len(), |i| i + 1);
    let (mut quoted, mut end) = (false, line.len());
    for (i, c) in line[from..].char_indices() {
        match c {
            '"' => quoted = !quoted,
            '/' if !quoted && line[from + i..].starts_with("//") => {
                end = from + i;
                break;
            }
            _ => {}
        }
    }
    let text = &line[from..end];
    let start = from + text.len() - text.trim_start().len();
    start..start.max(from + text.trim_end().len())
}

/// A section's lines `old` with what's other in `to` than in `from`.
/// `None`: a key is written another way than it's made (its id for its
/// name), so the lines can't be told apart.
fn section(old: &[&str], from: &Block, to: &Block) -> Option<Vec<String>> {
    let (from, to): (Vec<&str>, Vec<&str>) = (from.says().collect(), to.says().collect());
    let now = paired(&from, &to, |l| field(l).0, |a, b| field(a) == field(b));
    let mine: Vec<&str> = old.iter().skip(1).copied().filter(|l| key(l).is_some()).collect();
    let made = paired(&mine, &from, |l| key(l).unwrap_or(""), |_, _| true);
    if made.contains(&None) {
        return None;
    }
    // Each line, and which of `to` it is.
    let mut out: Vec<(Option<usize>, String)> = Vec::new();
    let mut made = made.into_iter().flatten();
    let mut written = vec![false; from.len()];
    for (i, line) in old.iter().enumerate() {
        if i == 0 || key(line).is_none() {
            out.push((None, line.to_string()));
            continue;
        }
        let f = made.next()?;
        written[f] = true;
        let Some(t) = now[f] else { continue };
        let (was, now) = (field(from[f]).1, field(to[t]).1);
        let mut line = line.to_string();
        if was != now {
            line.replace_range(value_at(&line), now);
        }
        out.push((Some(t), line));
    }
    // The new fields, each after the one it follows. One the author left
    // out (its default) stays so while it's that.
    let default = |t: usize| now.iter().position(|n| *n == Some(t)).is_some_and(|f| !written[f] && field(from[f]).1 == field(to[t]).1);
    let mut at = 0;
    for (t, line) in to.iter().enumerate() {
        match out.iter().position(|(o, _)| *o == Some(t)) {
            Some(i) => at = i,
            None if default(t) => {}
            None => {
                at += 1;
                out.insert(at, (Some(t), line.to_string()));
            }
        }
    }
    Some(out.into_iter().map(|(_, l)| l).collect())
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
pub fn convert(path: &Path, text: bool, replace: bool, game: &Game) -> Result<Vec<Converted>, String> {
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
            return Err(format!("{}: {}", path.display(), if text { format!("has no text form (these have: .{})", extensions().collect::<Vec<_>>().join(" .")) } else { "isn't a text form (war3map.w3u.bni ...)".into() }));
        }
        files.push(path.to_path_buf());
    }
    Ok(files
        .into_iter()
        .map(|from| {
            let name = from.to_string_lossy().into_owned();
            let to = PathBuf::from(if text { text_of(&name) } else { binary_of(&name).unwrap_or(&name).to_string() });
            let both = to.exists() && !replace;
            let error = one(&from, &to, text, replace, game).err();
            Converted { from, to, error, both }
        })
        .collect())
}

fn one(from: &Path, to: &Path, text: bool, replace: bool, game: &Game) -> Result<(), String> {
    if to.exists() && !replace {
        return Err(both(from, to));
    }
    let name = |p: &Path| p.to_string_lossy().into_owned();
    let said = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let bytes = std::fs::read(from).map_err(|e| said(from, e))?;
    let made = if text { to_text(&name(from), &bytes, game)?.into_bytes() } else { to_bytes(&name(from), &bytes, game)? };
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
    let wanted = std::iter::once(("*.bni".to_string(), "text")).chain(extensions().map(|e| (format!("*.{e}"), "binary")));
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
