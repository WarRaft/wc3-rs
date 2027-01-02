use crate::protocol::{GAME_ICONS, GAME_MODELS, ServerMsg};
use crate::session::Session;
use crate::testdir::{self, TestDir};

fn rows(s: &mut Session, k: u8) -> Vec<(String, String, String)> {
    let ServerMsg::ObjectList(l) = s.object_list(k) else { panic!() };
    assert_eq!(l.kind, k);
    l.objects.into_iter().map(|o| (o.0, o.1, o.2)).collect()
}

#[test]
fn the_games_files_each_once_by_group_and_only_those_there_are() {
    let dir = TestDir::new("gallery");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Units/UnitUI.slk", &testdir::slk(&[&["unitUIID", "file"], &["hfoo", "units\\human\\Footman\\Footman"], &["hkni", "Units\\Human\\Footman\\Footman.mdl"], &["ogru", "units\\orc\\None\\None"]]));
    dir.write("map/Units/UnitData.slk", &testdir::slk(&[&["unitID", "race"], &["hfoo", "human"], &["hkni", "human"], &["ogru", "orc"]]));
    dir.write("map/Units/HumanUnitStrings.txt", b"[hfoo]\nName=Footman\n");
    dir.write("map/Units/HumanUnitFunc.txt", b"[hfoo]\nArt=Icons\\BTNFootman.blp\nMissileart=Missiles\\Arrow.mdl\n");
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "category", "dir", "file", "numVar"], &["LObr", "S", "Doodads\\L", "Barrel", "2"]]));
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "category", "dir", "file", "numVar", "texID", "texFile"], &["LTlt", "D", "Doodads\\T", "Tree", "1", "31", "Bark\\Summer"]]));
    for f in ["units/human/Footman/Footman.mdx", "Missiles/Arrow.mdx", "Doodads/L/Barrel/Barrel0.mdx", "Doodads/L/Barrel/Barrel1.mdx", "Doodads/T/Tree/Tree.mdx", "Extra/Rune.mdx", "Icons/BTNFootman.blp"] {
        dir.write(&format!("map/{f}"), b"x");
    }
    dir.write("map/UI/UnitEditorData.txt", b"[unitRace]\n00=human,WESTRING_H\nNumValues=1\n");
    dir.write("map/UI/WorldEditData.txt", b"[DoodadCategories]\nS=WESTRING_S,icon\n[DestructibleCategories]\nD=WESTRING_D,icon\n[ExtraModels]\n00=1,Extra\\Rune,WESTRING_R\n01=1,Extra\\Gone,WESTRING_R\n");
    dir.write("map/UI/WorldEditStrings.txt", b"[WorldEditStrings]\nWESTRING_H=Human\nWESTRING_S=Structures\nWESTRING_D=Trees\nWESTRING_R=Rune\n");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let has = |l: &[(String, String, String)]| l.iter().map(|(p, n, g)| format!("{g}|{n}|{p}")).collect::<Vec<_>>();
    assert_eq!(
        has(&rows(&mut s, GAME_MODELS)),
        [
            "Units · Human|Footman|units\\human\\Footman\\Footman.mdl",
            "Missiles · Human|Footman|Missiles\\Arrow.mdl",
            "Doodads · Structures|LObr 0|Doodads\\L\\Barrel\\Barrel0.mdl",
            "Doodads · Structures|LObr 1|Doodads\\L\\Barrel\\Barrel1.mdl",
            "Destructables · Trees|LTlt|Doodads\\T\\Tree\\Tree.mdl",
            "World Editor|Rune|Extra\\Rune.mdl",
        ]
    );
    assert_eq!(has(&rows(&mut s, GAME_ICONS)), ["Units · Human|Footman|Icons\\BTNFootman.blp"]);
    // The palette's groups in words too.
    let palette = s.object_palette();
    let group = |id: &str| palette.iter().find(|e| e.id == id).map(|e| e.group.as_str());
    assert_eq!((group("hfoo"), group("LObr"), group("LTlt"), group("ogru")), (Some("Human"), Some("Structures"), Some("Trees"), Some("orc")));
    // What can't be read is said so.
    assert!(matches!(s.model_shown("Extra\\Gone.mdl").last(), Some(ServerMsg::ModelShown { model: -1, .. })));
}

/// The real game's (`WC3_GAME`): how many of each group, and how long it takes.
#[test]
#[ignore = "needs WC3_GAME"]
fn the_real_games_files() {
    let game = std::env::var("WC3_GAME").unwrap();
    let dir = TestDir::new("gallery-real");
    dir.write("wc3.bni", format!("[project]\ngame=\"{game}\"\n\n[map]\nroot=map\n").as_bytes());
    crate::newmap::write(&dir.path().join("map"), &crate::newmap::NewMap::lordaeron(64, 64, false)).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    for k in [GAME_MODELS, GAME_ICONS] {
        let at = std::time::Instant::now();
        let all = rows(&mut s, k);
        println!("{k}: {} in {:?}", all.len(), at.elapsed());
        let mut groups: Vec<(String, usize)> = Vec::new();
        for (_, _, g) in &all {
            match groups.iter_mut().find(|x| x.0 == *g) {
                Some(x) => x.1 += 1,
                None => groups.push((g.clone(), 1)),
            }
        }
        println!("{groups:?}\n{:?}", all.iter().step_by(all.len() / 12 + 1).collect::<Vec<_>>());
        assert!(all.len() > 800);
        // Each group's rows together.
        let mut last = all.iter().map(|r| &r.2).collect::<Vec<_>>();
        last.dedup();
        assert_eq!(last.len(), groups.len());
    }
    let at = std::time::Instant::now();
    assert!(matches!(s.model_shown("units\\human\\Footman\\Footman.mdl").last(), Some(ServerMsg::ModelShown { model: 0.., .. })));
    println!("a model {:?}", at.elapsed());
}
