//! The World Editor by commands, for an assistant (MCP `editor_do`): what
//! the mouse and keys do, said in JSON with the game's coordinates, done
//! by the same [`Session`] code (the grid, the room, what doodads lie on,
//! one undo each). Run in the editor open in VS Code (the page shows each
//! change; `Command`, `Answer`) or, with none open, by the MCP server on a
//! session of its own, saved after.
//!
//! A command is `{"do": ..., ...}`; a list is run in order, each answered
//! (`{"ok": ...}` or `{"error": ...}`), one failing doesn't stop the rest.
//! A thing is named by its file and number: `d12` (`war3map.doo`'s doodad
//! or destructable numbered 12), `u5` (`war3mapUnits.doo`'s unit or item):
//! a number stays as others are deleted, a place in the file doesn't.
//!
//! | do | fields | what |
//! |----|--------|------|
//! | `info` | | the map: its size, its bounds (the game's units), tileset, how many of each kind, groups, whether it's changed |
//! | `things` | `x0 y0 x1 y1` (a box), `kind`, `id`, `group`, `limit` | what's placed: ref, kind, id, name, x, y, z, facing (degrees), scale, player |
//! | `place` | `kind` (doodad, destructable, unit, item), `id`, `x`, `y`, `facing`, `scale`, `player`, `random_rotation`, `random_scale`, `meet`, `size` (1 to 8) and `shape` (circle, square: the doodad palette's brush, of doodads and destructables) | one put where it's said, as Place does; its ref (a brush's: a list of them) |
//! | `set` | `things`, `field`, `value` | a field of the selection's window (`x`, `y`, `z`, `facing`, `scale`, `scale_x` …, `player`, `life`, `hp` …) |
//! | `move` | `things`, `dx`, `dy`, `dz`, `turn` (degrees), `scale`, `around` | moved, turned, scaled together (around their common centre, or each in place: `around` false) |
//! | `delete` | `things` | taken away |
//! | `stamp` | `things`, `area` (`[x0, y0, x1, y1]`: a block of the ground, to whole cells of 128) with `parts` (of it, all: height, cliffs, texture, water, pathing); neither: what's copied; `x`, `y`, `turn` (degrees; ground by quarters), `meet` | copied and put with their middle there (the ground's, with an area: its things aren't taken unless named), turned: the stamp brush; the refs made |
//! | `brush` | `tool`, `x`, `y` or `points` (a stroke led through them, as the mouse leads it), `size`, `strength`, `texture`, `cliff`, `variation`, `pull` (false: a cliff doesn't pull the corners around to within two layers), `again` (true: a texture at random gives a variation where it is already too), `shape` (circle, square, diamond, mask), `mask` (a drawn shape's rows, the north first, `#` a cell on); `saved` (a brush saved: its settings, those given over them) | a terrain brush's stroke, one undo |
//! | `brushes` | `op` (list, save, delete), `brush` (its name or place), `name`, `settings` (an object: `tool` and the rest, as `brush`'s or `place`'s) | the brushes saved (`brushes.bni`), the page's buttons and number keys |
//! | `group` | `op` (new, add, remove, rename, delete), `group` (its name), `name`, `things` | the groups of things (`groups.bni`) |
//! | `picture` | `scale` (pixels a corner), `things` (false: the ground alone) | the map from above, north up: the ground, the cliffs dark brown (a ramp lighter), what's placed as dots (trees dark green, other destructables brown, doodads grey, units their player's colour, items yellow): a PNG's path |
//! | `undo`, `redo` | | |
//! | `save` | | the changed files written where they came from |
//!
//! `meet` (`place`, `stamp`): `blocked` (default: only where there's
//! room, as World Editor), `close` (doodads on doodads: Shift), `ignored`
//! (anything on anything: Collisions off).

use serde_json::{Value, json};

use crate::pathing::Meet;
use crate::protocol::ServerMsg;
use crate::session::Session;
use crate::spread::Spread;

/// Runs `commands` (one, or a list) on `s`: the answers (a list as long as
/// the commands), and what the page is told of the changes.
pub fn run(s: &mut Session, commands: &Value) -> (Value, Vec<ServerMsg>) {
    if s.drawn.is_none() {
        s.draw();
    }
    let list: Vec<&Value> = match commands {
        Value::Array(a) => a.iter().collect(),
        one => vec![one],
    };
    let mut out = Vec::new();
    let mut answers = Vec::new();
    for c in list {
        let mut msgs = Vec::new();
        // One command, one undo (a place with its facing, a stamp): what
        // it recorded joined (not undo and redo themselves).
        let depth = s.edits.depth();
        // Its step named by it (by an assistant: "place hfoo").
        s.edits.label = command_label(c);
        let result = one(s, c, &mut msgs);
        s.edits.label.clear();
        if !matches!(text(c, "do"), Some("undo" | "redo")) {
            s.edits.join(depth);
        }
        let answer = match result {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"error": e}),
        };
        answers.push(answer);
        out.extend(msgs);
    }
    (Value::Array(answers), out)
}

/// A command's step in the history: what it does and to what, short.
fn command_label(c: &Value) -> String {
    let what = text(c, "do").unwrap_or("?");
    let detail = match what {
        "place" => text(c, "id").map(str::to_string),
        "brush" => text(c, "tool").map(str::to_string),
        "tile_pathing" => text(c, "tile").map(str::to_string),
        "set" => text(c, "field").map(str::to_string),
        "group" | "symmetry" => text(c, "op").map(str::to_string),
        "move" | "delete" | "stamp" => c.get("things").and_then(Value::as_array).map(|t| if t.len() == 1 { "a thing".to_string() } else { format!("{} things", t.len()) }),
        _ => None,
    };
    let mut said = String::from("By command: ");
    said += what;
    if let Some(d) = detail {
        said += " ";
        said += &d;
    }
    said
}

/// The symmetry's areas: each its name, kind, on, its box in the game's
/// units (`x0 y0 x1 y1`, on the grid).
fn symmetry_list(s: &Session) -> Value {
    let (ox, oy) = (s.terrain.offset_x, s.terrain.offset_y);
    json!(s.symmetry.iter().map(|a| {
        let [l, b, r, t] = a.cells.map(|v| v as f32 * 128.0);
        json!({"name": a.name, "kind": crate::symmetry::Kind::NAMES[a.kind.index() as usize], "on": a.on, "x0": ox + l, "y0": oy + b, "x1": ox + r, "y1": oy + t})
    }).collect::<Vec<_>>())
}

/// `symmetry`: op new (name, kind, x0 y0 x1 y1), set (area: its name or
/// place; kind, on, name, the box: what's given), delete, up, down, list;
/// the areas after (`symmetry.bni`).
fn symmetry(s: &mut Session, c: &Value, msgs: &mut Vec<ServerMsg>) -> Result<Value, String> {
    let op = text(c, "op").unwrap_or("list");
    if op == "list" {
        return Ok(symmetry_list(s));
    }
    let (ox, oy) = (s.terrain.offset_x, s.terrain.offset_y);
    let found = match c.get("area") {
        Some(Value::String(name)) => s.symmetry.iter().position(|a| a.name.eq_ignore_ascii_case(name)).ok_or(format!("no symmetry area {name}")).map(Some),
        Some(v) => v.as_u64().map(|i| Some(i as usize)).filter(|i| i.is_some_and(|i| i < s.symmetry.len())).ok_or(format!("no symmetry area {v}")),
        None => Ok(None),
    }?;
    let was = found.map(|i| s.symmetry[i].clone());
    let kind = match text(c, "kind") {
        Some(k) => crate::symmetry::Kind::NAMES.iter().position(|n| *n == k).ok_or(format!("no kind {k}: vertical (left and right), horizontal (top and bottom), quad (the four quarters)"))? as u8,
        None => was.as_ref().map_or(0, |a| a.kind.index()),
    };
    let cell = |k: &str, o: f32, i: usize| num(c, k).map(|v| ((v - o) / 128.0).round() as i32).or(was.as_ref().map(|a| a.cells[i]));
    let cells = [cell("x0", ox, 0), cell("y0", oy, 1), cell("x1", ox, 2), cell("y1", oy, 3)];
    let name = text(c, "name").map(str::to_string).or(was.as_ref().map(|a| a.name.clone())).unwrap_or_default();
    let on = c.get("on").and_then(Value::as_bool).or(was.as_ref().map(|a| a.on)).unwrap_or(true);
    let n = match op {
        "new" => 0,
        "set" => 1,
        "delete" => 2,
        "up" => 3,
        "down" => 4,
        other => return Err(format!("no op {other}: new, set, delete, up, down, list")),
    };
    if n != 0 && found.is_none() {
        return Err("`area` (its name or place) is missing".into());
    }
    let cells = match cells {
        [Some(l), Some(b), Some(r), Some(t)] => [l, b, r, t],
        _ if n == 0 => return Err("a new area's box: x0, y0, x1, y1".into()),
        _ => [0; 4],
    };
    let before = s.symmetry.clone();
    msgs.extend(s.symmetry_edit(n, found.unwrap_or(0) as u32, &name, kind, on, cells));
    if s.symmetry == before && n != 3 && n != 4 {
        return Err(said(msgs));
    }
    Ok(symmetry_list(s))
}

/// What the last `State` of `msgs` said (an edit's refusal, a save's
/// list), or "".
fn said(msgs: &[ServerMsg]) -> String {
    msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap_or_default()
}

/// Why it wasn't done: the last thing said (the stroke's end says nothing).
fn refused(msgs: &[ServerMsg]) -> Option<String> {
    msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { (!st.message.is_empty()).then(|| st.message.clone()) } else { None })
}

fn num(c: &Value, k: &str) -> Option<f32> {
    c.get(k).and_then(Value::as_f64).map(|v| v as f32)
}

fn need(c: &Value, k: &str) -> Result<f32, String> {
    num(c, k).ok_or(format!("`{k}` (a number) is missing"))
}

fn text<'a>(c: &'a Value, k: &str) -> Option<&'a str> {
    c.get(k).and_then(Value::as_str)
}

/// The ground a `stamp` copies: `area`, the grid's corners nearest its
/// own, and `parts` of it.
fn area(s: &Session, c: &Value) -> Result<Option<crate::block::Area>, String> {
    use crate::block::{Area, part};
    let Some(area) = c.get("area") else {
        return if c.get("parts").is_some() { Err("`parts` are of the ground: `area` is missing".into()) } else { Ok(None) };
    };
    let v: Vec<f32> = area.as_array().into_iter().flatten().filter_map(Value::as_f64).map(|v| v as f32).collect();
    let [x0, y0, x1, y1] = v[..] else { return Err("`area` is [x0, y0, x1, y1]".into()) };
    let cell = |v: f32, o: f32| ((v - o) / 128.0).round() as i32;
    let (ox, oy) = (s.terrain.offset_x, s.terrain.offset_y);
    let parts = match c.get("parts") {
        None => part::ALL,
        Some(list) => list.as_array().ok_or(format!("`parts` is a list of {}", part::NAMES.join(", ")))?.iter().try_fold(0, |all, p| {
            let i = part::NAMES.iter().position(|n| p.as_str() == Some(n)).ok_or(format!("no part {p} of the ground: {}", part::NAMES.join(", ")))?;
            Ok::<u8, String>(all | 1 << i)
        })?,
    };
    Ok(Some(Area { cells: [cell(x0.min(x1), ox), cell(y0.min(y1), oy), cell(x0.max(x1), ox), cell(y0.max(y1), oy)], parts }))
}

/// A ray straight down onto `(x, y)` (the game's units): what a click
/// from above there meets.
fn down(s: &Session, x: f32, y: f32) -> ([f32; 3], [f32; 3]) {
    let o = s.drawn.as_ref().map_or([0.0; 2], |d| d.offset);
    ([(x - o[0]) / 128.0, (y - o[1]) / 128.0, 1000.0], [0.0, 0.0, -1.0])
}

/// `place`'s brush: `size`, `shape`; units and items have none.
fn spread(c: &Value, kind: u8) -> Result<Spread, String> {
    let size = num(c, "size").unwrap_or(1.0);
    if size.fract() != 0.0 || !(1.0..=crate::spread::MOST as f32).contains(&size) {
        return Err(format!("no brush size {size}: 1 to {}", crate::spread::MOST));
    }
    if size > 1.0 && kind > 1 {
        return Err("a brush (`size`) places doodads and destructables alone".into());
    }
    let square = match text(c, "shape").unwrap_or("circle") {
        "circle" => false,
        "square" => true,
        other => return Err(format!("no shape {other} to place by: circle, square")),
    };
    Ok(Spread { size: size as u32, square })
}

fn meet(c: &Value) -> Result<Meet, String> {
    Ok(match text(c, "meet").unwrap_or("blocked") {
        "blocked" => Meet::Blocked,
        "close" => Meet::Close,
        "ignored" => Meet::Ignored,
        other => return Err(format!("no meet {other}: blocked, close, ignored")),
    })
}

/// A thing's ref: `d12`, `u5`.
fn ref_of(s: &Session, file: u8, index: usize) -> String {
    match file {
        0 => format!("d{}", s.placed.doodads.as_ref().and_then(|d| d.doodads.get(index)).map_or(-1, |d| d.number)),
        _ => format!("u{}", s.placed.units.as_ref().and_then(|u| u.units.get(index)).map_or(-1, |u| u.number)),
    }
}

/// The things `c[k]` names (refs), each (file, index) now.
fn things(s: &Session, c: &Value, k: &str) -> Result<Vec<(u8, u32)>, String> {
    let list = c.get(k).and_then(Value::as_array).ok_or(format!("`{k}` (a list of refs: d12, u5) is missing"))?;
    list.iter()
        .map(|v| {
            let r = v.as_str().ok_or("a ref is text: d12, u5")?;
            let (file, n) = match (r.get(..1), r.get(1..).and_then(|n| n.parse::<i32>().ok())) {
                (Some("d"), Some(n)) => (0, n),
                (Some("u"), Some(n)) => (1, n),
                _ => return Err(format!("{r} isn't a ref: d12 (a doodad or destructable), u5 (a unit or item)")),
            };
            let index = match file {
                0 => s.placed.doodads.as_ref().and_then(|d| d.doodads.iter().position(|d| d.number == n)),
                _ => s.placed.units.as_ref().and_then(|u| u.units.iter().position(|u| u.number == n)),
            };
            index.map(|i| (file, i as u32)).ok_or(format!("no {r} on the map"))
        })
        .collect()
}

fn count(s: &Session, file: u8) -> usize {
    match file {
        0 => s.placed.doodads.as_ref().map_or(0, |d| d.doodads.len()),
        _ => s.placed.units.as_ref().map_or(0, |u| u.units.len()),
    }
}

const KINDS: [&str; 4] = ["doodad", "destructable", "unit", "item"];

/// Everything placed, as its files have it: (file, index, kind: 0 doodad
/// … 3 item, where, its player). The kind as drawn (the types'), else by
/// its file (a doodad, a unit): what the game's files don't know is still
/// on the map.
fn placed(s: &Session) -> Vec<(u8, usize, usize, doo_rs::Placement, Option<u32>)> {
    let drawn: std::collections::HashMap<(u8, usize), usize> = s
        .objects
        .iter()
        .flat_map(|o| &o.things)
        .map(|t| {
            let k = crate::placed::PLACED_CODES.iter().position(|k| *k == t.kind).unwrap_or(0);
            ((if k < 2 { 0 } else { 1 }, t.index), k)
        })
        .collect();
    let mut out = Vec::new();
    for (i, d) in s.placed.doodads.iter().flat_map(|d| d.doodads.iter()).enumerate() {
        out.push((0, i, *drawn.get(&(0, i)).unwrap_or(&0), d.placement.clone(), None));
    }
    for (i, u) in s.placed.units.iter().flat_map(|u| u.units.iter()).enumerate() {
        let k = *drawn.get(&(1, i)).unwrap_or(&2);
        out.push((1, i, k, u.placement.clone(), (k == 2).then_some(u.player)));
    }
    out
}

fn one(s: &mut Session, c: &Value, msgs: &mut Vec<ServerMsg>) -> Result<Value, String> {
    let what = text(c, "do").ok_or("`do` is missing: info, things, place, set, move, delete, stamp, brush, group, tile_pathing, picture, undo, redo, save")?;
    match what {
        "info" => Ok(info(s)),
        "things" => list(s, c),
        "place" => {
            let kind = text(c, "kind").ok_or("`kind` is missing: doodad, destructable, unit, item")?;
            let k = KINDS.iter().position(|n| *n == kind).ok_or(format!("no kind {kind}: doodad, destructable, unit, item"))? as u8;
            let id = text(c, "id").ok_or("`id` (a type's rawcode) is missing")?;
            let (x, y) = (need(c, "x")?, need(c, "y")?);
            let random = crate::session::Random {
                rotation: c.get("random_rotation").and_then(Value::as_bool).unwrap_or(false),
                scale: match text(c, "random_scale") {
                    Some("symmetric") => crate::session::Scale::Symmetric,
                    Some("z") => crate::session::Scale::Z,
                    Some("xy") => crate::session::Scale::Xy,
                    _ => crate::session::Scale::Fixed,
                },
            };
            let spread = spread(c, k)?;
            let file = if k < 2 { 0 } else { 1 };
            let before = count(s, file);
            let (origin, dir) = down(s, x, y);
            if k == 0 && s.is_special(id) {
                msgs.extend(s.place_step(true, meet(c)?, k, id, 0, random, spread, origin, dir));
                msgs.extend(s.stroke_end());
                let changed = s.placed.doodads.as_ref().and_then(|d| d.specials.last()).filter(|p| p.id.to_string() == id).map(|p| (p.x, p.y));
                return match (refused(msgs), changed) {
                    (None, Some((x, y))) => Ok(json!({"special": id, "cell": [x, y]})),
                    (why, _) => Err(why.unwrap_or_else(|| format!("{id} not placed at ({x}, {y}): outside the map"))),
                };
            }
            let player = num(c, "player").unwrap_or(0.0) as u32;
            msgs.extend(s.place_step(true, meet(c)?, k, id, player, random, spread, origin, dir));
            msgs.extend(s.stroke_end());
            if count(s, file) == before {
                return Err(match refused(msgs) {
                    Some(why) => format!("{id} not placed at ({x}, {y}): {why} (Here: `meet` \"close\" is Shift, \"ignored\" Collisions off.)"),
                    None => format!("{id} not placed at ({x}, {y}): outside the map"),
                });
            }
            // (One: its mirrors aren't said, nor set.)
            let made = if spread.size > 1 { count(s, file) } else { before + 1 };
            let all: Vec<(u8, u32)> = (before..made).map(|i| (file, i as u32)).collect();
            for (field, value) in [("facing", num(c, "facing")), ("scale", num(c, "scale"))] {
                if let Some(v) = value {
                    msgs.extend(s.thing_set(&all, field, v));
                }
            }
            if spread.size > 1 {
                return Ok(json!((before..made).map(|i| ref_of(s, file, i)).collect::<Vec<_>>()));
            }
            Ok(json!(ref_of(s, file, before)))
        }
        "set" => {
            let t = things(s, c, "things")?;
            let field = text(c, "field").ok_or("`field` is missing")?;
            msgs.extend(s.thing_set(&t, field, need(c, "value")?));
            Ok(json!(said(msgs)))
        }
        "move" => {
            let t = things(s, c, "things")?;
            let by = [num(c, "dx").unwrap_or(0.0), num(c, "dy").unwrap_or(0.0), num(c, "dz").unwrap_or(0.0)];
            let turn = num(c, "turn").unwrap_or(0.0).to_radians();
            let k = num(c, "scale").unwrap_or(1.0);
            let around = c.get("around").and_then(Value::as_bool).unwrap_or(true);
            msgs.extend(s.group_shift(true, &t, by, turn, around, [k; 3], k));
            msgs.extend(s.stroke_end());
            Ok(json!(said(msgs)))
        }
        "delete" => {
            let t = things(s, c, "things")?;
            msgs.extend(s.group_delete(&t));
            Ok(json!(format!("{} deleted", t.len())))
        }
        "stamp" => {
            let area = area(s, c)?;
            if c.get("things").is_some() || area.is_some() {
                let t = if c.get("things").is_some() { things(s, c, "things")? } else { Vec::new() };
                let said = s.copy(&t, area);
                if let Some(why) = refused(&said) {
                    return Err(why);
                }
            }
            let (origin, dir) = down(s, need(c, "x")?, need(c, "y")?);
            let got = s.paste(origin, dir, meet(c)?, num(c, "turn").unwrap_or(0.0).to_radians());
            let made = got.iter().find_map(|m| if let ServerMsg::Pasted(t) = m { Some(t.clone()) } else { None });
            msgs.extend(got);
            match made {
                Some(t) => Ok(json!(t.iter().map(|&(f, i)| ref_of(s, f, i as usize)).collect::<Vec<_>>())),
                None => Err(said(msgs)),
            }
        }
        "brush" => match text(c, "saved") {
            Some(name) => {
                let c = saved(s, name, c)?;
                brush(s, &c, msgs)
            }
            None => brush(s, c, msgs),
        },
        "brushes" => brushes(s, c, msgs),
        "group" => group(s, c, msgs),
        "symmetry" => symmetry(s, c, msgs),
        "tile_pathing" => {
            let id = text(c, "tile").ok_or("`tile` (a ground tile's id) is missing")?;
            let tiles: Vec<String> = s.terrain.ground.iter().map(ToString::to_string).collect();
            let index = tiles.iter().position(|t| t == id).ok_or(format!("the terrain has no tile {id}: {}", tiles.join(", ")))?;
            let names = c.get("forbids").and_then(Value::as_array).ok_or("`forbids` is missing: a list of walking, flying, building ([]: all allowed)")?;
            let names: Vec<&str> = names.iter().map(|n| n.as_str().unwrap_or("?")).collect();
            let forbids = crate::tiles::flags(&names).ok_or(format!("`forbids` is of walking, flying, building, not {}", names.join(", ")))?;
            msgs.extend(s.tile_pathing(index as u8, forbids));
            Ok(json!(said(msgs)))
        }
        "picture" => picture(s, c),
        "undo" | "redo" => {
            // `steps` of them (1), each said: what it took back.
            let redo = what == "redo";
            let steps = c.get("steps").and_then(Value::as_u64).unwrap_or(1).max(1);
            let mut took = Vec::new();
            for _ in 0..steps {
                let Some(of) = s.edits.next(redo) else { break };
                msgs.extend(s.undo(redo));
                took.push(of);
            }
            if took.is_empty() {
                return Err(format!("nothing to {what}"));
            }
            Ok(json!(took))
        }
        "history" => {
            // The steps undo and redo go through, the next of each first.
            let (undo, redo) = s.edits.history();
            let list = |l: Vec<String>| l.into_iter().rev().collect::<Vec<_>>();
            Ok(json!({"undo": list(undo), "redo": list(redo), "unsaved": s.state(String::new()).dirty}))
        }
        "save" => {
            msgs.extend(s.save());
            if msgs.iter().any(|m| matches!(m, ServerMsg::Missing(_))) {
                // A file none of the roots has: into the first, as the editor offers first.
                let first = s.project.roots.first().cloned().ok_or("the project has no root to save into")?;
                msgs.extend(s.save_into(first));
            }
            Ok(json!(said(msgs)))
        }
        other => Err(format!("no command {other}: info, things, place, set, move, delete, stamp, brush, brushes, group, symmetry, tile_pathing, picture, history, undo, redo, save")),
    }
}

fn info(s: &Session) -> Value {
    let t = &s.terrain;
    let o = s.drawn.as_ref().map_or([t.offset_x, t.offset_y], |d| d.offset);
    let (mut kinds, mut seen) = ([0usize; 4], 0);
    for (_, _, k, ..) in placed(s) {
        kinds[k] += 1;
        seen += 1;
    }
    let crate::protocol::ServerMsg::Map(m) = s.map_msg() else { unreachable!() };
    let ServerMsg::Groups(groups) = s.groups_msg() else { unreachable!() };
    json!({
        "name": m.name,
        "author": m.author,
        "cells": [t.width - 1, t.height - 1],
        "tileset": m.tileset,
        "bounds": {"x0": o[0], "y0": o[1], "x1": o[0] + (t.width - 1) as f32 * 128.0, "y1": o[1] + (t.height - 1) as f32 * 128.0},
        "things": {"doodads": kinds[0], "destructables": kinds[1], "units": kinds[2], "items": kinds[3], "all": seen},
        "groups": groups.iter().map(|g| json!({"name": g.name, "things": g.things.len(), "deleted": g.missing})).collect::<Vec<_>>(),
        "symmetry": symmetry_list(s),
        "changed": s.state(String::new()).dirty,
    })
}

fn list(s: &Session, c: &Value) -> Result<Value, String> {
    let bx = [num(c, "x0"), num(c, "y0"), num(c, "x1"), num(c, "y1")];
    let kind = text(c, "kind");
    let id = text(c, "id");
    let limit = c.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
    let only: Option<Vec<(u8, u32)>> = match text(c, "group") {
        Some(name) => {
            let ServerMsg::Groups(groups) = s.groups_msg() else { unreachable!() };
            Some(groups.into_iter().find(|g| g.name.eq_ignore_ascii_case(name)).ok_or(format!("no group {name}"))?.things)
        }
        None => None,
    };
    let mut out = Vec::new();
    let mut total = 0;
    for (file, index, k, p, player) in placed(s) {
        let (x, y) = (p.x, p.y);
        let tid = p.id.to_string();
        let inside = (bx[0].is_none_or(|v| x >= v)) && (bx[1].is_none_or(|v| y >= v)) && (bx[2].is_none_or(|v| x <= v)) && (bx[3].is_none_or(|v| y <= v));
        if !inside || kind.is_some_and(|w| w != KINDS[k]) || id.is_some_and(|w| w != tid) || only.as_ref().is_some_and(|o| !o.contains(&(file, index as u32))) {
            continue;
        }
        total += 1;
        if out.len() >= limit {
            continue;
        }
        let name = s.names.objects.get(crate::placed::PLACED_CODES[k], &tid).map(|n| wc3_server::names::plain(&n.shown())).unwrap_or_default();
        let mut row = json!({
            "ref": ref_of(s, file, index), "kind": KINDS[k], "id": tid, "name": name,
            "x": p.x.round(), "y": p.y.round(), "z": p.z.round(), "facing": (p.angle.to_degrees() * 10.0).round() / 10.0,
            "scale": p.scale.map(|v| (v * 100.0).round() / 100.0),
        });
        if let Some(player) = player {
            row["player"] = json!(player);
        }
        out.push(row);
    }
    Ok(json!({"count": total, "things": out}))
}

/// The brushes saved: each its name and settings (numbers as numbers).
fn brushes_list(s: &Session) -> Value {
    json!(s.brushes.iter().map(|b| json!({"name": b.name, "settings": settings(b)})).collect::<Vec<_>>())
}

/// A brush's settings as JSON: a number's value a number.
fn settings(b: &crate::brushes::Brush) -> serde_json::Map<String, Value> {
    b.fields.iter().map(|(k, v)| (k.clone(), v.parse::<f64>().ok().filter(|n| n.is_finite()).map_or_else(|| json!(v), |n| json!(n)))).collect()
}

/// The brush saved named `name` (any case), its settings with `c`'s over
/// them: a terrain brush's (a placing one is `place`'s).
fn saved(s: &Session, name: &str, c: &Value) -> Result<Value, String> {
    let b = s.brushes.iter().find(|b| b.name.eq_ignore_ascii_case(name)).ok_or(format!("no brush saved {name}"))?;
    if b.get("tool") == Some("place") {
        return Err(format!("brush {} places things: `place` with its kind ({}) and id ({})", b.name, b.get("kind").unwrap_or("?"), b.get("id").unwrap_or("?")));
    }
    let mut all = settings(b);
    if let Value::Object(given) = c {
        all.extend(given.iter().filter(|(k, _)| *k != "saved").map(|(k, v)| (k.clone(), v.clone())));
    }
    Ok(Value::Object(all))
}

/// `brushes`: op list, save (`name`, `settings`: a new one, or the one of
/// that name set), delete (`brush`); the brushes after (`brushes.bni`).
fn brushes(s: &mut Session, c: &Value, msgs: &mut Vec<ServerMsg>) -> Result<Value, String> {
    let op = text(c, "op").unwrap_or("list");
    let found = |s: &Session, v: Option<&Value>| -> Result<usize, String> {
        match v {
            Some(Value::String(name)) => s.brushes.iter().position(|b| b.name.eq_ignore_ascii_case(name)).ok_or(format!("no brush saved {name}")),
            Some(v) => v.as_u64().map(|i| i as usize).filter(|i| *i < s.brushes.len()).ok_or(format!("no brush saved {v}")),
            None => Err("`brush` (its name or place) is missing".into()),
        }
    };
    match op {
        "list" => return Ok(brushes_list(s)),
        "save" => {
            let name = text(c, "name").ok_or("`name` is missing")?;
            let given = c.get("settings").and_then(Value::as_object).ok_or("`settings` (an object: tool, size ...) is missing")?;
            if !given.contains_key("tool") {
                return Err("`settings` has no `tool`".into());
            }
            // `tool` first, the rest as given (JSON's: by name).
            let mut fields: Vec<(String, String)> = given.iter().map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect();
            fields.sort_by_key(|(k, _)| k != "tool");
            let at = s.brushes.iter().position(|b| b.name.eq_ignore_ascii_case(name));
            msgs.extend(match at {
                Some(i) => s.brush_edit(1, i as u32, name, fields),
                None => s.brush_edit(0, 0, name, fields),
            });
        }
        "delete" => {
            let i = found(s, c.get("brush"))?;
            msgs.extend(s.brush_edit(2, i as u32, "", Vec::new()));
        }
        other => return Err(format!("no op {other}: list, save, delete")),
    }
    Ok(brushes_list(s))
}

/// A drawn shape (`shape` mask): `mask`'s rows, the north first, `#`
/// (or `x`, `1`) a cell on; its cells as the editor has them (rows from
/// the south, square, 16 across at most). A string of rows: split by `/`.
fn mask_of(c: &Value) -> Result<Vec<u8>, String> {
    let rows: Vec<String> = match c.get("mask") {
        None => return Ok(Vec::new()),
        Some(Value::String(t)) => t.split('/').map(str::to_string).collect(),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string).ok_or("`mask`: rows of text")).collect::<Result<_, _>>()?,
        Some(_) => return Err("`mask`: rows of text, # a cell on".into()),
    };
    let n = rows.len().max(rows.iter().map(|r| r.chars().count()).max().unwrap_or(0));
    if n == 0 || n > crate::edit::MASK_MAX {
        return Err(format!("`mask`: 1 to {} cells across, not {n}", crate::edit::MASK_MAX));
    }
    let mut cells = vec![0u8; n * n];
    for (k, row) in rows.iter().enumerate() {
        let y = n - 1 - k;
        for (x, ch) in row.chars().enumerate() {
            cells[y * n + x] = u8::from(matches!(ch, '#' | 'x' | 'X' | '1'));
        }
    }
    Ok(cells)
}

/// The steps of a stroke led through `points` (the game's units) by a
/// brush `size` cells across: as the mouse's (`editor.js`, `lead`), one
/// each quarter of the brush along the way, and one at each point.
fn along(points: &[(f32, f32)], size: f32) -> Vec<(f32, f32)> {
    let gap = (size / 4.0).max(0.5) * 128.0;
    let mut out: Vec<(f32, f32)> = points.first().copied().into_iter().collect();
    for w in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        let d = (x1 - x0).hypot(y1 - y0);
        let n = (d / gap).ceil().clamp(1.0, 65536.0) as u32;
        out.extend((1..n).map(|k| gap * k as f32 / d).map(|t| (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)));
        out.push((x1, y1));
    }
    out
}

fn brush(s: &mut Session, c: &Value, msgs: &mut Vec<ServerMsg>) -> Result<Value, String> {
    use crate::edit::{Brush, Shape, Tool};
    let name = text(c, "tool").ok_or("`tool` is missing")?;
    let tool = match name {
        "raise" => Tool::Raise,
        "lower" => Tool::Lower,
        "plateau" => Tool::Plateau,
        "smooth" => Tool::Smooth,
        "noise" => Tool::Noise,
        "ripple" => Tool::Ripple,
        "texture" => Tool::Texture,
        "cliff_up" => Tool::CliffUp,
        "cliff_down" => Tool::CliffDown,
        "ramp" => Tool::Ramp,
        "shallow_water" => Tool::ShallowWater,
        "deep_water" => Tool::DeepWater,
        "water" => Tool::Water,
        "dry" => Tool::Dry,
        "blight" => Tool::Blight,
        "boundary_on" => Tool::BoundaryOn,
        "boundary_off" => Tool::BoundaryOff,
        other => return Err(format!("no tool {other}: raise, lower, plateau, smooth, noise, ripple, texture, cliff_up, cliff_down, ramp, shallow_water, deep_water, water, dry, blight, boundary_on, boundary_off")),
    };
    let texture = match text(c, "texture") {
        Some(t) => Some(parser_rs::bin::Rawcode::parse(t).ok_or(format!("{t} isn't a tile id"))?),
        None if tool == Tool::Texture => return Err("`texture` (a tile id of the map's tileset: info's, or the Texture tool's) is missing".into()),
        None => None,
    };
    let b = Brush {
        tool,
        size: num(c, "size").unwrap_or(4.0),
        strength: num(c, "strength").unwrap_or(0.25),
        texture,
        cliff: c.get("cliff").and_then(Value::as_i64).unwrap_or(-1) as i32,
        flags: 0,
        variation: c.get("variation").and_then(Value::as_i64).unwrap_or(-1) as i32,
        // (1 or 0 in brushes.bni.)
        pull: c.get("pull").is_none_or(|v| v.as_bool().unwrap_or(v.as_f64() != Some(0.0))),
        again: c.get("again").is_some_and(|v| v.as_bool().unwrap_or(v.as_f64() == Some(1.0))),
        shape: match text(c, "shape") {
            Some("square") => Shape::Square,
            Some("diamond") => Shape::Diamond,
            Some("mask") => Shape::Mask,
            _ => Shape::Circle,
        },
        mask: mask_of(c)?,
    };
    let points: Vec<(f32, f32)> = match c.get("points").and_then(Value::as_array) {
        Some(list) => list
            .iter()
            .map(|p| match p.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()) {
                Some(xy) if xy.len() == 2 => Ok((xy[0] as f32, xy[1] as f32)),
                _ => Err("a point is [x, y]".to_string()),
            })
            .collect::<Result<_, _>>()?,
        None => vec![(need(c, "x")?, need(c, "y")?)],
    };
    for (i, &(x, y)) in along(&points, b.size).iter().enumerate() {
        let (origin, dir) = down(s, x, y);
        s.lay(origin, dir, &b, i == 0);
    }
    msgs.extend(s.stroke_end());
    Ok(json!(said(msgs)))
}

fn group(s: &mut Session, c: &Value, msgs: &mut Vec<ServerMsg>) -> Result<Value, String> {
    let op = text(c, "op").ok_or("`op` is missing: new, add, remove, rename, delete")?;
    let ServerMsg::Groups(groups) = s.groups_msg() else { unreachable!() };
    let index = || -> Result<u32, String> {
        let name = text(c, "group").ok_or("`group` (its name) is missing")?;
        groups.iter().position(|g| g.name.eq_ignore_ascii_case(name)).map(|i| i as u32).ok_or(format!("no group {name}"))
    };
    let t = if c.get("things").is_some() { things(s, c, "things")? } else { Vec::new() };
    let got = match op {
        "new" => s.group_edit_named(0, 0, text(c, "name").unwrap_or("Group"), &t),
        "add" => s.group_edit_named(1, index()?, "", &t),
        "remove" => s.group_edit_named(2, index()?, "", &t),
        "rename" => s.group_edit_named(3, index()?, text(c, "name").ok_or("`name` (the new one) is missing")?, &[]),
        "delete" => s.group_edit_named(4, index()?, "", &[]),
        other => return Err(format!("no op {other}: new, add, remove, rename, delete")),
    };
    msgs.extend(got);
    Ok(json!(said(msgs)))
}

/// The map from above as a PNG in the temporary folder (its path): the
/// terrain as it is now (edits not saved too), what's placed as dots.
fn picture(s: &Session, c: &Value) -> Result<Value, String> {
    let t = &s.terrain;
    let side = t.width.max(t.height) as u32;
    let scale = match c.get("scale").and_then(Value::as_u64) {
        Some(k) => (k as u32).clamp(1, 16),
        None => 1024u32.div_ceil(side).clamp(1, 16),
    };
    let mut p = crate::picture::picture(&s.game, t, scale);
    crate::picture::cliffs(t, &mut p, scale);
    if c.get("things").and_then(Value::as_bool) != Some(false) {
        let o = s.drawn.as_ref().map_or([t.offset_x, t.offset_y], |d| d.offset);
        let (w, h) = (p.width as i64, p.height as i64);
        let tree = |id: &str| s.types.as_ref().and_then(|t| t.get(w3abdhqtu_rs::Kind::Destructable, id, "targType")).is_some_and(|v| v.split(',').any(|v| v.trim().eq_ignore_ascii_case("tree")));
        for (_, _, k, at, player) in placed(s) {
            let tree = k == 1 && tree(&at.id.to_string());
            let colour = match k {
                0 => [150, 150, 150],
                1 if tree => [20, 70, 25],
                1 => [140, 90, 40],
                3 => [255, 220, 0],
                _ => player.and_then(|p| crate::minimap::PLAYER_COLORS.get(p as usize).copied()).unwrap_or([255; 3]),
            };
            // A tree is a cell across, the rest less; seen at any scale.
            let r = (scale as f32 * if tree { 0.5 } else { 0.35 }).round().max(if k == 2 { 2.0 } else { 1.0 }) as i64;
            let px = ((at.x - o[0]) / 128.0 * scale as f32) as i64;
            let py = h - 1 - ((at.y - o[1]) / 128.0 * scale as f32) as i64;
            for y in (py - r).max(0)..=(py + r).min(h - 1) {
                for x in (px - r).max(0)..=(px + r).min(w - 1) {
                    if (x - px).pow(2) + (y - py).pow(2) > r * r + r {
                        continue;
                    }
                    let at = ((y * w + x) * 4) as usize;
                    p.rgba[at..at + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    let png = crate::png::encode(p.width, p.height, &p.rgba);
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let path = std::env::temp_dir().join(format!("wc3-editor-{}-{}.png", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
    let o = s.drawn.as_ref().map_or([t.offset_x, t.offset_y], |d| d.offset);
    Ok(json!({
        "path": path.display().to_string(),
        "width": p.width, "height": p.height,
        "about": format!("North up, {scale} pixels a cell: pixel (0, 0) is x {}, y {}; a pixel to the right is {} more x, one down {} less y.", o[0], o[1] + (t.height - 1) as f32 * 128.0, 128.0 / scale as f32, 128.0 / scale as f32),
        "notes": p.notes,
    }))
}

#[cfg(test)]
#[path = "commands.test.rs"]
mod tests;
