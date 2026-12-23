use super::*;
use crate::map::tests::make_map;
use crate::project::tests::TempDir;

fn setup(name: &str) -> (TempDir, PathBuf, MapFs) {
    let tmp = TempDir::new(name);
    let map = tmp.0.join("Test.w3x");
    make_map(&map, &[("war3map.j", "// j\n"), ("UI\\a.fdf", "a"), ("UI\\Sub\\b.txt", "b"), ("war3map.w3i", "i")]);
    (tmp, map, MapFs::default())
}

fn dir(fs: &mut MapFs, path: &Path) -> Vec<String> {
    fs.read_dir(path)
        .unwrap()
        .into_iter()
        .map(|(n, k)| if k == Kind::Dir { format!("{n}/") } else { n })
        .collect()
}

#[test]
fn a_map_reads_like_a_folder() {
    let (_tmp, map, mut fs) = setup("mapfs-read");
    assert_eq!(dir(&mut fs, &map), vec!["UI/", "war3map.j", "war3map.w3i"]);
    assert_eq!(dir(&mut fs, &map.join("ui")), vec!["Sub/", "a.fdf"]);
    assert_eq!(fs.stat(&map).unwrap().kind, Kind::Dir);
    let a = fs.stat(&map.join("UI/A.FDF")).unwrap();
    assert_eq!((a.kind, a.size, a.readonly), (Kind::File, 1, false));
    assert_eq!(fs.read(&map.join("UI/Sub/b.txt")).unwrap(), b"b");
    assert_eq!(fs.stat(&map.join("nope")), Err(FsError::NotFound));
    assert_eq!(fs.read_dir(&map.join("war3map.j")), Err(FsError::NotADirectory));
    assert_eq!(fs.read(&map.join("UI")), Err(FsError::IsADirectory));
}

#[test]
fn writes_add_replace_and_keep_the_rest() {
    let (_tmp, map, mut fs) = setup("mapfs-write");
    let before = fs.stat(&map.join("war3map.w3i")).unwrap().mtime;
    fs.write(&map.join("war3map.j"), b"// new\n".to_vec(), false, true).unwrap();
    fs.write(&map.join("New/c.j"), b"c".to_vec(), true, false).unwrap();
    assert_eq!(fs.read(&map.join("war3map.j")).unwrap(), b"// new\n");
    assert_eq!(fs.read(&map.join("new/C.J")).unwrap(), b"c");
    assert_eq!(fs.read(&map.join("UI/a.fdf")).unwrap(), b"a");
    assert_eq!(dir(&mut fs, &map), vec!["New/", "UI/", "war3map.j", "war3map.w3i"]);
    // Writing one file doesn't make the others look changed.
    assert_eq!(fs.stat(&map.join("war3map.w3i")).unwrap().mtime, before);
    // A fresh look at the map agrees.
    assert_eq!(dir(&mut MapFs::default(), &map), vec!["New/", "UI/", "war3map.j", "war3map.w3i"]);

    assert_eq!(fs.write(&map.join("war3map.j"), vec![], true, false), Err(FsError::Exists));
    assert_eq!(fs.write(&map.join("missing.j"), vec![], false, true), Err(FsError::NotFound));
    assert_eq!(fs.write(&map.join("UI"), vec![], true, true), Err(FsError::IsADirectory));
    assert_eq!(fs.write(&map.join("war3map.j/x"), vec![], true, true), Err(FsError::NotADirectory));
    assert!(!map.with_file_name(".Test.w3x.wc3-saving").exists());
}

/// More files than the map's table of names had places: it grows.
#[test]
fn as_many_files_as_wanted_are_put_in() {
    let (_tmp, map, mut fs) = setup("mapfs-many");
    let places = MpqArchive::open(&map).unwrap().hash_table.len();
    let name = |i: usize| map.join(format!("war3mapImported/{i}.mdx"));
    for i in 0..places + 8 {
        fs.write(&name(i), i.to_string().into_bytes(), true, false).unwrap();
    }
    assert!(MpqArchive::open(&map).unwrap().hash_table.len() > places);
    let mut fs = MapFs::default();
    for i in 0..places + 8 {
        assert_eq!(fs.read(&name(i)).unwrap(), i.to_string().as_bytes());
    }
    assert_eq!(fs.read(&map.join("UI/Sub/b.txt")).unwrap(), b"b");
}

#[test]
fn delete_and_rename_files_and_folders() {
    let (_tmp, map, mut fs) = setup("mapfs-delete");
    fs.delete(&map.join("war3map.w3i"), false).unwrap();
    assert_eq!(fs.stat(&map.join("war3map.w3i")), Err(FsError::NotFound));
    assert!(matches!(fs.delete(&map.join("UI"), false), Err(FsError::Other(_))));
    fs.rename(&map.join("UI"), &map.join("Frames"), false).unwrap();
    assert_eq!(dir(&mut fs, &map.join("Frames")), vec!["Sub/", "a.fdf"]);
    assert_eq!(fs.read(&map.join("Frames/Sub/b.txt")).unwrap(), b"b");
    assert_eq!(fs.stat(&map.join("UI")), Err(FsError::NotFound));
    // A new spelling of the same name.
    fs.rename(&map.join("war3map.j"), &map.join("WAR3MAP.J"), false).unwrap();
    assert_eq!(dir(&mut fs, &map), vec!["Frames/", "WAR3MAP.J"]);
    assert_eq!(fs.rename(&map.join("Frames/a.fdf"), &map.join("war3map.j"), false), Err(FsError::Exists));
    fs.delete(&map.join("Frames"), true).unwrap();
    assert_eq!(dir(&mut fs, &map), vec!["WAR3MAP.J"]);
    assert!(matches!(fs.delete(&map, true), Err(FsError::NoPermissions(_))));
}

#[test]
fn a_file_removed_or_replaced_gives_its_room_back() {
    let (_tmp, map, mut fs) = setup("mapfs-room");
    let size = |map: &Path| std::fs::metadata(map).unwrap().len();
    let small = size(&map);
    // (Nothing in it to compress.)
    let mut x = 1u32;
    let noise: Vec<u8> = (0..200_000).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as u8 }).collect();
    fs.write(&map.join("big.blp"), noise.clone(), true, true).unwrap();
    let big = size(&map);
    assert!(big > small + 190_000, "{small} to {big}");
    fs.write(&map.join("big.blp"), noise, true, true).unwrap();
    assert!(size(&map) < big + 1000, "written again: {big} to {}", size(&map));
    fs.delete(&map.join("big.blp"), false).unwrap();
    assert!(size(&map) < small + 1000, "removed: {small} to {}", size(&map));
    assert_eq!(fs.read(&map.join("UI/a.fdf")).unwrap(), b"a");
}

#[test]
fn moving_between_maps() {
    let (tmp, map, mut fs) = setup("mapfs-move");
    let other = tmp.0.join("Other.w3m");
    make_map(&other, &[("war3map.j", "// other\n")]);
    fs.rename(&map.join("UI/a.fdf"), &other.join("UI/a.fdf"), false).unwrap();
    assert_eq!(fs.read(&other.join("UI/a.fdf")).unwrap(), b"a");
    assert_eq!(fs.stat(&map.join("UI/a.fdf")), Err(FsError::NotFound));
}

#[test]
fn empty_folders_live_until_a_file_fills_them() {
    let (_tmp, map, mut fs) = setup("mapfs-mkdir");
    fs.create_dir(&map.join("Empty")).unwrap();
    assert_eq!(fs.create_dir(&map.join("empty")), Err(FsError::Exists));
    assert_eq!(dir(&mut fs, &map), vec!["Empty/", "UI/", "war3map.j", "war3map.w3i"]);
    fs.write(&map.join("Empty/x.txt"), b"x".to_vec(), true, false).unwrap();
    assert_eq!(dir(&mut fs, &map.join("Empty")), vec!["x.txt"]);
    fs.create_dir(&map.join("Gone")).unwrap();
    fs.delete(&map.join("Gone"), false).unwrap();
    assert_eq!(fs.stat(&map.join("Gone")), Err(FsError::NotFound));
}

#[test]
fn the_games_archives_are_read_only() {
    let tmp = TempDir::new("mapfs-mpq");
    let mpq = tmp.0.join("War3Patch.mpq");
    make_map(&mpq, &[("Scripts\\Blizzard.j", "// b\n")]);
    let mut fs = MapFs::default();
    assert!(fs.stat(&mpq.join("Scripts/Blizzard.j")).unwrap().readonly);
    assert!(matches!(fs.write(&mpq.join("Scripts/Blizzard.j"), vec![], true, true), Err(FsError::NoPermissions(_))));
    assert_eq!(fs.read(&mpq.join("Scripts/Blizzard.j")).unwrap(), b"// b\n");
}

#[test]
fn an_unused_top_script_is_noted() {
    let tmp = TempDir::new("mapfs-note");
    let map = tmp.0.join("Both.w3x");
    make_map(&map, &[("war3map.j", "// top\n"), ("Scripts\\war3map.j", "// scripts\n")]);
    let mut fs = MapFs::default();
    assert!(fs.stat(&map.join("war3map.j")).unwrap().note.contains("unused"));
    assert!(fs.stat(&map.join("Scripts/war3map.j")).unwrap().note.is_empty());
}

/// The real maps, when they're on this machine: a copy written to keeps
/// every file.
#[test]
fn real_maps_survive_a_write() {
    let maps = Path::new("/Volumes/TrascendSSD/Work/maps");
    let Ok(found) = std::fs::read_dir(maps) else {
        eprintln!("skipped: no maps");
        return;
    };
    let tmp = TempDir::new("mapfs-real");
    for project in found.flatten() {
        for file in std::fs::read_dir(project.path()).into_iter().flatten().flatten() {
            let src = file.path();
            if !crate::map::is_map(&src) {
                continue;
            }
            let copy = tmp.0.join(src.file_name().unwrap());
            std::fs::copy(&src, &copy).unwrap();
            let mut fs = MapFs::default();
            if fs.stat(&copy).unwrap().readonly {
                eprintln!("read-only: {}", src.display());
                continue;
            }
            let before = MpqArchive::open(&copy).unwrap();
            let names = crate::map::names_in(&before);
            let data: Vec<Vec<u8>> = names.iter().map(|n| before.read_file(n).unwrap()).collect();
            drop(before);
            fs.write(&copy.join("wc3-test.txt"), b"hello".to_vec(), true, false).unwrap();
            let after = MpqArchive::open(&copy).unwrap();
            for (n, d) in names.iter().zip(&data) {
                assert_eq!(&after.read_file(n).unwrap(), d, "{n} in {}", src.display());
            }
            assert_eq!(after.read_file("wc3-test.txt").unwrap(), b"hello");
        }
    }
}

#[test]
fn a_maps_header_and_its_files_without_names() {
    let tmp = TempDir::new("mapfs-names");
    let map = tmp.0.join("Protected.w3x");
    // A map whose (listfile) is gone, behind the lobby's header.
    let bare = tmp.0.join("bare.mpq");
    storm_rs::archive::MpqArchiveBuilder::new(&bare)
        .options(storm_rs::archive::MpqCreateOptions::default().create_listfile(false))
        .add_file("war3map.j", b"function main takes nothing returns nothing\ncall Preload(\"war3mapImported\\\\Hidden.txt\")\nendfunction\n".to_vec())
        .add_file("war3mapImported\\Hidden.txt", b"found by what the script says".to_vec())
        .add_file("Lost\\Nobody.txt", b"no one says my name".to_vec())
        .build()
        .unwrap();
    let mut head = b"HM3W\0\0\0\0|cffff0000Red|r Map\0".to_vec();
    head.extend(0x0004_8000u32.to_le_bytes());
    head.extend(6u32.to_le_bytes());
    head.resize(512, 0);
    head.extend(std::fs::read(&bare).unwrap());
    std::fs::write(&map, head).unwrap();

    let mut fs = MapFs::default();
    let info: serde_json::Value = serde_json::from_slice(&fs.info(&map).unwrap()).unwrap();
    assert_eq!(info["header"], serde_json::json!({"name": "|cffff0000Red|r Map", "flags": 0x48000, "flagNames": ["use item classification system", "use custom ability skins"], "players": 6}));
    // war3map.j is known without a listfile; the other two aren't.
    assert_eq!((info["files"].as_u64(), info["unnamed"].as_u64()), (Some(1), Some(2)));
    // The files no name opens: in _unknown at the top, read-only.
    assert_eq!(dir(&mut fs, &map), vec!["_unknown/", "war3map.j"]);
    let unknown = dir(&mut fs, &map.join("_unknown"));
    assert_eq!(unknown.len(), 2);
    assert!(unknown.iter().all(|n| n.starts_with("File") && n.ends_with(".txt")), "{unknown:?}");
    let all: Vec<Vec<u8>> = unknown.iter().map(|n| fs.read(&map.join("_unknown").join(n)).unwrap()).collect();
    assert!(all.contains(&b"no one says my name".to_vec()), "read without a name");
    let one = map.join("_unknown").join(&unknown[0]);
    assert!(fs.stat(&one).unwrap().readonly);
    assert!(matches!(fs.write(&one, b"x".to_vec(), false, true), Err(FsError::NoPermissions(_))));
    assert!(matches!(fs.delete(&one, false), Err(FsError::NoPermissions(_))));

    let found: serde_json::Value = serde_json::from_slice(&fs.restore_names(&map, false, false).unwrap()).unwrap();
    assert_eq!(found["found"], serde_json::json!(["war3mapImported\\Hidden.txt"]));
    assert_eq!((found["unnamed"].as_u64(), found["written"].as_bool()), (Some(1), Some(false)));
    assert_eq!(dir(&mut fs, &map), vec!["_unknown/", "war3map.j"], "only shown once written");

    // Written only in a project: into its (listfile), a root right over
    // the map; the map itself unchanged.
    assert!(fs.restore_names(&map, true, false).is_err(), "no project: nowhere to write");
    let before = std::fs::read(&map).unwrap();
    std::fs::write(tmp.0.join("wc3.bni"), "[map]\nroot=Protected.w3x\nroot=root\n").unwrap();
    let written: serde_json::Value = serde_json::from_slice(&fs.restore_names(&map, true, false).unwrap()).unwrap();
    assert_eq!(written["written"].as_bool(), Some(true));
    assert_eq!(std::fs::read(&map).unwrap(), before, "the map unchanged");
    assert_eq!(std::fs::read_to_string(tmp.0.join("(listfile)")).unwrap(), "war3mapImported\\Hidden.txt\r\n");
    assert_eq!(std::fs::read_to_string(tmp.0.join("wc3.bni")).unwrap(), "[map]\nroot=Protected.w3x\nroot=\"(listfile)\"\nroot=root\n");
    assert_eq!(dir(&mut fs, &map), vec!["_unknown/", "war3mapImported/", "war3map.j"]);
    assert_eq!(dir(&mut fs, &map.join("_unknown")).len(), 1, "a name found: out of _unknown");
    assert_eq!(fs.read(&map.join("war3mapImported/Hidden.txt")).unwrap(), b"found by what the script says");
    let info: serde_json::Value = serde_json::from_slice(&fs.info(&map).unwrap()).unwrap();
    assert_eq!((info["files"].as_u64(), info["unnamed"].as_u64(), info["header"]["players"].as_u64()), (Some(2), Some(1), Some(6)));
}

#[test]
fn the_projects_layers_name_the_maps_files() {
    let tmp = TempDir::new("mapfs-layers");
    let map = tmp.0.join("Test.w3x");
    storm_rs::archive::MpqArchiveBuilder::new(&map)
        .options(storm_rs::archive::MpqCreateOptions::default().create_listfile(false))
        .add_file("war3map.j", b"// j\n".to_vec())
        .add_file("Units\\Moved.txt", b"left in the map".to_vec())
        .build()
        .unwrap();
    // Outside a project only what a map always has is named.
    assert_eq!(dir(&mut MapFs::default(), &map), vec!["_unknown/", "war3map.j"]);
    // In one whose other root has a file of that name, it is.
    std::fs::create_dir_all(tmp.0.join("files/Units")).unwrap();
    std::fs::write(tmp.0.join("files/Units/Moved.txt"), "moved out").unwrap();
    std::fs::write(tmp.0.join("wc3.bni"), "[map]\nroot=Test.w3x\nroot=files\n").unwrap();
    let mut fs = MapFs::default();
    assert_eq!(dir(&mut fs, &map), vec!["Units/", "war3map.j"]);
    assert_eq!(fs.read(&map.join("Units/Moved.txt")).unwrap(), b"left in the map");
    let info: serde_json::Value = serde_json::from_slice(&fs.info(&map).unwrap()).unwrap();
    assert_eq!(info["unnamed"].as_u64(), Some(0));
}

#[test]
fn a_maps_named_files_written_into_a_folder() {
    let (tmp, map, mut fs) = setup("mapfs-extract");
    let folder = tmp.0.join("Test");
    let said: serde_json::Value = serde_json::from_slice(&fs.extract(&map, &folder, false).unwrap()).unwrap();
    assert_eq!((said["written"].as_u64(), said["unnamed"].as_u64()), (Some(4), Some(0)));
    assert_eq!(std::fs::read(folder.join("UI/Sub/b.txt")).unwrap(), b"b");
    assert_eq!(std::fs::read(folder.join("war3map.j")).unwrap(), b"// j\n");
    // Not empty now: only overwritten when asked, the rest kept.
    std::fs::write(folder.join("mine.txt"), "mine").unwrap();
    std::fs::write(folder.join("war3map.j"), "changed").unwrap();
    assert_eq!(fs.extract(&map, &folder, false), Err(FsError::Exists));
    fs.extract(&map, &folder, true).unwrap();
    assert_eq!(std::fs::read(folder.join("war3map.j")).unwrap(), b"// j\n");
    assert_eq!(std::fs::read(folder.join("mine.txt")).unwrap(), b"mine");
}

/// Files without a name keep the map: the ones written leave it.
#[test]
fn the_files_taken_out_leave_a_map_that_stays() {
    let tmp = TempDir::new("mapfs-take");
    let map = tmp.0.join("Kept.w3x");
    storm_rs::archive::MpqArchiveBuilder::new(&map)
        .options(storm_rs::archive::MpqCreateOptions::default().create_listfile(false))
        .add_file("war3map.j", b"// j\n".to_vec())
        .add_file("Lost\\Nobody.txt", b"no one says my name".to_vec())
        .build()
        .unwrap();
    let mut fs = MapFs::default();
    let folder = tmp.0.join("root");
    let said: serde_json::Value = serde_json::from_slice(&fs.extract(&map, &folder, false).unwrap()).unwrap();
    assert_eq!((said["written"].as_u64(), said["unnamed"].as_u64()), (Some(1), Some(1)));
    assert_eq!(std::fs::read(folder.join("war3map.j")).unwrap(), b"// j\n");
    let after = MpqArchive::open(&map).unwrap();
    assert!(!after.has_file("war3map.j"), "taken out of the map");
    assert_eq!(after.read_file("Lost\\Nobody.txt").unwrap(), b"no one says my name");
}

/// The folder's files said first; those skipped kept, the rest written.
#[test]
fn the_folders_files_said_and_skipped() {
    let (tmp, map, mut fs) = setup("mapfs-skip");
    let folder = tmp.0.join("root");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("war3map.j"), "mine").unwrap();
    let said: serde_json::Value = serde_json::from_slice(&fs.conflicts(&map, &folder).unwrap()).unwrap();
    assert_eq!(said["conflicts"], serde_json::json!(["war3map.j"]));
    let done: serde_json::Value = serde_json::from_slice(&fs.extract_skipping(&map, &folder, true, &["WAR3MAP.J".into()]).unwrap()).unwrap();
    assert_eq!((done["written"].as_u64(), done["skipped"].as_u64()), (Some(3), Some(1)));
    assert_eq!(std::fs::read(folder.join("war3map.j")).unwrap(), b"mine");
}
