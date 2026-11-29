use super::*;

#[test]
fn a_new_map_as_world_editor_makes_it() {
    let n = NewMap::lordaeron(64, 64, false);
    let made = files(&n).unwrap();
    let names: Vec<&str> = made.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, ["war3map.w3e", "war3map.w3i", "war3map.wts", "war3map.doo", "war3mapUnits.doo"]);
    // Each reads back.
    let t = w3e_rs::parse(&made[0].1).unwrap();
    assert_eq!((t.width, t.height, t.offset_x, t.tileset), (65, 65, -4096.0, b'L'));
    let p = t.point(32, 32).unwrap();
    assert_eq!((p.height, p.water_height(), p.edge(), p.layer_height(), p.texture(t.flags_version())), (0x2000, 0x2000, false, 2, 4));
    // The boundary's points are the map's edge; the last column has no cell.
    assert!(t.point(5, 32).unwrap().edge() && !t.point(6, 32).unwrap().edge());
    assert!(t.point(58, 32).unwrap().edge() && t.point(63, 32).unwrap().edge() && !t.point(64, 32).unwrap().edge());
    assert!(t.point(32, 3).unwrap().edge() && t.point(32, 56).unwrap().edge() && !t.point(32, 55).unwrap().edge());
    // As Blizzard's 64 by 64 maps: (4)Adrenaline's area and bounds.
    let i = w3i_rs::parse(&made[1].1).unwrap();
    assert_eq!((i.version, i.playable_width, i.playable_height, i.camera_complements), (25, 52, 52, [6, 6, 4, 8]));
    assert_eq!(i.camera_bounds, [-2816.0, -3328.0, 2816.0, 2816.0, -2816.0, 2816.0, 2816.0, -3328.0]);
    assert_eq!(i.flags, 0xdc10);
    assert_eq!((i.players.len(), i.forces.len(), i.players[0].name.as_str()), (1, 1, "TRIGSTR_005"));
    let wts = wts_rs::parse(&String::from_utf8(made[2].1.clone()).unwrap());
    assert!(wts.errors.is_empty());
    doo_rs::parse_doodads(&made[3].1, doo_rs::Layout::Classic).unwrap();
    // The plain variations the most, as in Blizzard's maps.
    let mut counts = std::collections::HashMap::new();
    for p in &t.points {
        *counts.entry(p.ground_variation()).or_insert(0) += 1;
    }
    for v in [0, 4, 8, 12, 16, 17] {
        assert!(counts[&v] > 500, "{counts:?}");
    }
    // Reforged's: info 31, the placement files with skins.
    let r = files(&NewMap::lordaeron(96, 128, true)).unwrap();
    assert_eq!(w3i_rs::parse(&r[1].1).unwrap().version, 31);
    assert!(files(&NewMap::lordaeron(50, 64, false)).is_err());
}

#[test]
fn a_new_map_written_into_a_root_opens() {
    let dir = crate::testdir::TestDir::new("newmap");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    write(&dir.path().join("map"), &NewMap::lordaeron(32, 32, false)).unwrap();
    let s = crate::session::Session::open(dir.path()).unwrap();
    let crate::protocol::ServerMsg::Map(m) = s.map_msg() else { panic!() };
    assert_eq!((m.name.as_str(), m.width, m.height), ("Just another Warcraft III map", 33, 33), "the points: a cell more");
    // Made only where there's none: a file there is kept.
    std::fs::write(dir.path().join("map/war3map.wts"), "STRING 1\n{\nMine\n}\n").unwrap();
    write(&dir.path().join("map"), &NewMap::lordaeron(64, 64, false)).unwrap();
    assert!(std::fs::read_to_string(dir.path().join("map/war3map.wts")).unwrap().contains("Mine"));
}

#[test]
fn a_tilesets_ground_and_cliffs_from_the_games_tables() {
    let dir = crate::testdir::TestDir::new("newmap-tilesets");
    dir.write("game/UI/WorldEditData.txt", b"[TileSets]\nL=WESTRING_LOCALE_LORDAERON_SUMMER,TerrainArt\\Blight\\Lords_Blight\nX=Listed,TerrainArt\\Blight\\B,Xaaa,Xbbb\nE=Empty,TerrainArt\\Blight\\B\n");
    dir.write("game/UI/WorldEditStrings.txt", b"[WorldEditStrings]\nWESTRING_LOCALE_LORDAERON_SUMMER=Lordaeron Summer\n");
    dir.write("game/TerrainArt/Terrain.slk", &crate::testdir::slk(&[&["tileID", "dir", "file"], &["Ldrt", "T", "a"], &["Fdrt", "T", "b"], &["Lgrs", "T", "c"], &["Xaaa", "T", "d"]]));
    dir.write("game/TerrainArt/CliffTypes.slk", &crate::testdir::slk(&[&["cliffID", "groundTile"], &["CLdi", "Ldrt"], &["CFdi", "Fdrt"], &["CLgr", "Lgrs"]]));
    let (game, _) = wc3_server::game::Game::open(&[dir.path().join("game")]);
    let t = tilesets(&game);
    // Listed ones as listed; the rest by letter, in the table's order; none: left out.
    assert_eq!(t.iter().map(|t| t.letter).collect::<Vec<_>>(), ['L', 'X']);
    assert_eq!(t[0].ground.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["Ldrt", "Lgrs"]);
    assert_eq!(t[0].cliffs, ["CLdi", "CLgr"]);
    assert_eq!(t[0].name, "Lordaeron Summer");
    assert_eq!(t[1].ground.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["Xaaa", "Xbbb"]);
}

/// The classic game's (`WC3_GAME`, its folder): Lordaeron Summer as
/// HiveWE's New Map has it, every tileset with ground and cliffs.
#[test]
#[ignore]
fn the_games_tilesets() {
    let folder = std::env::var("WC3_GAME").expect("WC3_GAME");
    let (game, _) = wc3_server::game::Game::open(&[folder.into()]);
    let t = tilesets(&game);
    let l = t.iter().find(|t| t.letter == 'L').unwrap();
    assert_eq!(l.ground.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["Ldrt", "Ldro", "Ldrg", "Lrok", "Lgrs", "Lgrd"]);
    assert_eq!(l.cliffs, ["CLdi", "CLgr"]);
    for t in &t {
        println!("{} {}: {:?} {:?}", t.letter, t.name, t.ground, t.cliffs);
        assert!(!t.ground.is_empty() && !t.cliffs.is_empty(), "{}", t.letter);
    }
}
