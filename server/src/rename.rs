//! Renaming a symbol: every occurrence the index finds (see `index`), in
//! every file of the project, open or not. Refused, with the reason, when
//! the rename can't be done safely:
//!
//! - **nothing to rename**: no symbol under the cursor;
//! - **not declared**: the symbol has no declaration anywhere (`print`);
//! - **ambiguous member**: a field or method of several structs that
//!   aren't one another's (two structs' `x`), gathered by its name where
//!   the use's struct isn't told (after a call); one told, or a member
//!   of one line of structs (an interface's and its implementation), is
//!   renamed;
//! - **invalid name**: not a plain name in every language the symbol is
//!   used in. Each language's own lexer decides (a keyword doesn't lex as
//!   a name), plus JASS and Zinc names start with a letter and JASS
//!   names don't end with `_`;
//! - **conflict**: the new name is already declared in the same scope
//!   (for a project-wide name, the same namespace);
//! - **in a read-only map**: an occurrence is in a file inside a map
//!   that can't be written (see `mapfs`). Files in other maps are renamed
//!   like any; the editor asks before changing a map;
//! - **World Editor's**: a trigger's `InitTrig_<name>` in the custom
//!   script (`war3map.wct`), which World Editor's script calls by the
//!   trigger's name: the trigger is renamed instead.
//!
//! What's never touched, and never stops a rename (user, 2026-12-11: no
//! prefixes for our natives, a name's clash is settled by renaming): the
//! natives' declarations (the game's, ours: jass-vm's, UjAPI's) and the
//! game's scripts (`common.j`, `Blizzard.j` ...; see `workspace`). Only
//! the project's occurrences are renamed:
//!
//! - **the project's own symbol**, even of a native's or a game
//!   function's name (a function `CreateText` of the project, which our
//!   native of the name came after): its declaration and every use in the
//!   project; the native and the game's uses stay;
//! - **a native or a game's function** (no declaration of the project):
//!   its uses in the project, redirected (a hook: `CreateUnit` renamed
//!   `CreateUnitHook`, the native as it was). The new name may be declared
//!   already (the hook written first); its own body's uses aren't
//!   redirected, which would make it call itself.
//!
//! A map's `war3map.j` is strict JASS, a whole program apart (see
//! `Project::is_compiled`): a rename in it changes it alone (a hotfix,
//! lost on the next build), and one elsewhere never reaches it.
//!
//! An AngelScript class is renamed with its constructors and destructor,
//! which are members named like it; renaming a constructor renames its
//! class.

use parser_rs::{LexSpec, Occurrence, Scope, SymbolKind, TokenKind};

use crate::document::{Document, Language, Position};
use crate::index::{at, matches, Answer, Out};
use crate::map;
use crate::workspace::Workspace;

/// Whether the name under the cursor can be renamed: its location and
/// current name (a constructor's is its class's), or why not.
pub fn prepare(ws: &Workspace, id: &str, pos: Position) -> Answer {
    if let Err(why) = plan(ws, id, pos) {
        return refused(why);
    }
    let mut out = Out::default();
    if let (Some((doc, _)), Some(o)) = (ws.file(id), at(ws, id, pos)) {
        let found = plan(ws, id, pos).unwrap_or_default();
        out.push(id, doc, &own_part(o, &found));
    }
    out.finish()
}

/// `o` as a rename replaces it: a vJASS public name written as it's known
/// outside its library (`Lib_Start`) its own part alone (`Start`), its
/// library's `Lib_` kept; any other as it is.
fn own_part(o: &Occurrence, found: &[Found]) -> Occurrence {
    let Some(decl) = found.iter().map(|f| f.2).find(|d| d.declaration && d.public.as_deref() == Some(o.name.as_str())) else {
        return o.clone();
    };
    let prefix = o.name.chars().count() - decl.name.chars().count();
    Occurrence { name: decl.name.clone(), col: o.col + prefix, ..o.clone() }
}

/// Every occurrence to replace with `new_name`, or why not.
pub fn rename(ws: &Workspace, id: &str, pos: Position, new_name: &str) -> Answer {
    rename_freeing(ws, id, pos, new_name, &[])
}

/// [`rename`] among others made at once: a declaration in `freed` (file,
/// line, column: one renamed too) frees its name, so `a` → `b` with `b` →
/// `c` (or `a` and `b` swapped) clashes with nothing.
pub fn rename_freeing(ws: &Workspace, id: &str, pos: Position, new_name: &str, freed: &[(&str, usize, usize)]) -> Answer {
    let found = match plan(ws, id, pos) {
        Ok(found) => found,
        Err(why) => return refused(why),
    };
    let Some(target) = at(ws, id, pos) else { return Answer::default() };
    if new_name == target.name {
        return Answer::default();
    }
    // A native's or a game function's uses, redirected: the project's own
    // symbol of the name stays declared; none of its own body's uses.
    let redirect = !found.iter().any(|f| f.2.declaration);
    let target = found.iter().find(|f| f.2.declaration).map_or(target, |f| f.2);
    let mut languages: Vec<Language> = found.iter().map(|f| f.1.language).collect();
    languages.dedup();
    if let Err(why) = valid_name(new_name, &languages) {
        return refused(why);
    }
    let mut found = found;
    if redirect {
        if let Some((file, o)) = conflict(ws, id, target, new_name, freed) {
            found.retain(|f| f.0 != file || !within(ws, file, o, f.2.line));
        }
        if found.is_empty() {
            return refused(format!("`{}` is used in the project only inside `{new_name}`: nothing to redirect.", target.name));
        }
    } else if let Some((file, o)) = conflict(ws, id, target, new_name, freed) {
        return refused(format!(
            "`{new_name}` is already declared in {}:{}.",
            file_name(file),
            o.line
        ));
    }
    let mut out = Out::default();
    for (file, doc, o) in &found {
        out.push(file, doc, &own_part(o, &found));
    }
    out.finish()
}

fn refused(why: String) -> Answer {
    Answer { locations: Vec::new(), text: why }
}

type Found<'a> = (&'a str, &'a Document, &'a Occurrence);

/// Every occurrence the rename would replace, if it can be renamed.
fn plan<'a>(ws: &'a Workspace, id: &'a str, pos: Position) -> Result<Vec<Found<'a>>, String> {
    let Some(mut target) = at(ws, id, pos) else {
        return Err("There's no symbol here to rename.".into());
    };
    // A constructor or destructor stands for its class.
    if target.scope == Scope::Member
        && let Some(class) = declarations(ws, id, |o| o.kind == SymbolKind::Class && o.name == target.name).next()
    {
        target = class.2;
    }
    let mut found = matches(ws, id, target);
    if target.kind == SymbolKind::Class {
        let name = target.name.clone();
        found.extend(declarations(ws, id, move |o| {
            o.scope == Scope::Member && o.kind == SymbolKind::Method && o.name == name
        }));
    }
    let decls: Vec<&Found> = found.iter().filter(|f| f.2.declaration).collect();
    if decls.is_empty() {
        return Err(format!("`{}` isn't declared anywhere, so it can't be renamed.", target.name));
    }
    // Never touched: the game's files, the natives' declarations. The
    // project's own declaration of the name, if any, is what's renamed.
    let untouched = |f: &Found| ws.is_game(f.0) || (f.2.declaration && f.2.kind == SymbolKind::Native);
    let decls: Vec<Found> = decls.into_iter().filter(|f| !untouched(f)).copied().collect();
    // A data format's name of the game's (an FDF frame): no hook to
    // redirect to, its uses would name nothing.
    if decls.is_empty() && target.scope == Scope::Data {
        return Err(format!("`{}` is the game's: it can't be renamed.", target.name));
    }
    found.retain(|f| !untouched(f));
    if found.is_empty() {
        return Err(format!("`{}` isn't used in this project: nothing to rename.", target.name));
    }
    let mut checked = Vec::new();
    for (archive, name) in found.iter().filter_map(|f| map::split(f.1.path.as_deref()?)) {
        if checked.contains(&archive) {
            continue;
        }
        checked.push(archive);
        if let Some(reason) = crate::mapfs::readonly(archive) {
            return Err(format!(
                "`{}` is used in {name} inside {}, which can't be changed ({reason}), so it can't be renamed.",
                target.name,
                archive.file_name().and_then(|n| n.to_str()).unwrap_or_default(),
            ));
        }
    }
    if let Some(trigger) = target.name.strip_prefix("InitTrig_")
        && decls.iter().any(|f| f.1.path.as_deref().is_some_and(crate::customtext::is_custom_text_file))
    {
        return Err(format!(
            "`{}` is what World Editor's script calls for the trigger `{trigger}`: rename the trigger instead, \
             and its `InitTrig_` and `gg_trg_` follow.",
            target.name
        ));
    }
    // Declared more than once: one member (an interface's method and a
    // struct's implementing it, a stub and its override) is renamed
    // together; members of structs apart, gathered by their name (a use's
    // struct not told), aren't.
    if target.scope == Scope::Member && decls.len() > 1 {
        let types = ws.types_seen(id);
        let owners: Vec<Option<String>> = decls.iter().map(|f| jass_rs::names::member_owner(&types, &f.2.namespace, &f.2.name)).collect();
        let one = owners.iter().all(|a| a.as_ref().is_some_and(|a| owners.iter().all(|b| b.as_ref().is_some_and(|b| jass_rs::names::related_owners(&types, a, b)))));
        if !one {
            let places: Vec<String> = decls.iter().map(|f| format!("{}:{}", file_name(f.0), f.2.line)).collect();
            return Err(format!(
                "`{}` is declared {} times ({}), members of structs that aren't one another's, \
                 and what this use is of isn't told: rename it where it's declared, or where its struct is told.",
                target.name,
                decls.len(),
                places.join(", ")
            ));
        }
    }
    Ok(found)
}

/// Is line `line` of `file` inside the function `decl` declares (its
/// block, `blocks::Blocks`)?
fn within(ws: &Workspace, file: &str, decl: &Occurrence, line: usize) -> bool {
    ws.blocks(file).and_then(|b| b.end(decl)).is_some_and(|end| decl.line <= line && line <= end)
}

/// Every declaration `id` sees (see `Workspace::scope`) matching `keep`.
fn declarations<'a>(ws: &'a Workspace, id: &str, keep: impl Fn(&Occurrence) -> bool + 'a) -> impl Iterator<Item = Found<'a>> + 'a {
    ws.scope(id)
        .flat_map(|(id, doc, symbols)| symbols.iter().map(move |o| (id, doc, o)))
        .filter(move |(_, _, o)| o.declaration && keep(o))
}

/// A declaration of `name` in the same scope as `target` (and, for a
/// project-wide one, the same namespace), if any.
fn conflict<'a>(ws: &'a Workspace, id: &str, target: &Occurrence, name: &str, freed: &[(&str, usize, usize)]) -> Option<(&'a str, &'a Occurrence)> {
    let scope = target.scope;
    ws.scope(id)
        .flat_map(|(file, _, symbols)| symbols.iter().map(move |o| (file, o)))
        .find(|(file, o)| {
            o.declaration
                && o.name == name
                && o.scope == scope
                && (!matches!(scope, Scope::Local(_)) || *file == id)
                && (scope != Scope::Project || o.namespace == target.namespace)
                && !freed.contains(&(*file, o.line, o.col))
        })
}

/// Is `name` a plain name in each of `languages`?
fn valid_name(name: &str, languages: &[Language]) -> Result<(), String> {
    let plain = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !plain {
        return Err(format!("`{name}` isn't a valid name: use letters, digits and `_`, not starting with a digit."));
    }
    for &language in languages {
        let Some(spec) = spec(language) else { continue };
        let starts_with_letter = name.starts_with(|c: char| c.is_ascii_alphabetic());
        if matches!(language, Language::Jass | Language::Zinc) && !starts_with_letter {
            return Err(format!("`{name}` isn't a valid {} name: it must start with a letter.", label(language)));
        }
        if language == Language::Jass && name.ends_with('_') {
            return Err(format!("`{name}` isn't a valid JASS name: it can't end with `_`."));
        }
        let lexed = parser_rs::tokenize_lossy(name, spec);
        // One name, then the end of input.
        let is_name = matches!(
            lexed.tokens.as_slice(),
            [t, end] if t.kind == TokenKind::Ident(name.to_string()) && end.kind == TokenKind::Eof
        );
        let reserved = language == Language::AngelScript && matches!(name, "this" | "super");
        if !is_name || reserved {
            return Err(format!("`{name}` is a keyword in {}.", label(language)));
        }
    }
    Ok(())
}

/// The lexer that decides what's a name. JASS is checked as vJASS, the
/// bigger keyword set, so a renamed name works in either dialect.
fn spec(language: Language) -> Option<&'static LexSpec> {
    match language {
        Language::Jass => Some(&jass_rs::lexer::VJASS_SPEC),
        Language::Zinc => Some(&zinc_rs::lexer::SPEC),
        Language::Lua => Some(&lua_rs::lexer::SPEC),
        Language::AngelScript => Some(&as_rs::lexer::SPEC),
        Language::Bni | Language::Slk | Language::Wts | Language::Txt2 | Language::Fdf | Language::Toc | Language::Mdl => None,
    }
}

fn label(language: Language) -> &'static str {
    match language {
        Language::Jass => "JASS",
        Language::Zinc => "Zinc",
        Language::Lua => "Lua",
        Language::AngelScript => "AngelScript",
        Language::Bni => "BNI",
        Language::Slk => "SLK",
        Language::Wts => "WTS",
        Language::Txt2 => "txt2",
        Language::Fdf => "FDF",
        Language::Toc => "TOC",
        Language::Mdl => "MDL",
    }
}

fn file_name(id: &str) -> &str {
    std::path::Path::new(id).file_name().and_then(|n| n.to_str()).unwrap_or(id)
}

#[cfg(test)]
#[path = "rename.test.rs"]
mod tests;
