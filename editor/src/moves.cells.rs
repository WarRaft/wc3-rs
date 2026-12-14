//! The ground's cells, what stands on them, ways through them, as Game.dll
//! 1.26a has it (its code read: wc3-run's `tests/maps/code-ways` tells the
//! same). A cell is 32 by 32; a unit takes a square of them by its
//! collision. A way is looked for twice: over squares of free ground, as
//! big as they come (the pathing map's, the trees', the buildings'), then
//! cell by cell to a place some 640 along it, round those that stand too.
//! All here is in cells, from the map's bottom left corner.

use std::collections::{HashMap, HashSet};

type Point2 = [f64; 2];

pub(super) type Cell = [i64; 2];
/// The cells from one to another, both too.
pub(super) type Area = [Cell; 2];

/// How far along the wide way the next search goes, in squares of two.
const AHEAD: f64 = 10.0;
/// How many places a search looks at.
const LOOKS: usize = 700;
const WIDE_LOOKS: usize = 400;

/// Who goes: how big (0 to 3), by which flags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Who {
    pub(super) size: usize,
    /// What of the pathing map's stops it.
    pub(super) by: u8,
    /// Where it stands: not in its own way.
    pub(super) own: Option<Area>,
}

/// What it goes to.
#[derive(Debug, Clone, Default)]
pub(super) struct To {
    /// The cells of who, of what it goes to: it's there when it touches.
    pub(super) touch: HashSet<Cell>,
    pub(super) own: Option<Area>,
}

/// The cells one of a size takes.
pub(super) fn area(size: usize, at: Cell) -> Area {
    let (down, up) = [(0, 0), (1, 0), (1, 1), (2, 1)][size.min(3)];
    [at.map(|c| c - down), at.map(|c| c + up)]
}

pub(super) fn cells([a, b]: Area) -> impl Iterator<Item = Cell> {
    (a[1]..=b[1]).flat_map(move |y| (a[0]..=b[0]).map(move |x| [x, y]))
}

fn has(a: Option<Area>, [x, y]: Cell) -> bool {
    a.is_some_and(|[a, b]| (a[0]..=b[0]).contains(&x) && (a[1]..=b[1]).contains(&y))
}

pub(super) fn cell(p: Point2) -> Cell {
    p.map(|v| v.floor() as i64)
}

fn far(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The steps round a place: where to, what it costs, the cells of the ring
/// that must be free for it, by the size.
const STEPS: [(Cell, u32, [u32; 4]); 8] = [
    ([-1, -1], 21, [0x83, 0xc07, 0xe00f, 0xf001f]),
    ([0, -1], 15, [2, 6, 0xe, 0x1e]),
    ([1, -1], 21, [0xe, 0x3e, 0xfe, 0x3fe]),
    ([-1, 0], 15, [0x80, 0xc00, 0xe000, 0xf0000]),
    ([1, 0], 15, [8, 0x30, 0xe0, 0x3c0]),
    ([-1, 1], 21, [0xe0, 0xf80, 0xfe00, 0xff800]),
    ([0, 1], 15, [0x20, 0x180, 0xe00, 0x7800]),
    ([1, 1], 21, [0x38, 0x1f0, 0xfe0, 0x7fc0]),
];

/// The cells one comes to by a step (aslant: the corners beside it too).
pub(super) fn new_cells(size: usize, from: Cell, to: Cell) -> impl Iterator<Item = Cell> {
    let (own, new) = (area(size, from), area(size, to));
    let both = [[0, 1].map(|i| own[0][i].min(new[0][i])), [0, 1].map(|i| own[1][i].max(new[1][i]))];
    cells(both).filter(move |c| !(0..2).all(|i| (own[0][i]..=own[1][i]).contains(&c[i])))
}

/// The cells round one's own: the bottom row to the right, up, the top row
/// to the left, down.
fn ring(size: usize, at: Cell) -> impl Iterator<Item = Cell> {
    let [a, b] = area(size, at);
    let ([x0, y0], [x1, y1]) = (a.map(|c| c - 1), b.map(|c| c + 1));
    let bottom = (x0..=x1).map(move |x| [x, y0]);
    let right = (y0 + 1..=y1).map(move |y| [x1, y]);
    let top = (x0..x1).rev().map(move |x| [x, y1]);
    let left = (y0 + 1..y1).rev().map(move |y| [x0, y]);
    bottom.chain(right).chain(top).chain(left)
}

/// A place a search has come to.
#[derive(Debug, Clone, Copy)]
struct Node {
    at: Cell,
    /// How big a free square it's the one of (a wide search's).
    level: u32,
    cost: u32,
    left: u32,
    from: Option<usize>,
    /// Is it to be looked at: the count of it so.
    turn: u32,
}

/// Those a search has come to, the next to be looked at.
#[derive(Debug, Default)]
struct Search {
    nodes: Vec<Node>,
    /// The cost, whose, its turn then; the first is none.
    heap: Vec<(u32, usize, u32)>,
    nearest: Option<(i64, usize)>,
}

impl Search {
    fn push(&mut self, n: usize) {
        let node = &mut self.nodes[n];
        node.turn += 1;
        let new = (node.cost + node.left, n, node.turn);
        if self.heap.is_empty() {
            self.heap.push((0, 0, 0));
        }
        self.heap.push(new);
        let mut i = self.heap.len() - 1;
        // (Before those that cost as much.)
        while i > 1 && self.heap[i >> 1].0 >= new.0 {
            self.heap[i] = self.heap[i >> 1];
            i >>= 1;
        }
        self.heap[i] = new;
    }

    fn pop(&mut self) -> Option<(usize, u32)> {
        if self.heap.len() < 2 {
            return None;
        }
        let out = self.heap[1];
        let last = self.heap.pop()?;
        let most = self.heap.len() - 1;
        if most > 0 {
            let mut i = 1;
            while i <= most >> 1 {
                let mut next = 2 * i;
                if next < most && self.heap[next + 1].0 <= self.heap[next].0 {
                    next += 1;
                }
                if last.0 <= self.heap[next].0 {
                    break;
                }
                self.heap[i] = self.heap[next];
                i = next;
            }
            self.heap[i] = last;
        }
        Some((out.1, out.2))
    }

    /// Come to one from another.
    fn come(&mut self, n: usize, from: usize, cost: u32, left: u32, goal: Cell) {
        let node = self.nodes[n];
        if node.turn == 0 {
            let off = (node.at[0] - goal[0]).pow(2) + (node.at[1] - goal[1]).pow(2);
            if self.nearest.is_none_or(|b| off < b.0) {
                self.nearest = Some((off, n));
            }
        } else if node.cost <= cost {
            return;
        }
        let node = &mut self.nodes[n];
        (node.from, node.cost, node.left) = (Some(from), cost, left);
        self.push(n);
    }

    /// From one back to the start.
    fn back(&self, n: usize) -> Vec<Node> {
        std::iter::successors(Some(self.nodes[n]), |n| n.from.map(|f| self.nodes[f])).collect()
    }
}

/// How far, about, in fifteenths of a cell: the game's.
fn about(a: Cell, b: Cell) -> u32 {
    let [x, y] = [0, 1].map(|i| ((a[i] - b[i]).unsigned_abs() * 15) as u32);
    let (most, least) = (x.max(y), x.min(y));
    if most >> 2 >= least {
        return most;
    }
    let least = least + (least >> 1);
    most - (most >> 4) + (most >> 6) + (least >> 2) + (least >> 7)
}

/// The game's square root.
fn root(n: u32) -> u32 {
    let mut g = match n {
        0 => return 0,
        1..0x100 => n / 12 + 1,
        0x100..0x10000 => n / 200 + 21,
        _ => n / 0x6877 + 0x1bc,
    } as i64;
    let n = i64::from(n);
    for _ in 0..32 {
        let q = n / g;
        let by = (g - q) / 2;
        g = (g + q) / 2;
        if by == 0 {
            break;
        }
    }
    g as u32
}

/// How far in a wide search.
fn wide(a: Cell, b: Cell) -> u32 {
    let [x, y] = [0, 1].map(|i| (24 * (a[i] - b[i]).unsigned_abs() as u32).pow(2));
    root(x.saturating_add(y))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Square {
    Free,
    Partly,
    Shut,
}

/// Squares of 2, 4, 8, 16 cells a side: free, shut.
#[derive(Debug, Clone)]
struct Squares {
    sides: [Cell; 4],
    is: [Vec<Square>; 4],
}

impl Squares {
    fn at(&self, level: u32, p: Cell) -> Square {
        let [x, y] = p.map(|c| c >> level);
        let [w, h] = self.sides[level as usize];
        if x < 0 || y < 0 || x >= w || y >= h { Square::Shut } else { self.is[level as usize][(y * w + x) as usize] }
    }

    fn free(&self, x: i64, y: i64) -> bool {
        self.at(0, [x, y]) == Square::Free
    }
}

/// The map's cells.
#[derive(Debug, Default)]
pub(super) struct Cells {
    wide: i64,
    high: i64,
    /// The pathing map's.
    flags: Vec<u8>,
    /// How many trees and buildings stand there; bridges one walks on.
    stand: Vec<u8>,
    decks: Vec<u8>,
    /// How many units stand there.
    units: Vec<u16>,
    squares: HashMap<u8, Squares>,
    /// How many places the last way's first search looked at.
    pub(super) looks: std::cell::Cell<usize>,
}

impl Cells {
    pub(super) fn new([wide, high]: Cell, flags: Vec<u8>) -> Cells {
        let n = flags.len();
        Cells { wide, high, flags, stand: vec![0; n], decks: vec![0; n], units: vec![0; n], squares: HashMap::new(), looks: Default::default() }
    }

    fn index(&self, [x, y]: Cell) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.wide && y < self.high).then(|| (y * self.wide + x) as usize)
    }

    /// Is it shut by the map, a tree, a building?
    pub(super) fn shut(&self, by: u8, c: Cell) -> bool {
        self.index(c).is_none_or(|i| self.stand[i] > 0 || self.decks[i] == 0 && self.flags[i] & by != 0)
    }

    /// Does a unit stand there, but for these?
    fn taken(&self, c: Cell, not: [Option<Area>; 2]) -> bool {
        let own = not.iter().filter(|a| has(**a, c)).count();
        self.index(c).is_some_and(|i| usize::from(self.units[i]) > own)
    }

    pub(super) fn put(&mut self, a: Area, there: bool) {
        for c in cells(a) {
            if let Some(i) = self.index(c) {
                self.units[i] = if there { self.units[i] + 1 } else { self.units[i].saturating_sub(1) };
            }
        }
    }

    /// A tree's, a building's there, or no more; those one walks on.
    pub(super) fn build(&mut self, shut: &[Cell], decks: &[Cell], there: bool) {
        for (which, all) in [(0, shut), (1, decks)] {
            for c in all {
                let Some(i) = self.index(*c) else { continue };
                let n = if which == 0 { &mut self.stand[i] } else { &mut self.decks[i] };
                *n = if there { n.saturating_add(1) } else { n.saturating_sub(1) };
            }
        }
        let mut squares = std::mem::take(&mut self.squares);
        for (by, s) in &mut squares {
            let mut of: HashSet<Cell> = shut.iter().chain(decks).map(|c| c.map(|v| v >> 1)).collect();
            for level in 0..4 {
                for c in &of {
                    self.square(*by, s, level, *c);
                }
                of = of.iter().map(|c| c.map(|v| v >> 1)).collect();
            }
        }
        self.squares = squares;
    }

    fn square(&self, by: u8, s: &mut Squares, level: usize, [x, y]: Cell) {
        let [w, h] = s.sides[level];
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let four = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[i, j]| [2 * x + i, 2 * y + j]);
        let is = if level == 0 {
            if four.iter().any(|c| self.shut(by, *c)) { Square::Shut } else { Square::Free }
        } else {
            let of = four.map(|c| s.at(level as u32 - 1, c.map(|v| v << (level - 1))));
            if of.iter().all(|s| *s == of[0]) { of[0] } else { Square::Partly }
        };
        s.is[level][(y * w + x) as usize] = is;
    }

    fn squares(&mut self, by: u8) {
        if self.squares.contains_key(&by) {
            return;
        }
        let sides = [1, 2, 3, 4].map(|l| [self.wide, self.high].map(|n| (n + (1 << l) - 1) >> l));
        let mut s = Squares { sides, is: sides.map(|[w, h]| vec![Square::Shut; (w * h) as usize]) };
        for (level, [w, h]) in sides.into_iter().enumerate() {
            for c in cells([[0, 0], [w - 1, h - 1]]) {
                self.square(by, &mut s, level, c);
            }
        }
        self.squares.insert(by, s);
    }

    /// Does one stand there free, of the map's alone or of units too?
    pub(super) fn fits(&self, who: &Who, at: Cell) -> bool {
        cells(area(who.size, at)).all(|c| !self.shut(who.by, c) && !self.taken(c, [who.own, None]))
    }

    /// Is it in what stands?
    pub(super) fn stuck(&self, who: &Who, at: Cell) -> bool {
        cells(area(who.size, at)).any(|c| self.shut(who.by, c))
    }

    /// The nearest place there's room at: rings of cells from the bottom
    /// left, round; as high as `level` says.
    pub(super) fn room(&self, who: &Who, at: Point2, level: impl Fn(Cell) -> bool) -> Point2 {
        let c = cell(at);
        if self.fits(who, c) {
            return at;
        }
        let round = |k: i64| {
            let ([x0, y0], [x1, y1]) = (c.map(|c| c - k), c.map(|c| c + k));
            let bottom = (x0 + 1..=x1).map(move |x| [x, y0]);
            let right = (y0 + 1..=y1).map(move |y| [x1, y]);
            let top = (x0..x1).rev().map(move |x| [x, y1]);
            let left = (y0..y1).rev().map(move |y| [x0, y]);
            bottom.chain(right).chain(top).chain(left)
        };
        (1..=32).flat_map(round).find(|c| self.fits(who, *c) && level(*c)).map_or(at, |c| c.map(|v| v as f64 + 0.5))
    }

    /// Cell by cell: the way from the goal back to the start; was nothing
    /// in its way, is it whole?
    fn near(&self, who: &Who, from: Point2, goal: Point2, to: &To) -> (Vec<Point2>, bool, bool) {
        let (a, b) = (cell(from), cell(goal));
        if a == b {
            return (vec![goal], true, true);
        }
        let mut of: HashMap<Cell, usize> = HashMap::from([(a, 0)]);
        let off = (a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2);
        let mut s = Search { nodes: vec![Node { at: a, level: 0, cost: 0, left: about(a, b), from: None, turn: 0 }], nearest: Some((off, 0)), ..Search::default() };
        s.push(0);
        let (mut clear, mut found) = (true, None);
        let mut looks = 0;
        'looks: for _ in 0..LOOKS {
            looks += 1;
            let Some((n, turn)) = s.pop() else { break };
            if s.nodes[n].turn != turn {
                continue;
            }
            s.nodes[n].turn += 1;
            let node = s.nodes[n];
            if node.at == b {
                found = Some(n);
                break;
            }
            let mut shut = 0u32;
            for (i, c) in ring(who.size, node.at).enumerate() {
                if to.touch.contains(&c) {
                    found = Some(n);
                    break 'looks;
                }
                if self.shut(who.by, c) || self.taken(c, [who.own, to.own]) {
                    shut |= 1 << i;
                }
            }
            clear &= shut == 0;
            for (by, cost, free) in &STEPS {
                if shut & free[who.size] != 0 {
                    continue;
                }
                let at = [node.at[0] + by[0], node.at[1] + by[1]];
                let next = *of.entry(at).or_insert_with(|| {
                    s.nodes.push(Node { at, level: 0, cost: 0, left: 0, from: None, turn: 0 });
                    s.nodes.len() - 1
                });
                s.come(next, n, node.cost + cost, about(at, b), b);
            }
        }
        // (The first part's are told of.)
        if self.looks.get() == 0 {
            self.looks.set(looks);
        }
        let whole = found.is_some();
        let end = found.or(s.nearest.map(|n| n.1)).unwrap_or(0);
        if end == 0 && found.is_none() {
            return (vec![from], clear, false);
        }
        let mut way: Vec<Point2> = s.back(end).iter().map(|n| n.at.map(|c| c as f64 + 0.5)).collect();
        if let Some(last) = way.last_mut() {
            *last = from;
        }
        if cell(way[0]) == b {
            way[0] = goal;
        }
        (way, clear, whole)
    }

    /// By the free squares, as big as they are: from the goal back, in
    /// squares of two.
    fn far(&self, who: &Who, from: Point2, goal: Point2, looks: usize) -> Vec<Point2> {
        let Some(squares) = self.squares.get(&who.by) else { return vec![goal] };
        let [from, goal] = [from, goal].map(|p| p.map(|v| v / 2.0));
        let (a, b) = (cell(from), cell(goal));
        if a == b {
            return vec![goal];
        }
        let mut w = Wide { squares, of: HashMap::new(), s: Search::default(), goal: b, two: who.size > 1 };
        let Come::To(start) = w.node(0, a) else { return vec![goal] };
        let end = if let Come::To(n) = w.node(0, b) { Some(n) } else { None };
        if end == Some(start) {
            return vec![goal];
        }
        w.s.nearest = Some(((a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2), start));
        w.s.nodes[start].left = wide(a, b);
        w.s.push(start);
        let mut found = None;
        for _ in 0..looks {
            let Some((n, turn)) = w.s.pop() else { break };
            if w.s.nodes[n].turn != turn {
                continue;
            }
            w.s.nodes[n].turn += 1;
            if Some(n) == end {
                found = Some(n);
                break;
            }
            w.look(n);
        }
        let last = found.or(w.s.nearest.map(|n| n.1)).unwrap_or(start);
        if found.is_none() && last == start {
            return vec![from];
        }
        // (A cell's middle, not the square's.)
        let middle = if w.two { 1.25 } else { 0.75 };
        let point = |n: &Node| {
            n.at.map(|c| {
                let ends = c == ((c >> n.level) << n.level) + (1 << n.level) - 1;
                (c - i64::from(w.two && n.level != 0 && ends)) as f64 + middle
            })
        };
        let mut way: Vec<Point2> = w.s.back(last).iter().map(point).collect();
        if let Some(last) = way.last_mut() {
            *last = from;
        }
        if found.is_some() {
            way[0] = goal;
        }
        way
    }

    /// The points those who go together go by; the goal last.
    pub(super) fn points(&mut self, who: &Who, from: Point2, goal: Point2) -> Vec<Point2> {
        self.squares(who.by);
        let found = Found { far: self.far(who, from, goal, WIDE_LOOKS), ..Found::default() };
        let mut i = found.far.len() - 1;
        let mut out = Vec::new();
        while i > 0 {
            i = found.next(i);
            out.push(if i > 0 { found.far[i].map(|v| v * 2.0) } else { goal });
        }
        if out.is_empty() { vec![goal] } else { out }
    }

    /// How far it is by the way from one place to another, if it's found in
    /// so many looks; else the nearest to it come to.
    pub(super) fn between(&mut self, who: &Who, from: Point2, goal: Point2, looks: usize) -> Result<f64, Point2> {
        self.squares(who.by);
        let way = self.far(who, from, goal, looks);
        if way[0].map(|v| v * 2.0) != goal && way[0] != goal {
            return Err(way[0].map(|v| v * 2.0));
        }
        // (In squares of two, each part's whole ones.)
        if way.len() < 2 {
            return Ok((far(from, goal) / 2.0).floor() * 2.0);
        }
        Ok(way.windows(2).map(|w| far(w[0], w[1]).floor()).sum::<f64>() * 2.0)
    }

    /// Straight from one place so far to another, by the cell.
    fn straight(&self, who: &Who, from: Point2, to: Point2, not: Option<Area>) -> bool {
        let long = far(from, to);
        let by = [0, 1].map(|i| (to[i] - from[i]) / long.max(1.0));
        // (The game's own slip: the first step is taken as one from the map's
        // corner, up and to the right.)
        let mut was = [0, 0];
        (1..).map(f64::from).take_while(|n| *n < long).all(|n| {
            let c = cell([0, 1].map(|i| from[i] + by[i] * n));
            let own = std::mem::replace(&mut was, c);
            let from = [0, 1].map(|i| c[i] - (c[i] - own[i]).signum());
            own == c || new_cells(who.size, from, c).all(|c| !self.shut(who.by, c) && !self.taken(c, [who.own, not]))
        })
    }

    /// Is there nothing between?
    pub(super) fn clear(&self, who: &Who, from: Point2, to: Point2, not: Option<Area>) -> bool {
        self.straight(who, from, to, not)
    }

    /// The way one goes: it walks (`goes`) to a point of it, up to where it
    /// is there by the game, then to the next one it sees; does it come
    /// there, or to what it goes to? `kept`: one found before, which of its
    /// corners it's gone to, how it's gone on. `goes`' second: a tick it
    /// stands, turning to it.
    pub(super) fn way(&mut self, who: &Who, from: Point2, goal: Point2, to: &To, kept: Option<Kept>, goes: &mut dyn FnMut(Point2, Option<Point2>) -> Point2) -> (bool, Found) {
        self.squares(who.by);
        self.looks.set(0);
        let mut at = from;
        let mut found = Found { far: kept.map_or_else(|| self.far(who, from, goal, WIDE_LOOKS), |k| k.found.far.clone()), ..Found::default() };
        let mut part = None;
        let mut i = found.far.len() - 1;
        let mut same = false;
        if let Some(Kept { found: was, nth, on }) = kept
            && let Some(&(p, k)) = was.corners.get(nth.saturating_sub(1))
        {
            let p = &was.parts[p];
            i = p.i;
            match on {
                On::To => part = Some((p.clone(), k)),
                On::Anew => same = true,
                // (So near the part's end: the next.)
                On::Past if i > 0 && super::turns::nears(at, found.far[i].map(|v| v * 2.0)) => {}
                On::Past if k > 0 => part = Some((p.clone(), self.pulled(who, at, &p.way, k, to))),
                On::Past if k == 0 && (i == 0 || p.whole) => return (p.whole, found),
                On::Past => {}
            }
        }
        loop {
            let (p, mut k) = part.take().unwrap_or_else(|| {
                if !std::mem::take(&mut same) {
                    i = found.next(i);
                }
                let there = if i > 0 { found.far[i].map(|v| v * 2.0) } else { goal };
                let (way, clear, all) = self.near(who, at, there, to);
                let whole = all && (i == 0 || cell(way[0]) != cell(there));
                let k = if clear { 0 } else { way.len().saturating_sub(2) };
                (Part { i, way, whole }, k)
            });
            let n = found.parts.len();
            let till = (i > 0).then(|| found.far[i].map(|v| v * 2.0));
            loop {
                found.corners.push((n, k));
                at = goes(p.way[k], till);
                if k == 0 || till.is_some_and(|t| super::turns::nears(at, t)) {
                    break;
                }
                k = self.pulled(who, at, &p.way, k, to);
            }
            let whole = p.whole;
            found.parts.push(p);
            // (It touches what it goes to.)
            if i == 0 || whole {
                return (whole, found);
            }
        }
    }

    /// The next of a way's points: the farthest up to one with something
    /// between.
    fn pulled(&self, who: &Who, at: Point2, way: &[Point2], k: usize, to: &To) -> usize {
        let mut k = k - 1;
        while k > 0 && self.straight(who, at, way[k - 1], to.own) {
            k -= 1;
        }
        k
    }
}

/// A way as found: the wide one, what's been looked for along it, the corners
/// gone to (which part's, which of its points).
#[derive(Debug, Clone, Default)]
pub(super) struct Found {
    far: Vec<Point2>,
    parts: Vec<Part>,
    corners: Vec<(usize, usize)>,
}

/// How a way found is gone on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum On {
    /// To that corner.
    To,
    /// From it.
    Past,
    /// The same part looked for anew.
    Anew,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Kept<'a> {
    pub(super) found: &'a Found,
    pub(super) nth: usize,
    pub(super) on: On,
}

/// Up to which of the wide way's points, the points (the last first), does it
/// come to what it's gone to.
#[derive(Debug, Clone)]
struct Part {
    i: usize,
    way: Vec<Point2>,
    whole: bool,
}

impl Found {
    /// What's gone to up to a corner: None: the goal itself.
    pub(super) fn part_end(&self, nth: usize) -> Option<Point2> {
        let p = &self.parts[self.corners.get(nth.checked_sub(1)?)?.0];
        (p.i > 0).then_some(p.way[0])
    }

    /// Which part a corner's in: by which of the wide way's points it ends at.
    pub(super) fn part_of(&self, nth: usize) -> Option<usize> {
        Some(self.parts[self.corners.get(nth.checked_sub(1)?)?.0].i)
    }

    /// Which of the wide way's points is looked for next.
    fn next(&self, i: usize) -> usize {
        let (mut i, mut long) = (i.saturating_sub(1), 0.0);
        while i > 0 {
            long += far(self.far[i], self.far[i + 1]);
            if long >= AHEAD {
                break;
            }
            i -= 1;
        }
        i
    }
}

/// What's come to in a wide search.
enum Come {
    To(usize),
    Partly,
    Shut,
}

/// A search over the free squares.
struct Wide<'a> {
    squares: &'a Squares,
    /// The squares come to, by how big they are.
    of: HashMap<(u32, Cell), usize>,
    s: Search,
    goal: Cell,
    /// One so big that it needs two.
    two: bool,
}

impl Wide<'_> {
    /// The biggest free square there.
    fn node(&mut self, level: u32, p: Cell) -> Come {
        match self.squares.at(level, p) {
            Square::Shut => return Come::Shut,
            Square::Partly => return if level == 0 { Come::Shut } else { Come::Partly },
            Square::Free => {}
        }
        let mut level = level;
        while level < 3 && self.squares.at(level + 1, p) == Square::Free {
            level += 1;
        }
        let s = &mut self.s;
        Come::To(*self.of.entry((level, p.map(|c| c >> level))).or_insert_with(|| {
            s.nodes.push(Node { at: p, level, cost: 0, left: 0, from: None, turn: 0 });
            s.nodes.len() - 1
        }))
    }

    fn come(&mut self, n: usize, from: usize) {
        let [a, b] = [n, from].map(|n| self.s.nodes[n].at);
        let cost = self.s.nodes[from].cost + wide(a, b);
        self.s.come(n, from, cost, wide(a, self.goal), self.goal);
    }

    fn free(&self, x: i64, y: i64) -> bool {
        self.squares.free(x, y)
    }

    fn look(&mut self, n: usize) {
        let Node { at: [x, y], level, .. } = self.s.nodes[n];
        if level == 0 { self.by_one(n, x, y) } else { self.by_edges(n, level, x, y) }
    }

    /// Round one of two cells.
    fn by_one(&mut self, n: usize, x: i64, y: i64) {
        let two = self.two;
        let side = |w: &mut Self, p: Cell, free: &dyn Fn(&Self, u32) -> bool| {
            let Come::To(to) = w.node(0, p) else { return false };
            let level = w.s.nodes[to].level;
            if two && !free(w, level) {
                return false;
            }
            w.come(to, n);
            true
        };
        let down = side(self, [x, y - 1], &|w, l| w.free(x + 1, y - 1) && (x & 1 == 0 || l == 0 || w.free(x + 1, y - 3) || w.free(x - 1, y - 1)));
        let right = side(self, [x + 1, y], &|w, _| w.free(x + 2, y) && w.free(x + 2, y + 1));
        let up = side(self, [x, y + 1], &|w, _| w.free(x, y + 2) && w.free(x + 1, y + 2));
        let left = side(self, [x - 1, y], &|w, l| w.free(x - 1, y + 1) && (y & 1 == 0 || l == 0 || w.free(x - 3, y + 1) || w.free(x - 1, y - 1)));
        if down && right {
            side(self, [x + 1, y - 1], &|w, _| w.free(x + 2, y - 1));
        }
        if right && up {
            side(self, [x + 1, y + 1], &|w, _| w.free(x + 2, y + 2));
        }
        if up && left {
            side(self, [x - 1, y + 1], &|w, _| w.free(x - 1, y + 2));
        }
        if left && down {
            side(self, [x - 1, y - 1], &|_, _| true);
        }
    }

    /// One bigger: all along its sides, then past its corners.
    fn by_edges(&mut self, n: usize, level: u32, x: i64, y: i64) {
        let wide = 1 << level;
        let [x0, y0] = [x, y].map(|c| (c >> level) << level);
        let (x, y) = if self.two { (x.min(x0 + wide - 2), y.min(y0 + wide - 2)) } else { (x, y) };
        let down = self.edge(n, level, [x, y0 - 1], Side::Down);
        let right = self.edge(n, level, [x0 + wide, y], Side::Right);
        let up = self.edge(n, level, [x, y0 + wide], Side::Up);
        let left = self.edge(n, level, [x0 - 1, y], Side::Left);
        let two = self.two;
        if down[1] && right[0] {
            let (x, y) = (x0 + wide, y0 - 1);
            self.corner(n, level, [x, y], &|w| !two || w.free(x + 1, y));
        }
        if right[1] && up[1] {
            let (x, y) = (x0 + wide, y0 + wide);
            self.corner(n, level, [x, y], &|w| !two || w.free(x + 1, y) && w.free(x, y + 1) && w.free(x + 1, y + 1));
        }
        if up[0] && left[1] {
            let (x, y) = (x0 - 1, y0 + wide);
            self.corner(n, level, [x, y], &|w| !two || w.free(x, y + 1));
        }
        if left[0] && down[0] {
            self.corner(n, level, [x0 - 1, y0 - 1], &|_| true);
        }
    }

    /// A side's squares, halved where they're partly free; are its low end,
    /// its high one next to one come to?
    fn edge(&mut self, n: usize, level: u32, p: Cell, side: Side) -> [bool; 2] {
        let along = usize::from(matches!(side, Side::Left | Side::Right));
        let (mut level, mut p, mut ends) = (level, p, [false; 2]);
        let mut split = false;
        let to = loop {
            match self.node(level, p) {
                Come::To(to) => break to,
                Come::Shut => return ends,
                Come::Partly => {}
            }
            let from = (p[along] >> level) << level;
            level -= 1;
            let middle = (1 << level) + from;
            let mut low = p;
            if p[along] < middle {
                p[along] = middle;
            } else {
                low[along] = middle - if level == 0 || !self.two { 1 } else { 2 };
            }
            let of = self.edge(n, level, low, side);
            // (The low end's the first half's.)
            if !split {
                ends[0] |= of[0];
            }
            split = true;
        };
        if self.two {
            let [x, y] = p;
            let last = p[along] >= ((p[along] >> level) << level) + (1 << level) - 1;
            let four = self.free(x + 1, y) && self.free(x, y + 1) && self.free(x + 1, y + 1);
            let free = match (side, last) {
                (Side::Down, false) => self.free(x + 1, y),
                (Side::Down, true) => self.free(x + 1, y) && self.free(x + 1, y + 1) && (self.free(x + 1, y + 2) || self.free(x - 1, y)),
                (Side::Left, false) => self.free(x, y + 1),
                (Side::Left, true) => self.free(x, y + 1) && self.free(x + 1, y + 1) && (self.free(x + 2, y + 1) || self.free(x, y - 1)),
                (_, false) => four,
                (Side::Right, true) => four && (self.free(x, y - 1) && self.free(x + 1, y - 1) || self.free(x - 2, y + 1) && self.free(x - 1, y + 1) || self.free(x - 1, y + 1) && self.free(x, y - 1)),
                (Side::Up, true) => four && (self.free(x - 1, y) && self.free(x - 1, y + 1) || self.free(x + 1, y - 2) && self.free(x + 1, y - 1) || self.free(x + 1, y - 1) && self.free(x - 1, y)),
            };
            if !free {
                return ends;
            }
        }
        self.come(to, n);
        if level != 0 {
            ends[1] = true;
            ends[0] |= !split;
        }
        ends
    }

    fn corner(&mut self, n: usize, level: u32, p: Cell, free: &dyn Fn(&Self) -> bool) {
        for level in (0..=level).rev() {
            match self.node(level, p) {
                Come::To(to) => {
                    if free(self) {
                        self.come(to, n);
                    }
                    return;
                }
                Come::Shut => return,
                Come::Partly => {}
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Side {
    Down,
    Right,
    Up,
    Left,
}
