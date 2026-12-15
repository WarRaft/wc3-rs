use super::*;
use crate::testdir::{self, TestDir};

#[test]
fn the_games_tables_and_profile_then_the_maps_object_data() {
    let dir = TestDir::new("types");
    dir.write("Units/UnitUI.slk", &testdir::slk(&[&["unitUIID", "file", "modelScale"], &["hfoo", "units\\human\\Footman\\Footman", "1"]]));
    dir.write("Units/ItemFunc.txt", b"[ratc]\nfile=Objects\\InventoryItems\\TreasureChest\\treasurechest.mdl\n");
    dir.write("Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTlt", "Doodads\\Tree", "_"]]));
    // The map's: a custom footman, its model changed. Without the
    // metadata at hand, `umdl` names no key: the change is left out.
    let game = wc3_server::game::Lookup { game: vec![], roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    let t = Types::load(&game);
    assert_eq!(t.get(Kind::Unit, "hfoo", "FILE"), Some("units\\human\\Footman\\Footman"));
    assert_eq!(t.number(Kind::Unit, "hfoo", "modelscale"), Some(1.0));
    assert_eq!(t.get(Kind::Item, "ratc", "file"), Some("Objects\\InventoryItems\\TreasureChest\\treasurechest.mdl"));
    // `_` is no value.
    assert_eq!(t.get(Kind::Doodad, "LTlt", "numVar"), None);
    assert!(t.has(Kind::Doodad, "LTlt") && !t.has(Kind::Destructable, "LTlt"));
}

/// With the game: a map's custom unit takes its standard one's model,
/// or its own (`WC3_GAME`, a game folder; skipped without it).
#[test]
fn custom_objects_with_the_games_metadata() {
    let Some(folder) = std::env::var_os("WC3_GAME") else { return };
    let dir = TestDir::new("types-game");
    use parser_rs::bin::Rawcode;
    use w3abdhqtu_rs::{Mod, Object, Set};
    let object = |id: &[u8; 4], mods: Vec<Mod>| Object { base: Rawcode(*b"hfoo"), id: Rawcode(*id), sets: vec![Set { flags: 0, mods }] };
    let model = Mod { field: Rawcode(*b"umdl"), level: 0, column: 0, value: Value::Str("Units\\Mine.mdl".into()), end: Rawcode::NONE };
    let mut data = w3abdhqtu_rs::ObjectData::new(Kind::Unit);
    data.customs.push(object(b"h000", vec![model]));
    data.customs.push(object(b"h001", vec![]));
    dir.write("war3map.w3u", &data.to_bytes().unwrap());
    let lookup = wc3_server::game::Lookup { game: vec![folder.into()], roots: vec![dir.path().to_path_buf()], ..Default::default() };
    let t = Types::load(&lookup.open().0);
    assert_eq!(t.get(Kind::Unit, "h000", "file"), Some("Units\\Mine.mdl"));
    assert_eq!(t.get(Kind::Unit, "h001", "file"), t.get(Kind::Unit, "hfoo", "file"));
    assert!(t.get(Kind::Unit, "hfoo", "file").unwrap().to_lowercase().contains("footman"));
}

#[test]
fn a_skins_art_over_the_table_its_hd_when_asked() {
    let dir = TestDir::new("types-skins");
    dir.write("Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "numVar"], &["YOgr", "4"]]));
    dir.write("Doodads/DoodadSkins.txt", b"[YOgr]\nfile=Doodads\\Grave\nfile:hd=Doodads\\GraveHD\nvertR=255,128,64\n");
    let lookup = wc3_server::game::Lookup { roots: vec![dir.path().to_path_buf()], ..Default::default() };
    let mut t = Types::load(&lookup.open().0);
    assert_eq!((t.get(Kind::Doodad, "YOgr", "file"), t.number(Kind::Doodad, "YOgr", "numVar")), (Some("Doodads\\Grave"), Some(4.0)));
    assert_eq!(t.item(Kind::Doodad, "YOgr", "vertR", 1), Some(128.0));
    t.hd = true;
    assert_eq!(t.get(Kind::Doodad, "YOgr", "file"), Some("Doodads\\GraveHD"));
}

/// A map's doodad coloured by variation: each variation its own, not the
/// first's for all, nor only where the table's column stood.
#[test]
fn a_doodads_colours_by_variation() {
    use parser_rs::bin::Rawcode;
    use w3abdhqtu_rs::{Mod, Object, Set};
    let dir = TestDir::new("types-variations");
    dir.write("Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "numVar", "vertR01", "vertR02"], &["LTrc", "3", "255", "255"]]));
    dir.write("Doodads/DoodadMetaData.slk", &testdir::slk(&[&["ID", "field", "repeat", "displayName", "type"], &["dvr1", "vertR", "10", "X", "int"]]));
    let colour = |field: &[u8; 4], level, v| Mod { field: Rawcode(*field), level, column: 0, value: Value::Int(v), end: Rawcode::NONE };
    let object = |id: &[u8; 4], mods| Object { base: Rawcode(*b"LTrc"), id: Rawcode(*id), sets: vec![Set { flags: 0, mods }] };
    let mut data = w3abdhqtu_rs::ObjectData::new(Kind::Doodad);
    data.customs.push(object(b"D000", vec![colour(b"dvr1", 1, 150), colour(b"dvr1", 3, 50)]));
    data.customs.push(object(b"D001", vec![colour(b"dvr2", 0, 70), colour(b"dvr0", 0, 80)]));
    let lookup = wc3_server::game::Lookup { roots: vec![dir.path().to_path_buf()], ..Default::default() };
    let mut t = Types::load(&lookup.open().0);
    t.apply(&HashMap::from([(Kind::Doodad, data)]));
    let of = |id: &str, n: &str| t.number(Kind::Doodad, id, &format!("vertR{n}"));
    assert_eq!([of("D000", "01"), of("D000", "02"), of("D000", "03")], [Some(150.0), Some(255.0), Some(50.0)]);
    assert_eq!([of("D001", "01"), of("D001", "02"), of("D001", "10")], [Some(255.0), Some(70.0), Some(80.0)]);
}
