use super::*;

/// A text form of objects as a document.
fn obj(text: impl AsRef<str>) -> crate::document::Document {
    crate::document::Document::new(crate::document::Language::Bni, 0, text.as_ref().to_string(), Some("all.w3o".into()))
}

const UNITS: &[u8] = &[
    2, 0, 0, 0, // version
    1, 0, 0, 0, b'h', b'f', b'o', b'o', 0, 0, 0, 0, // one original: hfoo
    1, 0, 0, 0, b'u', b'h', b'p', b'm', 0, 0, 0, 0, 0xF4, 1, 0, 0, b'h', b'f', b'o',
    b'o', // uhpm = 500
    0, 0, 0, 0, // no customs
];

/// [`UNITS`] as saved from its text: `uhpm` ends with 0, not `hfoo`, since
/// the text leaves the `end` id out (the game doesn't read it).
const UNITS_SAVED: &[u8] = &[
    2, 0, 0, 0, 1, 0, 0, 0, b'h', b'f', b'o', b'o', 0, 0, 0, 0, 1, 0, 0, 0, b'u', b'h', b'p', b'm', 0, 0, 0, 0, 0xF4, 1,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[test]
fn to_text_and_back() {
    let text = convert(TO_TEXT, "/maps/x.w3x/war3map.w3u", UNITS, &Metadata::default()).unwrap();
    let text = String::from_utf8(text).unwrap();
    assert!(
        text.contains("[w3u]\nversion=2\n\n[hfoo]\nuhpm=500\n"),
        "{text}"
    );
    assert_eq!(
        convert(TO_BYTES, "war3map.w3u", text.as_bytes(), &Metadata::default()).unwrap(),
        UNITS_SAVED
    );
}

#[test]
fn errors_are_messages() {
    assert_eq!(
        convert(TO_TEXT, "a.txt", UNITS, &Metadata::default()).unwrap_err(),
        "a.txt isn't object data (.w3a .w3b .w3d .w3h .w3q .w3t .w3u)"
    );
    assert_eq!(
        convert(TO_TEXT, "/m/war3map.w3u", &UNITS[..10], &Metadata::default()).unwrap_err(),
        "Can't read war3map.w3u: count 1 doesn't fit in the 2 bytes left (at byte 0x4)"
    );
    assert_eq!(
        convert(
            TO_BYTES,
            "war3map.w3u",
            b"[w3u]\nversion=2\n[hfoo]\nuhpm=x\nunam=1.5.1\n",
            &Metadata::default()
        )
        .unwrap_err(),
        "Can't save war3map.w3u: line 4: expected a value: a number, or a \"string\" (`int`, `real` or `unreal` before a number gives its type) (and 1 more)"
    );
    assert_eq!(
        convert(TO_BYTES, "war3map.w3a", b"[w3u]\nversion=2\n", &Metadata::default()).unwrap_err(),
        "Can't save war3map.w3a: the text holds .w3u data, not .w3a"
    );
}

#[test]
fn diagnostics_only_for_object_text() {
    let doc = bni_rs::parse("[w3u]\nversion=2\n[hfoo]\nuhpm=x\nbroken line\numvs=1.5\n");
    assert_eq!(doc.errors.len(), 1);
    let (errors, lint) = diagnostics_with(&doc, None);
    assert_eq!(errors.len(), 1);
    assert_eq!((errors[0].line, errors[0].col), (4, 6));
    assert!(lint.is_empty());

    // With the game's metadata, the fields are checked too.
    let table = "C;X1;Y1;K\"ID\"\nC;X2;K\"type\"\nC;X3;K\"field\"\nC;X1;Y2;K\"umvs\"\nC;X2;K\"int\"\nC;X3;K\"spd\"\n";
    let meta = Metadata::from_tables(table, &[]);
    let (_, lint) = diagnostics_with(&doc, Some(&meta));
    let rules: Vec<_> = lint.iter().map(|d| (d.line, d.rule)).collect();
    assert_eq!(rules, vec![(6, parser_rs::rule::OBJECT_VALUE_TYPE)]);

    assert_eq!(diagnostics_with(&bni_rs::parse("[Section]\nuhpm=x\n"), Some(&meta)), (Vec::new(), Vec::new()));
}

#[test]
fn names_from_the_game() {
    use crate::project::tests::TempDir;
    let tmp = TempDir::new("objects-names");
    let wc3 = tmp.0.join("wc3");
    std::fs::create_dir_all(&wc3).unwrap();
    let meta = "ID;PWXL;N;E\nC;X1;Y1;K\"ID\"\nC;X2;K\"displayName\"\nC;X1;Y2;K\"uhpm\"\nC;X2;K\"WESTRING_UEVAL_UHPM\"\nE\n";
    storm_rs::archive::MpqArchiveBuilder::new(wc3.join("War3.mpq"))
        .add_file("Units\\UnitMetaData.slk", meta.as_bytes().to_vec())
        .add_file("UI\\WorldEditStrings.txt", b"WESTRING_UEVAL_UHPM=Hit Points\n".to_vec())
        .build()
        .unwrap();
    // A loose file in the folder sits over the archive's.
    std::fs::create_dir_all(wc3.join("UI")).unwrap();
    std::fs::write(wc3.join("UI/WorldEditGameStrings.txt"), "WESTRING_UEVAL_UHPM=Hit Points Maximum\n").unwrap();

    let units = metadata(&Lookup { game: vec![wc3.clone()], roots: vec![], ..Default::default() }, Kind::Unit);
    assert_eq!(units.name(w3abdhqtu_rs::Rawcode(*b"uhpm")), Some("Hit Points Maximum"));
    // Abilities' table isn't there.
    assert!(metadata(&Lookup { game: vec![wc3.clone()], roots: vec![], ..Default::default() }, Kind::Ability).is_empty());

    let text = convert(TO_TEXT, "war3map.w3u", UNITS, &units).unwrap();
    let text = String::from_utf8(text).unwrap();
    // The name isn't in the text: it's an inlay hint, after the value.
    assert!(text.contains("\nuhpm=500\n"), "{text}");
    assert_eq!(convert(TO_BYTES, "war3map.w3u", text.as_bytes(), &units).unwrap(), UNITS_SAVED);
    let line = text.lines().position(|l| l == "uhpm=500").unwrap() as u32;
    assert_eq!(hints_with(&text, &crate::document::LineIndex::new(&text), &bni_rs::parse_text(&text), line, line, &units), format!("[[{line},8,\"Hit Points Maximum\"]]"));
    assert_eq!(hints_with(&text, &crate::document::LineIndex::new(&text), &bni_rs::parse_text(&text), 0, 1, &units), "[]");

    // A collection: each kind's block with its metadata, lines kept.
    let units = std::sync::Arc::new(units);
    let meta = Meta(w3o_rs::KINDS.iter().map(|&k| (k, if k == Kind::Unit { units.clone() } else { Default::default() })).collect());
    let mut c = w3o_rs::Collection::new();
    c.set(Kind::Unit, Some(parse(UNITS, Kind::Unit).unwrap()));
    c.set(Kind::Item, Some(w3abdhqtu_rs::ObjectData { kind: Kind::Item, version: 2, originals: vec![], customs: vec![] }));
    let bytes = c.to_bytes().unwrap();
    let text = String::from_utf8(convert_collection(TO_TEXT, "all.w3o", &bytes, &meta).unwrap()).unwrap();
    assert!(text.starts_with("[w3o]\nversion=1\n\n[w3u]\n"), "{text}");
    let line = text.lines().position(|l| l == "uhpm=500").unwrap() as u32;
    assert_eq!(hints(&obj(&text), 0, 100, &meta), format!("[[{line},8,\"Hit Points Maximum\"]]"));
    let pos = crate::document::Position { line, character: 1 };
    assert!(hover(&obj(&text), pos, &meta).unwrap().contains("Hit Points Maximum"));
    let saved = convert_collection(TO_BYTES, "all.w3o", text.as_bytes(), &meta).unwrap();
    assert_eq!(w3o_rs::parse(&saved).unwrap().kinds.iter().flatten().count(), 2);
    let bad = text.replace("uhpm=500", "uhpm=x");
    let (errors, _) = diagnostics(&bni_rs::parse(&bad), &bad, Some(&meta));
    assert_eq!(errors.iter().map(|e| e.line).collect::<Vec<_>>(), [line as usize + 1], "{errors:?}");
    assert!(convert_collection(TO_BYTES, "all.w3o", bad.as_bytes(), &meta).unwrap_err().starts_with(&format!("Can't save all.w3o: line {}", line + 1)));

    // A root's patch to the strings renames the field, the rest stays.
    let root = tmp.0.join("map");
    std::fs::create_dir_all(root.join("UI")).unwrap();
    std::fs::write(root.join("UI/WorldEditGameStrings.patch.txt"), "WESTRING_UEVAL_UHPM=Health\n").unwrap();
    let units = metadata(&Lookup { game: vec![wc3.clone()], roots: vec![root], ..Default::default() }, Kind::Unit);
    assert_eq!(units.name(w3abdhqtu_rs::Rawcode(*b"uhpm")), Some("Health"));
}

#[test]
fn which_files_change_the_metadata() {
    let folder = Path::new("/g/wc3");
    assert!(affects(folder, Path::new("/g/wc3/War3Patch.mpq")));
    assert!(affects(folder, Path::new("/g/wc3/units/abilitydata.slk")));
    assert!(affects(folder, Path::new("/g/wc3/UI/WorldEditStrings.txt")));
    assert!(affects(folder, Path::new("/g/wc3/UI/WorldEditStrings.patch.txt")));
    assert!(is_game_file_name(Path::new("/x/worldeditgamestrings.patch.txt")));
    assert!(!affects(folder, Path::new("/g/wc3/Units/Other.slk")));
    assert!(!affects(folder, Path::new("/g/other/War3Patch.mpq")));
    assert!(is_game_file_name(Path::new("/x/UNITMETADATA.SLK")));
    assert!(!is_game_file_name(Path::new("/x/a.slk")));
}

#[test]
fn the_cache_drops_what_changed() {
    let tmp = crate::project::tests::TempDir::new("objects-cache");
    let wc3 = tmp.0.join("wc3");
    std::fs::create_dir_all(wc3.join("Units")).unwrap();
    let table = |name: &str| format!("C;X1;Y1;K\"ID\"\nC;X2;K\"field\"\nC;X1;Y2;K\"uhpm\"\nC;X2;K\"{name}\"\n");
    std::fs::write(wc3.join("Units/UnitMetaData.slk"), table("HP")).unwrap();
    let game = Lookup { game: vec![wc3.clone()], roots: vec![], ..Default::default() };
    let mut cache = Cache::default();
    assert_eq!(cache.get(&game, Kind::Unit).name(w3abdhqtu_rs::Rawcode(*b"uhpm")), Some("HP"));

    std::fs::write(wc3.join("Units/UnitMetaData.slk"), table("Life")).unwrap();
    // Until the change is reported, the cache answers.
    assert_eq!(cache.get(&game, Kind::Unit).name(w3abdhqtu_rs::Rawcode(*b"uhpm")), Some("HP"));
    assert!(!cache.disk_changed(&[tmp.0.join("elsewhere.slk")]));
    assert!(cache.disk_changed(&[wc3.join("Units/UnitMetaData.slk")]));
    assert_eq!(cache.get(&game, Kind::Unit).name(w3abdhqtu_rs::Rawcode(*b"uhpm")), Some("Life"));

    // A map root over the game replaces the table; any change in it drops
    // what came through it.
    let root = tmp.0.join("map");
    std::fs::create_dir_all(root.join("units")).unwrap();
    std::fs::write(root.join("units/unitmetadata.slk"), table("Hit Points")).unwrap();
    let both = Lookup { game: vec![wc3.clone()], roots: vec![root.clone()], ..Default::default() };
    assert_eq!(cache.get(&both, Kind::Unit).name(w3abdhqtu_rs::Rawcode(*b"uhpm")), Some("Hit Points"));
    assert!(cache.disk_changed(&[root.join("units/unitmetadata.slk")]));
}

#[test]
fn hovers() {
    use crate::document::Position;
    let table = "C;X1;Y1;K\"ID\"\nC;X2;K\"field\"\nC;X3;K\"type\"\nC;X4;K\"minVal\"\nC;X5;K\"maxVal\"\nC;X6;K\"repeat\"\nC;X7;K\"data\"\nC;X8;K\"useSpecific\"\n\
C;X1;Y2;K\"Hbz1\"\nC;X2;K\"Number of Waves\"\nC;X3;K\"int\"\nC;X4;K\"1\"\nC;X5;K\"99999\"\nC;X6;K4\nC;X7;K1\nC;X8;K\"AHbz,ACbz\"\n\
C;X1;Y3;K\"aher\"\nC;X2;K\"Hero Ability\"\nC;X3;K\"bool\"\nC;X6;K0\nC;X7;K0\n";
    let objects = "C;X1;Y1;K\"alias\"\nC;X2;K\"code\"\nC;X1;Y2;K\"AIbz\"\nC;X2;K\"AHbz\"\n";
    let meta = Metadata::from_tables(table, &[]).with_codes(objects);
    let text = "[w3a]\nversion=2\n[A000]\n_parent=AIbz\nHbz1[2].A=x\naher=1\nzzzz=1\n";
    let at = |line, character| hover_with(text, &crate::document::LineIndex::new(text), &bni_rs::parse_text(text), Position::new(line, character), &meta);
    assert_eq!(
        at(4, 2).unwrap(),
        "**Number of Waves** `Hbz1`\n\n`int`: a whole number · 1 to 99999 in World Editor  \nper level · data column A (`.A`)\n\nData of `AHbz`, `ACbz`. `AIbz` has the data of `AHbz`."
    );
    assert_eq!(at(5, 0).unwrap(), "**Hero Ability** `aher`\n\n`bool`: a whole number · 0 or 1");
    let strings_text = "[w3a]\nversion=2\n[A000]\nanam=\"x\"\n";
    let strings = hover_with(strings_text, &crate::document::LineIndex::new(strings_text), &bni_rs::parse_text(strings_text), Position::new(3, 0), &Metadata::from_tables("C;X1;Y1;K\"ID\"\nC;X2;K\"type\"\nC;X3;K\"field\"\nC;X1;Y2;K\"anam\"\nC;X2;K\"string\"\nC;X3;K\"Name\"\n", &[]));
    assert_eq!(strings.unwrap(), "**Name** `anam`\n\n`string`");
    assert_eq!(at(6, 1).unwrap(), "`zzzz`\n\nNot a field of abilities in this game's metadata.");
    // Off a key: on a value, on `[A000]`.
    assert_eq!(at(4, 11), None);
    assert_eq!(at(2, 1), None);
    // No game.
    assert!(hover_with(text, &crate::document::LineIndex::new(text), &bni_rs::parse_text(text), Position::new(4, 0), &Metadata::default()).unwrap().contains("isn't in a project with `game=`"));
}
