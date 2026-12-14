//! What the map's code does with frames, for the Console view: a function
//! of the project's JASS it was told of, run as far as that's known
//! without the game (its locals, arrays and loops, constants, the
//! functions and structs' methods it calls ([`structs`]), in its file and
//! the project's others; the rest
//! said). Its calls place the console's frames and make new ones
//! ([`crate::made`]), and all are laid out with them. A frame dragged in
//! the view, the numbers that say its place are changed, or calls put
//! where the function last changes it; only in the function's own file:
//! a number another file has stays. Some the game puts where it wants, or
//! shows, again whenever a unit's selected (a node's `game`: `points`,
//! `shown`): what's set of them stays only held (`FrameHold`, the jvm's
//! own), so it's written with a move, and without it the game's place is
//! shown.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fdf_rs::edit::number;
use fdf_rs::layout::{self, POINTS, Place, Point, To};
use jass_rs::Dialect;
use jass_rs::ast::{Access, BinOp, Expr, ExprKind, FunctionDecl, GlobalDecl, Program, Span, Stmt, TopLevel, UnaryOp};
use serde_json::{Value, json};

use crate::made::Made;

#[path = "moves.structs.rs"]
mod structs;

#[path = "moves.frames.rs"]
mod frames;
#[path = "moves.own.rs"]
mod own;
#[path = "moves.events.rs"]
mod events;
#[path = "moves.timers.rs"]
mod timers;
#[path = "moves.tables.rs"]
mod tables;
#[path = "moves.waits.rs"]
mod waits;
#[path = "moves.told.rs"]
mod told;
#[path = "moves.orders.rs"]
pub(crate) mod orders;
#[path = "moves.healing.rs"]
mod healing;
#[path = "moves.fights.rs"]
mod fights;
#[path = "moves.making.rs"]
pub(crate) mod making;
#[path = "moves.attacks.rs"]
mod attacks;
#[path = "moves.casts.rs"]
mod casts;
#[path = "moves.autos.rs"]
mod autos;
#[path = "moves.items.rs"]
mod items;
#[path = "moves.places.rs"]
pub(crate) mod places;
#[path = "moves.regions.rs"]
mod regions;
#[path = "moves.camera.rs"]
mod camera;
#[path = "moves.sight.rs"]
mod sight;
#[path = "moves.trees.rs"]
mod trees;
#[path = "moves.cells.rs"]
mod cells;
#[path = "moves.groups.rs"]
mod groups;
#[path = "moves.meets.rs"]
mod meets;
#[path = "moves.ways.rs"]
mod ways;
#[path = "moves.soft.rs"]
mod soft;
#[path = "moves.turns.rs"]
mod turns;
#[path = "moves.shops.rs"]
mod shops;
#[path = "moves.spells.rs"]
mod spells;
#[path = "moves.players.rs"]
pub(crate) mod players;
#[path = "moves.units.rs"]
mod units;

pub use events::Act;
pub(crate) use events::control;
pub use frames::Files;
pub(crate) use frames::part_key;
use structs::{Held, TypeCode, Types};

/// The natives read, and how many arguments each has.
const NATIVES: [(&str, usize); 35] = [
    ("BlzFrameClearAllPoints", 1),
    ("BlzFrameSetPoint", 6),
    ("BlzFrameSetAbsPoint", 4),
    ("BlzFrameSetAllPoints", 2),
    ("BlzFrameSetSize", 3),
    ("BlzFrameSetVisible", 2),
    ("FrameHold", 3),
    ("BlzCreateFrame", 4),
    ("BlzCreateSimpleFrame", 3),
    ("BlzCreateFrameByType", 5),
    ("BlzDestroyFrame", 1),
    ("BlzFrameSetParent", 2),
    ("BlzFrameSetScale", 2),
    ("BlzFrameSetText", 2),
    ("BlzFrameSetTexture", 4),
    ("BlzFrameSetModel", 3),
    ("BlzFrameSetFont", 4),
    ("BlzFrameSetTextColor", 2),
    ("BlzFrameSetVertexColor", 2),
    ("BlzFrameSetTextAlignment", 3),
    ("BlzFrameSetAlpha", 2),
    ("BlzFrameSetEnable", 2),
    ("BlzFrameSetValue", 2),
    ("BlzFrameSetMinMaxValue", 3),
    ("BlzFrameSetTooltip", 2),
    ("BlzFrameSetLevel", 2),
    ("BlzFrameAddText", 2),
    ("FrameSetLight", 6),
    ("FrameClearLight", 1),
    // Nothing to see of these.
    ("BlzFrameSetFocus", 2),
    ("BlzFrameCageMouse", 2),
    ("BlzFrameSetStepSize", 2),
    ("BlzFrameSetTextSizeLimit", 2),
    ("BlzFrameClick", 1),
    ("BlzLoadTOCFile", 1),
];

/// The game's script of functions.
const BLIZZARD: &str = "Blizzard.j";

/// `FrameHold`'s names for what's held.
const HOLDS: [(&str, i64); 5] = [("FRAME_HOLD_TEXT", 1), ("FRAME_HOLD_TEXTURE", 2), ("FRAME_HOLD_MODEL", 4), ("FRAME_HOLD_POINTS", 8), ("FRAME_HOLD_VISIBLE", 16)];
const POINTS_HELD: i64 = 8;
const VISIBLE_HELD: i64 = 16;
/// The alignments, by the game's numbers.
pub(crate) const ALIGNS: [&str; 6] = ["TOP", "MIDDLE", "BOTTOM", "LEFT", "CENTER", "RIGHT"];

/// As many statements as a function is run.
const STEPS: usize = 100_000;
/// As many as one that does nothing with frames is.
const SHORT: usize = 10_000;
/// As deep as its functions call each other.
const DEEP: usize = 32;

/// A frame as code reaches it, as [`crate::console`]'s nodes have it
/// (`BlzGetFrameByName("ResourceBarFrame", 0)`); one the code made, by
/// when it was (`#3`).
pub(crate) type Key = String;

/// A value of the script's; None: not known without the game.
#[derive(Debug, Clone, PartialEq)]
enum Val {
    Int(i64),
    Real(f64),
    Bool(bool),
    Text(String),
    Null,
    Frame(Key),
    Point(u8),
    Align(u8),
    Origin(String),
    /// A struct's instance: which struct, its number (0: none).
    Object(usize, i64),
    /// One the code made, by when.
    Trigger(usize),
    Timer(usize),
    Table(usize),
    /// A function, by its place (a condition's: the function's).
    Code(usize),
    /// `FRAMEEVENT_...`.
    Event(i64),
    Player(i64),
    /// common.j's: an event's number, a `limitop`'s.
    Const(i64),
    Dialog(usize),
    Button(usize),
    /// The map's, by its place; those the code made after.
    Unit(usize),
    /// Whose, in which slot.
    Item(usize),
    Group(usize),
    Location(usize),
    Rect(usize),
    Region(usize),
    Fog(usize),
    Camera(usize),
    /// A destructable: the map's, then those the code made.
    Tree(usize),
}

impl Val {
    /// As the script's integers have it: an instance is its number.
    fn plain(self) -> Val {
        if let Val::Object(_, n) = self { Val::Int(n) } else { self }
    }

    fn real(&self) -> Option<f64> {
        match self {
            Val::Int(i) => Some(*i as f64),
            Val::Real(r) => Some(*r),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum What {
    Clear,
    /// Its point, to a frame's point (None: the screen's place), by.
    Point(u8, Option<(Key, u8)>, [f64; 2]),
    All(Key),
    Size([f64; 2]),
    Visible(bool),
    /// `FrameHold`: what of it, held or let go.
    Hold(i64, bool),
    /// A TOC's files read (its path).
    Toc(String),
    /// Made: of what, its name, its parent, its context.
    Made(Of, String, Option<Key>, i64),
    Destroyed,
    Parent(Key),
    Set(Set),
    /// A dialog's window put as it's shown: its buttons' frames, which
    /// each is ([`crate::made::Made::dialog`]).
    Dialog(Vec<(Key, usize)>),
}

/// What a frame's made of: a definition of a TOC's file (a simple frame's:
/// `true`), or a type inheriting one (or nothing).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Of {
    Named(String, bool),
    Type(String, String),
}

/// How a frame looks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Set {
    Scale(f64),
    Text(String),
    Texture(String),
    /// A file, the camera it's seen through (under 0: none).
    Model(String, i64),
    Font(String, f64),
    TextColor(u32),
    Color(u32),
    /// Down, across ([`ALIGNS`]).
    Align(u8, u8),
    Alpha(i64),
    Enable(bool),
    Value(f64),
    Range(f64, f64),
    Step(f64),
    Level(i64),
    /// A text area's line.
    Add(String),
    /// A check box clicked.
    Checked(bool),
    /// The frame shown while the mouse is over it.
    Tip(Key),
    /// Where the light goes, its colour, the ambient one's; None: none.
    Light(Option<([f64; 3], u32, u32)>),
}

/// Where a literal is written: its span, its statement's line.
type Said = (Span, usize);

/// A call made, in the order they are.
#[derive(Debug, Clone)]
pub(crate) struct Op {
    pub(crate) frame: Key,
    pub(crate) what: What,
    /// (0: no line's, the player's.)
    pub(crate) line: usize,
    /// What the player did that it was made for; None: the function's own.
    by: Option<Rc<str>>,
    /// The native's name.
    pub(crate) name: String,
    /// The function's own statement it was made in (its place among them).
    top: usize,
    /// Where its numbers (its boolean) are written, when they're literals
    /// (there, or given to the function that makes the call).
    said: Vec<Option<Said>>,
}

/// What a function does with frames.
#[derive(Debug, Default)]
pub struct Moves {
    ops: Vec<Op>,
    /// What isn't known without the game, by line.
    pub notes: Vec<(usize, String)>,
    /// Has the map's script `FrameHold` (it's the jvm's)?
    hold: bool,
    /// The function's place among the file's.
    function: usize,
    /// How many times each line was run.
    runs: HashMap<usize, usize>,
    /// The function's own statements, in no block: their lines, and where
    /// a call put after each goes (before this line).
    top: Vec<(usize, usize)>,
    /// The function's variables as its own statements set them: after
    /// which one, the variable, the frame or the struct's instance it has
    /// (None: not one known).
    vars: Vec<(usize, String, Option<Val>)>,
    /// The structs' fields that have frames.
    held: Vec<Held>,
    /// The FDF files and TOCs as they're typed, by the game's names for
    /// them (lower case).
    pub(crate) typed: HashMap<String, String>,
    /// Where a call put at its end goes (before this line), and how far in.
    end: usize,
    indent: String,
    /// What the player did, what each ran (for the page).
    pub(crate) played: Vec<Value>,
    /// The events the code waits for.
    waits: events::Waits,
    /// Those of no frame (for the page), the dialogs shown.
    pub(crate) events: Vec<Value>,
    pub(crate) dialogs: Vec<Value>,
    /// The units selected by what the player did here, or by the code (as
    /// the game keeps them), the one whose panel and commands are shown.
    pub(crate) selected: Option<(Vec<usize>, Option<usize>)>,
    /// The viewer's gold, lumber, food, as the code has them.
    pub(crate) resources: Option<players::Resources>,
    /// The upgrades' levels the code set, by player.
    pub(crate) techs: HashMap<(i64, String), i32>,
    /// The map's units as the code leaves them.
    pub(crate) units: Option<Vec<crate::console::Placed>>,
    /// The timers running (for the page), the time there is.
    pub(crate) timers: Vec<Value>,
    pub(crate) time: f64,
    /// The hour of the day, if the code has to do with it.
    pub(crate) hour: Option<f64>,
    /// Does a unit have life or mana to come back yet?
    pub(crate) mends: bool,
}

/// A function of the project's.
#[derive(Debug, Clone)]
struct Func {
    /// By its scopes' names and its own (a method's: its struct's too).
    name: String,
    /// Its scopes' names, each with a dot: where its names are looked for.
    scope: Rc<str>,
    /// A method's struct (its place among the types).
    class: Option<usize>,
    f: Rc<FunctionDecl>,
    /// Every function's name it calls.
    calls: Rc<HashSet<String>>,
    /// The globals and fields it sets.
    sets: Rc<HashSet<String>>,
    /// The file it's in; None: the one shown.
    file: Option<Rc<str>>,
}

/// A global: its name with its scopes', how it's declared.
type Global = (String, GlobalDecl);

/// A file of the project's code as [`read`] wants the others: what it
/// declares, the TOCs it loads.
#[derive(Debug, Clone, Default)]
pub struct Code {
    functions: Vec<Func>,
    globals: Vec<Global>,
    types: Vec<TypeCode>,
    libraries: Vec<String>,
    tocs: Vec<String>,
}

impl Func {
    fn new(name: String, scope: &str, f: FunctionDecl, file: Option<&Rc<str>>) -> Func {
        let names = std::cell::RefCell::new(HashSet::new());
        calls(&f.body, &|n| {
            names.borrow_mut().insert(n.to_string());
            false
        });
        let mut sets = HashSet::new();
        structs::sets(&f.body, &mut sets);
        locals(&f).keys().for_each(|l| {
            sets.remove(l);
        });
        Func { name, scope: scope.into(), class: None, f: Rc::new(f), calls: Rc::new(names.into_inner()), sets: Rc::new(sets), file: file.cloned() }
    }
}

impl Code {
    /// A file not shown, by the name it's said by; nothing of one that
    /// doesn't parse.
    pub fn read(name: &str, text: &str, dialect: Dialect) -> Code {
        let Ok(program) = jass_rs::parse_with(text, dialect) else { return Code::default() };
        Code::of(&program, Some(name.into()))
    }

    /// The game's own scripts: what the constants are, what the `...BJ`s
    /// do. (A `PolledWait` is [`waits`]'.)
    pub(crate) fn games(game: &wc3_server::game::Game) -> Vec<Code> {
        ["common.j", BLIZZARD]
            .into_iter()
            .filter_map(|name| {
                let text = wc3_server::document::decode(game.read(&format!("Scripts\\{name}"))?.0);
                let mut code = Code::read(name, &text, Dialect::VJass);
                code.functions.retain(|f| f.name != "PolledWait");
                Some(code)
            })
            .collect()
    }

    fn of(program: &Program, file: Option<Rc<str>>) -> Code {
        let mut all = Vec::new();
        functions(&program.items, "", &mut all);
        let mut named = Vec::new();
        globals(&program.items, "", &mut named);
        let mut types = Vec::new();
        structs::types(&program.items, "", file.as_ref(), &mut types);
        let mut libraries = Vec::new();
        structs::libraries(&program.items, &mut libraries);
        let mut methods = Vec::new();
        structs::methods(&program.items, "", &mut methods);
        let tocs = tocs(all.iter().chain(&methods));
        let functions = all.into_iter().map(|(name, f)| Func::new(name.clone(), &name[..name.len() - f.sig.name.len()], f, file.as_ref())).collect();
        Code { functions, globals: named, types, libraries, tocs }
    }
}

/// Which functions make frames or place them, themselves or by what they
/// call.
fn touching(all: &[Func], yes: &dyn Fn(&str) -> bool) -> Vec<bool> {
    let mut callers: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut out = vec![false; all.len()];
    let mut next = Vec::new();
    for (i, f) in all.iter().enumerate() {
        out[i] = f.calls.iter().any(|n| yes(n));
        if out[i] {
            next.push(i);
        }
        f.calls.iter().for_each(|n| callers.entry(n).or_default().push(i));
    }
    while let Some(i) = next.pop() {
        // (Said as a function's, a struct's: `function S.m`.)
        let own = &all[i].f.sig.name;
        let given = callers.iter().filter(|(n, _)| n.strip_prefix("function ").is_some_and(|f| f.rsplit('.').next() == Some(own))).flat_map(|c| c.1);
        for &c in callers.get(own.as_str()).into_iter().flatten().chain(given) {
            if !out[c] {
                out[c] = true;
                next.push(c);
            }
        }
    }
    out
}

/// The functions of a program, by their scopes' names and theirs.
fn functions(items: &[TopLevel], scope: &str, out: &mut Vec<(String, FunctionDecl)>) {
    for item in items {
        match item {
            TopLevel::Function(f) => out.push((format!("{scope}{}", f.sig.name), f.clone())),
            TopLevel::Library(l) => functions(&l.items, &format!("{scope}{}.", l.name), out),
            i => i.static_if_items().for_each(|i| functions(std::slice::from_ref(i), scope, out)),
        }
    }
}

fn calls(body: &[Stmt], yes: &dyn Fn(&str) -> bool) -> bool {
    body.iter().any(|s| match s {
        Stmt::Call { name, args, .. } => yes(name) || args.iter().any(|a| called(a, yes)),
        Stmt::Set { value, .. } | Stmt::Local { initializer: Some(value), .. } | Stmt::Return { value: Some(value), .. } => called(value, yes),
        Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => branches.iter().any(|b| called(&b.0, yes) || calls(&b.1, yes)) || else_branch.as_ref().is_some_and(|b| calls(b, yes)),
        Stmt::Loop { body, .. } => calls(body, yes),
        Stmt::ExitWhen { cond, .. } => called(cond, yes),
        Stmt::Debug { stmt, .. } => calls(std::slice::from_ref(stmt), yes),
        Stmt::CallMethod { call, .. } => called(call, yes),
        Stmt::SetMember { target, index, value, .. } => matches!(&target.kind, ExprKind::Member(_, n) if yes(&format!("operator {n}="))) || [Some(target), index.as_ref(), Some(value)].into_iter().flatten().any(|e| called(e, yes)),
        _ => false,
    })
}

fn places(name: &str) -> bool {
    NATIVES.iter().any(|n| n.0 == name)
}

/// Every function's call in an expression.
fn called(e: &Expr, yes: &dyn Fn(&str) -> bool) -> bool {
    let is = match &e.kind {
        ExprKind::Call(name, _) | ExprKind::MethodCall(_, name, _) => yes(name),
        ExprKind::Member(_, name) => yes(&format!("operator {name}")),
        ExprKind::FuncRef(name) => yes(&format!("function {name}")),
        _ => false,
    };
    is || e.children().iter().any(|c| called(c, yes))
}

/// The functions and structs' methods of a file that make frames or place
/// them, themselves or by the file's others they call: their names and
/// lines.
pub fn list(text: &str, dialect: Dialect) -> Vec<(String, usize)> {
    // Most files have none: not parsed.
    if !NATIVES.iter().any(|n| text.contains(n.0)) {
        return Vec::new();
    }
    let Ok(program) = jass_rs::parse_with(text, dialect) else { return Vec::new() };
    let mut all = Vec::new();
    functions(&program.items, "", &mut all);
    let mut all: Vec<Func> = all.into_iter().map(|(name, f)| Func::new(name, "", f, None)).collect();
    all.extend(structs::own_methods(&program.items));
    let touching = touching(&all, &places);
    all.into_iter().zip(touching).filter(|(f, t)| *t && !f.f.sig.name.starts_with("operator")).map(|(f, _)| (f.name, f.f.sig.line)).collect()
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
    /// With what it gives.
    Return(Option<Val>),
    /// Stopped ([`waits`]): in the statement itself, not in a body of it.
    Wait(bool),
}

/// A function being run: its variables by their names (an array's
/// elements `name[i]`), where the literals it was given are written.
#[derive(Default)]
struct Scope {
    /// Its library's name with a dot, as [`functions`] has it.
    library: String,
    vars: HashMap<String, Option<Val>>,
    /// Their types.
    types: HashMap<String, String>,
    /// A method's struct.
    class: Option<usize>,
    given: HashMap<String, Said>,
    /// Another file's: the line of the one shown it was called from, what
    /// file it is.
    from: Option<(usize, Rc<str>)>,
}

/// The program being run.
struct Run<'a> {
    functions: &'a [Func],
    /// Which of them a name may mean, in their order.
    named: HashMap<String, Vec<usize>>,
    /// Which of them make frames or place them.
    touching: Vec<bool>,
    /// By their names, a library's private ones with its name before.
    /// (a struct's fields: [`structs`]).
    globals: HashMap<String, Option<Val>>,
    private: HashSet<String>,
    /// How they're declared, by the same names.
    declared: HashMap<String, (Rc<str>, &'a GlobalDecl)>,
    /// What functions this one can't come to set: not known to be as it's
    /// declared.
    elsewhere: HashSet<&'a str>,
    /// Arrays and fields a block not run sets.
    forgotten: HashSet<String>,
    types: Types,
    libraries: HashSet<&'a str>,
    scopes: Vec<Scope>,
    /// The function's own statement being run.
    top: usize,
    /// How many frames were made.
    made: usize,
    out: Moves,
    steps: usize,
    /// The line run now; the globals taken as they're declared though
    /// other code sets them.
    line: usize,
    assumed: Vec<(usize, String)>,
    /// What the frames it makes are by their definitions.
    defs: frames::Defs<'a>,
    events: events::Events,
    timers: timers::Timers,
    told: told::Told,
    units: units::Units,
    items: items::Items,
    healing: healing::Healing,
    fights: fights::Fights,
    works: making::Works,
    attacks: attacks::Attacks,
    casts: casts::Casts,
    autos: autos::Autos,
    shops: shops::Shops,
    sight: sight::Sight,
    trees: trees::Trees,
    ways: ways::Ways,
    camera: camera::Camera,
    players: players::Players,
    places: places::Places,
    regions: regions::Regions,
    orders: orders::Orders,
    tables: tables::Tables,
    waiting: waits::Waiting<'a>,
    /// The last `key` given its number.
    keys: Cell<i64>,
    /// What the player did that's run now.
    cause: Option<Rc<str>>,
    /// As many steps as may be run now.
    limit: usize,
}

impl Func {
    /// A library's public one, by its name from outside.
    fn public_as(&self) -> Option<String> {
        (self.class.is_none() && self.f.sig.modifiers.access == Access::Public).then(|| self.name.replace('.', "_"))
    }
}

impl<'a> Run<'a> {
    /// The line of the file shown: this one, or the call's of what's in
    /// another.
    fn here(&self, line: usize) -> usize {
        self.scopes.last().and_then(|s| s.from.as_ref()).map_or(line, |f| f.0)
    }

    fn note(&mut self, line: usize, message: &str) {
        let said = self.scopes.last().and_then(|s| s.from.as_ref()).map(|f| format!("{message} ({} line {line})", f.1));
        let message = said.as_deref().unwrap_or(message);
        let line = self.here(line);
        if !self.out.notes.iter().any(|n| n.0 == line && n.1 == message) {
            self.out.notes.push((line, message.to_string()));
        }
    }

    fn scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("a function runs")
    }

    /// A global's name as `globals` has it: its library's private one's
    /// with the library's.
    fn global(&self, name: &str) -> String {
        let library = self.scopes.last().map_or("", |s| &s.library);
        let plain = name.split('[').next().unwrap_or(name);
        // An inner scope's, then those around it.
        let mut scope = library;
        while !scope.is_empty() {
            if self.private.contains(&format!("{scope}{plain}")) {
                return format!("{scope}{name}");
            }
            scope = scope[..scope.len() - 1].rfind('.').map_or("", |i| &scope[..=i]);
        }
        name.into()
    }

    /// A variable's value; None: there's no such one.
    fn var(&mut self, name: &str) -> Option<Option<Val>> {
        if let Some(v) = self.scopes.last().and_then(|s| s.vars.get(name)) {
            return Some(v.clone());
        }
        let array = name.split('[').next().unwrap_or(name);
        // A local array's element not set yet.
        if array != name && self.scopes.last().is_some_and(|s| s.vars.contains_key(array)) {
            return Some(None);
        }
        // A method's struct's, said with no `this.`.
        if let Some(v) = self.own_field(name) {
            return Some(v);
        }
        let key = self.global(name);
        if let Some(v) = self.globals.get(&key) {
            return Some(v.clone());
        }
        let plain = key.split('[').next().unwrap_or(&key).to_string();
        let (scope, decl) = self.declared.get(&plain).cloned()?;
        if decl.is_constant || decl.is_array && array == name {
            return Some(None);
        }
        Some(self.initial(&key, &plain, decl, &scope, None))
    }

    /// What's declared as it is when nothing has set it yet: what it's
    /// declared with, none of its type's. Where other code may have set it
    /// not known, but for a value written there (said so).
    fn initial(&mut self, key: &str, plain: &str, decl: &GlobalDecl, scope: &str, class: Option<usize>) -> Option<Val> {
        let unset = decl.initializer.as_ref().is_none_or(|e| e.kind == ExprKind::Null);
        let v = if self.forgotten.contains(plain) || unset && self.elsewhere.contains(decl.name.as_str()) {
            None
        } else if let Some(e) = &decl.initializer {
            self.scopes.push(Scope { library: scope.into(), class, from: self.scopes.last().and_then(|s| s.from.clone()), ..Scope::default() });
            let was = self.places.regions_made();
            let v = if self.scopes.len() < DEEP { self.value(e, decl.line) } else { None };
            self.places.too_early(was);
            self.scopes.pop();
            if v.is_some() && self.elsewhere.contains(decl.name.as_str()) && !plain.starts_with("bj_") {
                self.assumed.push((self.line, decl.name.clone()));
            }
            self.typed(&decl.type_name, class, scope, v)
        } else {
            self.none_of(&decl.type_name, class, scope)
        };
        self.globals.insert(key.into(), v.clone());
        v
    }

    fn put(&mut self, name: &str, v: Option<Val>) {
        let array = name.split('[').next().unwrap_or(name);
        let own = self.scopes.last().is_some_and(|s| s.vars.contains_key(array));
        if !own && self.put_own_field(name, v.clone()) {
            return;
        }
        let v = if own {
            let s = self.scope();
            let (ty, class, library) = (s.types.get(array).cloned().unwrap_or_default(), s.class, s.library.clone());
            let v = self.typed(&ty, class, &library, v);
            let s = self.scope();
            s.given.remove(name);
            s.vars.insert(name.into(), v.clone());
            v
        } else {
            let key = self.global(name);
            let of = self.declared.get(key.split('[').next().unwrap_or(&key)).cloned();
            let v = if let Some((scope, d)) = of { self.typed(&d.type_name, None, &scope, v) } else { v };
            self.globals.insert(key, v.clone());
            v
        };
        // The variables the function shown can say: its own, globals it
        // sees.
        let seen = |s: &Scope| !s.vars.contains_key(array) && (self.global(name) == name || self.scopes.last().is_some_and(|l| l.library == s.library));
        if !self.events.playing && if own { self.scopes.len() == 1 } else { self.scopes.first().is_some_and(seen) } {
            let held = v.filter(|v| matches!(v, Val::Frame(_) | Val::Object(..)));
            self.out.vars.push((self.top, name.into(), held));
        }
    }

    /// The function a name means here: its library's own first.
    fn function(&self, name: &str) -> Option<usize> {
        let library = self.scopes.last().map_or("", |s| &s.library);
        let own = format!("{library}{name}");
        let named = self.named.get(name).map_or(&[][..], |n| n);
        let is = |yes: &dyn Fn(&Func) -> bool| named.iter().copied().find(|i| self.functions[*i].f.sig.name == name && yes(&self.functions[*i]));
        let file = self.scopes.last().and_then(|s| s.from.as_ref()).map(|f| &f.1);
        is(&|f| f.name == own)
            .or_else(|| is(&|f| f.class.is_none() && f.file.as_ref() == file))
            .or_else(|| is(&|f| f.class.is_none() && f.f.sig.modifiers.access != Access::Private))
            // A public one by its library's name.
            .or_else(|| named.iter().copied().find(|i| self.functions[*i].public_as().as_deref() == Some(name)))
    }

    /// A function of the project's called (a method with its `this`); None: what it gives isn't known.
    fn run(&mut self, f: usize, v: Vec<Option<Val>>, given: Vec<Option<Said>>, line: usize, this: Option<Val>) -> Option<Val> {
        if self.stopped() {
            return None;
        }
        if self.scopes.len() >= DEEP {
            self.note(line, "functions calling each other too deep: not followed");
            return None;
        }
        let functions = self.functions;
        let at = f;
        let Func { scope, class, f, file, .. } = &functions[f];
        let from = file.as_ref().map(|file| (self.here(line), file.clone()));
        let mut s = Scope { library: scope.to_string(), class: *class, from, ..Scope::default() };
        s.vars.extend(this.map(|t| ("this".to_string(), Some(t))));
        for ((p, v), given) in f.sig.params.iter().zip(v.into_iter().chain(std::iter::repeat(None))).zip(given.into_iter().chain(std::iter::repeat(None))) {
            let v = self.typed(&p.type_name, *class, scope, v);
            s.vars.insert(p.name.clone(), v);
            s.types.insert(p.name.clone(), p.type_name.clone());
            s.given.extend(given.map(|g| (p.name.clone(), g)));
        }
        self.scopes.push(s);
        let flow = self.block(&f.body);
        let scope = self.scopes.pop();
        if matches!(flow, Flow::Wait(_)) {
            self.left(waits::Part::Call(at, scope, line));
            return None;
        }
        self.given_back(at, flow, line)
    }

    /// What a function run gives.
    fn given_back(&mut self, f: usize, flow: Flow, line: usize) -> Option<Val> {
        self.line = line;
        let functions = self.functions;
        let Func { scope, class, f, .. } = &functions[f];
        let v = if let Flow::Return(v) = flow { v } else { None };
        self.typed(f.sig.returns.as_deref().unwrap_or(""), *class, scope, v)
    }

    fn value(&mut self, e: &Expr, line: usize) -> Option<Val> {
        if self.stopped() {
            return None;
        }
        Some(match &e.kind {
            ExprKind::IntLiteral(i) => Val::Int(*i),
            ExprKind::RealLiteral(r) => Val::Real(*r),
            ExprKind::StringLiteral(s) => Val::Text(s.clone()),
            ExprKind::BoolLiteral(b) => Val::Bool(*b),
            ExprKind::Null => Val::Null,
            ExprKind::Var(name) => match self.var(name) {
                // (Blizzard.j's filters, made as the map starts: `filterX` of
                // `XFilter`.)
                Some(Some(Val::Null) | None) if name.strip_prefix("filter").is_some_and(|n| self.code(&format!("{n}Filter")).is_some()) => Val::Code(self.code(&format!("{}Filter", &name["filter".len()..]))?),
                // (What Blizzard.j keeps of the map as it starts.)
                Some(None) if name.starts_with("bj_mapInitial") => self.own_rect(name)?,
                Some(v) => v?,
                None => match name.strip_prefix("FRAMEPOINT_").and_then(|p| POINTS.iter().position(|q| *q == p)) {
                    Some(p) => Val::Point(p as u8),
                    None if HOLDS.iter().any(|h| h.0 == name) => Val::Int(HOLDS.iter().find(|h| h.0 == name)?.1),
                    None if name.starts_with("ORIGIN_FRAME_") => Val::Origin(name.clone()),
                    None if events::named(name).is_some() => Val::Event(events::named(name)?),
                    // As the build has them: `ExecuteFunc(SCOPE_PRIVATE + "F")`.
                    None if name == "SCOPE_PREFIX" || name == "SCOPE_PRIVATE" => {
                        let scope = self.scopes.last()?.library.trim_end_matches('.').replace('.', "_");
                        Val::Text(if scope.is_empty() { scope } else { scope + if name == "SCOPE_PREFIX" { "_" } else { "__" } })
                    }
                    None if name.starts_with("gg_unit_") => self.editors(name)?,
                    None if name.starts_with("gg_rct_") => self.own_rect(name)?,
                    None if name.starts_with("gg_cam_") => self.own_camera(name)?,
                    None if name.starts_with("gg_dest_") => self.own_tree(name)?,
                    None if name == "DEBUG_MODE" => Val::Bool(false),
                    None if name.starts_with("LIBRARY_") => Val::Bool(self.libraries.contains(&name["LIBRARY_".len()..])),
                    None => Val::Align(name.strip_prefix("TEXT_JUSTIFY_").and_then(|p| ALIGNS.iter().position(|q| *q == p))? as u8),
                },
            },
            ExprKind::ArrayAccess(name, i) => {
                let Val::Int(i) = self.value(i, line)?.plain() else { return None };
                return self.element(name, i, line);
            }
            ExprKind::FuncRef(name) => Val::Code(self.code(name)?),
            ExprKind::This => self.var("this")??,
            ExprKind::Member(of, name) => return self.member(of, name, None, line),
            ExprKind::Index(of, i) => {
                let Val::Int(i) = self.value(i, line)?.plain() else { return None };
                return self.index(of, i, line);
            }
            ExprKind::MethodCall(of, name, args) => return self.remembered(|run| run.method_call(of, name, args, line)),
            ExprKind::Call(name, args) => return self.remembered(|run| run.call(name, args, line, true)),
            ExprKind::Unary(op, e) => match (op, self.value(e, line)?) {
                (UnaryOp::Neg, Val::Int(i)) => Val::Int(i.checked_neg()?),
                (UnaryOp::Neg, Val::Real(r)) => Val::Real(-r),
                (UnaryOp::Plus, v @ (Val::Int(_) | Val::Real(_))) => v,
                (UnaryOp::Not, Val::Bool(b)) => Val::Bool(!b),
                _ => return None,
            },
            ExprKind::Binary(a, op, b) => {
                let a = self.value(a, line);
                // One side enough: the other isn't run.
                match (op, &a) {
                    (BinOp::And, Some(Val::Bool(false))) => return Some(Val::Bool(false)),
                    (BinOp::Or, Some(Val::Bool(true))) => return Some(Val::Bool(true)),
                    _ => {}
                }
                let b = self.value(b, line);
                match (op, &b) {
                    (BinOp::And, Some(Val::Bool(false))) => return Some(Val::Bool(false)),
                    (BinOp::Or, Some(Val::Bool(true))) => return Some(Val::Bool(true)),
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
                Stmt::Set { name, index, .. } => {
                    if index.is_some() {
                        self.forget_array(name);
                    } else {
                        self.put(name, None);
                    }
                }
                Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => {
                    branches.iter().for_each(|b| self.forget(&b.1));
                    else_branch.iter().for_each(|b| self.forget(b));
                }
                Stmt::Loop { body, .. } => self.forget(body),
                Stmt::Debug { stmt, .. } => self.forget(std::slice::from_ref(stmt)),
                Stmt::SetMember { target: Expr { kind: ExprKind::Member(_, name), .. }, .. } => self.forget_member(name),
                Stmt::Call { name, args, line, .. } => self.forget_saved(name, args, *line),
                _ => {}
            }
        }
    }

    /// Which of an array's is set isn't known: none of them is.
    fn forget_array(&mut self, name: &str) {
        let of = format!("{name}[");
        if let Some(s) = self.scopes.last_mut().filter(|s| s.vars.contains_key(name)) {
            s.vars.iter_mut().filter(|(k, _)| k.starts_with(&of)).for_each(|(_, v)| *v = None);
            return;
        }
        if self.scopes.last().and_then(|s| s.class).is_some_and(|c| self.types.field(c, name).is_some()) {
            return self.forget_member(name);
        }
        let key = self.global(name);
        let of = format!("{key}[");
        self.globals.iter_mut().filter(|(k, _)| k.starts_with(&of)).for_each(|(_, v)| *v = None);
        self.forgotten.insert(key);
    }

    /// A block of this run or not: said when it makes or places frames.
    fn skip(&mut self, bodies: &[&[Stmt]], line: usize, why: &str) {
        let functions = self.functions;
        let touching: HashSet<&str> = functions.iter().zip(&self.touching).filter(|(_, t)| **t).map(|(f, _)| f.f.sig.name.as_str()).collect();
        let games = self.scopes.last().and_then(|s| s.from.as_ref()).is_some_and(|f| *f.1 == *BLIZZARD);
        if !games && bodies.iter().any(|b| calls(b, &|n| places(n) || events::hears(n) || touching.contains(&n))) {
            self.note(line, why);
        }
        bodies.iter().for_each(|b| self.forget(b));
    }

    fn block(&mut self, body: &'a [Stmt]) -> Flow {
        self.go(body, 0, waits::Memo::default())
    }

    /// A body's statement.
    fn statement(&mut self, body: &'a [Stmt], i: usize) -> Flow {
        let s = &body[i];
        self.steps += 1;
        if self.steps > self.limit {
            if self.limit == STEPS {
                self.note(s.line(), "too long a loop: not run to its end");
            }
            return Flow::Return(None);
        }
        if !self.events.playing && self.scopes.len() == 1 && std::ptr::eq(body, self.own()) {
            self.top = i;
        }
        if self.scopes.last().is_some_and(|s| s.from.is_none()) {
            *self.out.runs.entry(s.line()).or_default() += 1;
        }
        self.line = s.line();
        match s {
            Stmt::Local { type_name, name, initializer, is_array, line, .. } => {
                let v = initializer.as_ref().filter(|_| !is_array).and_then(|e| self.value(e, *line));
                if self.stopped() {
                    return Flow::Wait(true);
                }
                self.scope().vars.insert(name.clone(), None);
                self.scope().types.insert(name.clone(), type_name.clone());
                self.put(name, v);
            }
            Stmt::Set { name, index, op, value, line, .. } => {
                let index = index.as_ref().map(|i| self.value(i, *line));
                let mut v = self.value(value, *line);
                if self.stopped() {
                    return Flow::Wait(true);
                }
                let name = match index {
                    None => name.clone(),
                    Some(Some(Val::Int(i) | Val::Object(_, i))) => {
                        if self.set_element(name, i, v.clone(), *line) {
                            return if self.stopped() { Flow::Wait(true) } else { Flow::Next };
                        }
                        format!("{name}[{i}]")
                    }
                    Some(_) => {
                        self.forget_array(name);
                        return Flow::Next;
                    }
                };
                if let Some(op) = op {
                    v = self.var(&name).flatten().zip(v).and_then(|(a, b)| binary(*op, a, b));
                }
                let was = self.varies(&name).then(|| self.var(&name).flatten());
                self.put(&name, v);
                if let Some(was) = was {
                    self.varied(&name, was, *line);
                }
            }
            Stmt::Call { name, args, line, .. } => {
                self.call(name, args, *line, false);
                if self.stopped() {
                    return Flow::Wait(true);
                }
            }
            Stmt::If { branches, else_branch, line, .. } | Stmt::StaticIf { branches, else_branch, line, .. } => {
                let mut run = else_branch.as_deref();
                let mut unknown = false;
                for (cond, body) in branches {
                    let is = self.value(cond, *line);
                    if self.stopped() {
                        return Flow::Wait(true);
                    }
                    match is {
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
            Stmt::Loop { body, .. } => return self.looped(body),
            Stmt::ExitWhen { cond, line } => match self.value(cond, *line) {
                _ if self.stopped() => return Flow::Wait(true),
                Some(Val::Bool(true)) => return Flow::Exit,
                Some(Val::Bool(false)) => {}
                _ => {
                    self.skip(&[body], *line, "how many times it goes round isn't known without the game: not run here");
                    return Flow::Exit;
                }
            },
            Stmt::Return { value, line } => {
                let v = value.as_ref().and_then(|e| self.value(e, *line));
                return if self.stopped() { Flow::Wait(true) } else { Flow::Return(v) };
            }
            // Left out of a map as it's played.
            Stmt::Debug { .. } => {}
            Stmt::SetMember { target, index, op, value, line, .. } => {
                self.set_member(target, index.as_ref(), *op, value, *line);
                if self.stopped() {
                    return Flow::Wait(true);
                }
            }
            Stmt::CallMethod { call, line, .. } => {
                self.value(call, *line);
                if self.stopped() {
                    return Flow::Wait(true);
                }
            }
        }
        Flow::Next
    }

    /// The statements of the function shown (the first run).
    fn own(&self) -> &[Stmt] {
        &self.functions[self.out.function].f.body
    }

    /// Where a literal given is written: here, or where this function was
    /// given it; None: another file has it.
    fn said(&self, e: &Expr, line: usize) -> Option<Said> {
        let here = self.scopes.last()?.from.is_none();
        match &e.kind {
            ExprKind::Var(name) => self.scopes.last()?.given.get(name).copied(),
            _ => (here && literal(e)).then_some((e.span, line)),
        }
    }

    /// A call, its value wanted or not.
    fn call(&mut self, name: &str, args: &[Expr], line: usize, wanted: bool) -> Option<Val> {
        if !places(name) {
            // A method's struct's, said with no `this.`.
            if let Some(v) = self.own_method(name, args, line) {
                return v;
            }
            if let Some(f) = self.function(name) {
                let given = args.iter().map(|a| self.said(a, line)).collect();
                let v = args.iter().map(|a| self.value(a, line)).collect();
                if self.stopped() {
                    return None;
                }
                if wanted || self.touching[f] {
                    return self.run(f, v, given, line, None);
                }
                // It only sets things: run if it isn't long.
                let (steps, limit) = (self.steps, self.limit);
                self.limit = limit.min(steps + SHORT);
                self.run(f, v, given, line, None);
                let over = self.steps > self.limit && !self.stopped();
                self.limit = limit;
                if !over {
                    return None;
                }
                self.steps = steps;
                let functions = self.functions;
                let Func { scope, f, .. } = &functions[f];
                self.scopes.push(Scope { library: scope.to_string(), vars: locals(f), ..Scope::default() });
                self.forget(&f.body);
                self.scopes.pop();
                return None;
            }
            // `S(x)`, `thistype(x)`, `integer(x)`: the number as another's.
            if let [x] = args
                && (name == "integer" || self.types.named(name, self.scopes.last().and_then(|s| s.class), self.scopes.last().map_or("", |s| &s.library)).is_some())
            {
                let v = self.value(x, line).map(Val::plain);
                let s = self.scopes.last()?;
                let (class, library) = (s.class, s.library.clone());
                return self.typed(name, class, &library, v);
            }
            if name.starts_with("BlzFrameSet") {
                self.note(line, &format!("{name} isn't shown here"));
            }
            let v: Vec<Option<Val>> = args.iter().map(|a| self.value(a, line).map(Val::plain)).collect();
            if self.stopped() {
                return None;
            }
            // (A location's: as its numbers'.)
            let given = match self.by_numbers(name, &v) {
                Some(Ok(plain)) => Some(plain),
                Some(Err(none)) => return none,
                None => None,
            };
            let (plain, v) = given.unwrap_or_else(|| (name.to_string(), v));
            let name = &plain;
            if let Some(v) = self.ground(name, &v, line) {
                return v;
            }
            let table = args.first().and_then(|a| if let ExprKind::Var(n) | ExprKind::Member(_, n) = &a.kind { Some(n.as_str()) } else { None });
            if let Some(v) = self.trigger(name, &v, line).or_else(|| self.timer(name, &v, line)).or_else(|| self.shops(name, &v, line)).or_else(|| self.sights(name, &v, line)).or_else(|| self.cameras(name, &v, line)).or_else(|| self.tree(name, &v, line)).or_else(|| self.order(name, &v, line)).or_else(|| self.told(name, &v, line)).or_else(|| self.player(name, &v, line)).or_else(|| self.thing(name, &v, line)).or_else(|| self.unit(name, &v, line)).or_else(|| self.table(name, &v, table, line)).or_else(|| self.wait(name, &v, line)).or_else(|| self.heals(name, &v)).or_else(|| self.fights(name, &v, line)) {
                // (What asks changes nothing: a limit come to isn't told by it.)
                if ["Set", "Kill", "Unit", "Add", "Revive", "Select", "Issue"].iter().any(|n| name.starts_with(n)) {
                    self.limits(false, line);
                }
                return v;
            }
            let got = self.got(name, &v).or_else(|| known(name, &v)).map(|v| if let Val::Frame(f) = v { Val::Frame(self.same(&f)) } else { v });
            if let Some(Val::Frame(f)) = &got
                && name == "BlzGetFrameByName"
                && !self.events.playing
                && self.late(f)
            {
                self.note(line, &format!("{f} is null in the map's initialization: the game makes it after"));
            }
            return got;
        }
        let v: Vec<Option<Val>> = args.iter().map(|a| self.value(a, line).map(Val::plain)).collect();
        if self.stopped() {
            return None;
        }
        if NATIVES.iter().any(|n| n.0 == name && n.1 != args.len()) {
            self.note(line, &format!("{name} has other arguments"));
            return None;
        }
        let said = |run: &Self, at: std::ops::Range<usize>| args[at].iter().map(|a| run.said(a, line)).collect::<Vec<Option<Said>>>();
        let text = |i: usize| if let Some(Val::Text(t)) = &v[i] { Some(t.clone()) } else { None };
        let int = |i: usize| if let Some(Val::Int(n)) = v[i] { Some(n) } else { None };
        let is = |i: usize| if let Some(Val::Bool(b)) = v[i] { Some(b) } else { None };
        let frame = |i: usize| if let Some(Val::Frame(f)) = &v[i] { Some(f.clone()) } else { None };
        let real = |i: usize| v[i].as_ref().and_then(Val::real);
        let here = self.here(line);
        let op = |run: &mut Self, frame: Key, what: What, said: Vec<Option<Said>>| run.out.ops.push(Op { frame, what, line: here, name: name.into(), top: run.top, by: run.cause.clone(), said });
        let made = match name {
            "BlzLoadTOCFile" => {
                match text(0) {
                    Some(t) => {
                        self.defs.toc(&t);
                        op(self, String::new(), What::Toc(t), Vec::new());
                    }
                    None => self.note(line, "which TOC isn't known without the game"),
                }
                return Some(Val::Bool(true));
            }
            "BlzCreateFrame" => Some((text(0).map(|t| Of::Named(t, false)), text(0), 1, 3)),
            "BlzCreateSimpleFrame" => Some((text(0).map(|t| Of::Named(t, true)), text(0), 1, 2)),
            "BlzCreateFrameByType" => Some((text(0).zip(text(3)).map(|(t, i)| Of::Type(t, i)), text(1), 2, 4)),
            _ => None,
        };
        if let Some((of, called, parent, context)) = made {
            let Some(of) = of else {
                self.note(line, "what it's made of isn't known without the game");
                return None;
            };
            self.made += 1;
            let key = format!("#{}", self.made);
            let none = matches!(&of, Of::Type(kind, _) if kind.eq_ignore_ascii_case("CONTROL"));
            op(self, key.clone(), What::Made(of, called.unwrap_or_default(), frame(parent), int(context).unwrap_or(0)), Vec::new());
            return Some(if none { Val::Null } else { Val::Frame(key) });
        }
        let Some(on) = frame(0) else {
            self.note(line, if v[0] == Some(Val::Null) { "no frame: null" } else { "which frame isn't known without the game" });
            return None;
        };
        let point = |i: usize| if let Some(Val::Point(p)) = v[i] { Some(p) } else { None };
        let color = |i: usize| int(i).map(|c| c as u32);
        let what = match name {
            "BlzFrameClearAllPoints" => Some((What::Clear, 1..1)),
            "BlzFrameSetPoint" => (|| Some((What::Point(point(1)?, Some((frame(2)?, point(3)?)), [real(4)?, real(5)?]), 4..6)))(),
            "BlzFrameSetAbsPoint" => (|| Some((What::Point(point(1)?, None, [real(2)?, real(3)?]), 2..4)))(),
            "BlzFrameSetAllPoints" => frame(1).map(|t| (What::All(t), 1..1)),
            "BlzFrameSetSize" => real(1).zip(real(2)).map(|(w, h)| (What::Size([w, h]), 1..3)),
            "BlzFrameSetVisible" => is(1).map(|b| (What::Visible(b), 1..2)),
            "FrameHold" => int(1).zip(is(2)).map(|(what, on)| (What::Hold(what, on), 1..1)),
            "BlzDestroyFrame" => Some((What::Destroyed, 1..1)),
            "BlzFrameSetParent" => frame(1).map(|p| (What::Parent(p), 1..1)),
            "BlzFrameSetFocus" | "BlzFrameCageMouse" | "BlzFrameSetTextSizeLimit" => return None,
            "BlzFrameClick" => {
                self.click(&on, false);
                return None;
            }
            _ => match name {
                "BlzFrameSetScale" => real(1).map(Set::Scale),
                "BlzFrameSetText" => text(1).map(Set::Text),
                "BlzFrameSetTexture" => text(1).map(Set::Texture),
                "BlzFrameSetModel" => text(1).zip(int(2)).map(|(m, c)| Set::Model(m, c)),
                "BlzFrameSetFont" => text(1).zip(real(2)).map(|(f, h)| Set::Font(f, h)),
                "BlzFrameSetTextColor" => color(1).map(Set::TextColor),
                "BlzFrameSetVertexColor" => color(1).map(Set::Color),
                "BlzFrameSetTextAlignment" => if let (Some(Val::Align(v)), Some(Val::Align(h))) = (&v[1], &v[2]) { Some(Set::Align(*v, *h)) } else { None },
                "BlzFrameSetAlpha" => int(1).map(Set::Alpha),
                "BlzFrameSetEnable" => is(1).map(Set::Enable),
                "BlzFrameSetValue" => real(1).map(Set::Value),
                "BlzFrameSetMinMaxValue" => real(1).zip(real(2)).map(|(a, b)| Set::Range(a, b)),
                "BlzFrameSetStepSize" => real(1).map(Set::Step),
                "BlzFrameSetLevel" => int(1).map(Set::Level),
                "BlzFrameAddText" => text(1).map(Set::Add),
                "BlzFrameSetTooltip" => frame(1).map(Set::Tip),
                "FrameSetLight" => (|| Some(Set::Light(Some(([real(1)?, real(2)?, real(3)?], color(4)?, color(5)?)))))(),
                _ => Some(Set::Light(None)),
            }
            .map(|s| (What::Set(s), 1..1)),
        };
        let Some((what, at)) = what else {
            self.note(line, "its values aren't known without the game");
            return None;
        };
        let said = said(self, at);
        let was = self.now_of(&on, name);
        op(self, on.clone(), what, said);
        self.changed(&on, name, was);
        if name == "BlzDestroyFrame" {
            self.unheard();
        }
        None
    }
}

/// A function's own names: none known.
fn locals(f: &FunctionDecl) -> HashMap<String, Option<Val>> {
    f.sig.params.iter().map(|p| p.name.clone()).chain(f.body.iter().filter_map(|s| if let Stmt::Local { name, .. } = s { Some(name.clone()) } else { None })).map(|n| (n, None)).collect()
}

/// `R2SW`'s: the minus before the width, which is of the whole part and
/// the fraction, no point; a fraction of one digit at least, of nine at
/// most; less than none: of six, its last zeros off (wc3-run's
/// `src/game/strings.rs`).
fn written(r: f64, width: i64, after: i64) -> String {
    let digits = if after < 0 { 6 } else { after.min(9) } as usize;
    let mut t = format!("{:.*}", digits, (r as f32).abs());
    if digits == 0 {
        t.push_str(".0");
    }
    let (whole, part) = t.split_once('.').unwrap_or((&t, "0"));
    let part = if after < 0 { Some(part.trim_end_matches('0')).filter(|p| !p.is_empty()).unwrap_or("0") } else { part };
    let wide = (width - if after < 0 { part.len() as i64 } else { digits as i64 }).clamp(1, 99) as usize;
    format!("{}{whole:>wide$}.{part}", if (r as f32) < 0.0 { "-" } else { "" })
}

/// The number a text begins with, as the game reads it; 0: none.
fn leading(t: &str, real: bool) -> f64 {
    let t = t.trim_start();
    let mut dot = !real;
    let end = t.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *i == 0 && matches!(c, '-' | '+') || *c == '.' && !std::mem::replace(&mut dot, true))).map_or(t.len(), |c| c.0);
    t[..end].parse().unwrap_or(0.0)
}

/// What a game's function gives, where its arguments say.
fn known(name: &str, v: &[Option<Val>]) -> Option<Val> {
    Some(match (name, v) {
        ("BlzGetOriginFrame", [Some(Val::Origin(kind)), Some(Val::Int(i))]) => Val::Frame(format!("BlzGetOriginFrame({kind}, {i})")),
        ("BlzGetFrameByName", [Some(Val::Text(name)), _]) if name.is_empty() => Val::Null,
        ("BlzGetFrameByName", [Some(Val::Text(name)), Some(Val::Int(i))]) => Val::Frame(by_name(name, *i)),
        ("ConvertFramePointType", [Some(Val::Int(i))]) if (0..9).contains(i) => Val::Point(*i as u8),
        ("I2R", [Some(Val::Int(i))]) => Val::Real(*i as f64),
        ("R2I", [Some(r)]) => Val::Int(r.real()? as i64),
        ("I2S", [Some(Val::Int(i))]) => Val::Text(i.to_string()),
        ("R2SW", [Some(r), Some(Val::Int(width)), Some(Val::Int(after))]) => Val::Text(written(r.real()?, *width, *after)),
        // (The game's reals.)
        ("R2S", [Some(r)]) => Val::Text(format!("{:.3}", r.real()? as f32)),
        ("S2I", [Some(Val::Text(t))]) => Val::Int(leading(t, false) as i64),
        ("S2R", [Some(Val::Text(t))]) => Val::Real(if t.starts_with(' ') { 0.0 } else { leading(t, true) }),
        ("S2I", [Some(Val::Null)]) => Val::Int(0),
        ("S2R", [Some(Val::Null)]) => Val::Real(0.0),
        // (Its end before its start: to the text's own.)
        ("SubString", [Some(Val::Text(t)), Some(Val::Int(from)), Some(Val::Int(to))]) if *from >= 0 => {
            let from = (*from as usize).min(t.len());
            let to = if *to < from as i64 { t.len() } else { (*to as usize).min(t.len()) };
            Val::Text(String::from_utf8_lossy(&t.as_bytes()[from..to.max(from)]).into_owned())
        }
        ("StringCase", [Some(Val::Text(t)), Some(Val::Bool(up))]) => Val::Text(if *up { t.to_ascii_uppercase() } else { t.to_ascii_lowercase() }),
        ("GetRandomInt", [Some(Val::Int(a)), Some(Val::Int(b))]) if a == b => Val::Int(*a),
        ("GetRandomReal", [Some(a), Some(b)]) if a.real()? == b.real()? => Val::Real(a.real()?),
        ("Deg2Rad", [Some(a)]) => Val::Real(a.real()?.to_radians()),
        ("Rad2Deg", [Some(a)]) => Val::Real(a.real()?.to_degrees()),
        ("Sin" | "Cos" | "Tan" | "Asin" | "Acos" | "Atan" | "SquareRoot", [Some(a)]) => {
            let a = a.real()?;
            let r = match name {
                "Sin" => a.sin(),
                "Cos" => a.cos(),
                "Tan" => a.tan(),
                "Asin" => a.asin(),
                "Acos" => a.acos(),
                "Atan" => a.atan(),
                _ => a.sqrt(),
            };
            // (Of what has none, 0.)
            Val::Real(if r.is_nan() { 0.0 } else { r })
        }
        ("Atan2", [Some(y), Some(x)]) => Val::Real(y.real()?.atan2(x.real()?)),
        // (By the positive's logarithm, but a whole one's.)
        ("Pow", [Some(a), Some(b)]) => {
            let (a, b) = (a.real()?, b.real()?);
            let r = if b.fract() == 0.0 && b >= 0.0 { a.powf(b) } else { a.abs().powf(b) };
            Val::Real(if r.is_finite() { r } else { 0.0 })
        }
        ("StringLength", [Some(Val::Text(t))]) => Val::Int(t.len() as i64),
        ("ModuloInteger", [Some(Val::Int(a)), Some(Val::Int(b))]) if *b != 0 => Val::Int(a.rem_euclid(*b)),
        ("RMinBJ" | "RMaxBJ" | "IMinBJ" | "IMaxBJ", [Some(a), Some(b)]) => {
            let least = a.real()? <= b.real()?;
            if least == name.contains("Min") { a.clone() } else { b.clone() }
        }
        _ => return None,
    })
}

/// How code asks for a frame by its name and context.
pub(crate) fn by_name(name: &str, context: i64) -> Key {
    format!("BlzGetFrameByName(\"{name}\", {context})")
}

fn literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::IntLiteral(_) | ExprKind::RealLiteral(_) | ExprKind::BoolLiteral(_) => true,
        ExprKind::Unary(UnaryOp::Neg, e) => matches!(e.kind, ExprKind::IntLiteral(_) | ExprKind::RealLiteral(_)),
        _ => false,
    }
}

fn binary(op: BinOp, a: Val, b: Val) -> Option<Val> {
    let (a, b) = (a.plain(), b.plain());
    if let (Val::Int(a), Val::Int(b)) = (&a, &b) {
        let of = |v: Option<i64>| v.map(Val::Int);
        // (32 bits, past them from the other end.)
        let whole = |v: i64| Some(Val::Int(i64::from(v as i32)));
        match op {
            BinOp::Add => return whole(a.wrapping_add(*b)),
            BinOp::Sub => return whole(a.wrapping_sub(*b)),
            BinOp::Mul => return whole(a.wrapping_mul(*b)),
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
        (BinOp::Add, Val::Text(a), Val::Text(b)) => Some(Val::Text(format!("{a}{b}"))),
        (BinOp::And, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(*a && *b)),
        (BinOp::Or, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(*a || *b)),
        _ if eq => Some(Val::Bool((a == b) == (op == BinOp::Eq))),
        _ => None,
    }
}

fn globals(items: &[TopLevel], scope: &str, out: &mut Vec<Global>) {
    for item in items {
        match item {
            TopLevel::Globals(g) => out.extend(g.iter().map(|g| (format!("{scope}{}", g.name), g.clone()))),
            TopLevel::Library(l) => globals(&l.items, &format!("{scope}{}.", l.name), out),
            i => i.static_if_items().for_each(|i| globals(std::slice::from_ref(i), scope, out)),
        }
    }
}

/// What `function` of `text` does with frames, the project's other files
/// `others`; `files`: what frames are made of is read from.
pub fn read(text: &str, dialect: Dialect, function: &str, others: &[&Code], files: Option<Files>, acts: &[Act]) -> Result<Moves, String> {
    let program: Program = jass_rs::parse_with(text, dialect).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let own = Code::of(&program, None);
    // The game's own after the project's.
    let others: Vec<&Code> = others.iter().copied().chain(files.iter().flat_map(|f| &f.map.scripts)).collect();
    let mut all: Vec<Func> = own.functions.iter().chain(others.iter().flat_map(|c| &c.functions)).cloned().collect();
    let types = Types::of(std::iter::once(&own).chain(others.iter().copied()).flat_map(|c| &c.types), &mut all);
    let Some(at) = all.iter().position(|f| f.name == function && f.file.is_none()) else { return Err(format!("no function {function} in the file")) };
    let f = &all[at].f;
    let lines: Vec<&str> = text.split('\n').collect();
    let end = lines.iter().skip(f.sig.line).position(|l| matches!(l.split_whitespace().next(), Some("endfunction" | "endmethod"))).map(|i| f.sig.line + i + 1).ok_or("the function has no end")?;
    let pad = |line: usize| lines.get(line - 1).map_or("", |l| &l[..l.len() - l.trim_start().len()]).to_string();
    // What's after a `return` isn't run.
    let end = f.body.last().filter(|s| matches!(s, Stmt::Return { .. })).map_or(end, Stmt::line);
    // A call after a statement: before the next one's comment, past the
    // locals, which are first.
    let after = |i: usize| {
        let next = f.body.iter().skip(i + 1).find(|s| !matches!(s, Stmt::Local { .. })).map_or(end, Stmt::line).min(end);
        let said = |l: &&usize| lines.get(**l - 2).is_some_and(|t| t.trim().is_empty() || t.trim_start().starts_with("//"));
        let least = f.body[i].line() + 1;
        (least..=next).rev().find(|l| *l == least || !said(&l)).unwrap_or(next)
    };
    let out = Moves {
        typed: files.map(|f| f.typed.clone()).unwrap_or_default(),
        function: at,
        top: (0..f.body.len()).map(|i| (f.body[i].line(), after(i))).collect(),
        end,
        indent: f.body.first().map_or_else(|| pad(f.sig.line) + "    ", |s| pad(s.line())),
        ..Moves::default()
    };
    let named: Vec<&Global> = own.globals.iter().chain(others.iter().flat_map(|c| &c.globals)).collect();
    let private = named.iter().filter(|(n, g)| n.contains('.') && g.modifiers.access == Access::Private).map(|g| g.0.clone()).collect();
    let libraries = std::iter::once(&own).chain(others.iter().copied()).flat_map(|c| &c.libraries).map(String::as_str).collect();
    let tocs: Vec<String> = own.tocs.iter().chain(others.iter().flat_map(|c| &c.tocs)).cloned().collect();
    let mut run = Run {
        functions: &all,
        named: {
            let mut named: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, f) in all.iter().enumerate() {
                let own = f.f.sig.name.to_string();
                let other = f.public_as().filter(|o| *o != own);
                for n in std::iter::once(own).chain(other) {
                    named.entry(n).or_default().push(i);
                }
            }
            named
        },
        touching: touching(&all, &|n| places(n) || events::hears(n)),
        globals: HashMap::new(),
        private,
        declared: HashMap::new(),
        elsewhere: structs::elsewhere(&all, at),
        forgotten: HashSet::new(),
        types,
        libraries,
        scopes: Vec::new(),
        top: 0,
        made: 0,
        out,
        steps: 0,
        line: 0,
        assumed: Vec::new(),
        defs: frames::Defs::new(files, tocs.clone()),
        events: events::Events::default(),
        timers: timers::Timers::default(),
        told: told::Told::default(),
        units: units::Units::default(),
        items: items::Items::default(),
        healing: healing::Healing::default(),
        fights: fights::Fights::default(),
        works: making::Works::default(),
        attacks: attacks::Attacks::default(),
        casts: casts::Casts::default(),
        autos: autos::Autos::default(),
        shops: shops::Shops::default(),
        // (Asked by the code itself: the game's scripts always do.)
        sight: sight::Sight::asked(touching(&all, &sight::asks).iter().zip(&all).any(|(asks, f)| *asks && !f.file.as_deref().is_some_and(|f| f == "common.j" || f == BLIZZARD))),
        camera: camera::Camera::default(),
        trees: trees::Trees::default(),
        ways: ways::Ways::default(),
        players: players::Players::default(),
        orders: orders::Orders::default(),
        places: places::Places::default(),
        regions: regions::Regions::default(),
        tables: tables::Tables::default(),
        waiting: waits::Waiting::default(),
        keys: Cell::new(0),
        cause: None,
        limit: STEPS,
    };
    for (name, g) in &named {
        let scope = &name[..name.len() - g.name.len()];
        let key = if run.private.contains(name) { name.clone() } else { g.name.clone() };
        run.declared.entry(key).or_insert((scope.into(), g));
    }
    // Twice: one may be of another file's, read after it.
    for _ in 0..2 {
        for (name, g) in named.iter().filter(|(_, g)| g.is_constant) {
            run.scopes.push(Scope { library: name[..name.len() - g.name.len()].into(), ..Scope::default() });
            let v = g.initializer.as_ref().and_then(|e| run.value(e, g.line));
            let v = run.typed(&g.type_name, None, &name[..name.len() - g.name.len()], v);
            let key = run.global(&g.name);
            run.scopes.pop();
            run.globals.insert(key, v);
        }
    }
    // The constants' calls (of functions) weren't the function's.
    run.out.notes.clear();
    run.out.ops.clear();
    run.out.vars.clear();
    run.out.runs.clear();
    run.out.held.clear();
    (run.steps, run.made) = (0, 0);
    run.assumed.clear();
    // What it's given isn't known; a method's `this`: one of its struct's,
    // what's in it not known.
    let mut scope = Scope { library: all[at].scope.to_string(), class: all[at].class, vars: locals(f), ..Scope::default() };
    scope.types.extend(f.sig.params.iter().map(|p| (p.name.clone(), p.type_name.clone())));
    if let Some(class) = all[at].class.filter(|_| !f.sig.modifiers.is_static) {
        let this = run.types.given(class);
        scope.vars.insert("this".into(), Some(this.clone()));
        run.out.vars.push((0, "this".into(), Some(this)));
    }
    run.units_stand(files.and_then(|f| f.unit));
    run.trees_stand();
    run.sight_begins();
    run.scopes.push(scope);
    run.block(&f.body);
    run.own_stopped();
    run.play(acts, f.sig.line);
    run.out.selected = run.shown();
    run.out.units = run.units_after();
    run.out.resources = run.resources();
    run.out.techs = run.players.techs.clone();
    for (line, name) in std::mem::take(&mut run.assumed) {
        run.note(line, &format!("{name} as it's declared: other code sets it too"));
    }
    run.out.held.iter_mut().for_each(|h| h.seen_by(&run.types, all[at].class));
    Ok(run.out.with_tocs(tocs))
}

/// The TOCs functions load by a path written there.
fn tocs<'a>(all: impl Iterator<Item = &'a (String, FunctionDecl)>) -> Vec<String> {
    fn of(body: &[Stmt], out: &mut Vec<String>) {
        fn load(e: &Expr, out: &mut Vec<String>) {
            if let ExprKind::Call(name, args) = &e.kind {
                path(name, args, out);
            }
            e.children().iter().for_each(|c| load(c, out));
        }
        fn path(name: &str, args: &[Expr], out: &mut Vec<String>) {
            if let ("BlzLoadTOCFile", [Expr { kind: ExprKind::StringLiteral(p), .. }]) = (name, args) {
                out.push(p.clone());
            }
        }
        for s in body {
            match s {
                Stmt::Call { name, args, .. } => path(name, args, out),
                Stmt::Set { value: e, .. } | Stmt::SetMember { value: e, .. } | Stmt::CallMethod { call: e, .. } | Stmt::Local { initializer: Some(e), .. } => load(e, out),
                Stmt::If { branches, else_branch, .. } => {
                    for (cond, body) in branches {
                        load(cond, out);
                        of(body, out);
                    }
                    else_branch.iter().for_each(|b| of(b, out));
                }
                Stmt::Loop { body, .. } => of(body, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    all.for_each(|f| of(&f.1.body, &mut out));
    out
}

/// A node by how code reaches it: the last made, as the game's table of
/// names keeps the newest; one the code made by its [`Key`] too.
pub(crate) fn by_code(nodes: &[Value]) -> HashMap<String, usize> {
    nodes.iter().enumerate().filter(|(_, n)| n["gone"] != true).flat_map(|(i, n)| [&n["key"], &n["code"]].into_iter().filter_map(move |k| Some((k.as_str()?.to_string(), i)))).collect()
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
            // What's said of a scaled frame is as many times as much; not a
            // place on the screen.
            let scale = n["scale"].as_f64().unwrap_or(1.0) as f32;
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
                    let by = if to == To::Screen { 1.0 } else { scale };
                    Point { point: index(&p["point"]), to, x: f(&p["x"]) * by, y: f(&p["y"]) * by, said: None }
                })
                .collect();
            Place { points, size: [0, 1].map(|k| f(&n["size"][k]) * scale), sized: matches!(n["kind"].as_str(), Some("String" | "TEXT")), cut: n["cut"] == true || CFRAMES.iter().any(|k| n["kind"] == *k) }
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

    /// With the TOCs other code of the map's loads, read before it runs
    /// (as if that's run already).
    fn with_tocs(mut self, tocs: Vec<String>) -> Moves {
        let new: Vec<String> = tocs.into_iter().filter(|t| !self.ops.iter().any(|o| matches!(&o.what, What::Toc(p) if p.eq_ignore_ascii_case(t)))).collect();
        for path in new {
            self.ops.insert(0, Op { frame: String::new(), what: What::Toc(path), line: 0, name: "BlzLoadTOCFile".into(), top: 0, by: None, said: Vec::new() });
        }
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

    /// The nodes as the function has them, laid out again, those it makes
    /// (`made`) with them; what it does, for the page: `[{"line", "code",
    /// "node", "undone"}]`, `node` null for what this console hasn't,
    /// `undone` for what the game sets again itself. A node its calls are
    /// of has them (`ops`: their places among these) and the statement
    /// after which it's last changed (`after`).
    pub(crate) fn apply(&self, nodes: &mut Vec<Value>, mut made: Option<&mut Made>) -> Vec<Value> {
        let mut by = by_code(nodes);
        let mut out: Vec<Value> = Vec::new();
        // Made of what the game has none of: no frame, as in the game.
        let mut none: Vec<&Key> = Vec::new();
        for (at, op) in self.ops.iter().enumerate() {
            match (&op.what, made.as_deref_mut()) {
                (What::Toc(path), Some(made)) => {
                    made.toc(path, op.line);
                    continue;
                }
                (What::Made(of, name, parent, context), Some(made)) => {
                    let parent = parent.as_ref().and_then(|p| by.get(p)).copied();
                    if parent.is_none() {
                        made.notes.push((op.line, "its parent isn't known here: put under the game's UI".into()));
                    }
                    let first = nodes.len();
                    match made.make(nodes, &op.frame, of, name, parent.unwrap_or(0), *context, op.line) {
                        Some(i) => {
                            for n in &mut nodes[first..] {
                                n["after"] = json!(op.top);
                            }
                            nodes[i]["ops"] = json!([at]);
                            nodes[i]["moved"] = json!([op.line]);
                            by = by_code(nodes);
                        }
                        None => none.push(&op.frame),
                    }
                    continue;
                }
                (What::Dialog(buttons), made) => {
                    if let (Some(made), Some(&i)) = (made, by.get(&op.frame)) {
                        let buttons: Vec<_> = buttons.iter().filter_map(|(k, b)| Some((*by.get(k)?, *b))).collect();
                        made.dialog(nodes, i, &buttons);
                    }
                    continue;
                }
                _ if none.contains(&&op.frame) => continue,
                (_, Some(made)) if op.frame.starts_with('#') && !by.contains_key(&op.frame) => {
                    made.note(op.line, "a frame the game makes itself in another: not shown here".into());
                    continue;
                }
                _ => {}
            }
            let node = by.get(&op.frame).copied();
            let undone = node.is_some_and(|i| match op.what {
                What::Clear | What::Point(..) | What::All(_) => self.undone(&nodes[i], "points"),
                What::Visible(_) => self.undone(&nodes[i], "shown"),
                // The game sets its place, not its size.
                _ => false,
            });
            if op.line > 0 && node.is_none_or(|i| nodes[i]["made"] != true) && !out.iter().any(|o| o["line"] == op.line && o["code"] == op.frame) {
                out.push(json!({"line": op.line, "code": op.frame, "node": node, "undone": undone}));
            }
            let Some(i) = node else { continue };
            if undone {
                nodes[i]["undone"] = json!(true);
            }
            match nodes[i]["ops"].as_array_mut() {
                Some(o) => o.push(json!(at)),
                None => nodes[i]["ops"] = json!([at]),
            }
            nodes[i]["after"] = json!(op.top);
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
                What::Size(s) => {
                    nodes[i]["size"] = json!(s);
                    nodes[i]["set"] = json!(s);
                }
                What::Visible(v) => {
                    if !crate::console::show(nodes, i, *v)
                        && let Some(made) = made.as_deref_mut()
                    {
                        made.note(op.line, "the simple frame it's in is hidden: the game changes nothing".into());
                    }
                }
                What::Destroyed => {
                    if let Some(made) = made.as_deref_mut() {
                        made.destroy(nodes, i, op.line);
                        by = by_code(nodes);
                    }
                }
                What::Parent(p) => {
                    if let (Some(made), Some(p)) = (made.as_deref_mut(), by.get(p)) {
                        made.put_under(nodes, i, *p, op.line, at);
                    }
                }
                What::Set(set) => {
                    if let Set::Text(t) = set {
                        nodes[i]["typed"] = json!(t);
                    }
                    if let Some(made) = made.as_deref_mut() {
                        let tip = if let Set::Tip(t) = set { by.get(t).copied() } else { None };
                        made.set(nodes, i, set, tip, &op.name, op.line, at);
                    }
                }
                What::Toc(_) | What::Made(..) | What::Dialog(_) => {}
            }
            let n = &mut nodes[i];
            if op.line > 0 && !n["moved"].as_array().is_some_and(|m| m.iter().any(|l| *l == op.line)) {
                match n["moved"].as_array_mut() {
                    Some(m) => m.push(json!(op.line)),
                    None => n["moved"] = json!([op.line]),
                }
            }
        }
        if let Some(made) = made {
            made.finish(nodes);
        } else {
            lay(nodes);
        }
        // How code says those it made, where a call would be put.
        let by = by_code(nodes);
        let ids = events::ids(&self.ops);
        for n in nodes.iter_mut() {
            // (The game's own's are by what they're asked by.)
            let key = n["key"].as_str().or(n["code"].as_str()).unwrap_or_default().to_string();
            let waits: Vec<Value> = self.waits.iter().filter(|w| w.0 == key).map(|w| json!({"event": w.1, "name": events::name_of(w.1), "line": w.2, "functions": w.3})).collect();
            n["id"] = json!(if n["made"] == true { events::id(&ids, &key) } else { Some(key).filter(|k| !k.is_empty()) });
            n["mouse"] = json!(n["part"].is_null() && n["kind"].as_str().is_some_and(control));
            n["waits"] = json!(waits);
        }
        let said: Vec<Option<String>> = (0..nodes.len()).map(|i| self.expr(nodes, i, &by)).collect();
        for (n, code) in nodes.iter_mut().zip(said).filter(|(n, _)| n["made"] == true) {
            n["code"] = json!(code);
        }
        out
    }

    /// How code says a node after the statement it's last changed at: by
    /// its name, if it's the last of that name; by a variable that has it.
    fn expr(&self, nodes: &[Value], i: usize, by: &HashMap<String, usize>) -> Option<String> {
        self.expr_after(nodes, i, by, nodes[i]["after"].as_u64().map_or(usize::MAX, |a| a as usize))
    }

    fn expr_after(&self, nodes: &[Value], i: usize, by: &HashMap<String, usize>, after: usize) -> Option<String> {
        let n = &nodes[i];
        let name = n["code"].as_str().filter(|c| n["made"] != true || by.get(*c) == Some(&i));
        if n["made"] != true {
            return name.map(str::to_string);
        }
        let is = |k: &Key| n["key"] == *k || Some(k.as_str()) == name;
        let mut has: HashMap<&str, &Option<Val>> = HashMap::new();
        for (_, var, v) in self.vars.iter().filter(|v| v.0 <= after) {
            has.insert(var, v);
        }
        let mut vars: Vec<String> = has.iter().filter(|(_, v)| matches!(v, Some(Val::Frame(k)) if is(k))).map(|(v, _)| v.to_string()).collect();
        if vars.is_empty() {
            // A field of an instance a variable has, of a struct.
            let mut fields: HashMap<(&str, usize, i64), &Held> = HashMap::new();
            for h in self.held.iter().filter(|h| h.top <= after) {
                fields.insert((&h.name, h.root, h.id), h);
            }
            for h in fields.values().filter(|h| h.frame.as_ref().is_some_and(&is)) {
                vars.extend(h.of.iter().map(|of| format!("{of}.{}", h.name)));
                vars.extend(has.iter().filter(|(_, v)| h.sees && matches!(v, Some(Val::Object(c, id)) if h.id == *id && h.family.contains(c))).map(|(v, _)| format!("{v}.{}", h.name)));
            }
        }
        vars.sort_unstable();
        vars.into_iter().next().or(name.map(str::to_string))
    }

    /// A node's calls.
    fn ops_of<'a>(&'a self, n: &'a Value) -> impl DoubleEndedIterator<Item = &'a Op> {
        n["ops"].as_array().map_or(&[][..], Vec::as_slice).iter().filter_map(|i| self.ops.get(i.as_u64()? as usize))
    }

    /// Where one of its numbers is written, if it's there alone that it
    /// is: in a line run once.
    fn alone<'a>(&self, op: &'a Op, k: usize) -> Option<&'a Span> {
        op.said.get(k)?.as_ref().filter(|s| self.runs.get(&s.1) == Some(&1)).map(|s| &s.0)
    }

    /// The call that says this of a node as things are.
    fn saying<'a>(&'a self, n: &'a Value, is: impl Fn(&What) -> bool) -> Option<&'a Op> {
        // What's before its points were cleared says nothing of them.
        self.ops_of(n).rev().take_while(|o| !matches!(o.what, What::Clear | What::All(_))).find(|o| is(&o.what))
    }

    /// Its numbers made these where they're written; None: one that
    /// changes isn't written alone.
    fn written(&self, op: &Op, was: &[f64], now: &[f64]) -> Option<Vec<([usize; 4], String)>> {
        let changed = (0..was.len()).filter(|k| number(was[*k]) != number(now[*k]));
        changed.map(|k| Some((at(self.alone(op, k)?), number(now[k])))).collect()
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
        let made = n["made"] == true;
        let after = n["after"].as_u64().filter(|_| made).map(|a| a as usize);
        let by = by_code(nodes);
        let mut edits: Vec<([usize; 4], String)> = Vec::new();
        if change["back"] == true {
            if made {
                return Err("the code makes it: it has no place of the game's".into());
            }
            let mut lines: Vec<usize> = self.ops_of(n).map(|o| o.line).collect();
            lines.sort();
            lines.dedup();
            if let Some(l) = lines.iter().find(|l| !self.top.iter().any(|t| t.0 == **l) || self.ops.iter().any(|o| o.line == **l && o.frame != code)) {
                return Err(format!("line {l} is in a loop, a condition or another function: change it there"));
            }
            edits.extend(lines.into_iter().map(|l| ([l, 1, l + 1, 1], String::new())));
            return Ok(said(edits));
        }
        let mut added: Vec<String> = Vec::new();
        let changed = change["points"].as_array().map_or(&[][..], Vec::as_slice);
        if !changed.is_empty() {
            // Not where its calls say: they are said anew.
            let mut whole = self.undone(n, "points") && self.ops_of(n).any(|o| matches!(o.what, What::Clear | What::Point(..) | What::All(_)));
            for c in changed.iter().filter(|_| !whole).collect::<Vec<_>>() {
                let p = index(&c["point"]);
                let op = self.saying(n, |w| matches!(w, What::Point(q, ..) if *q == p));
                let written = op.and_then(|op| {
                    let What::Point(_, _, was) = &op.what else { return None };
                    self.written(op, was, &[0, 1].map(|k| c[["x", "y"][k]].as_f64().unwrap_or(was[k])))
                });
                match written {
                    Some(w) => edits.extend(w),
                    None => {
                        whole = true;
                        break;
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
                    if let Some(to) = p["node"].as_u64().and_then(|t| self.expr_after(nodes, t as usize, &by, after.unwrap_or(usize::MAX))) {
                        added.push(format!("call BlzFrameSetPoint({code}, FRAMEPOINT_{point}, {to}, FRAMEPOINT_{}, {}, {})", p["toPoint"].as_str().unwrap_or_default(), number(x), number(y)));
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
            let now = [0, 1].map(|k| size[k].or(n["set"][k].as_f64()).or(n["size"][k].as_f64()).unwrap_or(0.0));
            let op = self.ops_of(n).rev().find(|o| matches!(o.what, What::Size(_)));
            let written = op.and_then(|op| if let What::Size(was) = &op.what { self.written(op, was, &now) } else { None });
            match written {
                Some(w) => edits.extend(w),
                None => added.push(format!("call BlzFrameSetSize({code}, {}, {})", number(now[0]), number(now[1]))),
            }
        }
        if let Some(v) = change["visible"].as_bool() {
            let op = self.ops_of(n).rev().find(|o| matches!(o.what, What::Visible(_))).and_then(|o| self.alone(o, 0));
            match op {
                Some(s) => edits.push((at(s), v.to_string())),
                None => added.push(format!("call BlzFrameSetVisible({code}, {v})")),
            }
        }
        // What the game sets again itself is held.
        for (is, what, name) in [(!changed.is_empty(), "points", "FRAME_HOLD_POINTS"), (change["visible"].is_boolean(), "shown", "FRAME_HOLD_VISIBLE")] {
            if is && self.undone(n, what) {
                added.push(format!("call FrameHold({code}, {name}, true)"));
            }
        }
        // What an event's triggers say would be said over it again.
        let last = |is: &dyn Fn(&What) -> bool| self.ops_of(n).rev().find(|o| is(&o.what));
        let of = [
            (added.iter().any(|a| a.contains("SetPoint(") || a.contains("SetAbsPoint(")), last(&|w| matches!(w, What::Clear | What::Point(..) | What::All(_)))),
            (size.iter().any(Option::is_some) && added.iter().any(|a| a.contains("SetSize(")), last(&|w| matches!(w, What::Size(_)))),
            (added.iter().any(|a| a.contains("SetVisible(")), last(&|w| matches!(w, What::Visible(_)))),
            (!added.is_empty(), last(&|w| matches!(w, What::Made(..)))),
        ];
        if let Some((by, line)) = of.iter().filter(|o| o.0).find_map(|o| o.1.and_then(|o| o.by.as_ref().map(|b| (b, o.line)))) {
            return Err(format!("line {line} says it, run by {by}: change it there, or say its function in \"Frames by\""));
        }
        if !added.is_empty() {
            let text = added.iter().map(|a| format!("{}{a}\n", self.indent)).collect();
            // Those the code makes where it last changes them: its variables
            // may have others after.
            let line = after.and_then(|a| self.top.get(a)).map_or(self.end, |t| t.1);
            edits.push(([line, 1, line, 1], text));
        }
        Ok(said(edits))
    }
}

fn at(s: &Span) -> [usize; 4] {
    [s.start_line, s.start_col, s.end_line, s.end_col]
}

fn said(mut edits: Vec<([usize; 4], String)>) -> Value {
    edits.sort_by_key(|e| e.0);
    edits.iter().map(|(span, text)| json!({"span": span, "text": text})).collect()
}

#[cfg(test)]
#[path = "moves.test.rs"]
pub(crate) mod tests;
