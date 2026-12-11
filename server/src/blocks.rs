//! Where a declaration's block ends: a function from `function` to
//! `endfunction`, a struct, a library ... For the outline's and sticky
//! scroll's ranges (`QueryKind::DocumentSymbols`), worked out from the
//! text alone, so a file that doesn't parse has them too.
//!
//! - **JASS, vJASS:** the line's first word after its modifiers
//!   (`private`, `static` ...) opens a block, its `end` word closes it
//!   (`library_once` by `endlibrary`). A function or a method ends at the
//!   first closer; another opener or an outer one's closer first (an
//!   interface's methods) gives none. Libraries, scopes ... nest.
//! - **cJass, Zinc, AngelScript:** the first `{` after the name (before a
//!   `;`: a prototype has none) to its `}`.
//! - **Lua:** a `function` to its `end`, counting `function` `if` `do`
//!   `repeat` against `end` `until`.
//!
//! Strings and comments are skipped. No block found: `None`.
//!
//! Worked out once a file is analyzed, with its symbols ([`Blocks`], the
//! workspace's per file): the outline, sticky scroll, folding, what
//! function a line is in, a rename's hook all read them there.

use std::collections::HashMap;

use crate::document::Language;
use parser_rs::{Occurrence, SymbolKind};

/// A file's blocks, as of its last analysis: each declaration's last
/// line, and what folds.
#[derive(Debug, Default)]
pub struct Blocks {
    /// The document's version they're of.
    pub version: i32,
    /// A declaration's block's last line (1-based), by its name's line
    /// and column.
    ends: HashMap<(usize, usize), usize>,
    /// What folds ([`folds`]).
    pub folds: Vec<(usize, usize)>,
}

impl Blocks {
    /// The blocks of `text` (version `version`), its declarations' among
    /// `symbols` (its analysis').
    pub fn of(text: &str, language: Language, version: i32, symbols: &[Occurrence]) -> Blocks {
        let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
        let ends = symbols
            .iter()
            .filter(|o| o.declaration)
            .filter_map(|o| end_in(&lines, language, o.kind, &o.name, o.line, o.end_col).map(|end| ((o.line, o.col), end)))
            .collect();
        Blocks { version, ends, folds: folds_in(&lines, language) }
    }

    /// The last line of the block `o` (a declaration) opens.
    pub fn end(&self, o: &Occurrence) -> Option<usize> {
        self.ends.get(&(o.line, o.col)).copied()
    }

    /// The innermost function's or method's block around line `line`, of
    /// `symbols` (the same file's): its first and last line.
    pub fn function_at(&self, symbols: &[Occurrence], line: usize) -> Option<(usize, usize)> {
        symbols
            .iter()
            .filter(|o| o.declaration && matches!(o.kind, SymbolKind::Function | SymbolKind::Method) && o.line <= line)
            .filter_map(|o| self.end(o).map(|end| (o.line, end)))
            .filter(|(_, end)| *end >= line)
            .max_by_key(|(start, _)| *start)
    }
}

/// The last line (1-based) of the block declared at `line` by the name
/// ending at codepoint column `end_col` (1-based, exclusive).
pub fn end_line(text: &str, language: Language, kind: SymbolKind, name: &str, line: usize, end_col: usize) -> Option<usize> {
    let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
    end_in(&lines, language, kind, name, line, end_col)
}

fn end_in(lines: &[&str], language: Language, kind: SymbolKind, name: &str, line: usize, end_col: usize) -> Option<usize> {
    use SymbolKind as K;
    if !matches!(kind, K::Function | K::Method | K::Library | K::Struct | K::Interface | K::Module | K::Namespace | K::Class | K::Enum) {
        return None;
    }
    match language {
        Language::Jass => words(&lines, name, line).or_else(|| braces(&lines, line, end_col)),
        Language::Zinc | Language::AngelScript => braces(&lines, line, end_col),
        Language::Lua => lua(&lines, line, end_col),
        _ => None,
    }
}

const MODIFIERS: [&str; 8] = ["private", "public", "static", "constant", "stub", "readonly", "optional", "debug"];

/// A line's first word after its modifiers, lowercase as written (JASS's
/// keywords have one case).
fn head(line: &str) -> Option<&str> {
    line.split(|c: char| c.is_whitespace() || c == '(')
        .filter(|w| !w.is_empty())
        .find(|w| !MODIFIERS.contains(w))
        .filter(|w| !w.starts_with("//"))
}

/// The closer of a JASS block opened by `word`.
fn closer(word: &str) -> Option<&'static str> {
    Some(match word {
        "function" => "endfunction",
        "method" => "endmethod",
        "struct" => "endstruct",
        "library" | "library_once" => "endlibrary",
        "scope" => "endscope",
        "module" => "endmodule",
        "interface" => "endinterface",
        _ => return None,
    })
}

fn words(lines: &[&str], name: &str, line: usize) -> Option<usize> {
    let decl = lines.get(line - 1)?;
    let open = head(decl)?;
    let close = closer(open)?;
    // The name the block's: `function F takes`, `library A requires B`.
    let mut after = decl.split_whitespace().skip_while(|w| *w != open).skip(1);
    if after.next().is_none_or(|w| w.split('(').next() != Some(name)) {
        return None;
    }
    let leaf = matches!(open, "function" | "method");
    let mut depth = 0usize;
    for (i, l) in lines.iter().enumerate().skip(line) {
        let Some(w) = head(l) else { continue };
        if w == close {
            if depth == 0 {
                return Some(i + 1);
            }
            depth -= 1;
        } else if closer(w) == Some(close) {
            if leaf {
                return None;
            }
            depth += 1;
        } else if leaf && w.starts_with("end") && ["endstruct", "endlibrary", "endscope", "endmodule", "endinterface"].contains(&w) {
            return None;
        }
    }
    None
}

/// Each character of `lines` from `line` (1-based) at codepoint column
/// `col` (1-based) on, outside strings and comments, with its line
/// (1-based): `--` comments for Lua, `//` and `/* */` else.
fn code(lines: &[&str], line: usize, col: usize, lua: bool) -> Vec<(usize, usize, char)> {
    let mut out = Vec::new();
    let mut block = false;
    for (n, l) in lines.iter().enumerate().skip(line - 1) {
        let chars: Vec<char> = l.chars().collect();
        let mut i = if n + 1 == line { col.saturating_sub(1) } else { 0 };
        while i < chars.len() {
            let c = chars[i];
            let next = chars.get(i + 1).copied();
            if block {
                if c == '*' && next == Some('/') {
                    block = false;
                    i += 1;
                }
            } else if (!lua && c == '/' && next == Some('/')) || (lua && c == '-' && next == Some('-')) {
                break;
            } else if !lua && c == '/' && next == Some('*') {
                block = true;
                i += 1;
            } else if c == '"' || c == '\'' {
                i += 1;
                while i < chars.len() && chars[i] != c {
                    i += if chars[i] == '\\' { 2 } else { 1 };
                }
            } else {
                out.push((n + 1, i, c));
            }
            i += 1;
        }
    }
    out
}

fn braces(lines: &[&str], line: usize, col: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (n, _, c) in code(lines, line, col, false) {
        match c {
            ';' if depth == 0 => return None,
            '{' => depth += 1,
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    return Some(n);
                }
            }
            _ => {}
        }
    }
    None
}

fn lua(lines: &[&str], line: usize, col: usize) -> Option<usize> {
    // From the line's start: `function` before the name opens it.
    let _ = col;
    let mut depth = 0usize;
    let mut word = String::new();
    let mut last = 0;
    let take = |w: &str, n: usize, depth: &mut usize| -> Option<usize> {
        match w {
            "function" | "if" | "do" | "repeat" => *depth += 1,
            "end" | "until" if *depth > 0 => {
                *depth -= 1;
                if *depth == 0 {
                    return Some(n);
                }
            }
            _ => {}
        }
        None
    };
    for (n, _, c) in code(lines, line, 1, true) {
        if n != last && !word.is_empty() {
            if let Some(e) = take(&word, last, &mut depth) {
                return Some(e);
            }
            word.clear();
        }
        last = n;
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else if !word.is_empty() {
            if let Some(e) = take(&word, n, &mut depth) {
                return Some(e);
            }
            word.clear();
        }
    }
    if !word.is_empty() { take(&word, last, &mut depth) } else { None }
}

/// The blocks of `text` that fold, each its first line and its closer's
/// (1-based: what folds is between, the closer stays shown; an `if`'s
/// part's closer its `elseif` / `else`): JASS's by their words (`function`,
/// `if` to `elseif` / `else` / `endif`, `loop`, `globals`, `struct`,
/// `library`, `//! textmacro` ...), braces (cJass, Zinc, AngelScript),
/// Lua's `function` `if` `do` `repeat` to `end` `until`; a `/* */`
/// comment over lines. Nothing between: none.
pub fn folds(text: &str, language: Language) -> Vec<(usize, usize)> {
    let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
    folds_in(&lines, language)
}

fn folds_in(lines: &[&str], language: Language) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut push = |a: usize, b: usize| {
        if b > a + 1 {
            out.push((a, b));
        }
    };
    match language {
        Language::Jass => {
            jass_folds(&lines, &mut push);
            brace_folds(&lines, &mut push);
        }
        Language::Zinc | Language::AngelScript => brace_folds(&lines, &mut push),
        Language::Lua => lua_folds(&lines, &mut push),
        _ => {}
    }
    comment_folds(&lines, language == Language::Lua, &mut push);
    out.sort();
    out.dedup();
    out
}

/// JASS's words: an opener's line to its closer's; `elseif` and `else`
/// end the part before them (on the line before) and start their own.
fn jass_folds(lines: &[&str], push: &mut impl FnMut(usize, usize)) {
    let mut open: Vec<(&str, usize)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let n = i + 1;
        let t = l.trim_start();
        // `//! textmacro`, `//! zinc`, `//! novjass`, `//! inject`.
        if let Some(d) = t.strip_prefix("//!") {
            let w = d.split_whitespace().next().unwrap_or("");
            match w {
                "textmacro" | "textmacro_once" | "zinc" | "novjass" | "inject" => open.push((w, n)),
                "endtextmacro" | "endzinc" | "endnovjass" | "endinject" => {
                    let want = |o: &str| w == format!("end{}", o.trim_end_matches("_once"));
                    if let Some(k) = open.iter().rposition(|(o, _)| want(o)) {
                        push(open[k].1, n);
                        open.truncate(k);
                    }
                }
                _ => {}
            }
            continue;
        }
        let Some(w) = head(l) else { continue };
        match w {
            "function" | "method" | "struct" | "library" | "library_once" | "scope" | "module" | "interface" | "globals" | "loop" | "if" => {
                // A method of an interface: a line alone.
                if w == "method" && open.last().is_some_and(|(o, _)| *o == "interface") {
                    continue;
                }
                open.push((w, n));
            }
            "elseif" | "else" => {
                if let Some(top) = open.last_mut().filter(|(o, _)| *o == "if") {
                    push(top.1, n);
                    top.1 = n;
                }
            }
            _ if w.starts_with("end") => {
                let opener = match w {
                    "endlibrary" => &["library", "library_once"][..],
                    "endfunction" => &["function"],
                    "endmethod" => &["method"],
                    "endstruct" => &["struct"],
                    "endscope" => &["scope"],
                    "endmodule" => &["module"],
                    "endinterface" => &["interface"],
                    "endglobals" => &["globals"],
                    "endloop" => &["loop"],
                    "endif" => &["if"],
                    _ => &[][..],
                };
                if let Some(k) = open.iter().rposition(|(o, _)| opener.contains(o)) {
                    push(open[k].1, n);
                    open.truncate(k);
                }
            }
            _ => {}
        }
    }
}

fn brace_folds(lines: &[&str], push: &mut impl FnMut(usize, usize)) {
    if lines.is_empty() {
        return;
    }
    let mut open = Vec::new();
    for (n, _, c) in code(lines, 1, 1, false) {
        match c {
            '{' => open.push(n),
            '}' => {
                if let Some(a) = open.pop() {
                    push(a, n);
                }
            }
            _ => {}
        }
    }
}

fn lua_folds(lines: &[&str], push: &mut impl FnMut(usize, usize)) {
    if lines.is_empty() {
        return;
    }
    let mut open = Vec::new();
    let mut word = String::new();
    let mut last = 0;
    let mut take = |w: &str, n: usize, open: &mut Vec<usize>| match w {
        "function" | "if" | "do" | "repeat" => open.push(n),
        "end" | "until" => {
            if let Some(a) = open.pop() {
                push(a, n);
            }
        }
        _ => {}
    };
    // `while x do`, `for ... do`: their `do` opens.
    for (n, _, c) in code(lines, 1, 1, true) {
        if n != last && !word.is_empty() {
            take(&word, last, &mut open);
            word.clear();
        }
        last = n;
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else if !word.is_empty() {
            take(&word, n, &mut open);
            word.clear();
        }
    }
    if !word.is_empty() {
        take(&word, last, &mut open);
    }
}

/// `/* ... */` (Lua's `--[[ ... ]]`) over lines.
fn comment_folds(lines: &[&str], lua: bool, push: &mut impl FnMut(usize, usize)) {
    let (open, close) = if lua { ("--[[", "]]") } else { ("/*", "*/") };
    let mut start = None;
    for (i, l) in lines.iter().enumerate() {
        match start {
            None => {
                if let Some(at) = l.find(open) {
                    if !l[at + open.len()..].contains(close) {
                        start = Some(i + 1);
                    }
                }
            }
            Some(a) => {
                if l.contains(close) {
                    push(a, i + 1);
                    start = None;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "blocks.test.rs"]
mod tests;
