use super::*;
use crate::pathing::Meet;
use crate::protocol::ServerMsg;
use crate::session::{Random, Session};
use crate::testdir::{self, TestDir};

/// 2 by 1 cells, the left corners a layer up, the walls not walked on.
fn cave() -> Vec<u8> {
    testdir::tga(8, 4, |x, _| if x < 4 { [255, 0, 255, 125] } else { [0, 0, 255, 0] })
}

fn session(name: &str) -> (TestDir, Session) {
    let dir = TestDir::new(name);
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (9, 9, -512.0, -512.0);
    t.points = vec![plain; 81];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "category", "numVar", "fixedRot", "pathTex"], &["LCc0", "Doodads\\Cave", "C", "1", "270", "Cave.tga"]]));
    dir.write("map/Cave.tga", &cave());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    (dir, s)
}

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];

fn put(s: &mut Session, x: f32, y: f32) -> String {
    let msgs = s.place_step(true, Meet::Blocked, 0, "LCc0", 0, Random::default(), &Default::default(), [x, y, 10.0], DOWN);
    s.stroke_end();
    msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap()
}

fn cells(s: &Session) -> Vec<(u32, u32)> {
    s.placed.doodads.as_ref().map(|d| d.specials.iter().map(|s| (s.x, s.y)).collect()).unwrap_or_default()
}

fn layers(s: &Session, y: usize) -> Vec<u8> {
    s.terrain.points[y * 9..y * 9 + 9].iter().map(|p| p.layer_height()).collect()
}

#[test]
fn a_cave_is_put_in_the_special_list_and_shapes_the_ground() {
    let (_dir, mut s) = session("specials");
    // The middle at (4, 3.5): cells 3 and 4 of row 3.
    assert_eq!(put(&mut s, 4.0, 3.4), "");
    assert_eq!(cells(&s), [(3, 3)]);
    assert!(s.placed.doodads.as_ref().unwrap().doodads.is_empty());
    // Its corners: 1 (the pixel at the left edge), 1 (3), 0 (7).
    assert_eq!((layers(&s, 3), layers(&s, 4)), (vec![2, 2, 2, 3, 3, 2, 2, 2, 2], vec![2, 2, 2, 3, 3, 2, 2, 2, 2]));
    // Nothing else is drawn under it.
    let draw = s.draw().into_iter().find_map(|m| if let ServerMsg::Terrain(d) = m { Some(d) } else { None }).unwrap();
    let under: Vec<usize> = draw.tile_flags.iter().enumerate().filter(|(_, f)| **f & crate::terrain::tile::SPECIAL != 0).map(|(i, _)| i).collect();
    assert_eq!(under, [3 * 8 + 3, 3 * 8 + 4]);
    assert!(!crate::terrain::tile::has_ground(crate::terrain::tile::SPECIAL));
    // Its pathing: its own texture's.
    let p = s.made_pathing();
    let cell = |x: usize| p.cells[(3 * 4) * 32 + x];
    assert_eq!(cell(12) & wpm_rs::NO_WALK, wpm_rs::NO_WALK);
    assert_eq!(cell(16) & (wpm_rs::NO_WALK | wpm_rs::NO_BUILD), wpm_rs::NO_BUILD);
    // One undo takes both back, one redo both again.
    s.undo(false);
    assert_eq!((cells(&s), layers(&s, 3)), (vec![], vec![2; 9]));
    s.undo(true);
    assert_eq!((cells(&s), layers(&s, 3)[3]), (vec![(3, 3)], 3));
    // Another over it: in its place.
    put(&mut s, 5.0, 3.4);
    assert_eq!(cells(&s), [(4, 3)]);
    // Off the map: said.
    assert!(put(&mut s, 0.2, 3.4).contains("doesn't fit"));
    assert_eq!(cells(&s), [(4, 3)]);
}

#[test]
fn a_cave_goes_with_the_ground_it_stands_on() {
    let (_dir, mut s) = session("specials-gone");
    put(&mut s, 4.0, 3.4);
    let brush = |tool| crate::edit::Brush { tool, size: 1.0, strength: 0.5, texture: None, cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: Default::default(), mask: Vec::new() };
    // The ground raised: still there.
    s.brush([4.0, 3.0, 10.0], DOWN, &brush(crate::edit::Tool::Raise), true);
    s.stroke_end();
    assert_eq!(cells(&s), [(3, 3)]);
    // A corner's layer changed: gone, back with the undo.
    s.brush([5.0, 3.0, 10.0], DOWN, &brush(crate::edit::Tool::CliffUp), true);
    s.stroke_end();
    assert_eq!(cells(&s), []);
    s.undo(false);
    assert_eq!(cells(&s), [(3, 3)]);
}

/// Blizzard's maps, to see that a shape is read right: each of their
/// special doodads stands on ground of its shape. `WC3=<the game>`.
#[test]
#[ignore = "needs the game: WC3=<its folder>"]
fn blizzards_caves_stand_on_their_shapes() {
    let root = std::env::var("WC3").expect("WC3");
    let (game, _) = Game::open(&[std::path::PathBuf::from(&root)]);
    let types = Types::load(&game);
    let mut shapes = Shapes::default();
    let (mut right, mut wrong) = (0, Vec::new());
    let mut dirs = vec![std::path::PathBuf::from(&root).join("Maps")];
    while let Some(dir) = dirs.pop() {
        for p in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            let Ok(map) = storm_rs::MpqArchive::open(&p) else { continue };
            let (Ok(doo), Ok(w3e)) = (map.read_file("war3map.doo"), map.read_file("war3map.w3e")) else { continue };
            let (Ok(doo), Ok(t)) = (doo_rs::parse_doodads_any(&doo), w3e_rs::parse(&w3e)) else { continue };
            for s in &doo.specials {
                if shapes.of(&game, &types, &s.id.to_string()).is_some_and(|f| f.matches(&t, s.x, s.y)) { right += 1 } else { wrong.push(format!("{} {} {},{}", p.display(), s.id, s.x, s.y)) }
            }
        }
    }
    println!("{right} right, wrong: {wrong:#?}");
    assert!(right > 0 && wrong.is_empty());
}
