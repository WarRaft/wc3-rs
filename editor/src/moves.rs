//! The console's frames as the map's code moves them: a function of the
//! project's JASS the Console view was told of, its `BlzFrameSetPoint`,
//! `BlzFrameSetAbsPoint`, `BlzFrameSetAllPoints`, `BlzFrameClearAllPoints`,
//! `BlzFrameSetSize` and `BlzFrameSetVisible` read (run: its locals,
//! loops and the file's constants, what can be known without the game;
//! the rest said), the frames laid out with them; a frame dragged in the
//! view, the calls that say its place there changed, or put at the
//! function's end. Some the game puts where it wants, or shows, again
//! whenever a unit's selected (a node's `game`: `points`, `shown`): what's
//! set of them stays only held (`FrameHold`, the jvm's own), so it's
//! written with a move, and without it the game's place is shown.

use std::collections::HashMap;

use fdf_rs::edit::number;
use fdf_rs::layout::{self, POINTS, Place, Point, To};
use jass_rs::Dialect;
use jass_rs::ast::{BinOp, Expr, ExprKind, FunctionDecl, GlobalDecl, Program, Span, Stmt, TopLevel, UnaryOp};
use serde_json::{Value, json};

/// The natives read, and how many arguments each has.
const NATIVES: [(&str, usize); 7] =
    [("BlzFrameClearAllPoints", 1), ("BlzFrameSetPoint", 6), ("BlzFrameSetAbsPoint", 4), ("BlzFrameSetAllPoints", 2), ("BlzFrameSetSize", 3), ("BlzFrameSetVisible", 2), ("FrameHold", 3)];

/// `FrameHold`'s names for what's held.
const HOLDS: [(&str, i64); 5] = [("FRAME_HOLD_TEXT", 1), ("FRAME_HOLD_TEXTURE", 2), ("FRAME_HOLD_MODEL", 4), ("FRAME_HOLD_POINTS", 8), ("FRAME_HOLD_VISIBLE", 16)];
const POINTS_HELD: i64 = 8;
const VISIBLE_HELD: i64 = 16;

/// As many statements as a function is run.
const STEPS: usize = 20_000;

/// A frame as code reaches it, as [`crate::console`]'s nodes have it
/// (`BlzGetFrameByName("ResourceBarFrame", 0)`).
type Key = String;

/// A value of the script's; None: not known without the game.
#[derive(Debug, Clone, PartialEq)]
enum Val {
    Int(i64),
    Real(f64),
    Bool(bool),
    Text(String),
    Frame(Key),
    Point(u8),
    Origin(String),
}

impl Val {
    fn real(&self) -> Option<f64> {
        match self {
            Val::Int(i) => Some(*i as f64),
            Val::Real(r) => Some(*r),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Clear,
    /// Its point, to a frame's point (None: the screen's place), by.
    Point(u8, Option<(Key, u8)>, [f64; 2]),
    All(Key),
    Size([f64; 2]),
    Visible(bool),
    /// `FrameHold`: what of it, held or let go.
    Hold(i64, bool),
}

/// A call made, in the order they are.
#[derive(Debug, Clone)]
struct Op {
    frame: Key,
    what: What,
    line: usize,
    /// Where its numbers (its boolean) are written, when they're literals.
    said: Option<Vec<Span>>,
}

/// What a function does with frames.
#[derive(Debug, Default)]
pub struct Moves {
    ops: Vec<Op>,
    /// What isn't known without the game, by line.
    pub notes: Vec<(usize, String)>,
    /// Has the map's script `FrameHold` (it's the jvm's)?
    hold: bool,
    /// How many times each line was run.
    runs: HashMap<usize, usize>,
    /// The lines of the function's own statements, in no block.
    top: Vec<usize>,
    /// Where a call put at its end goes (before this line), and how far in.
    end: usize,
    indent: String,
}

/// The functions of a program, by their scopes' names and theirs.
fn functions(items: &[TopLevel], scope: &str, out: &mut Vec<(String, FunctionDecl)>) {
    for item in items {
        match item {
            TopLevel::Function(f) => out.push((format!("{scope}{}", f.sig.name), f.clone())),
            TopLevel::Library(l) => functions(&l.items, &format!("{scope}{}.", l.name), out),
            _ => {}
        }
    }
}

fn calls(body: &[Stmt], yes: &dyn Fn(&str) -> bool) -> bool {
    body.iter().any(|s| match s {
        Stmt::Call { name, .. } => yes(name),
        Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => branches.iter().any(|b| calls(&b.1, yes)) || else_branch.as_ref().is_some_and(|b| calls(b, yes)),
        Stmt::Loop { body, .. } => calls(body, yes),
        Stmt::Debug { stmt, .. } => calls(std::slice::from_ref(stmt), yes),
        _ => false,
    })
}

fn places(name: &str) -> bool {
    NATIVES.iter().any(|n| n.0 == name)
}

/// The functions of a file that place frames: their names and lines.
pub fn list(text: &str, dialect: Dialect) -> Vec<(String, usize)> {
    // Most files have none: not parsed.
    if !NATIVES.iter().any(|n| text.contains(n.0)) {
        return Vec::new();
    }
    let Ok(program) = jass_rs::parse_with(text, dialect) else { return Vec::new() };
    let mut all = Vec::new();
    functions(&program.items, "", &mut all);
    all.into_iter().filter(|f| calls(&f.1.body, &places)).map(|f| (f.0, f.1.sig.line)).collect()
}

/// A file's text with a new function `name` at its end, and the function's
/// line: in a library that runs it as the map starts, where libraries are.
pub fn new_function(text: &str, dialect: Dialect, name: &str) -> Result<(String, usize), String> {
    let word = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !word {
        return Err(format!("{name:?} can't be a function's name: letters, digits and _ only, a letter first"));
    }
    let program = jass_rs::parse_with(text, dialect).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let mut all = Vec::new();
    functions(&program.items, "", &mut all);
    if all.iter().any(|f| f.0 == name || f.0.ends_with(&format!(".{name}"))) {
        return Err(format!("the file has a function {name}"));
    }
    let mut out = text.trim_end().to_string();
    if !out.is_empty() {
        out += "\n\n";
    }
    let said = "The game's frames as this map has them: VS Code's Console view reads\n// its calls and writes them as a frame is moved there.";
    if dialect == Dialect::VJass {
        out += &format!("// {said} Run as the map starts.\nlibrary {name}Library initializer {name}\n\n    function {name} takes nothing returns nothing\n    endfunction\n\nendlibrary\n");
    } else {
        out += &format!("// {said}\nfunction {name} takes nothing returns nothing\nendfunction\n");
    }
    let line = out.split('\n').position(|l| l.trim_start().starts_with(&format!("function {name} "))).map_or(1, |i| i + 1);
    Ok((out, line))
}

enum Flow {
    Next,
    Exit,
    Return,
}

/// A function being run.
struct Run<'a> {
    vars: HashMap<String, Option<Val>>,
    /// The program's functions that place frames, by their own names.
    placing: &'a [String],
    out: Moves,
    steps: usize,
}

impl Run<'_> {
    fn note(&mut self, line: usize, message: &str) {
        if !self.out.notes.iter().any(|n| n.0 == line && n.1 == message) {
            self.out.notes.push((line, message.to_string()));
        }
    }

    fn value(&self, e: &Expr) -> Option<Val> {
        Some(match &e.kind {
            ExprKind::IntLiteral(i) => Val::Int(*i),
            ExprKind::RealLiteral(r) => Val::Real(*r),
            ExprKind::StringLiteral(s) => Val::Text(s.clone()),
            ExprKind::BoolLiteral(b) => Val::Bool(*b),
            ExprKind::Var(name) => match self.vars.get(name) {
                Some(v) => v.clone()?,
                None => match name.strip_prefix("FRAMEPOINT_").and_then(|p| POINTS.iter().position(|q| *q == p)) {
                    Some(p) => Val::Point(p as u8),
                    None if HOLDS.iter().any(|h| h.0 == name) => Val::Int(HOLDS.iter().find(|h| h.0 == name)?.1),
                    None if name.starts_with("ORIGIN_FRAME_") => Val::Origin(name.clone()),
                    None => return None,
                },
            },
            ExprKind::Call(name, args) => {
                let v: Vec<Option<Val>> = args.iter().map(|a| self.value(a)).collect();
                match (name.as_str(), &v[..]) {
                    ("BlzGetOriginFrame", [Some(Val::Origin(kind)), Some(Val::Int(i))]) => Val::Frame(format!("BlzGetOriginFrame({kind}, {i})")),
                    ("BlzGetFrameByName", [Some(Val::Text(name)), Some(Val::Int(i))]) => Val::Frame(format!("BlzGetFrameByName(\"{name}\", {i})")),
                    ("I2R", [Some(Val::Int(i))]) => Val::Real(*i as f64),
                    ("R2I", [Some(r)]) => Val::Int(r.real()? as i64),
                    ("ModuloInteger", [Some(Val::Int(a)), Some(Val::Int(b))]) if *b != 0 => Val::Int(a.rem_euclid(*b)),
                    _ => return None,
                }
            }
            ExprKind::Unary(op, e) => match (op, self.value(e)?) {
                (UnaryOp::Neg, Val::Int(i)) => Val::Int(i.checked_neg()?),
                (UnaryOp::Neg, Val::Real(r)) => Val::Real(-r),
                (UnaryOp::Plus, v @ (Val::Int(_) | Val::Real(_))) => v,
                (UnaryOp::Not, Val::Bool(b)) => Val::Bool(!b),
                _ => return None,
            },
            ExprKind::Binary(a, op, b) => {
                let (a, b) = (self.value(a), self.value(b));
                // One side enough.
                match (op, &a, &b) {
                    (BinOp::And, Some(Val::Bool(false)), _) | (BinOp::And, _, Some(Val::Bool(false))) => return Some(Val::Bool(false)),
                    (BinOp::Or, Some(Val::Bool(true)), _) | (BinOp::Or, _, Some(Val::Bool(true))) => return Some(Val::Bool(true)),
                    _ => {}
                }
                binary(*op, a?, b?)?
            }
            _ => return None,
        })
    }

    /// What a block not run would have set isn't known after it.
    fn forget(&mut self, body: &[Stmt]) {
        for s in body {
            match s {
                Stmt::Set { name, .. } => {
                    self.vars.insert(name.clone(), None);
                }
                Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => {
                    branches.iter().for_each(|b| self.forget(&b.1));
                    else_branch.iter().for_each(|b| self.forget(b));
                }
                Stmt::Loop { body, .. } => self.forget(body),
                Stmt::Debug { stmt, .. } => self.forget(std::slice::from_ref(stmt)),
                _ => {}
            }
        }
    }

    /// A block of this run or not: said when it places frames.
    fn skip(&mut self, bodies: &[&[Stmt]], line: usize, why: &str) {
        let placing = self.placing;
        if bodies.iter().any(|b| calls(b, &|n| places(n) || placing.iter().any(|p| p == n))) {
            self.note(line, why);
        }
        bodies.iter().for_each(|b| self.forget(b));
    }

    fn block(&mut self, body: &[Stmt]) -> Flow {
        for s in body {
            self.steps += 1;
            if self.steps > STEPS {
                self.note(s.line(), "too long a loop: not run to its end");
                return Flow::Return;
            }
            *self.out.runs.entry(s.line()).or_default() += 1;
            match s {
                Stmt::Local { name, initializer, is_array, .. } => {
                    let v = initializer.as_ref().filter(|_| !is_array).and_then(|e| self.value(e));
                    self.vars.insert(name.clone(), v);
                }
                Stmt::Set { name, index, op, value, .. } => {
                    let mut v = self.value(value);
                    if let Some(op) = op {
                        v = self.vars.get(name).cloned().flatten().zip(v).and_then(|(a, b)| binary(*op, a, b));
                    }
                    // An array's are not kept.
                    self.vars.insert(name.clone(), v.filter(|_| index.is_none()));
                }
                Stmt::Call { name, args, line, .. } => self.call(name, args, *line),
                Stmt::If { branches, else_branch, line, .. } | Stmt::StaticIf { branches, else_branch, line, .. } => {
                    let mut run = else_branch.as_deref();
                    let mut unknown = false;
                    for (cond, body) in branches {
                        match self.value(cond) {
                            Some(Val::Bool(true)) => {
                                run = Some(body);
                                break;
                            }
                            Some(Val::Bool(false)) => {}
                            _ => {
                                unknown = true;
                                break;
                            }
                        }
                    }
                    if unknown {
                        let all: Vec<&[Stmt]> = branches.iter().map(|b| &b.1[..]).chain(else_branch.as_deref()).collect();
                        self.skip(&all, *line, "its condition isn't known without the game: not run here");
                    } else if let Some(body) = run {
                        match self.block(body) {
                            Flow::Next => {}
                            f => return f,
                        }
                    }
                }
                Stmt::Loop { body, .. } => loop {
                    if body.is_empty() {
                        break;
                    }
                    match self.block(body) {
                        Flow::Next => {}
                        Flow::Exit => break,
                        Flow::Return => return Flow::Return,
                    }
                },
                Stmt::ExitWhen { cond, line } => match self.value(cond) {
                    Some(Val::Bool(true)) => return Flow::Exit,
                    Some(Val::Bool(false)) => {}
                    _ => {
                        self.skip(&[body], *line, "how many times it goes round isn't known without the game: not run here");
                        return Flow::Exit;
                    }
                },
                Stmt::Return { .. } => return Flow::Return,
                // Left out of a map as it's played.
                Stmt::Debug { .. } | Stmt::SetMember { .. } | Stmt::CallMethod { .. } => {}
            }
        }
        Flow::Next
    }

    fn call(&mut self, name: &str, args: &[Expr], line: usize) {
        if !places(name) {
            if self.placing.iter().any(|p| p == name) {
                self.note(line, &format!("{name} places frames too: not followed here"));
            } else if name.starts_with("BlzFrameSet") && !matches!(name, "BlzFrameSetEnable" | "BlzFrameSetFocus") || name == "BlzDestroyFrame" {
                self.note(line, &format!("{name} isn't shown here"));
            }
            return;
        }
        if NATIVES.iter().any(|n| n.0 == name && n.1 != args.len()) {
            return self.note(line, &format!("{name} has other arguments"));
        }
        let v: Vec<Option<Val>> = args.iter().map(|a| self.value(a)).collect();
        let Some(Val::Frame(frame)) = &v[0] else { return self.note(line, "which frame isn't known without the game") };
        let real = |i: usize| v[i].as_ref().and_then(Val::real);
        let point = |i: usize| if let Some(Val::Point(p)) = v[i] { Some(p) } else { None };
        let to = |i: usize| if let Some(Val::Frame(f)) = &v[i] { Some(f.clone()) } else { None };
        let what = match name {
            "BlzFrameClearAllPoints" => Some((What::Clear, 1..1)),
            "BlzFrameSetPoint" => (|| Some((What::Point(point(1)?, Some((to(2)?, point(3)?)), [real(4)?, real(5)?]), 4..6)))(),
            "BlzFrameSetAbsPoint" => (|| Some((What::Point(point(1)?, None, [real(2)?, real(3)?]), 2..4)))(),
            "BlzFrameSetAllPoints" => to(1).map(|t| (What::All(t), 1..1)),
            "BlzFrameSetSize" => real(1).zip(real(2)).map(|(w, h)| (What::Size([w, h]), 1..3)),
            "FrameHold" => if let (Some(Val::Int(what)), Some(Val::Bool(on))) = (&v[1], &v[2]) { Some((What::Hold(*what, *on), 1..1)) } else { None },
            _ => if let Some(Val::Bool(b)) = v[1] { Some((What::Visible(b), 1..2)) } else { None },
        };
        let Some((what, at)) = what else { return self.note(line, "its values aren't known without the game") };
        let said: Option<Vec<Span>> = args[at].iter().map(|a| literal(a).then_some(a.span)).collect();
        self.out.ops.push(Op { frame: frame.clone(), what, line, said });
    }
}

fn literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::IntLiteral(_) | ExprKind::RealLiteral(_) | ExprKind::BoolLiteral(_) => true,
        ExprKind::Unary(UnaryOp::Neg, e) => matches!(e.kind, ExprKind::IntLiteral(_) | ExprKind::RealLiteral(_)),
        _ => false,
    }
}

fn binary(op: BinOp, a: Val, b: Val) -> Option<Val> {
    if let (Val::Int(a), Val::Int(b)) = (&a, &b) {
        let of = |v: Option<i64>| v.map(Val::Int);
        match op {
            BinOp::Add => return of(a.checked_add(*b)),
            BinOp::Sub => return of(a.checked_sub(*b)),
            BinOp::Mul => return of(a.checked_mul(*b)),
            BinOp::Div => return of(a.checked_div(*b)),
            BinOp::Mod => return of(a.checked_rem(*b)),
            _ => {}
        }
    }
    let eq = matches!(op, BinOp::Eq | BinOp::NotEq);
    if let (Some(x), Some(y)) = (a.real(), b.real()) {
        return Some(match op {
            BinOp::Add => Val::Real(x + y),
            BinOp::Sub => Val::Real(x - y),
            BinOp::Mul => Val::Real(x * y),
            BinOp::Div if y != 0.0 => Val::Real(x / y),
            BinOp::Eq => Val::Bool(x == y),
            BinOp::NotEq => Val::Bool(x != y),
            BinOp::Gt => Val::Bool(x > y),
            BinOp::Lt => Val::Bool(x < y),
            BinOp::GtEq => Val::Bool(x >= y),
            BinOp::LtEq => Val::Bool(x <= y),
            _ => return None,
        });
    }
    match (op, &a, &b) {
        (BinOp::And, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(*a && *b)),
        (BinOp::Or, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(*a || *b)),
        _ if eq => Some(Val::Bool((a == b) == (op == BinOp::Eq))),
        _ => None,
    }
}

fn constants<'a>(items: &'a [TopLevel], out: &mut Vec<&'a GlobalDecl>) {
    for item in items {
        match item {
            TopLevel::Globals(g) => out.extend(g.iter().filter(|g| g.is_constant)),
            TopLevel::Library(l) => constants(&l.items, out),
            _ => {}
        }
    }
}

/// What `function` of `text` does with frames.
pub fn read(text: &str, dialect: Dialect, function: &str) -> Result<Moves, String> {
    let program: Program = jass_rs::parse_with(text, dialect).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let mut all = Vec::new();
    functions(&program.items, "", &mut all);
    let Some((_, f)) = all.iter().find(|f| f.0 == function) else { return Err(format!("no function {function} in the file")) };
    let placing: Vec<String> = all.iter().filter(|g| g.0 != function && calls(&g.1.body, &places)).map(|g| g.1.sig.name.clone()).collect();
    let lines: Vec<&str> = text.split('\n').collect();
    let end = lines.iter().skip(f.sig.line).position(|l| l.split_whitespace().next() == Some("endfunction")).map(|i| f.sig.line + i + 1).ok_or("the function has no end")?;
    let pad = |line: usize| lines.get(line - 1).map_or("", |l| &l[..l.len() - l.trim_start().len()]).to_string();
    let out = Moves {
        top: f.body.iter().map(Stmt::line).collect(),
        // What's after a `return` isn't run.
        end: f.body.last().filter(|s| matches!(s, Stmt::Return { .. })).map_or(end, Stmt::line),
        indent: f.body.first().map_or_else(|| pad(f.sig.line) + "    ", |s| pad(s.line())),
        ..Moves::default()
    };
    let mut run = Run { vars: HashMap::new(), placing: &placing, out, steps: 0 };
    let mut named = Vec::new();
    constants(&program.items, &mut named);
    for g in named {
        let v = g.initializer.as_ref().and_then(|e| run.value(e));
        run.vars.insert(g.name.clone(), v);
    }
    // What it's given isn't known.
    run.vars.extend(f.sig.params.iter().map(|p| (p.name.clone(), None)));
    run.block(&f.body);
    Ok(run.out)
}

/// A node by how code reaches it: the last made, as the game's table of
/// names keeps the newest.
fn by_code(nodes: &[Value]) -> HashMap<String, usize> {
    nodes.iter().enumerate().filter_map(|(i, n)| Some((n["code"].as_str()?.to_string(), i))).collect()
}

fn index(name: &Value) -> u8 {
    POINTS.iter().position(|p| name == p).unwrap_or(0) as u8
}

/// The console's own that are `CFrame`s (the others simple frames).
const CFRAMES: [&str; 4] = ["CWorldFrameWar3", "CMinimap", "CPortraitButton", "CTimeOfDayIndicator"];

/// The nodes' places as they say them ([`crate::console`]'s JSON).
fn placed(nodes: &[Value]) -> Vec<Place> {
    let f = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    nodes
        .iter()
        .map(|n| {
            // The game's UI: the whole screen.
            if n["parent"].is_null() {
                let corner = |point: u8, x: f32, y: f32| Point { point, to: To::Screen, x, y, said: None };
                return Place { points: vec![corner(0, 0.0, 0.6), corner(8, 0.8, 0.0)], size: [0.0; 2], sized: false, cut: false };
            }
            let points: Vec<Point> = n["points"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|p| {
                    let tp = index(&p["toPoint"]);
                    let to = match (p["node"].as_u64(), p["to"].as_str()) {
                        (Some(i), _) => To::Node(i as usize, tp),
                        (None, Some(name)) => To::Missing(name.into(), tp),
                        _ => To::Screen,
                    };
                    Point { point: index(&p["point"]), to, x: f(&p["x"]), y: f(&p["y"]), said: None }
                })
                .collect();
            Place { points, size: [f(&n["size"][0]), f(&n["size"][1])], sized: matches!(n["kind"].as_str(), Some("String" | "TEXT")), cut: CFRAMES.iter().any(|k| n["kind"] == *k) }
        })
        .collect()
}

/// The nodes laid out by what they say of themselves.
pub(crate) fn lay(nodes: &mut [Value]) {
    let rects = layout::rects(&placed(nodes));
    for (n, rect) in nodes.iter_mut().zip(rects) {
        n["rect"] = json!(rect);
    }
}

impl Moves {
    /// Read for a map whose script has `FrameHold`, or hasn't.
    pub fn with_hold(mut self, hold: bool) -> Moves {
        self.hold = hold;
        self
    }

    pub fn has_hold(&self) -> bool {
        self.hold
    }

    /// Is this of a frame held at the function's end?
    fn held(&self, frame: &str, what: i64) -> bool {
        self.ops.iter().filter(|o| o.frame == frame).fold(false, |held, o| match o.what {
            What::Hold(w, on) if w & what != 0 => on,
            _ => held,
        })
    }

    /// Would the game undo what's set of a node: its `what` (`points`,
    /// `shown`) its own, not held?
    /// Not said of a script without it: what other games do isn't known.
    fn undone(&self, n: &Value, what: &str) -> bool {
        let mask = if what == "points" { POINTS_HELD } else { VISIBLE_HELD };
        self.hold && n["game"].as_array().is_some_and(|g| g.iter().any(|w| w == what)) && !self.held(n["code"].as_str().unwrap_or_default(), mask)
    }

    /// The nodes as the function has them, laid out again; what it does,
    /// for the page: `[{"line", "code", "node", "undone"}]`, `node` null
    /// for what this console hasn't, `undone` for what the game sets
    /// again itself.
    pub fn apply(&self, nodes: &mut [Value]) -> Vec<Value> {
        let by = by_code(nodes);
        let mut out: Vec<Value> = Vec::new();
        for op in &self.ops {
            let node = by.get(&op.frame).copied();
            let undone = node.is_some_and(|i| match op.what {
                What::Clear | What::Point(..) | What::All(_) => self.undone(&nodes[i], "points"),
                What::Visible(_) => self.undone(&nodes[i], "shown"),
                // The game sets its place, not its size.
                What::Size(_) | What::Hold(..) => false,
            });
            if !out.iter().any(|o| o["line"] == op.line && o["code"] == op.frame) {
                out.push(json!({"line": op.line, "code": op.frame, "node": node, "undone": undone}));
            }
            let Some(i) = node else { continue };
            if undone {
                nodes[i]["undone"] = json!(true);
            }
            let label = |nodes: &[Value], to: &Key| by.get(to).map_or(to.clone(), |t| nodes[*t]["name"].as_str().or(nodes[*t]["kind"].as_str()).unwrap_or("").to_string());
            let put = |nodes: &mut [Value], point: u8, to: Option<(&Key, u8)>, [x, y]: [f64; 2]| {
                let said = to.map(|(t, _)| label(nodes, t));
                let p = json!({"point": POINTS[point as usize], "to": said, "node": to.and_then(|(t, _)| by.get(t)), "toPoint": POINTS[to.map_or(0, |t| t.1) as usize], "x": x, "y": y, "own": false, "said": false});
                let Some(points) = nodes[i]["points"].as_array_mut() else { return };
                points.retain(|q| q["point"] != p["point"]);
                points.push(p);
            };
            match &op.what {
                _ if undone => {}
                What::Hold(..) => {}
                What::Clear => nodes[i]["points"] = json!([]),
                What::Point(p, to, by) => put(nodes, *p, to.as_ref().map(|(t, tp)| (t, *tp)), *by),
                What::All(to) => {
                    nodes[i]["points"] = json!([]);
                    put(nodes, 0, Some((to, 0)), [0.0; 2]);
                    put(nodes, 8, Some((to, 8)), [0.0; 2]);
                }
                What::Size(s) => nodes[i]["size"] = json!(s),
                What::Visible(v) => nodes[i]["shown"] = json!(v),
            }
            let n = &mut nodes[i];
            if !n["moved"].as_array().is_some_and(|m| m.iter().any(|l| *l == op.line)) {
                match n["moved"].as_array_mut() {
                    Some(m) => m.push(json!(op.line)),
                    None => n["moved"] = json!([op.line]),
                }
            }
        }
        lay(nodes);
        out
    }

    /// The call that says this of a frame as things are, if one's alone
    /// to do it, written in numbers.
    fn saying(&self, frame: &str, is: impl Fn(&What) -> bool) -> Option<&Op> {
        // What's before its points were cleared says nothing of them.
        let op = self.ops.iter().rev().filter(|o| o.frame == frame).take_while(|o| !matches!(o.what, What::Clear | What::All(_))).find(|o| is(&o.what))?;
        (op.said.is_some() && self.runs.get(&op.line) == Some(&1)).then_some(op)
    }

    /// The text's changes that give a node its new place: `{"node": its
    /// place among `nodes` (as [`Moves::apply`] left them), "points":
    /// [{"point", "x", "y"}] those that change, "size": [w | null, h |
    /// null], "visible": true | false | null}`, or `{"node", "back": true}`:
    /// the function's calls for it taken away. `[{"span", "text"}]`.
    pub fn place(&self, nodes: &[Value], change: &Value) -> Result<Value, String> {
        let i = change["node"].as_u64().map_or(0, |i| i as usize);
        let n = nodes.get(i).ok_or("no such frame")?;
        let code = n["code"].as_str().ok_or("code can't reach it: no name, no origin frame")?;
        let mut edits: Vec<([usize; 4], String)> = Vec::new();
        if change["back"] == true {
            let mut lines: Vec<usize> = self.ops.iter().filter(|o| o.frame == code).map(|o| o.line).collect();
            lines.sort();
            lines.dedup();
            if let Some(l) = lines.iter().find(|l| !self.top.contains(l) || self.ops.iter().any(|o| o.line == **l && o.frame != code)) {
                return Err(format!("line {l} is in a loop or a condition: change it there"));
            }
            edits.extend(lines.into_iter().map(|l| ([l, 1, l + 1, 1], String::new())));
            return Ok(said(edits));
        }
        let at = |s: &Span| [s.start_line, s.start_col, s.end_line, s.end_col];
        let mut added: Vec<String> = Vec::new();
        let changed = change["points"].as_array().map_or(&[][..], Vec::as_slice);
        if !changed.is_empty() {
            // Not where its calls say: they are said anew.
            let mut whole = self.undone(n, "points") && self.ops.iter().any(|o| o.frame == code && !matches!(o.what, What::Size(_) | What::Visible(_) | What::Hold(..)));
            for c in changed.iter().filter(|_| !whole).collect::<Vec<_>>() {
                let p = index(&c["point"]);
                let Some(op) = self.saying(code, |w| matches!(w, What::Point(q, ..) if *q == p)) else {
                    whole = true;
                    break;
                };
                let What::Point(_, _, was) = &op.what else { continue };
                for ((span, was), k) in op.said.iter().flatten().zip(was).zip(["x", "y"]) {
                    let v = c[k].as_f64().unwrap_or(*was);
                    if number(v) != number(*was) {
                        edits.push((at(span), number(v)));
                    }
                }
            }
            if whole {
                // All its points, the game's own gone first: where it is is
                // all there.
                edits.clear();
                added.push(format!("call BlzFrameClearAllPoints({code})"));
                for p in n["points"].as_array().into_iter().flatten() {
                    let new = changed.iter().find(|c| c["point"] == p["point"]);
                    let [mut x, mut y] = ["x", "y"].map(|k| new.and_then(|c| c[k].as_f64()).or(p[k].as_f64()).unwrap_or(0.0));
                    let point = p["point"].as_str().unwrap_or_default();
                    let to = p["node"].as_u64().map(|t| &nodes[t as usize]);
                    if let Some(to) = to.filter(|t| t["code"].is_string()) {
                        added.push(format!("call BlzFrameSetPoint({code}, FRAMEPOINT_{point}, {}, FRAMEPOINT_{}, {}, {})", to["code"].as_str().unwrap_or_default(), p["toPoint"].as_str().unwrap_or_default(), number(x), number(y)));
                        continue;
                    }
                    // To what code can't reach: where that is on the screen.
                    if let Some(to) = to {
                        let r = |k: usize| to["rect"][k].as_f64().ok_or(format!("{} isn't anywhere", p["to"]));
                        let (tp, [l, b, r, t]) = (index(&p["toPoint"]) as usize, [r(0)?, r(1)?, r(2)?, r(3)?]);
                        x += [l, (l + r) / 2.0, r][tp % 3];
                        y += [t, (t + b) / 2.0, b][tp / 3];
                    }
                    added.push(format!("call BlzFrameSetAbsPoint({code}, FRAMEPOINT_{point}, {}, {})", number(x), number(y)));
                }
            }
        }
        let size = [0, 1].map(|k| change["size"][k].as_f64());
        if size.iter().any(Option::is_some) {
            let now = [0, 1].map(|k| size[k].or(n["size"][k].as_f64()).unwrap_or(0.0));
            let op = self.ops.iter().rev().find(|o| o.frame == code && matches!(o.what, What::Size(_))).filter(|o| o.said.is_some() && self.runs.get(&o.line) == Some(&1));
            match op {
                Some(op) => edits.extend(op.said.iter().flatten().zip(now).map(|(s, v)| (at(s), number(v)))),
                None => added.push(format!("call BlzFrameSetSize({code}, {}, {})", number(now[0]), number(now[1]))),
            }
        }
        if let Some(v) = change["visible"].as_bool() {
            let op = self.ops.iter().rev().find(|o| o.frame == code && matches!(o.what, What::Visible(_))).filter(|o| o.said.is_some() && self.runs.get(&o.line) == Some(&1));
            match op {
                Some(op) => edits.extend(op.said.iter().flatten().map(|s| (at(s), v.to_string()))),
                None => added.push(format!("call BlzFrameSetVisible({code}, {v})")),
            }
        }
        // What the game sets again itself is held.
        for (is, what, name) in [(!changed.is_empty(), "points", "FRAME_HOLD_POINTS"), (change["visible"].is_boolean(), "shown", "FRAME_HOLD_VISIBLE")] {
            if is && self.undone(n, what) {
                added.push(format!("call FrameHold({code}, {name}, true)"));
            }
        }
        if !added.is_empty() {
            let text = added.iter().map(|a| format!("{}{a}\n", self.indent)).collect();
            edits.push(([self.end, 1, self.end, 1], text));
        }
        Ok(said(edits))
    }
}

fn said(mut edits: Vec<([usize; 4], String)>) -> Value {
    edits.sort_by_key(|e| e.0);
    edits.iter().map(|(span, text)| json!({"span": span, "text": text})).collect()
}

#[cfg(test)]
#[path = "moves.test.rs"]
mod tests;
