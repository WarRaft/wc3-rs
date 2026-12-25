use super::*;
use crate::testdir::{self, TestDir};
use mdx_rs::{Chunk, Extent, Fixed, Geoset, Model};
use w3e_rs::Point;

/// A model of one triangle.
fn triangle() -> Vec<u8> {
    let g = Geoset {
        vertices: vec![[0.0, 0.0, 0.0], [128.0, 0.0, 0.0], [0.0, 128.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        face_types: vec![4],
        face_groups: vec![3],
        faces: vec![0, 1, 2],
        vertex_groups: vec![0; 3],
        matrix_groups: vec![1],
        matrix_indices: vec![0],
        extent: Extent::default(),
        uv_sets: vec![vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]],
        ..Default::default()
    };
    let _ = Fixed::new("", 0);
    Model { chunks: vec![Chunk::Version(800), Chunk::Geosets(vec![g])] }.to_bytes().unwrap()
}

/// `w` by `h` points, flat at layer 2, then `point` on each.
fn terrain(w: u32, h: u32, point: impl Fn(u32, u32, &mut Point)) -> Terrain {
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    t.width = w;
    t.height = h;
    t.points = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let mut p = Point { height: 0x2000, water: 0x2000, flags: 0, variation: 0, layer: 2 };
            point(x, y, &mut p);
            p
        })
        .collect();
    t
}

fn setup(dir: &TestDir) -> (Game, Tileset) {
    dir.write("TerrainArt/CliffTypes.slk", &testdir::slk(&[&["cliffID", "cliffModelDir", "rampModelDir", "groundTile"], &["CLdi", "Cliffs", "CliffTrans", "Ldrt"]]));
    let game = wc3_server::game::Lookup { game: vec![], roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    let tileset = Tileset::load(&game, 'L');
    (game, tileset)
}

#[test]
fn a_cliff_by_its_corners_layers_and_the_variation_the_game_has() {
    let dir = TestDir::new("cliffs");
    dir.write("Doodads/Terrain/Cliffs/CliffsABBA0.mdx", &triangle());
    dir.write("Doodads/Terrain/Cliffs/CliffsABBA1.mdx", &triangle());
    let (game, tileset) = setup(&dir);
    // The right column a layer up; the cliff's corner asks for variation 3.
    let t = terrain(3, 2, |x, _, p| {
        if x == 2 {
            p.set_layer_height(3);
        }
        if x == 1 {
            p.set_cliff_variation(3);
        }
    });
    let c = Cliffs::of(&game, &t, &tileset);
    assert!(c.notes.is_empty(), "{:?}", c.notes);
    assert_eq!(c.models.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["Doodads\\Terrain\\Cliffs\\CliffsABBA1.mdx"]);
    assert_eq!(c.placed, [Placed { model: 0, x: 1, y: 0, cell: (1, 0), base: 0.0, texture: 0 }]);
    assert_eq!(c.tile_flags, [0, tile::CLIFF]);
    let meshes = meshes(&c);
    assert_eq!(meshes[0].instances, [1.0, 0.0, 0.0, 0.0]);
    assert_eq!((meshes[0].positions.len(), meshes[0].indices.len(), meshes[0].error.as_str()), (9, 3, ""));
}

#[test]
fn a_cliff_the_game_hasnt_is_said_once() {
    let dir = TestDir::new("cliffs-missing");
    let (game, tileset) = setup(&dir);
    let t = terrain(3, 3, |x, _, p| {
        if x == 2 {
            p.set_layer_height(3);
        }
    });
    let c = Cliffs::of(&game, &t, &tileset);
    assert!(c.placed.is_empty());
    assert_eq!(c.notes, ["No cliff model Doodads\\Terrain\\Cliffs\\CliffsABBA0.mdx in the game's files or the roots."]);
}

#[test]
fn a_ramp_is_ground_between_its_sides_models() {
    let dir = TestDir::new("cliffs-ramp");
    for name in ["BHLA", "HBAL"] {
        dir.write(&format!("Doodads/Terrain/CliffTrans/CliffTrans{name}0.mdx"), &triangle());
    }
    let (game, tileset) = setup(&dir);
    let v = w3e_rs::Version::of(11);
    // The top row a layer up; a ramp three corners wide down from it.
    let t = terrain(5, 4, |x, y, p| {
        if y == 3 {
            p.set_layer_height(3);
        }
        p.set_ramp(v, (1..4).contains(&x) && y > 0);
    });
    let c = Cliffs::of(&game, &t, &tileset);
    assert!(c.notes.is_empty(), "{:?}", c.notes);
    assert_eq!(c.models.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["Doodads\\Terrain\\CliffTrans\\CliffTransBHLA0.mdx", "Doodads\\Terrain\\CliffTrans\\CliffTransHBAL0.mdx"]);
    // Each over two tiles, the lower one's its place.
    assert_eq!(c.placed, [Placed { model: 0, x: 0, y: 1, cell: (0, 2), base: 0.0, texture: 0 }, Placed { model: 1, x: 3, y: 1, cell: (3, 2), base: 0.0, texture: 0 }]);
    let ground: Vec<bool> = c.tile_flags.iter().map(|&f| tile::has_ground(f)).collect();
    assert_eq!(ground, [[true; 4], [false, true, true, false], [false, true, true, false]].concat());
}

#[test]
fn the_ramp_brush_on_a_cliffs_edge_makes_world_editors_ramp() {
    // A circle a layer down, the ramp brush between two rows just inside
    // its east edge (straight there): two pieces, the game's.
    let dir = TestDir::new("cliffs-ramp-brush");
    for name in ["LHBA", "ABHL"] {
        dir.write(&format!("Doodads/Terrain/CliffTrans/CliffTrans{name}0.mdx"), &triangle());
    }
    let (game, tileset) = setup(&dir);
    let mut t = terrain(100, 100, |_, _, _| {});
    let mut e = crate::edit::Edits::default();
    let b = |tool, size| crate::edit::Brush { tool, size, strength: 1.0, texture: None, cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    e.apply(&mut t, 60.0, 60.0, &b(crate::edit::Tool::CliffDown, 21.0), true).unwrap();
    e.end();
    e.apply(&mut t, 70.0, 60.5, &b(crate::edit::Tool::Ramp, 3.0), true).unwrap();
    let v = t.flags_version();
    let ramps: Vec<(u32, u32)> = (55..66).flat_map(|y| (65..76).map(move |x| (x, y))).filter(|&(x, y)| t.point(x, y).unwrap().ramp(v)).collect();
    assert_eq!(ramps, [(69, 60), (70, 60), (71, 60), (69, 61), (70, 61), (71, 61)]);
    let c = Cliffs::of(&game, &t, &tileset);
    let pieces: Vec<_> = c.placed.iter().filter(|p| c.models[p.model].0.contains("CliffTrans")).map(|p| (p.x, p.y)).collect();
    assert_eq!(pieces, [(69, 59), (69, 61)]);
}

#[test]
fn the_ramp_brush_all_round_crooked_cliffs_leaves_no_cell_the_game_has_no_model_for() {
    let mut t = terrain(100, 100, |_, _, _| {});
    let mut e = crate::edit::Edits::default();
    let b = |tool, size| crate::edit::Brush { tool, size, strength: 1.0, texture: None, cliff: 0, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    for (x, y, size) in [(40.0, 40.0, 14.0), (52.0, 44.0, 10.0), (46.0, 54.0, 7.0), (75.0, 45.0, 12.0)] {
        e.apply(&mut t, x, y, &b(crate::edit::Tool::CliffDown, size), true).unwrap();
        e.end();
    }
    for (x, y, r) in [(40.0f32, 40.0f32, 8.0f32), (40.0, 40.0, 6.0), (52.0, 44.0, 5.0), (52.0, 44.0, 6.0), (46.0, 54.0, 4.0), (75.0, 45.0, 6.0), (75.0, 45.0, 5.0)] {
        for step in 0..24 {
            let a = step as f32 * std::f32::consts::TAU / 24.0;
            e.apply(&mut t, x + r * a.cos(), y + r * a.sin(), &b(crate::edit::Tool::Ramp, 4.0), step == 0).unwrap();
        }
        e.end();
    }
    let ramps = Ramps::new(&t);
    let cells: Vec<Cell> = (0..99).flat_map(|y| (0..99).map(move |x| (x, y))).map(|(x, y)| { assert!(!ramps.broken(x, y), "{x} {y}"); ramps.cell(x, y) }).collect();
    let n = |is: fn(&Cell) -> bool| cells.iter().filter(|c| is(c)).count();
    let sides = n(|c| matches!(c, Cell::Model { .. }));
    assert!(sides > 0 && sides == n(|c| *c == Cell::Under));

    // Along a straight cliff: one ramp, whole.
    let mut t = terrain(100, 100, |x, _, p| p.set_layer_height(if x < 50 { 3 } else { 2 }));
    for step in 0..20 {
        e.apply(&mut t, 51.0, 40.0 + step as f32, &b(crate::edit::Tool::Ramp, 4.0), step == 0).unwrap();
    }
    let ramps = Ramps::new(&t);
    let of = |is: fn(&Cell) -> bool| (0..99).flat_map(|y| (0..99).map(move |x| (x, y))).filter(|&(x, y)| is(&ramps.cell(x, y))).count();
    let v = t.flags_version();
    let long = (0..100).filter(|&y| t.point(51, y).unwrap().ramp(v)).count();
    assert!(long >= 20, "{long}");
    assert_eq!((of(|c| matches!(c, Cell::Model { .. })), of(|c| *c == Cell::Ground)), (2, 2 * (long - 1)));
}

#[test]
fn a_cliffs_variations_pictures_the_highest_below_where_the_game_has_none() {
    let dir = TestDir::new("cliffs-pictures");
    dir.write("Doodads/Terrain/Cliffs/CliffsBBAA0.mdx", &triangle());
    dir.write("Doodads/Terrain/Cliffs/CliffsABAA2.mdx", &triangle());
    let (game, _) = setup(&dir);
    let red = crate::textures::Layers { size: 1, count: 1, rgba: vec![255, 0, 0, 255] };
    let all = pictures(&mut |p| game.read(p).map(|(b, _)| b), "Cliffs", &red, 0, 8);
    assert_eq!(all.len(), 8);
    assert!(all.iter().all(|i| i.width == 8 && i.rgba.len() == 8 * 8 * 4));
    // Some of it covered, and red; a corner of the square not.
    assert!(all[0].rgba.chunks_exact(4).any(|p| p[3] == 255 && p[0] > 100 && p[1] == 0));
    assert!(all[0].rgba.chunks_exact(4).any(|p| p[3] == 0));
    // No models: empty ones.
    assert!(pictures(&mut |_| None, "Cliffs", &red, 0, 8).iter().all(|i| i.width == 0));
}

#[test]
fn a_brushs_pieces_worked_out_alone_are_what_the_whole_is() {
    use crate::edit::{Brush, Edits, Shape, Tool};
    let tileset = Tileset::default();
    let grounds = terrain::Grounds { ids: vec!["Ldrt".into(), "Lgrs".into(), "blight".into()], blight: 2, cliff_ground: vec![1] };
    let whole = |t: &Terrain| {
        let c = Cliffs::with(&mut |_| Some(Vec::new()), t, &tileset);
        (terrain::Draw::new(t, &grounds, c.tile_flags.clone(), &|i| i == 1, 0.5), c)
    };
    // Where each model stands, whatever the order.
    let stands = |c: &Cliffs| {
        let mut all: Vec<String> = c.placed.iter().map(|p| format!("{} {:?}", c.models[p.model].0, Placed { model: 0, ..p.clone() })).collect();
        all.sort();
        all
    };
    let mut t = terrain(90, 70, |x, y, p| p.set_cliff_texture(if (x + y) % 5 == 0 { 0 } else { 15 }));
    let (mut draw, mut cliffs) = whole(&t);
    let mut shown = t.points.clone();
    let mut e = Edits::default();
    let mut seed = 7u32;
    let mut roll = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % n
    };
    let tools = [Tool::Raise, Tool::CliffUp, Tool::CliffDown, Tool::Ramp, Tool::Ramp, Tool::Ramp, Tool::Texture, Tool::ShallowWater, Tool::Blight, Tool::BoundaryOn];
    let mut pieces = 0;
    for step in 0..400 {
        let tool = tools[roll(tools.len() as u32) as usize];
        let b = Brush { tool, size: 1.0 + roll(8) as f32, strength: 0.5, texture: (tool == Tool::Texture).then_some(t.ground[0]), cliff: 0, flags: 0, variation: -1, pull: true, again: false, shape: Shape::Circle, mask: Vec::new() };
        // Now and then two apart at once, as symmetry's (the map's edges too).
        for _ in 0..1 + step % 2 {
            let _ = e.apply(&mut t, roll(90) as f32, roll(70) as f32, &b, true);
            e.end();
        }
        let Some(rects) = terrain::changed(&shown, &t) else {
            (draw, cliffs) = whole(&t);
            shown.clone_from(&t.points);
            continue;
        };
        for r in rects {
            let wide = r.wider(terrain::REACH, &t);
            let (d, c) = whole(&terrain::crop(&t, wide));
            draw.put(r.x0, r.y0, &d.cut(terrain::Rect { x0: r.x0 - wide.x0, y0: r.y0 - wide.y0, x1: r.x1 - wide.x0, y1: r.y1 - wide.y0 }));
            cliffs.patch(c, (wide.x0, wide.y0), r);
            pieces += 1;
        }
        shown.clone_from(&t.points);
        let (d, c) = whole(&t);
        assert!(draw == d, "step {step}, {tool:?}");
        assert_eq!(stands(&cliffs), stands(&c), "step {step}, {tool:?}");
    }
    assert!(pieces > 300 && cliffs.models.iter().any(|m| m.0.contains("CliffTrans")), "{pieces}");
}
