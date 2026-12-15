use super::*;

/// The real map's `war3map.wpm` against what its files make, flag by
/// flag (`WC3_PROJECT`; skipped without it).
#[test]
fn as_the_map_has_it() {
    let Some(root) = std::env::var_os("WC3_PROJECT") else { return };
    let mut s = crate::session::Session::open(std::path::Path::new(&root)).unwrap();
    s.draw();
    let types = Types::load(&s.game);
    let made = compute(&s.game, &s.terrain, &s.tileset, &types, &s.placed);
    let file = s.placed.pathing.as_ref().unwrap();
    assert_eq!((made.width, made.height), (file.width, file.height));
    // Each cell that differs: where, ours, the file's, the terrain cell's
    // corners (layer, ramp, water over the ground).
    if let Some(out) = std::env::var_os("WPM_DIFF") {
        let t = &s.terrain;
        let v = t.flags_version();
        let w = made.width as usize;
        let mut text = String::new();
        for i in (0..made.cells.len()).filter(|&i| made.cells[i] != file.cells[i]) {
            let (x, y) = (i % w, i / w);
            let corner = |dx: u32, dy: u32| {
                let p = t.point(x as u32 / 4 + dx, y as u32 / 4 + dy).unwrap();
                let water = p.has_water(v).then(|| (f32::from(p.water_height()) - f32::from(p.height)) / 4.0 - (p.layer_height() as f32 - 2.0) * 128.0);
                format!("{}{}:{water:?}", p.layer_height(), if p.ramp(v) { "r" } else { "" })
            };
            text += &format!("{x} {y} {:02x} {:02x} {} {} {} {}\n", made.cells[i], file.cells[i], corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
        }
        std::fs::write(std::path::Path::new(&out).join("cells.txt"), text).unwrap();
    }
    for (bit, name) in wpm_rs::FLAGS {
        let both = made.cells.iter().zip(&file.cells).filter(|(m, f)| (*m & bit) == (*f & bit)).count();
        let only_made = made.cells.iter().zip(&file.cells).filter(|(m, f)| *m & bit != 0 && *f & bit == 0).count();
        let only_file = made.cells.iter().zip(&file.cells).filter(|(m, f)| *m & bit == 0 && *f & bit != 0).count();
        eprintln!("{name:>12}: {:.2}% the same; only made {only_made}, only the file's {only_file}", both as f64 * 100.0 / file.cells.len() as f64);
        // Where they differ, for a look (`WPM_DIFF`: a folder).
        if let Some(out) = std::env::var_os("WPM_DIFF") {
            let diff: Vec<u8> = made.cells.iter().zip(&file.cells).map(|(m, f)| ((m & bit != 0) as u8) << 1 | (f & bit != 0) as u8).collect();
            std::fs::write(std::path::Path::new(&out).join(format!("{bit:02x}.raw")), diff).unwrap();
        }
    }
}

#[test]
fn manual_changes_kept_over_what_the_files_make() {
    let made = Pathing { version: 0, width: 2, height: 1, cells: vec![NO_WATER, NO_WATER | NO_BUILD] };
    let painted = Pathing { version: 0, width: 2, height: 1, cells: vec![NO_WATER | NO_WALK, NO_WATER] };
    let manual = Manual::of(&made, &painted);
    // Made again, the second cell now walkable-only: the paint over it.
    let mut again = Pathing { version: 0, width: 2, height: 1, cells: vec![NO_WATER, NO_WATER | NO_BUILD | NO_FLY] };
    manual.apply(&mut again);
    assert_eq!(again.cells, [NO_WATER | NO_WALK, NO_WATER | NO_FLY]);
}

#[test]
fn a_pathing_texture_turned_onto_the_cells() {
    // 2 by 1: its left pixel red (no walking), right blue (no building).
    let rgba = vec![255, 0, 0, 255, 0, 0, 255, 255];
    let mut cells = vec![0u8; 4 * 4];
    blit(&mut cells, 4, 4, (2.0, 2.0), 0, (2, 1, &rgba));
    assert_eq!((cells[4 + 1], cells[4 + 2]), (NO_WALK, NO_BUILD));
    // Green: no flying.
    let green = vec![0, 255, 0, 255, 0, 255, 0, 255];
    let mut flyers = vec![0u8; 16];
    blit(&mut flyers, 4, 4, (2.0, 2.0), 0, (2, 1, &green));
    assert_eq!((flyers[4 + 1], flyers[4 + 2]), (NO_FLY, NO_FLY));
    let mut turned = vec![0u8; 4 * 4];
    blit(&mut turned, 4, 4, (2.0, 2.0), 90, (2, 1, &rgba));
    assert_eq!((turned[4 + 1], turned[2 * 4 + 1]), (NO_WALK, NO_BUILD));
}

#[test]
fn the_destructables_pathing_a_blockers_and_a_bridges_deck() {
    let dir = crate::testdir::TestDir::new("pathing-destructables");
    dir.write("Units/DestructableData.slk", &crate::testdir::slk(&[
        &["DestructableID", "pathTex", "pathTexDeath", "walkable"],
        &["YTpb", "PathTextures\\Block.tga", "_", "0"],
        &["YT00", "PathTextures\\Bridge.tga", "PathTextures\\Gone.tga", "1"],
    ]));
    // A blocker: 2 by 2, no walking and no flying; a bridge: 2 by 3,
    // its rails (top and bottom rows) no walking, its deck no building.
    dir.write("PathTextures/Block.tga", &crate::testdir::tga(2, 2, |_, _| [255, 255, 0, 255]));
    dir.write("PathTextures/Bridge.tga", &crate::testdir::tga(2, 3, |_, y| if y == 1 { [0, 0, 255, 255] } else { [255, 0, 255, 255] }));
    dir.write("PathTextures/Gone.tga", &crate::testdir::tga(2, 3, |_, _| [255, 0, 255, 255]));
    let game = wc3_server::game::Lookup { game: vec![], roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    let types = Types::load(&game);
    // A terrain of 4 by 2 cells: 16 by 8 pathing cells, from (0, 0).
    let mut t = w3e_rs::parse(&crate::testdir::terrain()).unwrap();
    t.width = 5;
    t.height = 3;
    t.points = vec![t.points[0]; 15];
    (t.offset_x, t.offset_y) = (0.0, 0.0);
    let thing = |id: &[u8; 4], x: f32, flags: u8, life: u8| doo_rs::Doodad {
        placement: doo_rs::Placement::new(parser_rs::bin::Rawcode(*id), x, 128.0),
        flags,
        life,
        item_table: -1,
        item_sets: Vec::new(),
        number: 0,
        reforged: Default::default(),
    };
    let mut doodads = crate::edit::new_doodads(Default::default());
    // At cells (4, 4) and (12, 4); a non-solid blocker at (8, 4): nothing.
    doodads.doodads = vec![thing(b"YTpb", 128.0, 2, 100), thing(b"YT00", 384.0, 2, 100), thing(b"YTpb", 256.0, 0, 100)];
    let files = Files { doodads: Some(doodads), ..Default::default() };
    let cells = destructables(&game, &t, &types, &files);
    let at = |x: usize, y: usize| cells[y * 16 + x];
    assert_eq!(at(4, 4), NO_WALK | NO_FLY);
    assert_eq!(at(8, 4), 0);
    // The bridge turned a quarter (angle 0: as World Editor places it,
    // + 90): its rails and its deck.
    let bridge: Vec<u8> = (2..6).flat_map(|y| (10..14).map(move |x| (x, y))).map(|(x, y)| at(x, y)).filter(|c| *c != 0).collect();
    assert!(bridge.contains(&(NO_WALK | NO_BUILD)) && bridge.contains(&(NO_BUILD | DECK)), "{bridge:?}");
    // Dead: its death's texture, no deck.
    let mut dead = files.clone();
    dead.doodads.as_mut().unwrap().doodads[1].life = 0;
    let cells = destructables(&game, &t, &types, &dead);
    assert!(cells.iter().all(|c| c & DECK == 0));
}

/// A terrain of `w` by `h` points, two layers up everywhere, of `Ldrt`.
fn ground(w: u32, h: u32) -> Terrain {
    let mut t = w3e_rs::parse(&crate::testdir::terrain()).unwrap();
    (t.width, t.height) = (w, h);
    t.points = vec![t.points[0]; (w * h) as usize];
    (t.offset_x, t.offset_y) = (0.0, 0.0);
    t
}

#[test]
fn water_cliffs_and_the_edge_as_world_editor_makes_them() {
    let game = wc3_server::game::Lookup::default().open().0;
    let types = Types::load(&game);
    let tileset = Tileset { deep: 52.0, ..Default::default() };
    let mut t = ground(5, 4);
    let v = t.flags_version();
    let at = |x: u32, y: u32| (y * 5 + x) as usize;
    // Water 52 deep over point (1, 1) and 51 over (2, 1); none elsewhere.
    for (x, deep) in [(1, 52), (2, 51)] {
        let p = &mut t.points[at(x, 1)];
        p.set_has_water(v, true);
        p.set_water_height(0x2000 + deep * 4);
    }
    // A cliff right of (3, 2); a boundary cell at (0, 2).
    t.points[at(4, 2)].set_layer_height(3);
    t.points[at(0, 2)].set_boundary(v, true);
    t.points[at(2, 3)].set_blight(v, true);
    let made = compute(&game, &t, &tileset, &types, &Files::default());
    assert_eq!((made.width, made.height), (16, 12));
    let cell = |x: usize, y: usize| made.cells[y * 16 + x];
    assert_eq!(cell(4, 4), NO_WALK | NO_BUILD, "deep: 52 and more");
    assert_eq!(cell(8, 4), NO_BUILD | NO_WATER, "shallow, not over every corner");
    assert_eq!(cell(13, 8), NO_WALK | NO_BUILD | NO_WATER | 0x80, "a cliff");
    assert_eq!(cell(1, 8), NO_WALK | NO_FLY | NO_BUILD | NO_WATER | 0x80, "a boundary");
    assert_eq!(cell(8, 11), NO_WATER | BLIGHT);
    assert_eq!(cell(12, 1), NO_WATER);
}

#[test]
fn what_doodads_and_bridges_lay() {
    let dir = crate::testdir::TestDir::new("pathing-things");
    dir.write("Doodads/Doodads.slk", &crate::testdir::slk(&[&["doodID", "pathTex"], &["ARrk", "PathTextures\\Rock.tga"]]));
    dir.write("Units/DestructableData.slk", &crate::testdir::slk(&[&["DestructableID", "pathTex", "walkable"], &["YT00", "PathTextures\\Bridge.tga", "1"]]));
    dir.write("PathTextures/Rock.tga", &crate::testdir::tga(2, 2, |_, _| [255, 0, 255, 255]));
    dir.write("PathTextures/Bridge.tga", &crate::testdir::tga(2, 2, |_, _| [0, 0, 255, 255]));
    let game = wc3_server::game::Lookup { game: vec![], roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    let types = Types::load(&game);
    let mut t = ground(5, 4);
    let v = t.flags_version();
    for p in &mut t.points {
        p.set_has_water(v, true);
        p.set_water_height(0x2000 + 100 * 4);
    }
    let thing = |id: &[u8; 4], x: f32, y: f32| doo_rs::Doodad {
        placement: doo_rs::Placement::new(parser_rs::bin::Rawcode(*id), x, y),
        flags: 2,
        life: 100,
        item_table: -1,
        item_sets: Vec::new(),
        number: 0,
        reforged: Default::default(),
    };
    let mut doodads = crate::edit::new_doodads(Default::default());
    doodads.doodads = vec![thing(b"ARrk", 128.0, 128.0), doo_rs::Doodad { flags: 4, ..thing(b"YT00", 384.0, 128.0) }];
    let made = compute(&game, &t, &Tileset { deep: 52.0, ..Default::default() }, &types, &Files { doodads: Some(doodads), ..Default::default() });
    let cell = |x: usize, y: usize| made.cells[y * 16 + x];
    let deep = NO_WALK | NO_BUILD;
    assert_eq!(cell(8, 4), deep);
    assert_eq!(cell(4, 4), deep | NO_WATER | 0x80, "the rock's added");
    assert_eq!(cell(12, 4), 0, "under the bridge: the water's not asked");
}

#[test]
fn an_odd_texture_goes_half_a_cell_down() {
    let rgba = vec![255; 3 * 4];
    let mut cells = vec![0u8; 8 * 4];
    blit(&mut cells, 8, 4, (4.0, 2.0), 0, (3, 1, &rgba));
    let at: Vec<usize> = (0..cells.len()).filter(|&i| cells[i] != 0).collect();
    assert_eq!(at, [8 + 2, 8 + 3, 8 + 4]);
}
