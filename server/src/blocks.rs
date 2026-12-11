//! A file's blocks, by its language's crate, all one model
//! (`parser_rs::blocks`): `jass_rs::blocks` (JASS's words and cJass's
//! `{ }`), `zinc_rs::blocks`, `as_rs::blocks` (`{ }`), `lua_rs::blocks`
//! (`function` ... `end`, `repeat` ... `until`). From them: where a
//! declaration's block ends (outline, sticky scroll), what folds, what
//! function a line is in; what a line break closes is the crates'
//! `close_after` (`index.rs`, query `close`). Worked out by tokens, so a
//! file that doesn't parse has them too.
//!
//! A declaration's block: JASS's the word block on its line of its kind
//! (`function` ... `endfunction`); a `{ }` one's the `{` its statement
//! has after the name (`parser_rs::blocks::body`: none for a prototype,
//! `function f();`); Lua's the `function` on its line.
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
    /// The blocks a line break closes ([`closing`]): the crates'
    /// `close_after` read them here, not worked out again a keystroke.
    pub closing: Vec<Block>,
}

impl Blocks {
    /// The blocks of `text` (version `version`), its declarations' among
    /// `symbols` (its analysis').
    pub fn of(text: &str, language: Language, dialect: jass_rs::Dialect, version: i32, symbols: &[Occurrence]) -> Blocks {
        let found = Found::of(text, language, dialect);
        let ends = symbols
            .iter()
            .filter(|o| o.declaration)
            .filter_map(|o| found.end(o.kind, o.line, o.end_col).map(|end| ((o.line, o.col), end)))
            .collect();
        let folds = found.folds(text, language);
        Blocks { version, ends, folds, closing: found.closing() }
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

/// A file's blocks by its language: its words' and its `{ }`.
struct Found {
    language: Language,
    words: Vec<Block>,
    braces: Vec<Block>,
}

impl Found {
    fn of(text: &str, language: Language, dialect: jass_rs::Dialect) -> Found {
        let (words, braces) = match language {
            Language::Jass => (jass_rs::blocks::blocks(text, dialect), jass_rs::blocks::braces(text)),
            Language::Zinc => (Vec::new(), zinc_rs::blocks::blocks(text)),
            Language::AngelScript => (Vec::new(), as_rs::blocks::blocks(text)),
            Language::Lua => (lua_rs::blocks::blocks(text), Vec::new()),
            _ => (Vec::new(), Vec::new()),
        };
        Found { language, words, braces }
    }

    /// The last line of the block of a declaration of `kind` whose name
    /// is at `line` and ends at codepoint column `end_col`.
    fn end(&self, kind: SymbolKind, line: usize, end_col: usize) -> Option<usize> {
        use SymbolKind as K;
        if !matches!(kind, K::Function | K::Method | K::Library | K::Struct | K::Interface | K::Module | K::Namespace | K::Class | K::Enum) {
            return None;
        }
        let word = |opener: &str| self.words.iter().find(|b| b.line == line && b.opener == opener).and_then(|b| b.end);
        let brace = || parser_rs::blocks::body(&self.braces, line, end_col).and_then(|b| b.end);
        match self.language {
            Language::Jass => {
                let opener = match kind {
                    K::Function => "function",
                    K::Method => "method",
                    K::Library => "library",
                    K::Namespace => "scope",
                    K::Struct => "struct",
                    K::Interface => "interface",
                    K::Module => "module",
                    _ => "",
                };
                word(opener).or_else(brace)
            }
            Language::Lua => word("function"),
            _ => brace(),
        }
    }

    /// The blocks a line break closes: a keyword language's words (JASS,
    /// Lua), a `{ }` one's braces (Zinc, AngelScript).
    fn closing(self) -> Vec<Block> {
        if self.words.is_empty() { self.braces } else { self.words }
    }

    /// What folds ([`folds`]).
    fn folds(&self, text: &str, language: Language) -> Vec<(usize, usize)> {
        let mut out = parser_rs::blocks::folds(&self.words);
        out.extend(parser_rs::blocks::folds(&self.braces));
        let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
        comment_folds(&lines, language == Language::Lua, &mut |a, b| {
            if b > a + 1 {
                out.push((a, b));
            }
        });
        out.sort();
        out.dedup();
        out
    }
}

/// The last line (1-based) of the block declared at `line` by the name
/// ending at codepoint column `end_col` (1-based, exclusive). (JASS read
/// as vJASS.)
pub fn end_line(text: &str, language: Language, kind: SymbolKind, line: usize, end_col: usize) -> Option<usize> {
    Found::of(text, language, jass_rs::Dialect::VJass).end(kind, line, end_col)
}

/// The blocks of `text` a line break closes (`Blocks::closing`, for a
/// text changed since its analysis).
pub fn closing(text: &str, language: Language, dialect: jass_rs::Dialect) -> Vec<Block> {
    Found::of(text, language, dialect).closing()
}

/// The blocks of `text` that fold, each its first line and its closer's
/// (1-based: what folds is between, the closer stays shown; an `if`'s
/// part's closer its `elseif` / `else`): its blocks
/// (`parser_rs::blocks::folds`), and a `/* */` comment over lines.
/// Nothing between: none.
pub fn folds(text: &str, language: Language, dialect: jass_rs::Dialect) -> Vec<(usize, usize)> {
    Found::of(text, language, dialect).folds(text, language)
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
