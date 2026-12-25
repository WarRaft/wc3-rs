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
pub const LEFT_HEAD: &str = "// wc3 merge: your main and config, what they call put in. Red: on the right too, the build's or World Editor's: take it out, keep or add the rest, then Apply (your own InitGlobals, CreateAllUnits ... taken out whole are called again).";
pub const RIGHT_HEAD: &str = "// wc3 merge: main and config as World Editor's script would have them: the build's, made of the map's files, and your own of World Editor's it doesn't make, all put in.";

/// The names of World Editor's script's functions of the map's part (what
/// its `main` and `config` call), which a build makes of the map's files
/// when it has them: put into `main` and `config` for the diff.
pub(crate) fn world_editor(name: &str) -> bool {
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
    NAMES.contains(&name) || name.starts_with("InitTrig_") || numbered.iter().any(|p| name.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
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

/// The parts of World Editor's `main` before `InitBlizzard`, in its order.
const BEFORE_BLIZZARD: [&str; 9] = ["InitSounds", "CreateRegions", "CreateCameras", "InitUpgrades", "InitTechTree", "InitRandomGroups", "CreateAllDestructables", "CreateAllItems", "CreateAllUnits"];

/// The build's part (`made`) as World Editor's script would have it: the
/// file's own functions of World Editor's that the build doesn't make
/// (the map's files of them gone: a protected map's) called where World
/// Editor's `main` calls them (`InitSounds` ... before `InitBlizzard`,
/// `InitGlobals` after it, `InitCustomTriggers` before the triggers run),
/// and put after it, with the file's other functions of World Editor's
/// (`InitTrig_*` ...), to be put in.
fn as_world_editor(made: &str, funcs: &[Func], lines: &[&str], made_names: &HashSet<String>) -> String {
    let theirs = |n: &str| !made_names.contains(n) && funcs.iter().any(|f| f.name == n && f.plain);
    let call = |n: &str| format!("    call {n}()");
    let mut out: Vec<String> = Vec::new();
    let mains = made.lines().filter(|l| l.starts_with("function main ")).count();
    let mut main = 0;
    for l in made.lines() {
        if l.starts_with("function main ") {
            main += 1;
            out.push(l.to_string());
            // The last part: the triggers made before they run.
            if main == mains && main > 1 && theirs("InitCustomTriggers") {
                out.push(call("InitCustomTriggers"));
            }
            continue;
        }
        if main == 1 && l.trim() == "call InitBlizzard()" {
            out.extend(BEFORE_BLIZZARD.iter().filter(|n| theirs(n)).map(|n| call(n)));
            out.push(l.to_string());
            if theirs("InitGlobals") {
                out.push(call("InitGlobals"));
            }
            if mains == 1 && theirs("InitCustomTriggers") {
                out.push(call("InitCustomTriggers"));
            }
            continue;
        }
        out.push(l.to_string());
    }
    for f in funcs.iter().filter(|f| world_editor(&f.name) && !made_names.contains(&f.name)) {
        out.extend(lines[f.sig - 1..f.end].iter().map(|l| l.to_string()));
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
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
    let made = as_world_editor(made, &funcs, &lines, made_names);
    let made = made.as_str();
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

/// `source` with the diff's left text `left` put back: its `main`,
/// `config` and the functions the build makes taken out, `left` (but its first line) where the first of them
/// was: what was added to it (functions, globals) with it.
pub fn apply(source: &str, left: &str, made_names: &HashSet<String>) -> Result<String, String> {
    let funcs = functions(source).ok_or("the file doesn't read")?;
    let lines: Vec<&str> = source.lines().collect();
    let by_name: HashMap<&str, &Func> = funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let entries: Vec<&Func> = funcs.iter().filter(|f| f.name == "main" || f.name == "config").collect();
    let Some(first) = entries.iter().map(|f| f.sig).min() else { return Err("the file has no main and no config".into()) };
    // The functions the build makes: gone (a second would be an error;
    // what calls them calls the build's). The file's own of World
    // Editor's it doesn't make stay: called again below.
    let mut gone: Vec<(usize, usize)> = entries.iter().map(|f| (f.sig, f.end)).collect();
    gone.extend(funcs.iter().filter(|f| made_names.contains(&f.name) && f.name != "main" && f.name != "config").map(|f| (f.sig, f.end)));
    let left = called_again(left, &funcs, &by_name, &lines, made_names)?;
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

/// The merge's left text (its first line left out) with a call of each of
/// the file's own functions of World Editor's that the build doesn't make
/// (`InitGlobals`, `CreateAllUnits` ...: the right side has them put in)
/// whose lines were all taken out of its `main` and that it doesn't call:
/// at the top of `main`, after its locals, in World Editor's order.
fn called_again(left: &str, funcs: &[Func], by_name: &HashMap<&str, &Func>, lines: &[&str], made_names: &HashSet<String>) -> Result<String, String> {
    let text: String = left.lines().filter(|l| !l.starts_with("// wc3 merge:")).map(|l| format!("{l}\n")).collect();
    let theirs = |n: &str| !made_names.contains(n) && funcs.iter().any(|f| f.name == n && f.plain);
    let order = BEFORE_BLIZZARD.iter().chain(&["InitGlobals", "InitCustomTriggers"]).copied().filter(|n| theirs(n));
    let mine = functions(&text).ok_or("the merged text doesn't read")?;
    let Some(main) = mine.iter().find(|f| f.name == "main") else { return Ok(text) };
    let mine_lines: Vec<&str> = text.lines().collect();
    let in_main: HashSet<String> = mine_lines[main.sig..main.end - 1].iter().filter_map(|l| canonical(l)).collect();
    let put = |n: &str| made_names.contains(n) || world_editor(n);
    let mut calls = Vec::new();
    for name in order {
        if main.calls.iter().any(|(_, c)| c == name) {
            continue;
        }
        let (_, body, _) = inlined(by_name[name], by_name, lines, &put);
        let body: Vec<String> = body.iter().filter_map(|l| canonical(l)).collect();
        if !body.is_empty() && body.iter().all(|l| !in_main.contains(l)) {
            calls.push(format!("    call {name}()\n"));
        }
    }
    if calls.is_empty() {
        return Ok(text);
    }
    let after = main.locals.iter().map(|l| l.line).max().unwrap_or(main.sig);
    let mut out = String::with_capacity(text.len());
    for (k, l) in text.split_inclusive('\n').enumerate() {
        out += l;
        if k + 1 == after {
            out.extend(calls.iter().map(String::as_str));
        }
    }
    Ok(out)
}

/// The lines of `left` (0-based) the same as one of `right`'s, as their
/// tokens say them ([`canonical`]), each matched once (as many as the
/// other has); `function`, `endfunction`, comments and blank lines aside:
/// what both do, to be taken out of the left.
pub fn same_lines(left: &str, right: &str) -> Vec<usize> {
    let plain = |l: &str| {
        let t = l.trim();
        t.is_empty() || t.starts_with("//") || t.starts_with("function ") || t == "function" || t.starts_with("endfunction")
    };
    let mut theirs: HashMap<String, usize> = HashMap::new();
    for l in right.lines().filter(|l| !plain(l)) {
        if let Some(c) = canonical(l) {
            *theirs.entry(c).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    for (k, l) in left.lines().enumerate() {
        if plain(l) {
            continue;
        }
        if let Some(n) = canonical(l).and_then(|c| theirs.get_mut(&c)).filter(|n| **n > 0) {
            *n -= 1;
            out.push(k);
        }
    }
    out
}

/// `left` without its lines [`same_lines`] finds in `right`.
pub fn without_same(left: &str, right: &str) -> String {
    let same: HashSet<usize> = same_lines(left, right).into_iter().collect();
    left.lines().enumerate().filter(|(k, _)| !same.contains(k)).map(|(_, l)| format!("{l}\n")).collect()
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

