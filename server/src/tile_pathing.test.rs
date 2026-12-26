use super::*;
use crate::project::tests::TempDir;
use crate::workspace::Workspace;

const HEAD: &str = "ID;PWXL;N;E\nC;X1;Y1;K\"tileID\"\nC;X2;K\"buildable\"\nC;X3;K\"walkable\"\nC;X4;K\"flyable\"\n";

/// A table of rows: id, buildable, walkable, flyable.
fn table(rows: &[(&str, u8, u8, u8)]) -> String {
    let rows: String = rows.iter().enumerate().map(|(i, (id, b, w, f))| format!("C;X1;Y{};K\"{id}\"\nC;X2;K{b}\nC;X3;K{w}\nC;X4;K{f}\n", i + 2)).collect();
    format!("{HEAD}{rows}E\n")
}

#[test]
fn three_numbers_there_and_back() {
    let rules = read("Oaby=1,1,1\n[forbids]\nOaby=0,0,1 // only building\nLdrt = 1, 1, 0\nLgrs=0,0,0\nBad1=1,0\nBad2=building\n");
    assert_eq!(rules, Rules::from([("Oaby".into(), wpm_rs::NO_BUILD), ("Ldrt".into(), wpm_rs::NO_WALK | wpm_rs::NO_FLY), ("Lgrs".into(), 0)]));
    let text = write(&rules);
    assert!(text.ends_with("[forbids]\nLdrt=1,1,0\nLgrs=0,0,0\nOaby=0,0,1\n"), "{text}");
    assert_eq!(read(&text), rules);
}

fn project(name: &str) -> TempDir {
    let tmp = TempDir::new(name);
    let put = |f: &str, t: &str| {
        let f = tmp.0.join(f);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, t).unwrap();
    };
    put("wc3.bni", "[project]\ngame=game\n[map]\nroot=map\n");
    put("tiles.bni", "[forbids]\nLgrs=0,0,1\n");
    put("game/TerrainArt/Terrain.slk", &table(&[("Oaby", 0, 0, 1), ("Ldrt", 1, 1, 1), ("Lgrs", 1, 1, 1), ("Lrok", 0, 1, 1)]));
    put("map/TerrainArt/Terrain.slk", &table(&[("Oaby", 0, 1, 1), ("Ldrt", 1, 1, 1), ("Lgrs", 0, 0, 0), ("Lrok", 0, 1, 1)]));
    tmp
}

#[test]
fn a_maps_table_gone_its_difference_asked_about_and_kept() {
    let tmp = project("tiles-lost");
    let mut ws = Workspace::default();
    ws.set_roots(vec![tmp.0.clone()]);
    let table = tmp.0.join("map/TerrainArt/Terrain.slk");
    let text = std::fs::read_to_string(&table).unwrap();
    assert!(ws.take_tiles_lost().is_empty());

    // Its folder gone with it (the system may tell of that alone). The
    // same in both tables, or in tiles.bni: not lost.
    std::fs::remove_dir_all(tmp.0.join("map/TerrainArt")).unwrap();
    ws.disk_changed(&[tmp.0.join("map/TerrainArt")]);
    let lost = ws.take_tiles_lost();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert_eq!((&lost[0].0, &lost[0].2), (&tmp.0, &Rules::from([("Oaby".into(), wpm_rs::NO_BUILD)])));
    assert!(ws.take_tiles_lost().is_empty());

    // Back again: nothing to keep. Gone again: asked again, kept.
    std::fs::create_dir_all(table.parent().unwrap()).unwrap();
    std::fs::write(&table, &text).unwrap();
    ws.disk_changed(std::slice::from_ref(&table));
    assert!(ws.keep_tiles(&tmp.0).is_err());
    std::fs::remove_file(&table).unwrap();
    ws.disk_changed(std::slice::from_ref(&table));
    assert_eq!(ws.take_tiles_lost().len(), 1);
    ws.keep_tiles(&tmp.0).unwrap();
    assert_eq!(of(&tmp.0), Rules::from([("Lgrs".into(), wpm_rs::NO_BUILD), ("Oaby".into(), wpm_rs::NO_BUILD)]));
}

#[test]
fn a_table_that_changes_nothing_goes_unasked() {
    let tmp = project("tiles-same");
    let table = tmp.0.join("map/TerrainArt/Terrain.slk");
    std::fs::copy(tmp.0.join("game/TerrainArt/Terrain.slk"), &table).unwrap();
    let mut ws = Workspace::default();
    ws.set_roots(vec![tmp.0.clone()]);
    std::fs::remove_file(&table).unwrap();
    ws.disk_changed(&[table]);
    assert!(ws.take_tiles_lost().is_empty());
}
