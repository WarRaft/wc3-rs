//! Where a declaration's block ends: a function from `function` to
//! `endfunction`, a struct, a library ... For the outline's and sticky
//! scroll's ranges (`QueryKind::DocumentSymbols`), worked out from the
//! text alone, so a file that doesn't parse has them too.
//!
//! - **JASS, vJASS:** `jass_rs::blocks`, by tokens (the formatter's and
//!   a line break's closing too: one model, `parser_rs::blocks`).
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
use parser_rs::blocks::Block;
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
    pub fn of(text: &str, language: Language, dialect: jass_rs::Dialect, version: i32, symbols: &[Occurrence]) -> Blocks {
        let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
        let jass = (language == Language::Jass).then(|| jass_rs::blocks::blocks(text, dialect));
        let ends = symbols
            .iter()
            .filter(|o| o.declaration)
            .filter_map(|o| end_in(&lines, language, jass.as_deref(), o.kind, o.line, o.end_col).map(|end| ((o.line, o.col), end)))
            .collect();
        Blocks { version, ends, folds: folds_in(&lines, language, jass.as_deref()) }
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
/// (JASS read as vJASS.)
pub fn end_line(text: &str, language: Language, kind: SymbolKind, line: usize, end_col: usize) -> Option<usize> {
    let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
    let jass = (language == Language::Jass).then(|| jass_rs::blocks::blocks(text, jass_rs::Dialect::VJass));
    end_in(&lines, language, jass.as_deref(), kind, line, end_col)
}

fn end_in(lines: &[&str], language: Language, jass: Option<&[Block]>, kind: SymbolKind, line: usize, end_col: usize) -> Option<usize> {
    use SymbolKind as K;
    if !matches!(kind, K::Function | K::Method | K::Library | K::Struct | K::Interface | K::Module | K::Namespace | K::Class | K::Enum) {
        return None;
    }
    match language {
        Language::Jass => jass.and_then(|b| jass_end(b, kind, line)).or_else(|| braces(lines, line, end_col)),
        Language::Zinc | Language::AngelScript => braces(&lines, line, end_col),
        Language::Lua => lua(&lines, line, end_col),
        _ => None,
    }
}

/// A JASS declaration's block, of `kind` opened at `line`: its end.
fn jass_end(blocks: &[Block], kind: SymbolKind, line: usize) -> Option<usize> {
    let opener = match kind {
        SymbolKind::Function => "function",
        SymbolKind::Method => "method",
        SymbolKind::Library => "library",
        SymbolKind::Namespace => "scope",
        SymbolKind::Struct => "struct",
        SymbolKind::Interface => "interface",
        SymbolKind::Module => "module",
        _ => return None,
    };
    blocks.iter().find(|b| b.line == line && b.opener == opener)?.end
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
pub fn folds(text: &str, language: Language, dialect: jass_rs::Dialect) -> Vec<(usize, usize)> {
    let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
    let jass = (language == Language::Jass).then(|| jass_rs::blocks::blocks(text, dialect));
    folds_in(&lines, language, jass.as_deref())
}

fn folds_in(lines: &[&str], language: Language, jass: Option<&[Block]>) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut push = |a: usize, b: usize| {
        if b > a + 1 {
            out.push((a, b));
        }
    };
    match language {
        Language::Jass => {
            for (a, b) in parser_rs::blocks::folds(jass.unwrap_or_default()) {
                push(a, b);
            }
            brace_folds(lines, &mut push);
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
