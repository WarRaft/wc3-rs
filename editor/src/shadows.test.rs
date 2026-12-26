use super::*;
use crate::session::Session;
use crate::testdir::{self, TestDir};

const GAME: &str = "[Light]\r\nDirection=0.3,0.3,-0.25\r\n[Terrain]\r\nMaxHeight=1536\r\nMinHeight=-128\r\n";

/// The sun, and how far (chunks) a shadow falls from what's the highest.
#[test]
fn the_suns_direction_and_its_reach() {
    let sun = Sun::read(GAME);
    assert!((sun.toward[0] + 0.6092).abs() < 1e-3 && (sun.toward[2] - 0.5077).abs() < 1e-3, "{:?}", sun.toward);
    assert_eq!(sun.chunks, [-4, -4]);
}

/// Toward the sun: the first met says; one behind the cell too, and then
/// it's no shadow (World Editor's).
#[test]
fn a_triangle_between_the_cell_and_the_sun() {
    let up = [0.0, 0.0, 1.0];
    let over = |z: f32| [[-10.0, -10.0, z], [10.0, -10.0, z], [0.0, 10.0, z]];
    assert_eq!(meets([0.0; 3], up, &over(5.0)), Some(5.0));
    assert_eq!(meets([0.0; 3], up, &over(-5.0)), Some(-5.0));
    assert_eq!(meets([50.0, 0.0, 0.0], up, &over(5.0)), None);
    // Along it.
    assert_eq!(meets([0.0; 3], [1.0, 0.0, 0.0], &over(5.0)), None);
    let caster = |triangles: Vec<[V3; 3]>, radius: f32| Caster { at: [0.0; 2], triangles, middle: [0.0; 3], radius };
    assert!(caster(vec![over(5.0)], 20.0).shades([0.0; 3], up));
    assert!(!caster(vec![over(5.0), over(-5.0)], 20.0).shades([0.0; 3], up));
    // The ball about it isn't passed: its triangles aren't looked at.
    assert!(!caster(vec![over(5.0)], 20.0).shades([30.0, 0.0, 0.0], up));
    assert!(!caster(vec![over(5.0)], 0.0).shades([1.0, 0.0, 0.0], up));
}

/// A wall of heights: in shadow is what's behind it along the light, as
/// far as it falls.
#[test]
fn the_terrain_shades_what_is_behind_it() {
    let sun = Sun::read(GAME);
    let (w, h) = (12, 12);
    let mut heights = vec![0.0; w * h];
    heights[2 * w + 2] = 60.0;
    let mut cells = vec![0; w * h];
    terrain_shadows(&sun, &heights, (w, h), &mut cells);
    // A cell on goes down 26.7: two are lower than the light.
    let shaded: Vec<usize> = (0..w * h).filter(|i| cells[*i] != 0).collect();
    assert_eq!(shaded, [3 * w + 3, 4 * w + 4]);
}

/// 8 by 8 cells of flat ground, a layer up at the middle: `Shadows` by the
/// map's files, a doodad with `shadow` on it.
fn session(name: &str, doodads: &[&[&str]]) -> (TestDir, Session) {
    let dir = TestDir::new(name);
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (9, 9, -512.0, -512.0);
    t.points = vec![plain; 81];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/UI/MiscData.txt", GAME.as_bytes());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(doodads));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    (dir, s)
}

const FIELDS: &[&str] = &["doodID", "file", "numVar", "shadow", "maxPitch", "maxRoll", "visRadius"];

#[test]
fn flat_ground_has_no_shadow() {
    let (_dir, mut s) = session("shadows-flat", &[FIELDS]);
    let made = s.made_shadows();
    assert_eq!((made.width, made.height), (32, 32));
    assert!(made.cells.iter().all(|c| *c == 0));
    // A point raised: a shadow away from the sun, up and to the right.
    s.terrain.points[4 * 9 + 4].height += 128 * 4;
    s.draw();
    let made = s.made_shadows();
    let shaded: Vec<(usize, usize)> = made.cells.iter().enumerate().filter(|(_, c)| **c == SHADOW).map(|(i, _)| (i % 32, i / 32)).collect();
    assert!(!shaded.is_empty() && shaded.iter().all(|(x, y)| x + y > 32), "{shaded:?}");
}

/// Its limits are radians to World Editor: 10 "degrees" limit nothing; a
/// value below 0 is a turn of its own; neither: upright.
#[test]
fn a_doodad_lies_on_the_ground_as_world_editor_leans_it() {
    let (_dir, mut s) = session("shadows-lean", &[FIELDS]);
    // Up along x, 64 a cell: half as much as it's long.
    for (i, p) in s.terrain.points.iter_mut().enumerate() {
        p.height += (i % 9) as u16 * 64 * 4;
    }
    let draw = s.draw().into_iter().find_map(|m| if let crate::protocol::ServerMsg::Terrain(d) = m { Some(d) } else { None }).unwrap();
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
    assert_eq!(lean(&draw, [0.0; 2], 1.0, 0.0, 0.0, 50.0), [1.0, 0.0, 0.0]);
    let slope = 0.5f32.atan();
    let along = lean(&draw, [0.0; 2], 0.0, 10.0, 5.0, 50.0);
    assert!(near(along, [0.0, -slope, 0.0]), "{along:?}");
    let least = lean(&draw, [0.0; 2], 0.0, 0.1, 5.0, 50.0);
    assert!(near(least, [0.0, -0.1, 0.0]), "{least:?}");
    let fixed = lean(&draw, [0.0; 2], 0.0, -1.5, 0.0, 50.0);
    assert!(near(fixed, [0.0, 1.5, 0.0]), "{fixed:?}");
}

/// The maps of a folder (`SHD_MAPS`) World Editor saved with their shadows
/// (`wc3-we save --shadows`), cell for cell (it has no camera there: no
/// billboards): `SHD_GAME=<game> cargo test --release world_editors -- --ignored`.
#[test]
#[ignore]
fn world_editors_shadows() {
    let (game, maps) = (std::env::var("SHD_GAME").unwrap(), std::env::var("SHD_MAPS").unwrap());
    let (mut same, mut bad) = (0, Vec::new());
    for map in std::fs::read_dir(maps).unwrap().flatten().map(|e| e.path()).filter(|p| wc3_server::map::is_map_name(p)) {
        let dir = TestDir::new("shadows-we");
        let quote = |p: &std::path::Path| bni_rs::string::quote(&p.to_string_lossy());
        dir.write("wc3.bni", format!("[project]\ngame={}\n[map]\nroot={}\n[build]\nkeep=war3map.shd\n", quote(game.as_ref()), quote(&map)).as_bytes());
        let Ok(mut s) = Session::open(dir.path()) else { continue };
        s.draw();
        let Some(theirs) = s.shadows.clone() else { continue };
        let ours = s.shadows_made(false);
        let count = |f: fn(u8, u8) -> bool| ours.cells.iter().zip(&theirs.cells).filter(|(o, t)| f(**o, **t)).count();
        let (more, less) = (count(|o, t| o != 0 && t == 0), count(|o, t| o == 0 && t != 0));
        println!("{}: {more} more, {less} less", map.display());
        same += usize::from(more + less == 0);
        if more + less > 0 {
            bad.push(map);
        }
    }
    println!("{same} the same");
    assert!(same > 0 && bad.is_empty(), "{bad:?}");
}
