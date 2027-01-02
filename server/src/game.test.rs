use super::*;
use crate::project::tests::TempDir;
use storm_rs::archive::MpqArchiveBuilder;

fn mpq(path: &Path, files: &[(&str, &str)]) {
    let mut b = MpqArchiveBuilder::new(path);
    for (name, text) in files {
        b = b.add_file(*name, text.as_bytes().to_vec());
    }
    b.build().unwrap();
}

fn text(game: &Game, name: &str) -> Option<String> {
    game.read(name).map(|(data, _)| String::from_utf8(data).unwrap())
}

#[test]
fn archives_stack_in_game_order_and_the_folder_wins() {
    let tmp = TempDir::new("game-layers");
    let wc3 = tmp.0.join("wc3");
    std::fs::create_dir_all(wc3.join("Scripts")).unwrap();
    // Lowercase on disk, as some installs have it.
    mpq(&wc3.join("war3.mpq"), &[("Scripts\\common.j", "war3"), ("a.txt", "war3"), ("b.txt", "war3")]);
    mpq(&wc3.join("War3x.mpq"), &[("Scripts\\common.j", "war3x"), ("a.txt", "war3x")]);
    mpq(&wc3.join("War3Patch.mpq"), &[("Scripts\\common.j", "patch")]);
    std::fs::write(wc3.join("Scripts/Blizzard.j"), "folder").unwrap();

    let (game, errors) = Game::open(std::slice::from_ref(&wc3));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(text(&game, "Scripts\\common.j").as_deref(), Some("patch"));
    assert_eq!(text(&game, "a.txt").as_deref(), Some("war3x"));
    assert_eq!(text(&game, "b.txt").as_deref(), Some("war3"));
    assert_eq!(text(&game, "scripts/blizzard.J").as_deref(), Some("folder"));
    assert_eq!(game.find("Scripts\\Blizzard.j"), Some(Source::File(wc3.join("Scripts/Blizzard.j"))));
    assert_eq!(game.find("SCRIPTS/COMMON.J"), Some(Source::Archive(wc3.join("War3Patch.mpq"))));
    assert_eq!(game.find("missing.txt"), None);
    assert_eq!(game.find("../wc3/Scripts/Blizzard.j"), None);

    std::fs::write(wc3.join("Scripts/common.j"), "loose").unwrap();
    let (game, _) = Game::open(std::slice::from_ref(&wc3));
    assert_eq!(text(&game, "Scripts\\common.j").as_deref(), Some("loose"));
}

#[test]
fn a_later_folder_overrides_an_earlier_one() {
    let tmp = TempDir::new("game-override");
    let (wc3, over) = (tmp.0.join("wc3"), tmp.0.join("over"));
    std::fs::create_dir_all(wc3.join("Scripts")).unwrap();
    std::fs::create_dir_all(over.join("Scripts")).unwrap();
    std::fs::write(wc3.join("Scripts/common.j"), "game").unwrap();
    std::fs::write(wc3.join("Scripts/Blizzard.j"), "game").unwrap();
    std::fs::write(over.join("Scripts/common.j"), "custom").unwrap();
    mpq(&over.join("War3Patch.mpq"), &[("Scripts\\Blizzard.j", "over-mpq")]);

    let (game, _) = Game::open(&[wc3.clone(), over.clone(), tmp.0.join("missing")]);
    assert_eq!(text(&game, "Scripts\\common.j").as_deref(), Some("custom"));
    assert_eq!(text(&game, "Scripts\\Blizzard.j").as_deref(), Some("over-mpq"));

    let (game, _) = Game::open(&[over, wc3]);
    assert_eq!(text(&game, "Scripts\\common.j").as_deref(), Some("game"));
}

#[test]
fn a_broken_archive_is_reported_and_skipped() {
    let tmp = TempDir::new("game-broken");
    std::fs::write(tmp.0.join("War3.mpq"), "not an archive").unwrap();
    std::fs::write(tmp.0.join("x.txt"), "x").unwrap();
    let (game, errors) = Game::open(std::slice::from_ref(&tmp.0));
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("War3.mpq"), "{errors:?}");
    assert_eq!(text(&game, "x.txt").as_deref(), Some("x"));
}

/// The real game, when it's on this machine: 1.26a, with UJAPI's
/// `common.j` over it.
#[test]
fn real_game_with_an_override() {
    let wc3 = PathBuf::from("/Volumes/TrascendSSD/Warcraft III/Warcraft III 1.26a Full (EN)");
    let ujapi = PathBuf::from("/Volumes/TrascendSSD/UJAPI");
    if !wc3.is_dir() || !ujapi.is_dir() {
        eprintln!("skipped: no game at {}", wc3.display());
        return;
    }
    let (game, errors) = Game::open(&[wc3.clone(), ujapi.clone()]);
    assert!(errors.is_empty(), "{errors:?}");

    let (blizzard, from) = game.read("Scripts\\Blizzard.j").expect("Blizzard.j");
    assert!(matches!(from, Source::Archive(_)), "{from:?}");
    assert!(String::from_utf8_lossy(&blizzard).contains("function InitBlizzard"));

    let (common, from) = game.read("Scripts\\common.j").expect("common.j");
    assert_eq!(from, Source::File(ujapi.join("Scripts/common.j")));
    assert_eq!(common, std::fs::read(ujapi.join("Scripts/common.j")).unwrap());

    let (game, _) = Game::open(std::slice::from_ref(&wc3));
    let (common, from) = game.read("Scripts\\common.j").expect("game's own common.j");
    assert!(matches!(from, Source::Archive(_)), "{from:?}");
    assert!(String::from_utf8_lossy(&common).contains("native ConvertRace"));
}

#[test]
fn which_changes_affect_a_game_folder() {
    let folder = Path::new("/G/Warcraft III");
    assert!(affects(folder, Path::new("/G/Warcraft III/War3Patch.mpq")));
    assert!(affects(folder, Path::new("/g/warcraft iii/war3.MPQ")));
    assert!(affects(folder, Path::new("/G/Warcraft III/Scripts/common.j")));
    assert!(affects(folder, Path::new("/G/Warcraft III/scripts/BLIZZARD.J")));
    assert!(affects(folder, Path::new("/G/Warcraft III/Scripts/common.ai")));
    assert!(!affects(folder, Path::new("/G/Warcraft III/Maps/A.w3x")));
    assert!(!affects(folder, Path::new("/G/Warcraft III/Scripts/human.ai")));
    assert!(!affects(folder, Path::new("/G/Warcraft III/Sub/War3.mpq")));
    assert!(!affects(folder, Path::new("/G/Warcraft III2/War3.mpq")));
    assert!(is_archive_name(Path::new("/x/war3xlocal.mpq")) && !is_archive_name(Path::new("/x/other.mpq")));
}

#[test]
fn a_patch_is_named_before_the_extension() {
    assert_eq!(patch_name("UI\\TriggerData.txt"), "UI\\TriggerData.patch.txt");
    assert_eq!(patch_name("UI/a.b.txt"), "UI/a.b.patch.txt");
    assert_eq!(patch_name("UI\\README"), "UI\\README.patch");
    assert_eq!(patch_name("dir.d\\.hidden"), "dir.d\\.hidden.patch");
}

#[test]
fn patches_from_the_base_layer_up_change_it_by_meaning() {
    let tmp = TempDir::new("game-patches");
    let (wc3, low, high) = (tmp.0.join("wc3"), tmp.0.join("low"), tmp.0.join("high"));
    std::fs::create_dir_all(wc3.join("UI")).unwrap();
    mpq(&wc3.join("War3.mpq"), &[("UI\\TriggerData.txt", "[A]\na=game\nb=game\n")]);
    std::fs::write(wc3.join("UI/TriggerData.patch.txt"), "[A]\nb=game patch\n").unwrap();
    let (game, _) = Game::open(std::slice::from_ref(&wc3));
    // The folder's patch is over the archive's file.
    assert_eq!(game.read_patched("ui/triggerdata.txt").as_deref(), Some("[A]\na=game\nb=game patch\n"));
    // A file nobody patches reads as it is; one nobody has, not at all.
    assert_eq!(game.read_patched("missing.txt"), None);

    std::fs::create_dir_all(low.join("UI")).unwrap();
    std::fs::create_dir_all(high.join("ui")).unwrap();
    std::fs::write(low.join("UI/TriggerData.patch.txt"), "[A]\nc=low\n").unwrap();
    std::fs::write(high.join("ui/triggerdata.PATCH.txt"), "[A]\nc=high\n[B]\nd=high\n").unwrap();
    let lookup = Lookup { game: vec![wc3.clone()], roots: vec![low.clone(), high.clone()], ..Default::default() };
    let (game, _) = lookup.open();
    // Lowest first: each one over the ones before.
    assert_eq!(game.read_patched("UI\\TriggerData.txt").as_deref(), Some("[A]\na=game\nb=game patch\nc=high\n[B]\nd=high\n"));

    // A root that replaces the file shadows the patches below it.
    std::fs::write(low.join("UI/TriggerData.txt"), "[A]\na=low\n").unwrap();
    let (game, _) = lookup.open();
    assert_eq!(game.read_patched("UI\\TriggerData.txt").as_deref(), Some("[A]\na=low\nc=high\n[B]\nd=high\n"));

    // Only patches: on an empty file.
    let only = Lookup { game: vec![], roots: vec![high], ..Default::default() };
    assert_eq!(only.open().0.read_patched("UI\\TriggerData.txt").as_deref(), Some("[A]\nc=high\n[B]\nd=high\n"));
}

/// A resource as the game finds it: its extension dropped, its kind's
/// tried in order; the first found wins whatever layer each is in (a
/// `.dds` in the game's folder over a `.blp` in the folder over it), the
/// layers' own rule for one name (the last wins).
#[test]
fn a_resource_the_first_of_its_kind_s_found() {
    use wc3_build::resource::Kind;
    let tmp = TempDir::new("game-resource");
    let (wc3, over) = (tmp.0.join("wc3"), tmp.0.join("over"));
    for d in [&wc3, &over] {
        std::fs::create_dir_all(d.join("Textures")).unwrap();
        std::fs::create_dir_all(d.join("Sound")).unwrap();
    }
    std::fs::write(wc3.join("Textures/Rock.dds"), "dds").unwrap();
    std::fs::write(over.join("Textures/Rock.blp"), "blp").unwrap();
    std::fs::write(wc3.join("Sound/Hit.wav"), "wav below").unwrap();
    std::fs::write(over.join("Sound/Hit.wav"), "wav over").unwrap();
    let (game, _) = Game::open(&[wc3, over]);
    let found = |p: &str, k: Kind| game.find_resource(p, k).map(|(n, b, _)| (n, String::from_utf8(b).unwrap()));
    assert_eq!(found("Textures\\Rock.blp", Kind::Texture), Some(("Textures\\Rock.dds".into(), "dds".into())));
    assert_eq!(found("Textures\\Rock", Kind::Texture), Some(("Textures\\Rock.dds".into(), "dds".into())));
    assert_eq!(found("Sound\\Hit.flac", Kind::Sound), Some(("Sound\\Hit.wav".into(), "wav over".into())));
    assert_eq!(found("Sound\\Miss.wav", Kind::Sound), None);
}

/// A file by the name the map's data gives it: as is, else as the game
/// finds a resource (an object's `.mdl` read as the map's `.MDX`).
#[test]
fn a_file_by_its_data_name_as_the_game_finds_it() {
    let tmp = TempDir::new("game-read-resource");
    let root = tmp.0.join("root");
    std::fs::create_dir_all(root.join("war3mapImported")).unwrap();
    std::fs::write(root.join("war3mapImported/tile_carpet[tile].MDX"), "mdx").unwrap();
    std::fs::write(root.join("war3map.j"), "j").unwrap();
    let (game, _) = Game::open(&[root]);
    let read = |p: &str| game.read_resource(p).map(|(n, b, _)| (n.to_ascii_lowercase(), String::from_utf8(b).unwrap()));
    assert_eq!(read("war3mapImported\\tile_carpet[tile].mdl"), Some(("war3mapimported\\tile_carpet[tile].mdx".into(), "mdx".into())));
    assert_eq!(read("war3map.j"), Some(("war3map.j".into(), "j".into())));
    assert_eq!(read("war3map.lua"), None);
}

#[test]
fn the_maps_tileset_archive_lies_under_war3patch() {
    let tmp = TempDir::new("game-tileset");
    let wc3 = tmp.0.join("wc3");
    std::fs::create_dir_all(&wc3).unwrap();
    // War3x.mpq's C.mpq (Felwood): over War3.mpq and War3x.mpq, under
    // War3Patch.mpq; War3.mpq's C.mpq not opened (Storm finds War3x's).
    let inner = tmp.0.join("C.mpq");
    mpq(&inner, &[("ReplaceableTextures\\Cliff\\Cliff0.blp", "felwood"), ("patched.txt", "felwood")]);
    let bytes = std::fs::read(&inner).unwrap();
    let old = tmp.0.join("old.mpq");
    mpq(&old, &[("ReplaceableTextures\\Cliff\\Cliff0.blp", "war3's felwood")]);
    MpqArchiveBuilder::new(wc3.join("War3.mpq"))
        .add_file("ReplaceableTextures\\Cliff\\Cliff0.blp", b"base".to_vec())
        .add_file_with_flags("C.mpq", std::fs::read(&old).unwrap(), storm_rs::MPQ_FILE_EXISTS)
        .build()
        .unwrap();
    MpqArchiveBuilder::new(wc3.join("War3x.mpq")).add_file_with_flags("C.mpq", bytes, storm_rs::MPQ_FILE_EXISTS).build().unwrap();
    mpq(&wc3.join("War3Patch.mpq"), &[("patched.txt", "patch")]);
    let map = tmp.0.join("map");
    std::fs::create_dir_all(&map).unwrap();
    let mut w3e = b"W3E!\x0b\0\0\0C\x01\0\0\0".to_vec();
    w3e.extend([0u8; 16]);
    std::fs::write(map.join("war3map.w3e"), w3e).unwrap();

    let lookup = Lookup { game: vec![wc3.clone()], roots: vec![map], ..Lookup::default() };
    let (game, errors) = lookup.open();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(text(&game, "ReplaceableTextures\\Cliff\\Cliff0.blp").as_deref(), Some("felwood"));
    assert_eq!(text(&game, "patched.txt").as_deref(), Some("patch"));
    let from = game.find("ReplaceableTextures\\Cliff\\Cliff0.blp");
    assert_eq!(from, Some(Source::Archive(wc3.join("War3x.mpq").join("C.mpq"))));
    // The map's info has the say, as in the game.
    let info = w3i_rs::Info { version: 25, tileset: b'L', ..Default::default() };
    std::fs::write(lookup.roots[0].join("war3map.w3i"), info.to_bytes().unwrap()).unwrap();
    assert_eq!(text(&lookup.open().0, "ReplaceableTextures\\Cliff\\Cliff0.blp").as_deref(), Some("base"));
    // No map: no tileset's archive.
    let (game, _) = Game::open(std::slice::from_ref(&wc3));
    assert_eq!(text(&game, "ReplaceableTextures\\Cliff\\Cliff0.blp").as_deref(), Some("base"));
}

/// UjAPI's archive in a game folder: over the game's, under the folder's
/// own files.
#[test]
fn ujapis_archive_lies_over_the_games() {
    let tmp = TempDir::new("game-ujapi");
    let (wc3, uj) = (tmp.0.join("wc3"), tmp.0.join("ujapi"));
    std::fs::create_dir_all(&wc3).unwrap();
    std::fs::create_dir_all(uj.join("Scripts")).unwrap();
    mpq(&wc3.join("War3Patch.mpq"), &[("Scripts\\common.j", "patch"), ("Scripts\\Blizzard.j", "patch")]);
    mpq(&uj.join("UjAPI.mpq"), &[("Scripts\\common.j", "ujapi"), ("Scripts\\DefaultScript.j", "ujapi")]);
    std::fs::write(uj.join("Scripts").join("DefaultScript.j"), "folder").unwrap();
    let (game, errors) = Game::open(&[wc3, uj]);
    assert!(errors.is_empty(), "{errors:?}");
    let all = ["common.j", "Blizzard.j", "DefaultScript.j"].map(|n| text(&game, &format!("Scripts\\{n}")));
    assert_eq!(all.each_ref().map(|t| t.as_deref()), [Some("ujapi"), Some("patch"), Some("folder")]);
}

/// A custom map's tables are its data set's (`Custom_V1`), the map's own
/// file over them, a file the set hasn't the game's.
#[test]
fn a_maps_data_set_is_read_as_the_game_does() {
    let tmp = TempDir::new("game-data-set");
    let (wc3, map) = (tmp.0.join("wc3"), tmp.0.join("map"));
    std::fs::create_dir_all(&wc3).unwrap();
    std::fs::create_dir_all(map.join("Units")).unwrap();
    mpq(&wc3.join("War3x.mpq"), &[("Custom_V1\\Units\\A.txt", "custom"), ("Custom_V1\\Units\\B.txt", "custom")]);
    mpq(&wc3.join("War3Patch.mpq"), &[("Units\\A.txt", "latest"), ("Units\\B.txt", "latest"), ("Units\\C.txt", "latest")]);
    std::fs::write(map.join("Units/B.txt"), "map").unwrap();
    let mut info = w3i_rs::Info { version: 25, ..Default::default() };
    let lookup = Lookup { game: vec![wc3], roots: vec![map.clone()], ..Lookup::default() };
    let read = |info: &w3i_rs::Info| {
        std::fs::write(map.join("war3map.w3i"), info.to_bytes().unwrap()).unwrap();
        let game = lookup.open().0;
        ["A", "B", "C"].map(|n| text(&game, &format!("Units\\{n}.txt")).unwrap())
    };
    assert_eq!(read(&info), ["custom", "map", "latest"]);
    info.flags = 4;
    assert_eq!(read(&info), ["latest", "map", "latest"]);
    info.game_data_set = 1;
    assert_eq!(read(&info), ["custom", "map", "latest"]);
    // A loose file in the game's folder is over its archives' set, as
    // Storm looks on disk first; a folder over the game's too.
    std::fs::create_dir_all(lookup.game[0].join("Units")).unwrap();
    std::fs::write(lookup.game[0].join("Units/C.txt"), "loose").unwrap();
    std::fs::write(lookup.game[0].join("Units/A.txt"), "loose").unwrap();
    assert_eq!(read(&info), ["loose", "map", "loose"]);
    std::fs::remove_dir_all(lookup.game[0].join("Units")).unwrap();
    let over = tmp.0.join("mod");
    std::fs::create_dir_all(over.join("Units")).unwrap();
    std::fs::write(over.join("Units/A.txt"), "mod").unwrap();
    let two = Lookup { game: vec![lookup.game[0].clone(), over], ..lookup.clone() };
    assert_eq!(text(&two.open().0, "Units\\A.txt").as_deref(), Some("mod"));
    // Where it is, by its name there; the set of a map asked for.
    let game = lookup.open().0;
    assert_eq!((game.set(), game.name_of("Units\\A.txt").as_str()), (Some("Custom_V1"), "Custom_V1\\Units\\A.txt"));
    assert_eq!(game.name_of("Units\\B.txt"), "Units\\B.txt");
    assert_eq!(text(&lookup.open_as(ByMap::default()).0, "Units\\A.txt").as_deref(), Some("latest"));
}

#[test]
fn a_files_path_for_a_field() {
    use wc3_build::resource::Kind;
    let tmp = TempDir::new("game-path-of");
    let (src, over, map) = (tmp.0.join("src"), tmp.0.join("over"), tmp.0.join("map.w3x"));
    for (dir, file) in [(&src, "Units/A.mdx"), (&src, "Units/A.blp"), (&src, "Units/B.blp"), (&src, "Units/B.dds"), (&src, "Units/C.tga"), (&over, "Units/C.tga"), (&src, "m.mp3"), (&src, "notes.txt")] {
        let at = dir.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, "x").unwrap();
    }
    mpq(&map, &[("Icons\\I.blp", "x")]);
    let lookup = Lookup { roots: vec![map.clone(), src.clone(), over.clone()], ..Default::default() };
    let path = |f: PathBuf, k| lookup.path_of(&f, k);
    assert_eq!(path(src.join("Units/A.mdx"), Some(Kind::Model)).as_deref(), Ok("Units\\A.mdx"));
    assert_eq!(path(src.join("Units/A.blp"), Some(Kind::Texture)).as_deref(), Ok("Units\\A.blp"));
    assert_eq!(path(src.join("m.mp3"), Some(Kind::Sound)).as_deref(), Ok("m.mp3"));
    assert_eq!(path(src.join("notes.txt"), None).as_deref(), Ok("notes.txt"));
    // Inside a map.
    assert_eq!(path(map.join("Icons/I.blp"), Some(Kind::Texture)).as_deref(), Ok("Icons\\I.blp"));
    // Another kind, in no root, not what the game takes.
    assert!(path(src.join("Units/A.mdx"), Some(Kind::Texture)).unwrap_err().contains("isn't a texture"));
    assert!(path(tmp.0.join("X.blp"), Some(Kind::Texture)).unwrap_err().contains("none of the map's folders"));
    assert!(path(src.join("Units/B.blp"), Some(Kind::Texture)).unwrap_err().contains("B.dds"));
    assert!(path(src.join("Units/C.tga"), Some(Kind::Texture)).unwrap_err().contains("over"));
    assert!(path(over.join("Units/C.tga"), Some(Kind::Texture)).is_ok());
}

#[test]
fn a_models_own_texture_in_place_of_the_games() {
    let tmp = TempDir::new("game-beside");
    let (wc3, kept) = (tmp.0.join("wc3"), tmp.0.join("kept"));
    std::fs::create_dir_all(wc3.join("Textures")).unwrap();
    std::fs::create_dir_all(kept.join("replaceabletextures/Tree")).unwrap();
    mpq(&wc3.join("war3.mpq"), &[("ReplaceableTextures\\Tree\\Ash.blp", "game"), ("Textures\\Fire.blp", "game")]);
    std::fs::write(kept.join("replaceabletextures/Tree/Ash.blp"), "own").unwrap();
    // By its name alone: not in place of the game's, only for one found nowhere.
    std::fs::write(kept.join("Fire.blp"), "own").unwrap();
    let (game, _) = Game::open(std::slice::from_ref(&wc3));
    let of = |path: &str, dir: Option<&Path>| game.find_beside(path, wc3_build::resource::Kind::Texture, dir).map(|f| String::from_utf8(f.1).unwrap());
    assert_eq!(of("ReplaceableTextures\\Tree\\Ash.blp", Some(&kept)).as_deref(), Some("own"));
    assert_eq!(of("ReplaceableTextures\\Tree\\Ash.blp", None).as_deref(), Some("game"));
    assert_eq!(of("Textures\\Fire.blp", Some(&kept)).as_deref(), Some("game"));
    assert_eq!(of("Gone\\Fire.blp", Some(&kept)).as_deref(), Some("own"));
}
