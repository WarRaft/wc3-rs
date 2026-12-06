//! The base of the game's natives and functions: jassdoc's files
//! (`common.j`, `Blizzard.j`, `common.ai` with a doc comment above each
//! declaration) read from a folder of the user's own copy, each
//! declaration's comment by its name.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use jass_rs::doc::{Doc, comment_above, parse};

/// The files read, in this order (a name in a later one isn't taken
/// again).
pub const FILES: [&str; 3] = ["common.j", "Blizzard.j", "common.ai"];

/// The doc comments of a folder's declarations, by name.
#[derive(Debug, Clone, Default)]
pub struct Base {
    pub folder: PathBuf,
    /// A declaration's name → its comment's text, the file and line (from
    /// 1) it's declared on.
    comments: HashMap<String, (String, &'static str, usize)>,
}

impl Base {
    /// Reads `folder`'s files ([`FILES`]); a file missing is skipped.
    pub fn load(folder: &Path) -> Base {
        let mut base = Base { folder: folder.to_path_buf(), comments: HashMap::new() };
        for file in FILES {
            let Ok(text) = std::fs::read_to_string(folder.join(file)) else { continue };
            base.add(file, &text);
        }
        base
    }

    /// Takes the declarations of `text` (a file of `FILES`).
    pub fn add(&mut self, file: &'static str, text: &str) {
        for (i, line) in parser_rs::lines::lines(text).enumerate() {
            let Some(name) = declared(line) else { continue };
            if self.comments.contains_key(name) {
                continue;
            }
            if let Some(c) = comment_above(text, i + 1) {
                self.comments.insert(name.to_string(), (c, file, i + 1));
            }
        }
    }

    /// How many declarations have a comment.
    pub fn len(&self) -> usize {
        self.comments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.comments.is_empty()
    }

    /// `name`'s doc comment, read: this folder's, else the site's base
    /// built in (`jass_rs::declarations`, so the editor needs no network).
    pub fn get(&self, name: &str) -> Option<Doc> {
        self.comments.get(name).map(|(c, _, _)| parse(c)).or_else(|| bundled(name))
    }

    /// The file and line `name` is declared on.
    pub fn place(&self, name: &str) -> Option<(&'static str, usize)> {
        self.comments.get(name).map(|(_, f, l)| (*f, *l))
    }
}

/// `name`'s doc comment in the site's base built in.
pub fn bundled(name: &str) -> Option<Doc> {
    let all = jass_rs::declarations::DECLARATIONS;
    let i = all.binary_search_by(|(n, _, _)| (*n).cmp(name)).ok()?;
    Some(parse(all[i].2)).filter(|d| !d.is_empty())
}

/// The name `line` declares: a native's, a function's, a global's or a
/// type's (`constant native X`, `function X takes`, `type x extends`,
/// `constant integer X = ...`).
fn declared(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    let mut first = words.next()?;
    if first == "constant" {
        first = words.next()?;
        if first != "native" {
            // A constant global: `constant <type> <name> = ...`.
            return words.next();
        }
    }
    match first {
        "native" | "function" | "type" => words.next(),
        _ => None,
    }
}

#[cfg(test)]
#[path = "jassdoc.test.rs"]
mod tests;
