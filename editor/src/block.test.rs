use super::*;
use crate::pathing::Meet;
use crate::protocol::ServerMsg;
use crate::session::Session;
use crate::testdir::{self, TestDir};

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];
/// The map's corners a side.
const N: u32 = 17;

/// A flat map 16 cells a side, its middle at 0, with a rock type to place;
/// `change` its ground.
fn session(name: &str, change: impl FnOnce(&mut Terrain)) -> (TestDir, Session) {
    let dir = TestDir::new(name);
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    t.points = vec![t.points[0]; (N * N) as usize];
    (t.width, t.height, t.offset_x, t.offset_y) = (N, N, -1024.0, -1024.0);
    t.ground.push(Rawcode(*b"Lgrs"));
    change(&mut t);
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/war3map.wpm", &wpm_rs::Pathing { version: 0, width: 64, height: 64, cells: vec![wpm_rs::NO_WATER; 64 * 64] }.to_bytes().unwrap());
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "pathTex"], &["LTlt", "Doodads\\Tree", "1", "Tree.tga"]]));
    dir.write("map/Tree.tga", &testdir::tga(4, 4, |_, _| [0, 0, 255, 255]));
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    (dir, s)
}

fn said(msgs: &[ServerMsg]) -> String {
    msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap()
}

fn save(s: &mut Session) {
    let root = s.root().join("map");
    s.save_into(root);
    assert!(!s.state(String::new()).dirty);
}

fn at(s: &Session, x: u32, y: u32) -> Point {
    *s.terrain.point(x, y).unwrap()
}

/// A corner of its own at (2, 2), 3 by 2 cells copied from (1, 1).
fn marked(t: &mut Terrain) {
    let v = t.flags_version();
    let p = t.point_mut(2, 2).unwrap();
    p.height = 0x2100;
    p.set_texture(v, 1);
    p.set_ground_variation(5);
    p.set_has_water(v, true);
    p.set_blight(v, true);
}

const AREA: Area = Area { cells: [1, 1, 4, 3], parts: part::ALL };

#[test]
fn turned_and_mirrored_the_corners_and_the_cells() {
    // 1 2 3 over 4 5 6 (the bottom row first): a quarter to the left.
    assert_eq!(quarter(&[1, 2, 3, 4, 5, 6], 3), [4, 1, 5, 2, 6, 3]);
    assert_eq!(mirror(&[1, 2, 3, 4, 5, 6], 3, (true, false)), [3, 2, 1, 6, 5, 4]);
    assert_eq!(mirror(&[1, 2, 3, 4, 5, 6], 3, (true, true)), [6, 5, 4, 3, 2, 1]);
    let (_dir, s) = session("block-turned", marked);
    let b = Block::of(&s.terrain, None, AREA).unwrap();
    assert_eq!((b.width, b.height, b.turned(1).width, b.turned(1).height), (3, 2, 2, 3));
    assert_eq!((b.turned(4), b.turned(-1)), (b.clone(), b.turned(3)));
    assert_eq!(b.mirrored((true, false)).mirrored((true, false)), b);
}

#[test]
fn a_block_put_elsewhere_is_as_it_was_one_undo() {
    let (_dir, mut s) = session("block-put", marked);
    let before = s.terrain.points.clone();
    assert_eq!(said(&s.copy(&[], Some(AREA))), "");
    // Its middle by (9.6, 8.1): its corner at (8, 7).
    let msgs = s.paste([9.6, 8.1, 100.0], DOWN, Meet::Blocked, 0.0);
    assert!(matches!(msgs.last(), Some(ServerMsg::Pasted(t)) if t.is_empty()), "{:?}", said(&msgs));
    for (x, y) in (0..4).flat_map(|x| (0..3).map(move |y| (x, y))) {
        assert_eq!(at(&s, 8 + x, 7 + y), before[((1 + y) * N + 1 + x) as usize], "{x} {y}");
    }
    let changed = s.terrain.points.iter().zip(&before).filter(|(a, b)| a != b).count();
    assert_eq!(changed, 1, "nothing but the marked corner");
    s.undo(false);
    assert!(s.terrain.points == before && !s.edits.can_undo());
    s.undo(true);
    assert_eq!(at(&s, 9, 8).height, 0x2100);
    s.undo(false);
    // A quarter to the left: 2 by 3, the corner (1, 1) of it at (1, 1) again.
    s.paste([9.0, 8.5, 100.0], DOWN, Meet::Blocked, 1.5);
    let marked: Vec<(u32, u32)> = (0..N).flat_map(|y| (0..N).map(move |x| (x, y))).filter(|&(x, y)| (x, y) != (2, 2) && at(&s, x, y).height == 0x2100).collect();
    assert_eq!(marked, [(9, 8)]);
    // (The cell's variation goes with the cell: up and right of the corner, now up and left.)
    assert_eq!((at(&s, 9, 8).ground_variation(), at(&s, 8, 8).ground_variation()), (0, 5));
    // The parts asked for alone.
    s.undo(false);
    s.copy(&[], Some(Area { parts: part::TEXTURE, ..AREA }));
    s.paste([9.6, 8.1, 100.0], DOWN, Meet::Blocked, 0.0);
    let (p, v) = (at(&s, 9, 8), s.terrain.flags_version());
    assert_eq!((p.height, p.texture(v), p.ground_variation(), p.has_water(v), p.blight(v)), (0x2000, 1, 5, false, true));
    // Over the map's edge: what's on it; none of the map copied: said.
    s.copy(&[], Some(AREA));
    s.paste([0.1, 0.1, 100.0], DOWN, Meet::Blocked, 0.0);
    assert_eq!(at(&s, 0, 0).height, 0x2100);
    assert!(said(&s.copy(&[], Some(Area { cells: [40, 1, 50, 3], ..AREA }))).contains("No cell"));
    assert!(said(&s.copy(&[], Some(Area { parts: 0, ..AREA }))).contains("Nothing of the ground"));
}

#[test]
fn a_cliffs_block_pulls_the_ground_around_and_leaves_no_ramp_in_half() {
    // A hill four layers up, a ramp on its right side.
    let (_dir, mut s) = session("block-cliffs", |t| {
        for (x, y) in (2..6).flat_map(|x| (2..8).map(move |y| (x, y))) {
            t.point_mut(x, y).unwrap().set_layer_height(4);
        }
        for (x, y) in (0..8).flat_map(|x| (0..10).map(move |y| (x, y))) {
            let p = t.point_mut(x, y).unwrap();
            p.set_layer_height(p.layer_height().max(3));
        }
        let v = t.flags_version();
        for (x, y) in (5..8).flat_map(|x| (4..7).map(move |y| (x, y))) {
            t.point_mut(x, y).unwrap().set_ramp(v, true);
        }
    });
    let ramps = |s: &Session| {
        let r = Ramps::new(&s.terrain);
        (0..N as usize - 1).flat_map(|y| (0..N as usize - 1).map(move |x| (x, y))).filter(|&(x, y)| r.broken(x, y)).count()
    };
    let was = ramps(&s);
    // The hill's right half and a corner of the ramp's: put on the flat.
    s.copy(&[], Some(Area { cells: [3, 3, 6, 6], parts: part::ALL }));
    s.paste([12.5, 12.5, 100.0], DOWN, Meet::Blocked, 0.0);
    assert_eq!(at(&s, 11, 11).layer_height(), 4);
    assert!(ramps(&s) <= was, "no new hole");
    let step = (0..N - 1).flat_map(|y| (0..N - 1).map(move |x| (x, y))).map(|(x, y)| {
        let l = [at(&s, x, y), at(&s, x + 1, y), at(&s, x, y + 1), at(&s, x + 1, y + 1)].map(|p| p.layer_height());
        l.iter().max().unwrap() - l.iter().min().unwrap()
    });
    assert!(step.max().unwrap() <= 2, "no step the game has no cliff for");
}

#[test]
fn the_things_copied_with_it_stand_on_it_and_none_of_it_without_room() {
    let (_dir, mut s) = session("block-things", |t| {
        for (x, y) in (1..5).flat_map(|x| (1..4).map(move |y| (x, y))) {
            t.point_mut(x, y).unwrap().height = 0x2200;
        }
    });
    s.place_step(true, Meet::Ignored, 0, "LTrc", 0, Default::default(), &Default::default(), [2.0, 2.0, 100.0], DOWN);
    s.stroke_end();
    let z = |s: &Session, i: usize| s.placed.doodads.as_ref().unwrap().doodads[i].placement.clone();
    assert_eq!((z(&s, 0).x, z(&s, 0).z), (-768.0, 128.0));
    s.copy(&[(0, 0)], Some(AREA));
    let depth = s.edits.depth();
    // The corner at (8, 7): a cell right and up of it, as it was.
    let msgs = s.paste([9.5, 8.0, 100.0], DOWN, Meet::Ignored, 0.0);
    assert!(matches!(msgs.last(), Some(ServerMsg::Pasted(t)) if t == &[(0, 1)]), "{:?}", said(&msgs));
    let p = z(&s, 1);
    assert_eq!((p.x, p.y, p.z), (128.0, 0.0, 128.0));
    assert_eq!(s.edits.depth(), depth + 1);
    // Turned by a quarter: a cell right of its left side, one down from its top right.
    s.paste([9.5, 8.0, 100.0], DOWN, Meet::Ignored, std::f32::consts::FRAC_PI_2);
    let (p, c) = (z(&s, 2), at(&s, 9, 8));
    assert_eq!(c.height, 0x2200, "{p:?}");
    s.undo(false);
    s.undo(false);
    assert_eq!((s.placed.doodads.as_ref().unwrap().doodads.len(), at(&s, 9, 8).height), (1, 0x2000));
    // No room for the things: nothing of it, no change.
    save(&mut s);
    let ground = s.terrain.points.clone();
    s.place_step(true, Meet::Ignored, 0, "LTlt", 0, Default::default(), &Default::default(), [2.5, 2.5, 100.0], DOWN);
    s.stroke_end();
    s.copy(&[(0, 1)], Some(AREA));
    save(&mut s);
    let depth = s.edits.depth();
    let msgs = s.paste([2.5, 2.0, 100.0], DOWN, Meet::Blocked, 0.0);
    assert!(!said(&msgs).is_empty() && !matches!(msgs.last(), Some(ServerMsg::Pasted(_))));
    assert!(s.terrain.points == ground && s.edits.depth() == depth && !s.edits.can_redo() && !s.state(String::new()).dirty);
    s.undo(false);
    // A start location of the area isn't copied, the rest is.
    s.place_step(true, Meet::Ignored, 2, "sloc", 0, Default::default(), &Default::default(), [3.0, 2.0, 100.0], DOWN);
    assert!(said(&s.copy(&[(0, 0), (1, 0)], Some(AREA))).contains("without the start location"));
    let msgs = s.paste([9.5, 8.0, 100.0], DOWN, Meet::Ignored, 0.0);
    assert!(matches!(msgs.last(), Some(ServerMsg::Pasted(t)) if t.len() == 1));
    // Things copied alone after: no ground any more.
    s.undo(false);
    s.copy(&[(0, 0)], None);
    s.paste([9.5, 8.0, 100.0], DOWN, Meet::Ignored, 0.0);
    assert_eq!(at(&s, 9, 8).height, 0x2000);
}

#[test]
fn what_was_painted_of_the_pathing_goes_with_it() {
    let (_dir, mut s) = session("block-pathing", |_| {});
    let brush = |flags| crate::edit::Brush { tool: crate::edit::Tool::PathingOn, size: 0.25, strength: 1.0, texture: None, cliff: -1, flags, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Square, mask: Vec::new() };
    s.brush([2.1, 2.1, 100.0], DOWN, &brush(wpm_rs::NO_BUILD), true);
    s.stroke_end();
    let cell = |s: &Session, x: usize, y: usize| s.placed.pathing.as_ref().unwrap().cells[y * 64 + x];
    let painted: Vec<usize> = (0..64 * 64).filter(|i| cell(&s, i % 64, i / 64) & wpm_rs::NO_BUILD != 0).collect();
    assert_eq!(painted.len(), 1);
    let (x, y) = (painted[0] % 64, painted[0] / 64);
    s.copy(&[], Some(AREA));
    s.paste([9.5, 8.0, 100.0], DOWN, Meet::Ignored, 0.0);
    assert!(cell(&s, x + 28, y + 24) & wpm_rs::NO_BUILD != 0);
    s.undo(false);
    assert!(cell(&s, x + 28, y + 24) & wpm_rs::NO_BUILD == 0 && cell(&s, x, y) & wpm_rs::NO_BUILD != 0);
}

#[test]
fn in_a_symmetrys_area_its_mirror_too_and_by_a_command() {
    let (_dir, mut s) = session("block-symmetry", marked);
    s.symmetry_edit(0, 0, "All", 0, true, [0, 0, 16, 16]);
    let run = |s: &mut Session, c: serde_json::Value| crate::commands::run(s, &c).0[0].clone();
    let done = run(&mut s, serde_json::json!({"do": "stamp", "area": [-896, -896, -512, -640], "x": -512, "y": 512}));
    assert_eq!(done, serde_json::json!({"ok": []}));
    // Copied with its corner at (3, 11) (its middle at 4.5: rounded from 4): the mark at (4, 12) or (3, 12), and over x = 8.
    let marks: Vec<(u32, u32)> = (10..N).flat_map(|y| (0..N).map(move |x| (x, y))).filter(|&(x, y)| at(&s, x, y).height == 0x2100).collect();
    assert_eq!(marks.len(), 2, "{marks:?}");
    assert_eq!((marks[0].0 + marks[1].0, marks[0].1), (16, marks[1].1));
    let err = |v: serde_json::Value| v["error"].as_str().unwrap_or_default().to_string();
    assert!(err(run(&mut s, serde_json::json!({"do": "stamp", "area": [0, 0, 128, 128], "parts": ["hills"], "x": 0, "y": 0}))).contains("no part"));
    assert!(err(run(&mut s, serde_json::json!({"do": "stamp", "parts": ["height"], "x": 0, "y": 0}))).contains("`area` is missing"));
}
