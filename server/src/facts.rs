//! What a file of code gives the checks that ask the whole project
//! (`Workspace::check_unused`: what nothing uses, what's the same as
//! another's, what only passes its parameters on): found once per file,
//! when first asked after its analysis, so an edit finds it again for the
//! file edited alone.

use crate::analysis;
use crate::document::{Document, Language};
use crate::project::Project;
use jass_rs::ast::TopLevel;
use parser_rs::{Occurrence, Span, SymbolKind};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct Facts {
    /// How many references it has to each name (`Occurrence::symbol_name`).
    pub refs: HashMap<String, usize>,
    /// The names as its references write them.
    pub names: HashSet<String>,
    /// The functions and natives it declares.
    pub functions: HashSet<String>,
    /// The words of its strings.
    pub words: HashSet<String>,
    /// Its `ExecuteFunc` calls.
    pub executes: Vec<jass_rs::execute::Call>,
    /// The values it gives globals (`jass_rs::execute::assignments`):
    /// what an `ExecuteFunc` of a global may call.
    pub assigned: Vec<(String, Option<String>)>,
    /// Its functions others can call that only pass their parameters on.
    pub wrappers: Vec<jass_rs::fix::Wrapper>,
    /// Its functions at the top: name and where the name is.
    pub top: Vec<(String, Span)>,
    /// Those that can be the same as another: what they do (the same for
    /// the same), line, name.
    pub bodies: Vec<(String, usize, String)>,
    /// Those doing one thing that it calls itself: name, line.
    pub inline: Vec<(String, usize)>,
    /// The lines of the functions it declares with parameters (in
    /// libraries and static ifs too): `ExecuteFunc` can't call those.
    pub with_params: HashSet<usize>,
}

impl Facts {
    pub fn of(doc: &Document, settings: Option<&Project>, symbols: &[Occurrence], literals: &[parser_rs::Literal], program: Option<&jass_rs::Program>) -> Facts {
        let mut f = Facts::default();
        for o in symbols {
            if o.declaration {
                if matches!(o.kind, SymbolKind::Function | SymbolKind::Native) {
                    f.functions.insert(o.symbol_name().to_string());
                }
                continue;
            }
            *f.refs.entry(o.symbol_name().to_string()).or_default() += 1;
            f.names.insert(o.name.clone());
        }
        for l in literals {
            f.words.extend(words(&l.text).map(String::from));
        }
        let Some(p) = program else { return f };
        f.executes = jass_rs::execute::calls(p);
        f.assigned = jass_rs::execute::assignments(p);
        // A struct's methods as the build names them: `ExecuteFunc("s__S_m")`.
        f.functions.extend(jass_rs::execute::lowered(p));
        with_params(&p.items, &mut f.with_params);
        if doc.language != Language::Jass {
            return f;
        }
        f.wrappers = jass_rs::fix::wrappers_of(&p.items, &doc.text);
        let lines: Vec<&str> = doc.text.lines().collect();
        for item in &p.items {
            let TopLevel::Function(fun) = item else { continue };
            let (name, line) = (&fun.sig.name, fun.sig.line);
            let Some(at) = lines.get(line.wrapping_sub(1)) else { continue };
            let Some(range) = crate::workspace::name_in_line(at, line, name) else { continue };
            f.top.push((name.clone(), Span::new(line, range.start.character as usize + 1, line, range.end.character as usize + 1)));
        }
        f.bodies = bodies(doc, settings, p);
        let called = jass_rs::inline::called(p);
        for name in jass_rs::inline::inlinable(p).into_iter().filter(|n| called.contains(n)) {
            let line = p.items.iter().find_map(|i| match i {
                TopLevel::Function(f) if f.sig.name == name => Some(f.sig.line),
                _ => None,
            });
            if let Some(line) = line {
                f.inline.push((name, line));
            }
        }
        f
    }
}

/// The lines of the functions of `items` that take parameters.
fn with_params(items: &[TopLevel], out: &mut HashSet<usize>) {
    for item in items {
        match item {
            TopLevel::Function(f) if !f.sig.params.is_empty() => {
                out.insert(f.sig.line);
            }
            TopLevel::Library(l) => with_params(&l.items, out),
            TopLevel::StaticIf { .. } => {
                for i in item.static_if_items() {
                    with_params(std::slice::from_ref(i), out);
                }
            }
            _ => {}
        }
    }
}

/// The names in JASS text (its identifiers, its strings' words).
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// What each function at the top does: its parameters' types and value's,
/// and its body's tokens, the parameters by their place; not an empty one,
/// nor one naming itself, nor `main` or `config`.
fn bodies(doc: &Document, settings: Option<&Project>, p: &jass_rs::Program) -> Vec<(String, usize, String)> {
    let mut out = Vec::new();
    let dialect = analysis::jass_dialect(doc, settings);
    let lines: Vec<&str> = parser_rs::lines::lines(&doc.text).collect();
    for item in &p.items {
        let TopLevel::Function(f) = item else { continue };
        let name = &f.sig.name;
        if name == "main" || name == "config" {
            continue;
        }
        // Its lines after the header, up to `endfunction` (the
        // program's lines the text's: not an expansion's, cJass's).
        if !lines.get(f.sig.line.wrapping_sub(1)).is_some_and(|l| l.contains("function") && l.contains(name.as_str())) {
            continue;
        }
        let Some(end) = (f.sig.line + 1..=lines.len()).find(|&l| lines[l - 1].trim_start().starts_with("endfunction")) else { continue };
        let body = lines[f.sig.line..end - 1].join("\n");
        let toks = parser_rs::tokenize_lossy(&body, dialect.spec()).tokens;
        let params: Vec<&str> = f.sig.params.iter().map(|p| p.name.as_str()).collect();
        let mut key = format!("{:?} {:?}\n", f.sig.params.iter().map(|p| &p.type_name).collect::<Vec<_>>(), f.sig.returns);
        let mut any = false;
        let mut own = false;
        for t in &toks {
            let k = match &t.kind {
                parser_rs::TokenKind::Eof => continue,
                parser_rs::TokenKind::Ident(n) if n == name => {
                    own = true;
                    break;
                }
                parser_rs::TokenKind::Ident(n) => match params.iter().position(|p| p == n) {
                    Some(i) => format!("${i}"),
                    None => format!("{:?}", t.kind),
                },
                other => format!("{other:?}"),
            };
            any = true;
            key.push_str(&k);
            key.push(' ');
        }
        if any && !own {
            out.push((key, f.sig.line, name.clone()));
        }
    }
    out
}
