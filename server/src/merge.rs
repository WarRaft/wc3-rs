//! A file of code's `main` and `config` beside what a build makes of the
//! map's files (a map's deprotected script has both, the build's written
//! into them): two texts for a diff, each with what it calls of the
//! map's part put in (`InitCustomTeams`, `CreateAllUnits` ...: World
//! Editor's functions, the build's own), so they compare line by line
//! whatever order the calls were in. The left one, the code's, is edited
//! (what the build does taken out, anything added), then [`apply`] puts
//! it back into the file: its `main` and `config` replaced, the functions
//! put into them taken out, what was added kept.

use std::collections::{HashMap, HashSet};

use jass_rs::ast::{Stmt, TopLevel};

/// The first line of each text, said in neither file: what the two are.
pub const LEFT_HEAD: &str = "// wc3 merge: your main and config, what they call of the map's part put in. Take out what the build does (on the right), keep or add the rest, then Apply.";
pub const RIGHT_HEAD: &str = "// wc3 merge: what the build puts into main and config, made of the map's files, what they call put in the same way.";

/// The names of World Editor's script's functions of the map's part (what
/// its `main` and `config` call), which a build makes of the map's files
/// when it has them: put into `main` and `config` for the diff.
fn world_editor(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "InitGlobals",
        "InitSounds",
        "CreateRegions",
        "CreateCameras",
        "CreateAllUnits",
        "CreateAllItems",
        "CreateAllDestructables",
        "CreateNeutralHostile",
        "CreateNeutralPassive",
        "CreateNeutralPassiveBuildings",
        "CreateNeutralHostileBuildings",
        "CreatePlayerBuildings",
        "CreatePlayerUnits",
        "InitUpgrades",
        "InitTechTree",
        "InitRandomGroups",
        "InitCustomPlayerSlots",
        "InitCustomTeams",
        "InitAllyPriorities",
        "InitCustomTriggers",
        "RunInitializationTriggers",
    ];
    let numbered = ["CreateBuildingsForPlayer", "CreateUnitsForPlayer", "InitUpgrades_Player", "InitTechTree_Player"];
    NAMES.contains(&name) || numbered.iter().any(|p| name.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// A local of a function: its line (1-based), name, type, whether it's
/// an array, given a value, written with `local`.
#[derive(Debug, Clone)]
struct Local {
    line: usize,
    name: String,
    ty: String,
    array: bool,
    init: bool,
    keyword: bool,
}

/// A function of a text: its lines (1-based, `sig` its `function` line,
/// `end` its `endfunction`'s), its locals, its calls of nothing.
#[derive(Debug, Clone)]
struct Func {
    name: String,
    sig: usize,
    end: usize,
    locals: Vec<Local>,
    /// `call F()` statements at its top: line, name.
    calls: Vec<(usize, String)>,
    /// Whether it takes or returns anything, or returns early: not put in.
    plain: bool,
}

/// The functions at the top of `text` (read as jass-vm reads it: either
/// way of writing), in order; `None` when it doesn't parse.
fn functions(text: &str) -> Option<Vec<Func>> {
    let program = jass_rs::parse_with(text, jass_rs::Dialect::JassVm).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    fn has_return(body: &[Stmt]) -> bool {
        body.iter().any(|s| match s {
            Stmt::Return { .. } => true,
            Stmt::If { branches, else_branch, .. } => branches.iter().any(|(_, b)| has_return(b)) || else_branch.as_deref().is_some_and(has_return),
            Stmt::Loop { body, .. } => has_return(body),
            _ => false,
        })
    }
    let mut out = Vec::new();
    for item in &program.items {
        let TopLevel::Function(f) = item else { continue };
        let sig = f.sig.line;
        let end = (sig..=lines.len()).find(|&l| lines[l - 1].trim_start().starts_with("endfunction"))?;
        let mut locals = Vec::new();
        let mut calls = Vec::new();
        for st in &f.body {
            match st {
                Stmt::Local { name, type_name, is_array, initializer, line, keyword } => {
                    locals.push(Local { line: *line, name: name.clone(), ty: type_name.clone(), array: *is_array, init: initializer.is_some(), keyword: *keyword })
                }
                Stmt::Call { name, args, line, .. } if args.is_empty() => calls.push((*line, name.clone())),
                _ => {}
            }
        }
        let plain = f.sig.params.is_empty() && f.sig.returns.is_none() && !has_return(&f.body);
        out.push(Func { name: f.sig.name.clone(), sig, end, locals, calls, plain });
    }
    Some(out)
}

/// What [`put_in`] makes: the locals declared at the top, the body.
#[derive(Default)]
struct Inlined {
    /// Each local by name: its type.
    declared: HashMap<String, String>,
    top: Vec<String>,
    body: Vec<String>,
    /// The functions put in, in order.
    used: Vec<String>,
}

/// The lines of `f` (between its signature and `endfunction`) into `out`,
/// as written, but each call of a plain function `put` names (once) put
/// in its place: its lines the same way, its locals declared at the top
/// (one already declared of the same type: that one; of another: renamed)
/// and given their values where they were.
fn put_in(f: &Func, own_locals: bool, by_name: &HashMap<&str, &Func>, lines: &[&str], put: &dyn Fn(&str) -> bool, out: &mut Inlined) {
    let mut renames: Vec<(String, String)> = Vec::new();
    if !own_locals {
        for l in &f.locals {
            let name = match out.declared.get(&l.name) {
                Some(t) if *t == l.ty => continue,
                Some(_) => {
                    let mut new = format!("{}_{}", l.name, f.name);
                    while out.declared.contains_key(&new) {
                        new.push('_');
                    }
                    renames.push((l.name.clone(), new.clone()));
                    new
                }
                None => l.name.clone(),
            };
            out.declared.insert(name.clone(), l.ty.clone());
            let array = if l.array { " array" } else { "" };
            out.top.push(format!("    {}{}{array} {name}", if l.keyword { "local " } else { "" }, l.ty));
        }
    }
    let rename = |s: &str| renames.iter().fold(s.to_string(), |acc, (a, b)| replace_word(&acc, a, b));
    let calls: HashMap<usize, &str> = f.calls.iter().map(|(l, n)| (*l, n.as_str())).collect();
    for k in f.sig + 1..f.end {
        let text = lines[k - 1];
        if !own_locals && let Some(l) = f.locals.iter().find(|l| l.line == k) {
            // Its value given where it was.
            if l.init && let Some(eq) = text.find('=') {
                let indent: String = text.chars().take_while(|c| c.is_whitespace()).collect();
                let name = renames.iter().find(|(a, _)| *a == l.name).map_or(l.name.as_str(), |(_, b)| b.as_str());
                out.body.push(format!("{indent}{}{name} = {}", if l.keyword { "set " } else { "" }, rename(text[eq + 1..].trim())));
            }
            continue;
        }
        let callee = calls.get(&k).and_then(|n| by_name.get(n)).filter(|c| c.plain && put(&c.name) && !out.used.contains(&c.name));
        match callee {
            Some(c) => {
                out.used.push(c.name.clone());
                put_in(c, false, by_name, lines, put, out);
            }
            None => out.body.push(rename(text)),
        }
    }
}

/// `f` with what it calls of `put` put in ([`put_in`]), and the names of
/// what was.
fn inlined(f: &Func, by_name: &HashMap<&str, &Func>, lines: &[&str], put: &dyn Fn(&str) -> bool) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut out = Inlined { declared: f.locals.iter().map(|l| (l.name.clone(), l.ty.clone())).collect(), ..Default::default() };
    put_in(f, true, by_name, lines, put, &mut out);
    (out.top, out.body, out.used)
}

/// `s` with the word `a` (an identifier) as `b`.
fn replace_word(s: &str, a: &str, b: &str) -> String {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(k) = rest.find(a) {
        let before = rest[..k].chars().next_back();
        let after = rest[k + a.len()..].chars().next();
        out.push_str(&rest[..k]);
        if before.is_some_and(is_word) || after.is_some_and(is_word) {
            out.push_str(a);
        } else {
            out.push_str(b);
        }
        rest = &rest[k + a.len()..];
    }
    out.push_str(rest);
    out
}

/// One function's text for the diff: its signature, then the locals put
/// in, then its body with what it calls put in.
fn written(sig: &str, top: &[String], body: &[String], end: &str) -> String {
    let mut out = format!("{sig}\n");
    for l in top.iter().chain(body) {
        out += l;
        out.push('\n');
    }
    out += end;
    out.push('\n');
    out
}

/// The two texts of the diff of the file of code `source` and the build's
/// map part (`made`, its functions in the game's JASS, `main` twice: its
/// part before the code, its part after), for its `main` and `config` in
/// the order the file has them. `Err` says why there's none.
pub fn views(source: &str, made: &str, made_names: &HashSet<String>) -> Result<(String, String), String> {
    let funcs = functions(source).ok_or("the file doesn't read")?;
    let lines: Vec<&str> = source.lines().collect();
    let by_name: HashMap<&str, &Func> = funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let entries: Vec<&Func> = funcs.iter().filter(|f| f.name == "main" || f.name == "config").collect();
    if entries.is_empty() {
        return Err("the file has no main and no config".into());
    }
    let put = |n: &str| made_names.contains(n) || world_editor(n);
    let built = functions(made).ok_or("the build's part doesn't read")?;
    let built_lines: Vec<&str> = made.lines().collect();
    let built_by_name: HashMap<&str, &Func> = built.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut left = format!("{LEFT_HEAD}\n");
    let mut right = format!("{RIGHT_HEAD}\n");
    for e in entries {
        let (top, body, _) = inlined(e, &by_name, &lines, &put);
        let (sig, end) = (lines[e.sig - 1], lines[e.end - 1]);
        left += &written(sig, &top, &body, end);
        // The build's: `main` its two parts, each with what it calls.
        let mut r_top = Vec::new();
        let mut r_body = Vec::new();
        for f in built.iter().filter(|f| f.name == e.name) {
            let (t, b, _) = inlined(f, &built_by_name, &built_lines, &|_| true);
            for x in t {
                if !r_top.contains(&x) {
                    r_top.push(x);
                }
            }
            r_body.extend(b);
        }
        // A line the same as one of the code's, as the code writes it
        // (`call` or not, `$80` or 128): the diff shows them alike.
        let mut theirs: HashMap<String, Vec<&str>> = HashMap::new();
        for l in top.iter().chain(&body) {
            if let Some(c) = canonical(l) {
                theirs.entry(c).or_default().push(l);
            }
        }
        let mut alike = |l: String| match canonical(&l).and_then(|c| theirs.get_mut(&c)).filter(|v| !v.is_empty()) {
            Some(v) => v.remove(0).to_string(),
            None => l,
        };
        let r_top: Vec<String> = r_top.into_iter().map(&mut alike).collect();
        let r_body: Vec<String> = r_body.into_iter().map(&mut alike).collect();
        right += &written(sig, &r_top, &r_body, end);
    }
    Ok((left, right))
}

/// `source` with the diff's left text `left` put back: its `main` and
/// `config` and the functions [`views`] put into them (called nowhere
/// else) taken out, `left` (but its first line) where the first of them
/// was: what was added to it (functions, globals) with it.
pub fn apply(source: &str, left: &str, made_names: &HashSet<String>) -> Result<String, String> {
    let funcs = functions(source).ok_or("the file doesn't read")?;
    let lines: Vec<&str> = source.lines().collect();
    let by_name: HashMap<&str, &Func> = funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let entries: Vec<&Func> = funcs.iter().filter(|f| f.name == "main" || f.name == "config").collect();
    let Some(first) = entries.iter().map(|f| f.sig).min() else { return Err("the file has no main and no config".into()) };
    let put = |n: &str| made_names.contains(n) || world_editor(n);
    // What was put in: gone with them, unless something else calls it.
    let used: Vec<String> = entries.iter().flat_map(|e| inlined(e, &by_name, &lines, &put).2).collect();
    let words = word_counts(source);
    let mut gone: Vec<(usize, usize)> = entries.iter().map(|f| (f.sig, f.end)).collect();
    for name in &used {
        let f = by_name[name.as_str()];
        // Its declaration and the one call put in.
        if words.get(name.as_str()).copied().unwrap_or(0) <= 2 {
            gone.push((f.sig, f.end));
        }
    }
    let left: String = left.lines().filter(|l| !l.starts_with("// wc3 merge:")).map(|l| format!("{l}\n")).collect();
    let mut out = String::with_capacity(source.len());
    for (k, l) in source.split_inclusive('\n').enumerate() {
        let n = k + 1;
        if n == first {
            out += &left;
        }
        if gone.iter().any(|(a, b)| (*a..=*b).contains(&n)) {
            continue;
        }
        out += l;
    }
    Ok(out)
}

/// How many times each identifier is in `text`'s code.
fn word_counts(text: &str) -> HashMap<String, usize> {
    let lexed = parser_rs::tokenize_lossy(text, jass_rs::Dialect::JassVm.spec());
    let mut out = HashMap::new();
    for t in &lexed.tokens {
        if let jass_rs::token::TokenKind::Ident(s) = &t.kind {
            *out.entry(s.clone()).or_default() += 1;
        }
    }
    out
}

/// A line of JASS as its tokens say it, however written: `call`, `set`,
/// `local` left out, numbers by their values (`$80` is 128, `4928.` is
/// 4928.0). `None` for a line of no tokens.
pub fn canonical(line: &str) -> Option<String> {
    use jass_rs::token::{Kw, TokenKind};
    let lexed = parser_rs::tokenize_lossy(line, jass_rs::Dialect::JassVm.spec());
    let mut toks: Vec<&TokenKind> = lexed.tokens.iter().map(|t| &t.kind).filter(|k| !matches!(k, TokenKind::Eof)).collect();
    if matches!(toks.first(), Some(TokenKind::Keyword(Kw::Call | Kw::Set | Kw::Local))) {
        toks.remove(0);
    }
    if toks.is_empty() {
        return None;
    }
    let words: Vec<String> = toks
        .iter()
        .map(|k| match k {
            TokenKind::Int(v) => v.to_string(),
            TokenKind::Real(v) => format!("{v:?}"),
            TokenKind::Str(s) => format!("{s:?}"),
            TokenKind::Ident(s) => s.clone(),
            TokenKind::Keyword(k) => k.to_string(),
            TokenKind::Punct(p) => p.to_string(),
            _ => String::new(),
        })
        .collect();
    Some(words.join(" "))
}

