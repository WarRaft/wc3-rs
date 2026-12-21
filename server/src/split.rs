//! A script split into files by what its parts are (`wc3 split`, the
//! editor's "Split into Files", MCP `jass_split`): a map's `war3map.j`
//! taken apart (deprotected, cleaned of what the build makes) into a
//! project's code, not a file per function but a file per thing:
//!
//! - **triggers** (`triggers/<Name>.j`): the World Editor's
//!   `InitTrig_<Name>`, `Trig_<Name>_…`, `gg_trg_<Name>`;
//! - **structs** (`structs/<S>.j`): JassHelper's lowered struct `S`
//!   (`si__S_F` …, `s__S_…`, `sc__S_…`, `sa__S_…`, `st__S_…`);
//! - **libraries and scopes** (`libraries/<X>.j`): what's between
//!   JassHelper's marks (`//library X:` … `//library X ends`, `// scope X
//!   begins`, `//globals from X:`), and its `X__…`; vJASS's own
//!   `library`/`scope`/`struct` blocks whole;
//! - **cJass** (`cjass.j`): AdicHelper's `cj_…`; **vJASS** (`vjass.j`):
//!   JassHelper's own (`jasshelper__…`, function interfaces' `f__…`);
//! - **the map** (`map.j`): what the World Editor writes from the map's
//!   files (`main`, `config`, `InitGlobals`, `CreateAllUnits` …, `gg_`
//!   globals but triggers'), which a build makes again;
//! - **functions** (`functions/<F>.j`): the rest, each with the functions
//!   only it calls (a timer's callback, a filter);
//! - **globals** (`globals.j`): globals more than one file uses (or none),
//!   types, natives.
//!
//! A file's globals are at its top without a `globals` block: a project's
//! code is jass-vm's, which reads them anywhere at the top.
//!
//! A function or a global goes where everything that uses it is: a
//! helper only a trigger calls is the trigger's, a variable only a
//! struct reads is the struct's. Nothing is lost or changed: every
//! declaration is in exactly one file, as written, with the comments
//! before it (the last ones with the last declaration); the lines of the
//! parts are counted against the script's, and a split that lost one is
//! an error. Only `globals`/`endglobals` and JassHelper's marks are left
//! out. A build sorts functions by their calls, so files have no order.

use jass_rs::ast::{Expr, ExprKind, Stmt, TopLevel};
use std::collections::{BTreeMap, HashMap, HashSet};

/// One file of a split: its path (relative, `/`), its text, what's in it.
#[derive(Debug, Clone)]
pub struct Part {
    pub path: String,
    pub text: String,
    pub functions: usize,
    pub globals: usize,
}

impl Part {
    /// What it is, its text left out (a plan of the split).
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({ "path": self.path, "functions": self.functions, "globals": self.globals, "lines": self.text.lines().count() })
    }
}

/// What a group is, by its files' folders.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Group {
    Map,
    Globals,
    Vjass,
    Cjass,
    Trigger(String),
    Struct(String),
    Library(String),
    Function(String),
}

impl Group {
    fn path(&self) -> String {
        match self {
            Group::Map => "map.j".into(),
            Group::Globals => "globals.j".into(),
            Group::Vjass => "vjass.j".into(),
            Group::Cjass => "cjass.j".into(),
            Group::Trigger(n) => format!("triggers/{}.j", file_name(n)),
            Group::Struct(n) => format!("structs/{}.j", file_name(n)),
            Group::Library(n) => format!("libraries/{}.j", file_name(n)),
            Group::Function(n) => format!("functions/{}.j", file_name(n)),
        }
    }

    /// A function only this group's call taken into it (not the map's:
    /// what a build makes again is left alone).
    fn takes_helpers(&self) -> bool {
        !matches!(self, Group::Map | Group::Globals)
    }
}

fn file_name(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ' ') { c } else { '_' }).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "_".into() } else { s }
}

/// The World Editor's functions made of the map's files.
fn generated(name: &str) -> bool {
    const EXACT: &[&str] = &[
        "main", "config", "InitGlobals", "InitSounds", "CreateAllUnits", "CreateAllItems", "CreateAllDestructables", "CreateRegions", "CreateCameras",
        "InitCustomTriggers", "RunInitializationTriggers", "InitCustomPlayerSlots", "InitCustomTeams", "InitAllyPriorities", "InitRandomGroups",
        "InitUpgrades", "InitTechTree", "CreateNeutralHostile", "CreateNeutralPassive", "CreateNeutralHostileBuildings", "CreateNeutralPassiveBuildings",
        "CreatePlayerBuildings", "CreatePlayerUnits", "InitBlizzard", "InitMapRects",
    ];
    if EXACT.contains(&name) {
        return true;
    }
    let num = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    for p in ["CreateBuildingsForPlayer", "CreateUnitsForPlayer", "InitUpgrades_Player", "InitTechTree_Player"] {
        if name.strip_prefix(p).is_some_and(num) {
            return true;
        }
    }
    for (p, s) in [("Unit", "_DropItems"), ("ItemTable", "_DropItems"), ("Doodad", "_DropItems"), ("Destructable", "_DropItems")] {
        if name.strip_prefix(p).and_then(|r| r.strip_suffix(s)).is_some_and(num) {
            return true;
        }
    }
    false
}

/// A top-level declaration: its name, the lines it takes (its comments
/// above it with it), what it is, the names it uses.
struct Item {
    name: String,
    lines: (usize, usize),
    function: bool,
    global: bool,
    uses: HashSet<String>,
    /// Kept whole by its own name (a vJASS block).
    block: Option<Group>,
    /// The functions it gives a trigger as its action or condition
    /// (`TriggerAddAction(gg_trg_X, function F)`): (X, F).
    binds: Vec<(String, String)>,
}

/// `TriggerAddAction(gg_trg_X, function F)`, `TriggerAddCondition(gg_trg_X,
/// Condition(function F))`: (X, F).
fn binding(name: &str, args: &[Expr]) -> Option<(String, String)> {
    if !matches!(name, "TriggerAddAction" | "TriggerAddCondition") {
        return None;
    }
    let ExprKind::Var(t) = &args.first()?.kind else { return None };
    let t = t.strip_prefix("gg_trg_")?;
    let f = match &args.get(1)?.kind {
        ExprKind::FuncRef(f) => f,
        ExprKind::Call(c, inner) if matches!(c.as_str(), "Condition" | "Filter") => match &inner.first()?.kind {
            ExprKind::FuncRef(f) => f,
            _ => return None,
        },
        _ => return None,
    };
    Some((t.to_string(), f.clone()))
}

fn binds_in(stmts: &[Stmt], out: &mut Vec<(String, String)>) {
    for s in stmts {
        match s {
            Stmt::Call { name, args, .. } => out.extend(binding(name, args)),
            Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => {
                branches.iter().for_each(|(_, b)| binds_in(b, out));
                else_branch.iter().for_each(|b| binds_in(b, out));
            }
            Stmt::Loop { body, .. } => binds_in(body, out),
            Stmt::Debug { stmt, .. } => binds_in(std::slice::from_ref(stmt), out),
            _ => {}
        }
    }
}

fn walk_expr(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Var(n) | ExprKind::FuncRef(n) => {
            out.insert(n.clone());
        }
        ExprKind::ArrayAccess(n, _) | ExprKind::Call(n, _) => {
            out.insert(n.clone());
        }
        // `ExecuteFunc("Name")`, `TriggerRegisterVariableEvent(t, "udg_x", …)`.
        ExprKind::StringLiteral(s) if !s.is_empty() && s.len() < 128 && !s.contains(char::is_whitespace) => {
            out.insert(s.clone());
        }
        _ => {}
    }
    for c in e.children() {
        walk_expr(c, out);
    }
}

fn walk(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::Local { initializer, .. } => initializer.iter().for_each(|e| walk_expr(e, out)),
            Stmt::Set { name, index, value, .. } => {
                out.insert(name.clone());
                index.iter().for_each(|e| walk_expr(e, out));
                walk_expr(value, out);
            }
            Stmt::Call { name, args, .. } => {
                out.insert(name.clone());
                args.iter().for_each(|e| walk_expr(e, out));
            }
            Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => {
                for (c, b) in branches {
                    walk_expr(c, out);
                    walk(b, out);
                }
                if let Some(b) = else_branch {
                    walk(b, out);
                }
            }
            Stmt::Loop { body, .. } => walk(body, out),
            Stmt::ExitWhen { cond, .. } => walk_expr(cond, out),
            Stmt::Return { value, .. } => value.iter().for_each(|e| walk_expr(e, out)),
            Stmt::Debug { stmt, .. } => walk(std::slice::from_ref(stmt), out),
            Stmt::SetMember { target, index, value, .. } => {
                walk_expr(target, out);
                index.iter().for_each(|e| walk_expr(e, out));
                walk_expr(value, out);
            }
            Stmt::CallMethod { call, .. } => walk_expr(call, out),
        }
    }
}

/// The line `endword` closes the block opened on line `from` on (the
/// first at its start after it), else the last.
fn end_of(lines: &[&str], from: usize, endword: &str) -> usize {
    (from + 1..lines.len()).find(|&i| lines[i].trim_start().split(|c: char| !c.is_alphanumeric()).next() == Some(endword)).unwrap_or(lines.len().saturating_sub(1))
}

/// A mark JassHelper leaves of a library or a scope: its name, whether it
/// begins.
fn mark(line: &str) -> Option<(&str, bool)> {
    let l = line.trim().strip_prefix("//")?.trim_start();
    let name = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_');
    let found = if let Some(r) = l.strip_prefix("library ") {
        r.strip_suffix(" ends").map(|n| (n, false)).or_else(|| r.strip_suffix(':').map(|n| (n, true)))
    } else if let Some(r) = l.strip_prefix("scope ") {
        r.strip_suffix(" ends").map(|n| (n, false)).or_else(|| r.strip_suffix(" begins").map(|n| (n, true)))
    } else if let Some(r) = l.strip_prefix("globals from ") {
        r.strip_suffix(':').map(|n| (n, true))
    } else {
        l.strip_prefix("endglobals from ").map(|n| (n, false))
    };
    found.filter(|(n, _)| name(n))
}

/// The library or scope each line is in, by JassHelper's marks (the
/// innermost; one that never ends isn't one).
fn marked<'a>(lines: &[&'a str]) -> Vec<Option<&'a str>> {
    let mut out = vec![None; lines.len()];
    let mut open: Vec<(&str, usize)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        match mark(l) {
            Some((n, true)) => open.push((n, i)),
            Some((n, false)) => {
                let Some(k) = open.iter().rposition(|o| o.0 == n) else { continue };
                let from = open[k].1;
                open.truncate(k);
                // What a mark inside took stays its.
                out[from..=i].iter_mut().filter(|o| o.is_none()).for_each(|o| *o = Some(n));
            }
            None => {}
        }
    }
    out
}

/// JassHelper's structs of the script: those with instances of their own
/// (`si__S_F`), children (`s__S__allocate`), and those only their
/// triggers' actions name (`sa__S_method`, `S` with no `_`).
fn structs_of(items: &[Item]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let add = |s: &str, out: &mut Vec<String>| {
        if !s.is_empty() && !s.starts_with('_') && !out.iter().any(|x| x == s) {
            out.push(s.to_string());
        }
    };
    for i in items {
        if let Some(s) = i.name.strip_prefix("si__").and_then(|r| r.strip_suffix("_F")) {
            add(s, &mut out);
        }
        if let Some(s) = i.name.strip_prefix("s__").and_then(|r| r.strip_suffix("__allocate")) {
            add(s, &mut out);
        }
    }
    for i in items.iter().filter(|i| i.function) {
        if let Some(rest) = i.name.strip_prefix("sa__")
            && !rest.starts_with('_')
            && !out.iter().any(|s| rest.starts_with(&format!("{s}_")))
            && let Some((s, _)) = rest.split_once('_')
        {
            add(s, &mut out);
        }
    }
    out
}

/// The items of `program` (their lines in `src`'s `lines`, from 0; the
/// tree's count from 1).
fn items(program: &jass_rs::ast::Program, lines: &[&str]) -> Vec<Item> {
    let at = |l: usize| l.saturating_sub(1);
    let mut out = Vec::new();
    let push_global = |g: &jass_rs::ast::GlobalDecl, out: &mut Vec<Item>| {
        let mut uses = HashSet::new();
        g.initializer.iter().for_each(|e| walk_expr(e, &mut uses));
        out.push(Item { name: g.name.clone(), lines: (at(g.line), at(g.line)), function: false, global: true, uses, block: None, binds: Vec::new() });
    };
    for t in &program.items {
        match t {
            TopLevel::Globals(list) => list.iter().for_each(|g| push_global(g, &mut out)),
            TopLevel::Global(g) => push_global(g, &mut out),
            TopLevel::Function(f) => {
                let mut uses = HashSet::new();
                walk(&f.body, &mut uses);
                let mut binds = Vec::new();
                binds_in(&f.body, &mut binds);
                let end = end_of(lines, at(f.sig.line), "endfunction");
                out.push(Item { name: f.sig.name.clone(), lines: (at(f.sig.line), end), function: true, global: false, uses, block: None, binds });
            }
            TopLevel::Native(sig) => out.push(Item { name: sig.name.clone(), lines: (at(sig.line), at(sig.line)), function: false, global: false, uses: HashSet::new(), binds: Vec::new(), block: Some(Group::Globals) }),
            TopLevel::TypeDef { name, line, .. } => out.push(Item { name: name.clone(), lines: (at(*line), at(*line)), function: false, global: false, uses: HashSet::new(), binds: Vec::new(), block: Some(Group::Globals) }),
            TopLevel::Library(l) => out.push(Item { name: l.name.clone(), lines: (at(l.line), at(l.end_line)), function: false, global: false, uses: HashSet::new(), binds: Vec::new(), block: Some(Group::Library(l.name.clone())) }),
            TopLevel::Struct(s) => out.push(Item { name: s.name.clone(), lines: (at(s.line), at(s.end_line)), function: false, global: false, uses: HashSet::new(), binds: Vec::new(), block: Some(Group::Struct(s.name.clone())) }),
            TopLevel::Interface(d) | TopLevel::Module(d) => out.push(Item { name: d.name.clone(), lines: (at(d.line), at(d.end_line)), function: false, global: false, uses: HashSet::new(), binds: Vec::new(), block: Some(Group::Library(d.name.clone())) }),
            other => {
                let line = other.line();
                let end = match other {
                    TopLevel::StaticIf { end_line, .. } => *end_line,
                    TopLevel::Zinc(z) => z.span().end_line,
                    _ => line,
                };
                out.push(Item { name: format!("#{line}"), lines: (at(line), at(end)), function: false, global: false, uses: HashSet::new(), binds: Vec::new(), block: Some(Group::Vjass) });
            }
        }
    }
    out
}

/// The group a name says it's of, if it says.
fn group_by_name(name: &str, triggers: &[String], structs: &[String]) -> Option<Group> {
    // A trigger's (one with its `InitTrig_`: a `gg_trg_` of none is a
    // variable left of one gone).
    if let Some(t) = name.strip_prefix("gg_trg_").or_else(|| name.strip_prefix("InitTrig_"))
        && triggers.iter().any(|x| x == t)
    {
        return Some(Group::Trigger(t.to_string()));
    }
    if name.starts_with("gg_trg_") {
        return None;
    }
    if let Some(rest) = name.strip_prefix("Trig_") {
        // The longest trigger whose functions it may be (`Trig_A_B_Actions`: `A_B` before `A`).
        if let Some(t) = triggers.iter().filter(|t| rest == t.as_str() || rest.starts_with(&format!("{t}_"))).max_by_key(|t| t.len()) {
            return Some(Group::Trigger(t.clone()));
        }
    }
    if name.starts_with("gg_") || generated(name) {
        return Some(Group::Map);
    }
    if name.starts_with("cj_") {
        return Some(Group::Cjass);
    }
    for p in ["s__", "si__", "sc__", "sa__", "st__", "sp__", "s___"] {
        if let Some(rest) = name.strip_prefix(p)
            && let Some(s) = structs.iter().filter(|s| rest.starts_with(&format!("{s}_"))).max_by_key(|s| s.len())
        {
            return Some(Group::Struct(s.clone()));
        }
    }
    if name.starts_with("jasshelper__") || name.starts_with("f__") || name.starts_with("si__") || name.starts_with("sa___") {
        return Some(Group::Vjass);
    }
    // JassHelper's library or scope `X`: `X__name`, `X___name`.
    if let Some((x, rest)) = name.split_once("__")
        && !x.is_empty()
        && !rest.is_empty()
        && !matches!(x, "s" | "si" | "sc" | "sa" | "st" | "sp" | "f" | "cj")
    {
        return Some(Group::Library(x.to_string()));
    }
    None
}

/// `src` split: its parts, or why not (it doesn't parse).
pub fn split(src: &str) -> Result<Vec<Part>, String> {
    let program = jass_rs::parse_file(src).map_err(|e| format!("it doesn't parse: {e:?}"))?;
    let lines: Vec<&str> = src.lines().collect();
    let items = items(&program, &lines);

    let triggers: Vec<String> = items.iter().filter(|i| i.function).filter_map(|i| i.name.strip_prefix("InitTrig_")).map(String::from).collect();
    let structs = structs_of(&items);
    let marks = marked(&lines);

    let index: HashMap<&str, usize> = items.iter().enumerate().map(|(i, it)| (it.name.as_str(), i)).collect();
    // Who uses each (functions only: a global's initializer isn't a use).
    let mut users: Vec<HashSet<usize>> = vec![HashSet::new(); items.len()];
    for (i, it) in items.iter().enumerate() {
        if !it.function {
            continue;
        }
        for u in &it.uses {
            if let Some(&j) = index.get(u.as_str())
                && j != i
            {
                users[j].insert(i);
            }
        }
    }

    let mut group: Vec<Option<Group>> = items
        .iter()
        .map(|it| {
            let named = it.block.clone().or_else(|| group_by_name(&it.name, &triggers, &structs));
            let library = marks.get(it.lines.0).copied().flatten();
            match (named, library) {
                // The marks know better than a name (`PreventSave___Exit`, a
                // scope's of the library antiSave).
                (None | Some(Group::Library(_)), Some(l)) if it.block.is_none() => Some(Group::Library(l.to_string())),
                (named, _) => named,
            }
        })
        .collect();
    // A trigger's action and condition, as its `InitTrig_` gives them,
    // are its whatever their names (`Trig_IceBoss_Actions` of `Ice_Boss`)
    // and whoever else calls them.
    for it in &items {
        if !it.name.starts_with("InitTrig_") {
            continue;
        }
        for (t, f) in &it.binds {
            if let Some(&j) = index.get(f.as_str())
                && triggers.iter().any(|x| x == t)
                && items[j].function
                && !matches!(group[j], Some(Group::Map | Group::Struct(_) | Group::Library(_)))
            {
                group[j] = Some(Group::Trigger(t.clone()));
            }
        }
    }

    // A function whose every user is of one group (one that takes them): that group's.
    loop {
        let mut changed = false;
        for i in 0..items.len() {
            if group[i].is_some() || !items[i].function || users[i].is_empty() {
                continue;
            }
            let gs: HashSet<&Group> = users[i].iter().filter_map(|&u| group[u].as_ref()).collect();
            let all_known = users[i].iter().all(|&u| group[u].is_some());
            if all_known
                && gs.len() == 1
                && let Some(g) = gs.into_iter().next().filter(|g| g.takes_helpers())
            {
                group[i] = Some(g.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // The rest: a function used by one other function alone goes with it
    // (a callback, a filter); else it's its own.
    let mut owner: Vec<usize> = (0..items.len()).collect();
    for i in 0..items.len() {
        if group[i].is_none() && items[i].function && users[i].len() == 1 {
            let u = *users[i].iter().next().unwrap();
            if group[u].is_none() {
                owner[i] = u;
            }
        }
    }
    let root = |mut i: usize| {
        let mut seen = HashSet::new();
        while owner[i] != i && seen.insert(i) {
            i = owner[i];
        }
        i
    };
    for i in 0..items.len() {
        if group[i].is_none() && items[i].function {
            group[i] = Some(Group::Function(items[root(i)].name.clone()));
        }
    }
    // Globals: where every function using them is; the map's own stay its.
    for i in 0..items.len() {
        if !items[i].global || group[i].as_ref().is_some_and(|g| matches!(g, Group::Map | Group::Trigger(_) | Group::Struct(_) | Group::Library(_) | Group::Cjass | Group::Vjass)) {
            continue;
        }
        // The map's own uses (InitGlobals setting every variable) don't count.
        let gs: HashSet<&Group> = users[i].iter().filter_map(|&u| group[u].as_ref()).filter(|g| **g != Group::Map).collect();
        group[i] = Some(match (gs.len(), gs.into_iter().next()) {
            (1, Some(g)) if g.takes_helpers() => g.clone(),
            _ => Group::Globals,
        });
    }

    // Each declaration's lines, with what's written since the one before
    // it (comments); what's after the last, with the last.
    let mut taken = vec![false; lines.len()];
    for it in &items {
        for l in it.lines.0..=it.lines.1.min(lines.len().saturating_sub(1)) {
            taken[l] = true;
        }
    }
    let kept = |l: &str| !matches!(l.trim(), "globals" | "endglobals") && mark(l).is_none();
    // The lines of `from..to` kept, no blank ones first (one after a
    // comment stays: it's not the declaration's below).
    let between = |from: usize, to: usize| -> Vec<&str> {
        let mut v: Vec<&str> = (from..to).filter(|&l| !taken[l] && kept(lines[l])).map(|l| lines[l].trim_end()).collect();
        let blank = v.iter().take_while(|l| l.is_empty()).count();
        v.drain(..blank);
        v.dedup_by(|a, b| a.is_empty() && b.is_empty());
        v
    };
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].lines);

    let mut files: BTreeMap<String, (Vec<String>, Vec<String>, usize, usize)> = BTreeMap::new();
    let mut from = 0;
    for (n, &i) in order.iter().enumerate() {
        let it = &items[i];
        let g = group[i].clone().unwrap_or(Group::Globals);
        let e = files.entry(g.path()).or_default();
        let end = it.lines.1.min(lines.len().saturating_sub(1));
        let mut text = between(from.min(it.lines.0), it.lines.0);
        // (Two globals of one line: it's the first's.)
        text.extend(&lines[it.lines.0.max(from)..=end.max(it.lines.0)]);
        from = from.max(end + 1);
        if n + 1 == order.len() {
            text.extend(between(from, lines.len()));
            while text.last().is_some_and(|l| l.trim().is_empty()) {
                text.pop();
            }
        }
        if it.global {
            let text: Vec<&str> = text.iter().map(|l| l.trim_start()).collect();
            e.0.push(text.join("\n"));
            e.3 += 1;
        } else {
            e.1.push(text.join("\n"));
            if it.function {
                e.2 += 1;
            }
        }
    }
    // macOS and Windows: names of one spelling but case are one file.
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for (path, (globals, rest, functions, nglobals)) in files {
        let lower = path.to_lowercase();
        let n = seen.entry(lower).or_insert(0);
        *n += 1;
        let path = if *n == 1 { path } else { format!("{}_{}.j", path.trim_end_matches(".j"), n) };
        let mut text = String::new();
        // Globals at the top, no `globals` block: jass-vm reads them
        // anywhere (a project's code is jass-vm's; `redundant-globals`).
        for g in &globals {
            text.push_str(g);
            text.push('\n');
        }
        for r in &rest {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(r);
            text.push('\n');
        }
        out.push(Part { path, text, functions, globals: nglobals });
    }
    lost(&lines, &out)?;
    Ok(out)
}

/// The parts add up to the script: every line written in it (but
/// `globals`, `endglobals`, JassHelper's marks) in them as many times.
fn lost(lines: &[&str], parts: &[Part]) -> Result<(), String> {
    let mut count: HashMap<&str, i64> = HashMap::new();
    for l in lines.iter().filter(|l| !matches!(l.trim(), "" | "globals" | "endglobals") && mark(l).is_none()) {
        *count.entry(l.trim()).or_default() += 1;
    }
    for l in parts.iter().flat_map(|p| p.text.lines()).filter(|l| !l.trim().is_empty()) {
        *count.entry(l.trim()).or_default() -= 1;
    }
    let mut wrong: Vec<(&str, i64)> = count.into_iter().filter(|(_, n)| *n != 0).collect();
    wrong.sort();
    match wrong.first() {
        None => Ok(()),
        Some((l, n)) => Err(format!("the parts don't add up to the script, so it isn't split: {} lines, the first {l:?} ({})", wrong.len(), if *n > 0 { "lost" } else { "twice" })),
    }
}

/// `file` split into the folder `to` (made; files there of those names
/// replaced), in the file's line endings; `remove`: the file then removed
/// (else the project has both: every name twice). The parts, written
/// unless `dry`.
pub fn split_file(file: &std::path::Path, to: &std::path::Path, dry: bool, remove: bool) -> Result<Vec<Part>, String> {
    let src = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let src = String::from_utf8(src).map_err(|_| format!("{}: not UTF-8; its parts would be written in another encoding", file.display()))?;
    let crlf = src.contains("\r\n");
    let parts = split(&src.replace("\r\n", "\n"))?;
    if dry {
        return Ok(parts);
    }
    for p in &parts {
        let path = to.join(&p.path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let text = if crlf { p.text.replace('\n', "\r\n") } else { p.text.clone() };
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if remove {
        std::fs::remove_file(file).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(parts)
}

#[cfg(test)]
#[path = "split.test.rs"]
mod tests;
