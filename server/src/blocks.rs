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

use crate::document::Language;
use parser_rs::SymbolKind;

/// The last line (1-based) of the block declared at `line` by the name
/// ending at codepoint column `end_col` (1-based, exclusive).
pub fn end_line(text: &str, language: Language, kind: SymbolKind, name: &str, line: usize, end_col: usize) -> Option<usize> {
    use SymbolKind as K;
    if !matches!(kind, K::Function | K::Method | K::Library | K::Struct | K::Interface | K::Module | K::Namespace | K::Class | K::Enum) {
        return None;
    }
    let lines: Vec<&str> = parser_rs::lines::lines(text).collect();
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

#[cfg(test)]
#[path = "blocks.test.rs"]
mod tests;
