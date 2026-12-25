use super::*;
use crate::project::tests::TempDir;
use parser_rs::Level;

/// A project on disk: `files` are (relative path, text).
fn project(name: &str, files: &[(&str, &str)]) -> TempDir {
    let tmp = TempDir::new(name);
    for (rel, text) in files {
        let path = tmp.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    tmp
}

/// id → (version, error count, token count) of every report.
fn reports(ws: &mut Workspace) -> Vec<(String, i32, usize, usize)> {
    ws.take_reports()
        .into_iter()
        .map(|msg| {
            let ServerMsg::File { id, version, diagnostics, tokens, .. } = msg else {
                panic!("only file reports");
            };
            let errors = diagnostics.iter().filter(|d| d.level == Level::Error).count();
            (id, version, errors, tokens.len())
        })
        .collect()
}

/// The ids of `reports` relative to `root`, for short assertions.
fn names(root: &Path, reports: &[(String, i32, usize, usize)]) -> Vec<String> {
    reports
        .iter()
        .map(|r| Path::new(&r.0).strip_prefix(root).map_or(r.0.clone(), |p| p.to_string_lossy().into_owned()))
        .collect()
}

const OK: &str = "function F takes nothing returns nothing\nendfunction";
const BAD: &str = "function";

fn init(root: &Path) -> Workspace {
    let mut ws = Workspace::default();
    ws.set_roots(vec![root.to_path_buf()]);
    ws
}

#[test]
fn without_sources_only_the_manifest_is_loaded() {
    let tmp = project("ws-no-sources", &[("wc3.bni", "[jass]\ndialect=vjass\n"), ("a.j", OK)]);
    crate::map::tests::make_map(&tmp.0.join("Map.w3x"), &[("war3map.j", OK)]);
    let mut ws = init(&tmp.0);
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["wc3.bni"]);
}

#[test]
fn sources_dot_is_the_whole_folder() {
    let tmp = project("ws-whole", &[
        ("wc3.bni", "[code]\nsources=.\n"),
        ("a.j", OK),
        ("deep/b.zn", "library L {}"),
        ("notes.txt", "not code"),
        (".git/c.j", BAD),
    ]);
    let mut ws = init(&tmp.0);
    let r = reports(&mut ws);
    assert_eq!(names(&tmp.0, &r), vec!["a.j", "deep/b.zn", "wc3.bni"]);
    assert!(r.iter().all(|(_, version, errors, tokens)| *version == 0 && *errors == 0 && *tokens == 0));
}

#[test]
fn sources_limit_the_files_and_the_manifest_is_always_one() {
    let tmp = project("ws-sources", &[
        ("wc3.bni", "[code]\nsources=src\n"),
        ("src/a.j", OK),
        ("src/.cache/x.j", BAD),
        ("tools/b.j", BAD),
    ]);
    let mut ws = init(&tmp.0);
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["src/a.j", "wc3.bni"]);
}

#[test]
fn a_nested_project_owns_its_files() {
    let tmp = project("ws-nested", &[
        ("wc3.bni", "[code]\nsources=.\n"),
        ("a.j", OK),
        ("inner/wc3.bni", "[code]\nsources=.\n[jass]\ndialect=vjass\n"),
        ("inner/b.j", "globals\n    integer library = 1\nendglobals"),
    ]);
    let mut ws = init(&tmp.0);
    let r = reports(&mut ws);
    assert_eq!(names(&tmp.0, &r), vec!["a.j", "inner/b.j", "inner/wc3.bni", "wc3.bni"]);
    // b.j is read with the inner project's vJASS.
    assert_eq!(r[1].2, 1);
}

#[test]
fn files_without_a_project_are_not_loaded() {
    let tmp = project("ws-none", &[("a.j", BAD)]);
    let mut ws = init(&tmp.0);
    assert!(reports(&mut ws).is_empty());
}

#[test]
fn opening_a_file_from_an_unknown_project_loads_that_project() {
    let tmp = project("ws-open", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", OK), ("b.j", BAD)]);
    let mut ws = Workspace::default(); // no workspace folders at all
    let a = tmp.0.join("a.j");
    ws.open(path_id(&a), Some(a.clone()), Language::Jass, 3, OK.into());
    let r = reports(&mut ws);
    assert_eq!(names(&tmp.0, &r), vec!["a.j", "b.j", "wc3.bni"]);
    // The open one has the editor's version and highlighting.
    assert_eq!((r[0].1, r[0].3 > 0), (3, true));
    assert_eq!((r[1].1, r[1].2, r[1].3), (0, 1, 0));
}

#[test]
fn a_file_opened_and_closed_as_it_is_reads_nothing_else_again() {
    let calls = "function G takes nothing returns nothing\n    call F()\n    call Gone()\nendfunction";
    let tmp = project("ws-open-same", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", OK), ("b.j", calls)]);
    let (a, b) = (tmp.0.join("a.j"), tmp.0.join("b.j"));
    let mut ws = init(&tmp.0);
    while !reports(&mut ws).is_empty() {}
    let known = |ws: &Workspace, p: &Path| (ws.files[&path_id(p)].program.clone().unwrap(), ws.files[&path_id(p)].named.len());
    let (pa, pb) = (known(&ws, &a), known(&ws, &b));
    ws.open(path_id(&b), Some(b.clone()), Language::Jass, 7, calls.into());
    assert!(!ws.is_idle());
    let r = reports(&mut ws);
    assert_eq!((names(&tmp.0, &r), r[0].1, r[0].3 > 0), (vec!["b.j".to_string()], 7, true), "its highlighting alone");
    assert!(Arc::ptr_eq(&known(&ws, &a).0, &pa.0) && Arc::ptr_eq(&known(&ws, &b).0, &pb.0) && known(&ws, &b).1 == pb.1);
    // Closed as it is, written again as it is: the same.
    ws.close(&path_id(&b));
    let r = reports(&mut ws);
    assert_eq!((names(&tmp.0, &r), r[0].1, r[0].3), (vec!["b.j".to_string()], 0, 0));
    ws.disk_changed(std::slice::from_ref(&a));
    assert!(ws.is_idle() && Arc::ptr_eq(&known(&ws, &a).0, &pa.0) && Arc::ptr_eq(&known(&ws, &b).0, &pb.0));
    // Opened with another text: read again.
    ws.open(path_id(&a), Some(a.clone()), Language::Jass, 1, OK.replace('F', "H"));
    reports(&mut ws);
    assert!(!Arc::ptr_eq(&known(&ws, &a).0, &pa.0));
}

#[test]
fn an_edit_checks_again_only_what_names_what_it_declares() {
    let calls = "function G takes nothing returns nothing\n    call F()\nendfunction";
    let alone = "function H takes integer x returns nothing\n    call G()\nendfunction";
    let tmp = project("ws-edit-names", &[("game/README", ""), ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"), ("p/a.j", OK), ("p/b.j", calls), ("p/c.j", alone)]);
    crate::map::tests::make_map(&tmp.0.join("game/War3Patch.mpq"), &[("Scripts\\common.j", "type unit extends handle\n")]);
    let [a, b, c] = ["a.j", "b.j", "c.j"].map(|n| tmp.0.join("p").join(n));
    let mut ws = init(&tmp.0);
    while !reports(&mut ws).is_empty() {}
    let of = |ws: &Workspace, p: &Path, what: &str| {
        let e = &ws.files[&path_id(p)];
        e.named.iter().chain(&e.unused).filter(|d| d.message.contains(what)).count()
    };
    let facts = |ws: &Workspace, p: &Path| ws.files[&path_id(p)].facts.get().map(|f| f as *const _ as usize);
    assert_eq!((of(&ws, &b, "'F'"), of(&ws, &c, "'H' is never used")), (0, 1));
    ws.open(path_id(&a), Some(a.clone()), Language::Jass, 1, OK.into());
    reports(&mut ws);
    let (fb, fc) = (facts(&ws, &b), facts(&ws, &c));
    let mut v = 1;
    let mut put = |ws: &mut Workspace, text: &str| {
        v += 1;
        ws.close(&path_id(&a));
        ws.open(path_id(&a), Some(a.clone()), Language::Jass, v, text.into());
        while !reports(ws).is_empty() {}
    };
    // Its function renamed (and given a parameter: one of none isn't said
    // unused by default): the file that calls it says so.
    put(&mut ws, &OK.replace('F', "F2").replace("takes nothing", "takes integer x"));
    assert_eq!((of(&ws, &b, "'F'"), of(&ws, &a, "'F2' is never used")), (1, 1));
    put(&mut ws, OK);
    assert_eq!(of(&ws, &b, "'F'"), 0);
    // Not parsing as it's typed: what it declared isn't said gone.
    put(&mut ws, &format!("{OK}\nfunction ("));
    assert!(ws.files[&path_id(&a)].program.is_none());
    assert_eq!(of(&ws, &b, "'F'"), 0);
    // Parsing again without it: gone.
    put(&mut ws, "function Other takes nothing returns nothing\ncall H()\nendfunction");
    assert_eq!((of(&ws, &b, "'F'"), of(&ws, &c, "'H' is never used")), (1, 0));
    // What the others give the whole project's checks was found once.
    assert!(fb.is_some() && (fb, fc) == (facts(&ws, &b), facts(&ws, &c)));
}

#[test]
fn closing_a_project_file_reverts_it_to_disk() {
    let tmp = project("ws-close", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", OK)]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let a = tmp.0.join("a.j");
    ws.open(path_id(&a), Some(a.clone()), Language::Jass, 2, BAD.into());
    assert_eq!(reports(&mut ws), vec![(path_id(&a), 2, 1, 5)]);
    ws.close(&path_id(&a));
    // Still reported, from disk now: no error, no tokens.
    assert_eq!(reports(&mut ws), vec![(path_id(&a), 0, 0, 0)]);
}

#[test]
fn closing_anything_else_clears_it() {
    let mut ws = Workspace::default();
    ws.open("untitled:1".into(), None, Language::Jass, 1, BAD.into());
    reports(&mut ws);
    ws.close("untitled:1");
    assert_eq!(reports(&mut ws), vec![("untitled:1".into(), 0, 0, 0)]);
    assert!(ws.is_idle());
}

/// An asset changed in `assets.bni` on disk (by anything): the map's data
/// moved to its new reference.
#[test]
fn an_asset_changed_moves_the_maps_data() {
    let (m, t1, t2) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
    let old = format!("[model]\nname=Knight\nhash={m}\ntextures={t1}\n");
    let new = old.replace(&t1, &t2);
    let at = |t: &str| wc3_build::assets::parse(t).0[0].path();
    let tmp = project("ws-assets", &[("wc3.bni", "[map]\nroot=map\n"), ("map/assets.bni", &old), ("map/war3mapUnits.txt", &format!("[hfoo]\nfile={}\n", at(&old)))]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let file = tmp.0.join("map/assets.bni");
    std::fs::write(&file, &new).unwrap();
    ws.disk_changed(std::slice::from_ref(&file));
    assert_eq!(std::fs::read_to_string(tmp.0.join("map/war3mapUnits.txt")).unwrap(), format!("[hfoo]\nfile={}\n", at(&new)));
}

#[test]
fn disk_changes_update_add_and_drop_files() {
    let tmp = project("ws-disk", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", OK)]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let (a, b) = (tmp.0.join("a.j"), tmp.0.join("b.j"));

    std::fs::write(&a, BAD).unwrap();
    std::fs::write(&b, OK).unwrap();
    ws.disk_changed(&[a.clone(), b.clone(), tmp.0.join("x.txt")]);
    assert_eq!(reports(&mut ws), vec![(path_id(&a), 0, 1, 0), (path_id(&b), 0, 0, 0)]);

    std::fs::remove_file(&a).unwrap();
    ws.disk_changed(std::slice::from_ref(&a));
    assert_eq!(reports(&mut ws), vec![(path_id(&a), 0, 0, 0)]);
    assert!(ws.is_idle());
}

#[test]
fn the_editor_text_wins_over_the_disk_while_open() {
    let tmp = project("ws-open-wins", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", OK)]);
    let mut ws = init(&tmp.0);
    let a = tmp.0.join("a.j");
    ws.open(path_id(&a), Some(a.clone()), Language::Jass, 5, OK.into());
    reports(&mut ws);
    std::fs::write(&a, BAD).unwrap();
    ws.disk_changed(std::slice::from_ref(&a));
    assert!(ws.is_idle());
}

#[test]
fn a_manifest_change_reloads_projects_and_re_analyzes_everything() {
    let tmp = project("ws-manifest", &[
        ("wc3.bni", "[code]\nsources=.\n[vjass]\nenable=0\n"),
        ("src/a.j", "globals\n    integer library = 1\nendglobals"),
        ("tools/b.j", OK),
    ]);
    let mut ws = init(&tmp.0);
    let r = reports(&mut ws);
    assert_eq!(names(&tmp.0, &r), vec!["src/a.j", "tools/b.j", "wc3.bni"]);
    assert_eq!(r[0].2, 0);

    // Narrow the sources and switch to vJASS.
    let manifest = tmp.0.join("wc3.bni");
    std::fs::write(&manifest, "[code]\nsources=src\n").unwrap();
    ws.disk_changed(&[manifest]);
    let r = reports(&mut ws);
    // tools/b.j left (cleared, reported first); src/a.j is now an error.
    assert_eq!(names(&tmp.0, &r), vec!["tools/b.j", "src/a.j", "wc3.bni"]);
    assert_eq!(r[1].2, 1);
}

#[test]
fn sources_outside_the_root_are_loaded_and_watched() {
    let tmp = project("ws-outside", &[
        ("game/wc3.bni", "[code]\nsources=src,../shared\n"),
        ("game/src/a.j", OK),
        ("shared/lib.j", OK),
    ]);
    let game = tmp.0.join("game");
    let mut ws = init(&game);
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["game/src/a.j", "game/wc3.bni", "shared/lib.j"]);
    assert_eq!(ws.watch_paths(), vec![game.clone(), tmp.0.join("shared")]);

    // A change there is picked up, not mistaken for a stray file.
    let lib = tmp.0.join("shared/lib.j");
    std::fs::write(&lib, BAD).unwrap();
    ws.disk_changed(std::slice::from_ref(&lib));
    assert_eq!(reports(&mut ws), vec![(path_id(&lib), 0, 1, 0)]);
}

#[test]
fn legacy_encodings_are_read_lossily() {
    let tmp = project("ws-latin1", &[("wc3.bni", "[code]\nsources=.\n")]);
    std::fs::write(tmp.0.join("a.j"), b"// caf\xe9\nfunction F takes nothing returns nothing\nendfunction").unwrap();
    let mut ws = init(&tmp.0);
    let r = reports(&mut ws);
    assert_eq!(names(&tmp.0, &r), vec!["a.j", "wc3.bni"]);
    assert_eq!(r[0].2, 0);
}

#[test]
fn many_files_are_analyzed_in_parallel_in_a_stable_order() {
    let files: Vec<(String, &str)> = (0..40).map(|i| (format!("f{i:02}.j"), if i % 2 == 0 { OK } else { BAD })).collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), *t)).collect();
    let mut all = vec![("wc3.bni", "[code]\nsources=.\n")];
    all.extend(refs);
    let tmp = project("ws-many", &all);
    let mut ws = init(&tmp.0);
    let r = reports(&mut ws);
    assert_eq!(r.len(), 41);
    for (i, report) in r.iter().take(40).enumerate() {
        assert!(report.0.ends_with(&format!("f{i:02}.j")));
        assert_eq!(report.2, i % 2);
    }
}

#[test]
fn scripts_inside_maps_are_project_files() {
    let tmp = project("ws-maps", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", OK), (".hidden/x.j", BAD)]);
    let map = tmp.0.join("Test.w3x");
    crate::map::tests::make_map(&map, &[("war3map.j", BAD), ("Scripts\\lib.j", OK), ("war3map.w3i", "x")]);
    std::fs::write(tmp.0.join(".hidden/Hidden.w3x"), "").unwrap();
    let mut ws = init(&tmp.0);
    let r = reports(&mut ws);
    assert_eq!(
        names(&tmp.0, &r),
        vec!["Test.w3x/Scripts/lib.j", "Test.w3x/war3map.j", "a.j", "wc3.bni"]
    );
    assert_eq!(r[1].2, 1, "war3map.j is analyzed: {r:?}");
    let script = map.join("war3map.j");
    assert_eq!(ws.file(&path_id(&script)).unwrap().0.path.as_deref(), Some(script.as_path()));

    // Opened and closed: back to the map's text.
    ws.open(path_id(&script), Some(script.clone()), Language::Jass, 1, OK.into());
    assert_eq!(reports(&mut ws)[0].2, 0);
    ws.close(&path_id(&script));
    assert_eq!(reports(&mut ws), vec![(path_id(&script), 0, 1, 0)]);

    // The map is saved again: its files are read again, gone ones dropped.
    crate::map::tests::make_map(&map, &[("war3map.j", OK)]);
    ws.disk_changed(std::slice::from_ref(&map));
    let r = reports(&mut ws);
    assert_eq!(names(&tmp.0, &r), vec!["Test.w3x/Scripts/lib.j", "Test.w3x/war3map.j"]);
    assert_eq!((r[1].1, r[1].2), (0, 0));
    assert!(ws.file(&path_id(&map.join("Scripts/lib.j"))).is_none());

    // A manifest change keeps the map's files without reading it again.
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=.\n[jass]\ndialect=vjass\n").unwrap();
    ws.disk_changed(&[tmp.0.join("wc3.bni")]);
    assert_eq!(
        names(&tmp.0, &reports(&mut ws)),
        vec!["Test.w3x/war3map.j", "a.j", "wc3.bni"]
    );

    // The map is deleted.
    std::fs::remove_file(&map).unwrap();
    ws.disk_changed(std::slice::from_ref(&map));
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["Test.w3x/war3map.j"]);
    assert!(ws.file(&path_id(&script)).is_none());
}

#[test]
fn sources_can_name_a_map() {
    let tmp = project("ws-map-sources", &[("wc3.bni", "[code]\nsources=Main.w3m\n"), ("a.j", OK)]);
    crate::map::tests::make_map(&tmp.0.join("Main.w3m"), &[("war3map.j", OK)]);
    crate::map::tests::make_map(&tmp.0.join("Other.w3x"), &[("war3map.j", OK)]);
    let mut ws = init(&tmp.0);
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["Main.w3m/war3map.j", "wc3.bni"]);
}

#[test]
fn excluded_files_and_map_scripts_leave_the_model() {
    let tmp = project("ws-exclude", &[
        ("wc3.bni", "[code]\nsources=.\nexclude=test.j,**/old/**\n"),
        ("a.j", OK),
        ("test.j", BAD),
        ("lib/old/b.j", BAD),
    ]);
    crate::map::tests::make_map(&tmp.0.join("Map.w3x"), &[("war3map.j", OK), ("war3map.lua", "local x = 1\n")]);
    let mut ws = init(&tmp.0);
    assert_eq!(
        names(&tmp.0, &reports(&mut ws)),
        vec!["Map.w3x/war3map.j", "Map.w3x/war3map.lua", "a.j", "wc3.bni"]
    );

    // Excluding a map's script drops just that file.
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=.\nexclude=test.j,**/old/**,**/war3map.lua\n").unwrap();
    ws.disk_changed(&[tmp.0.join("wc3.bni")]);
    let r = reports(&mut ws);
    assert_eq!(r[0], (path_id(&tmp.0.join("Map.w3x/war3map.lua")), 0, 0, 0), "cleared first: {r:?}");
    assert!(ws.file(&path_id(&tmp.0.join("Map.w3x/war3map.lua"))).is_none());

    // Source masks: only the matching maps.
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=*.w3x\n").unwrap();
    ws.disk_changed(&[tmp.0.join("wc3.bni")]);
    reports(&mut ws);
    let mut ids: Vec<_> = ws.all_files().map(|(id, _, _)| id.to_string()).collect();
    ids.sort();
    assert_eq!(
        names(&tmp.0, &ids.into_iter().map(|id| (id, 0, 0, 0)).collect::<Vec<_>>()),
        vec!["Map.w3x/war3map.j", "Map.w3x/war3map.lua", "wc3.bni"]
    );
}

#[test]
fn game_scripts_are_seen_by_their_projects_only() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const COMMON: &str = "native CreateTimer takes nothing returns timer\n";
    const BLIZZARD: &str = "function BJDebugMsg takes string msg returns nothing\n    local integer unused\nendfunction\n";
    const USE: &str = "function F takes nothing returns nothing\n    call BJDebugMsg(\"x\")\n    call CreateTimer()\nendfunction\n";

    let tmp = project("ws-game", &[
        ("game/wc3/README", ""),
        ("game/ujapi/Scripts/common.j", "native CreateTimer takes nothing returns timer\nnative UjapiOnly takes nothing returns nothing\n"),
        ("a/wc3.bni", "[project]\ngame=../game/wc3\n[code]\nsources=.\n"),
        ("a/main.j", USE),
        ("b/wc3.bni", "[project]\ngame=../game/wc3\ngame=../game/ujapi\n[code]\nsources=.\n"),
        ("b/main.j", USE),
    ]);
    let patch = tmp.0.join("game/wc3/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", COMMON), ("Scripts\\Blizzard.j", BLIZZARD)]);
    let mut ws = init(&tmp.0);
    let raw = ws.take_reports();
    let r: Vec<(String, usize)> = raw
        .into_iter()
        .map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } => (id, diagnostics.len()),
            _ => unreachable!(),
        })
        .collect();
    let common = path_id(&patch.join("Scripts/common.j"));
    let blizzard = path_id(&patch.join("Scripts/Blizzard.j"));
    let ujapi = path_id(&tmp.0.join("game/ujapi/Scripts/common.j"));
    // Loaded once each, without diagnostics (Blizzard.j's unused local).
    for id in [&common, &blizzard, &ujapi] {
        let found: Vec<_> = r.iter().filter(|x| &x.0 == id).collect();
        assert_eq!(found, vec![&(id.clone(), 0)], "{r:?}");
        assert!(ws.is_game(id));
    }

    let definition = |file: &str, line: u32, ch: u32| -> Vec<String> {
        let id = path_id(&tmp.0.join(file));
        answer(&ws, QueryKind::Definition, &id, Position::new(line, ch), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    // `a` gets the game's common.j, `b` UJAPI's, which sits over it.
    assert_eq!(definition("a/main.j", 2, 10), vec![common.clone()]);
    assert_eq!(definition("b/main.j", 2, 10), vec![ujapi.clone()]);
    // Blizzard.j is the same file for both.
    assert_eq!(definition("a/main.j", 1, 10), vec![blizzard.clone()]);
    assert_eq!(definition("b/main.j", 1, 10), vec![blizzard.clone()]);
    // References of a project's function don't reach the other project.
    let refs = answer(&ws, QueryKind::References, &path_id(&tmp.0.join("a/main.j")), Position::new(0, 10), "");
    assert!(refs.locations.iter().all(|l| l.id.contains("/a/")), "{:?}", refs.locations);

    // A game function's uses are redirected (a hook), its file never
    // touched.
    let renamed = answer(&ws, QueryKind::Rename, &path_id(&tmp.0.join("a/main.j")), Position::new(1, 10), "Hooked");
    assert!(renamed.text.is_empty() && !renamed.locations.is_empty() && renamed.locations.iter().all(|l| l.id.contains("/a/")), "{renamed:?}");

    // Opened and closed, a game file stays one.
    ws.open(blizzard.clone(), Some(PathBuf::from(&blizzard)), Language::Jass, 1, BLIZZARD.into());
    ws.close(&blizzard);
    let r = reports(&mut ws);
    assert_eq!(r, vec![(blizzard.clone(), 0, 0, 0)]);
    assert!(ws.is_game(&blizzard));

    // Without game= the files leave.
    std::fs::write(tmp.0.join("a/wc3.bni"), "").unwrap();
    std::fs::write(tmp.0.join("b/wc3.bni"), "").unwrap();
    ws.disk_changed(&[tmp.0.join("a/wc3.bni")]);
    reports(&mut ws);
    assert!(ws.file(&common).is_none() && ws.file(&ujapi).is_none());
}

#[test]
fn ai_scripts_see_common_ai_and_map_scripts_blizzard_j() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const COMMON: &str = "native CreateTimer takes nothing returns timer\n";
    const BLIZZARD: &str = "function BJDebugMsg takes string msg returns nothing\nendfunction\n";
    const COMMON_AI: &str = "native GetUnitCountDone takes integer unitid returns integer\nfunction InitAI takes nothing returns nothing\n    call CreateTimer()\nendfunction\n";
    const CALLS: &str = "function F takes nothing returns nothing\n    call CreateTimer()\n    call BJDebugMsg(\"x\")\n    call InitAI()\nendfunction\n";

    let tmp = project("ws-game-ai", &[
        ("game/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/main.j", CALLS),
        ("p/ai/elf.ai", CALLS),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(
        &patch,
        &[("Scripts\\common.j", COMMON), ("Scripts\\Blizzard.j", BLIZZARD), ("Scripts\\common.ai", COMMON_AI)],
    );
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let in_game = |name: &str| path_id(&patch.join("Scripts").join(name));
    let definition = |id: &str, line: u32| -> Vec<String> {
        answer(&ws, QueryKind::Definition, id, Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    let main = path_id(&tmp.0.join("p/main.j"));
    let ai = path_id(&tmp.0.join("p/ai/elf.ai"));
    // A map script: common.j and Blizzard.j, not common.ai.
    assert_eq!(definition(&main, 1), vec![in_game("common.j")]);
    assert_eq!(definition(&main, 2), vec![in_game("Blizzard.j")]);
    assert!(definition(&main, 3).is_empty());
    // An AI script: common.j and common.ai, not Blizzard.j.
    assert_eq!(definition(&ai, 1), vec![in_game("common.j")]);
    assert!(definition(&ai, 2).is_empty());
    assert_eq!(definition(&ai, 3), vec![in_game("common.ai")]);
    // common.ai itself sees common.j.
    assert_eq!(definition(&in_game("common.ai"), 2), vec![in_game("common.j")]);
    assert!(ws.is_game(&in_game("common.ai")));
}

#[test]
fn an_ai_script_runs_on_its_own() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-ai-alone", &[
        ("wc3.bni", "[code]\nsources=.\n"),
        ("main.j", "function MapOnly takes nothing returns nothing\n    call Shared()\n    call AiOnly()\nendfunction\n"),
        ("lib.j", "function Shared takes nothing returns nothing\nendfunction\n"),
        ("elf.ai", "function AiOnly takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\n    call AiOnly()\n    call MapOnly()\n    call OtherAi()\nendfunction\n"),
        ("orc.ai", "function OtherAi takes nothing returns nothing\nendfunction\nfunction AiOnly takes nothing returns nothing\nendfunction\n"),
    ]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let definition = |file: &str, line: u32| -> Vec<String> {
        answer(&ws, QueryKind::Definition, &id(file), Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    // Map scripts see each other, not AI scripts.
    assert_eq!(definition("main.j", 1), vec![id("lib.j")]);
    assert!(definition("main.j", 2).is_empty());
    // An AI script sees itself only: its own AiOnly, not orc.ai's.
    assert_eq!(definition("elf.ai", 3), vec![id("elf.ai")]);
    assert!(definition("elf.ai", 4).is_empty());
    assert!(definition("elf.ai", 5).is_empty());
    // References of an AI script's function stay in it.
    let refs = answer(&ws, QueryKind::References, &id("elf.ai"), Position::new(0, 10), "");
    assert!(refs.locations.iter().all(|l| l.id == id("elf.ai")), "{:?}", refs.locations);
    assert_eq!(refs.locations.len(), 2);
}

/// Strict JASS (compiled code: the `war3map.j` a build made, a
/// `// @jass.strict=1` file) is a whole program, with nothing to import: it sees the game's
/// files only, not its project's, and no file of the project sees it.
#[test]
fn a_strict_file_sees_only_the_game() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const COMMON: &str = "native CreateTimer takes nothing returns timer\n";
    let tmp = project("ws-strict-alone", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[code]\nsources=src,build\n"),
        ("src/lib.j", "function Shared takes nothing returns nothing\n    call Built()\nendfunction\n"),
        ("build/war3map.j", "function Built takes nothing returns nothing\n    call CreateTimer()\n    call Shared()\nendfunction\n"),
        ("src/check.j", "// @jass.strict=1\nfunction Own takes nothing returns nothing\n    call Shared()\nendfunction\n"),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", COMMON)]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let definition = |file: &str, line: u32| -> Vec<String> {
        answer(&ws, QueryKind::Definition, &id(file), Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    // The game's, yes; a neighbour's, no.
    assert_eq!(definition("build/war3map.j", 1), vec![path_id(&patch.join("Scripts").join("common.j"))]);
    assert!(definition("build/war3map.j", 2).is_empty());
    assert!(definition("src/check.j", 2).is_empty());
    // Nor does a neighbour see it.
    assert!(definition("src/lib.j", 1).is_empty());
}

#[test]
fn game_folders_are_watched_and_reread() {
    let tmp = project("ws-game-watch", &[
        ("game/Maps/README", ""),
        ("over/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\ngame=../over\n[code]\nsources=.\n"),
        ("p/main.j", OK),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", "native A takes nothing returns nothing\n")]);
    let mut ws = init(&tmp.0.join("p"));
    reports(&mut ws);
    let in_mpq = path_id(&patch.join("Scripts/common.j"));
    assert!(ws.watch_paths().contains(&tmp.0.join("game")));
    assert!(ws.watch_paths().contains(&tmp.0.join("over")));

    // The archive is saved again: common.j is read again.
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", "native B takes nothing returns nothing\n")]);
    ws.disk_changed(std::slice::from_ref(&patch));
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["game/War3Patch.mpq/Scripts/common.j"]);
    assert!(ws.file(&in_mpq).unwrap().0.text.contains("native B"));

    // A loose common.j in a folder above replaces it.
    let loose = tmp.0.join("over/Scripts/common.j");
    std::fs::create_dir_all(loose.parent().unwrap()).unwrap();
    std::fs::write(&loose, "native C takes nothing returns nothing\n").unwrap();
    ws.disk_changed(std::slice::from_ref(&loose));
    assert_eq!(
        names(&tmp.0, &reports(&mut ws)),
        vec!["game/War3Patch.mpq/Scripts/common.j", "over/Scripts/common.j"]
    );
    assert!(ws.file(&in_mpq).is_none());
    assert!(ws.is_game(&path_id(&loose)));

    // Edited, then deleted: back to the archive's.
    std::fs::write(&loose, "native D takes nothing returns nothing\n").unwrap();
    ws.disk_changed(std::slice::from_ref(&loose));
    reports(&mut ws);
    assert!(ws.file(&path_id(&loose)).unwrap().0.text.contains("native D"));
    std::fs::remove_file(&loose).unwrap();
    ws.disk_changed(std::slice::from_ref(&loose));
    reports(&mut ws);
    assert!(ws.file(&path_id(&loose)).is_none());
    assert!(ws.file(&in_mpq).unwrap().0.text.contains("native B"));

    // Anything else in a game folder doesn't reload it.
    ws.disk_changed(&[tmp.0.join("game/Maps/A.w3x")]);
    assert!(reports(&mut ws).is_empty());
}

#[test]
fn one_file_per_game_path_whichever_project_led_there() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-game-one", &[
        ("game/Scripts/common.j", "constant integer STATE = 1\n"),
        ("game/Scripts/Blizzard.j", "function BJ takes nothing returns integer\n    return STATE\nendfunction\n"),
        ("ujapi/Scripts/COMMON.J", "constant integer STATE = 2\n"),
        ("noblizz/Scripts/blizzard.j", ""),
        ("a/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("a/main.j", "function F takes nothing returns nothing\n    call BJ()\nendfunction\n"),
        ("b/wc3.bni", "[project]\ngame=../game\ngame=../ujapi\n[code]\nsources=.\n"),
        ("b/main.j", "function F takes nothing returns nothing\n    call BJ()\nendfunction\n"),
        ("c/wc3.bni", "[project]\ngame=../game\ngame=../noblizz\n[code]\nsources=.\n"),
        ("c/main.j", "function F takes nothing returns nothing\n    call BJ()\nendfunction\n"),
    ]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let definition = |file: &str, line: u32, ch: u32| -> Vec<String> {
        answer(&ws, QueryKind::Definition, &id(file), Position::new(line, ch), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    let blizzard = "game/Scripts/Blizzard.j";
    // Opened on its own: Blizzard.j sees one common.j.
    assert_eq!(definition(blizzard, 1, 12).len(), 1);
    // Reached from b: b's common.j (UJAPI's, any case).
    assert_eq!(definition("b/main.j", 1, 10), vec![id(blizzard)]);
    assert_eq!(definition(blizzard, 1, 12), vec![id("ujapi/Scripts/COMMON.J")]);
    // Reached from a: the game's.
    assert_eq!(definition("a/main.j", 1, 10), vec![id(blizzard)]);
    assert_eq!(definition(blizzard, 1, 12), vec![id("game/Scripts/common.j")]);
    // An empty blizzard.j above it takes Blizzard.j's functions away.
    assert!(definition("c/main.j", 1, 10).is_empty());
    assert!(ws.is_game(&id("noblizz/Scripts/blizzard.j")));
}

#[test]
fn a_maps_own_blizzard_j_replaces_the_games_for_that_map() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const CALLS: &str = "function F takes nothing returns nothing\n    call Stock()\n    call Optimized()\n    call N()\nendfunction\n";
    let tmp = project("ws-map-blizzard", &[
        ("game/Scripts/common.j", "native N takes nothing returns nothing\n"),
        ("game/Scripts/Blizzard.j", "function Stock takes nothing returns nothing\nendfunction\n"),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/main.j", CALLS),
    ]);
    let a = tmp.0.join("p/A.w3x");
    crate::map::tests::make_map(&a, &[
        ("war3map.j", CALLS),
        ("scripts\\BLIZZARD.J", "function Optimized takes nothing returns nothing\n    local integer unused\n    call N()\nendfunction\n"),
    ]);
    crate::map::tests::make_map(&tmp.0.join("p/B.w3x"), &[("war3map.j", CALLS)]);
    let mut ws = init(&tmp.0.join("p"));
    let raw = ws.take_reports();
    let own = path_id(&a.join("scripts/BLIZZARD.J"));
    let quiet = raw.iter().any(|m| matches!(m, ServerMsg::File { id, diagnostics, .. } if *id == own && diagnostics.is_empty()));
    assert!(quiet, "the map's Blizzard.j is reported without diagnostics");
    assert!(ws.is_map_script(&own));

    let definition = |file: &Path, line: u32| -> Vec<String> {
        answer(&ws, QueryKind::Definition, &path_id(file), Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    let stock = path_id(&tmp.0.join("game/Scripts/Blizzard.j"));
    let common = path_id(&tmp.0.join("game/Scripts/common.j"));
    // In map A: its own Blizzard.j, not the game's.
    assert!(definition(&a.join("war3map.j"), 1).is_empty());
    assert_eq!(definition(&a.join("war3map.j"), 2), vec![own.clone()]);
    assert_eq!(definition(&a.join("war3map.j"), 3), vec![common.clone()]);
    // Map B and the project's own files: the game's, never A's.
    for file in [tmp.0.join("p/B.w3x/war3map.j"), tmp.0.join("p/main.j")] {
        assert_eq!(definition(&file, 1), vec![stock.clone()], "{}", file.display());
        assert!(definition(&file, 2).is_empty(), "{}", file.display());
    }
    // The map's Blizzard.j sees common.j.
    assert_eq!(definition(Path::new(&own), 2), vec![common]);
}

#[test]
fn game_folders_of_a_file() {
    let tmp = project(
        "ws-game-folders",
        &[("p/wc3.bni", "[project]\ngame=wc3\ngame=ujapi\n[code]\nsources=maps/*.w3x,src\n"), ("p/wc3/x", "")],
    );
    let mut ws = Workspace::default();
    let p = tmp.0.join("p");
    let both = vec![p.join("wc3"), p.join("ujapi")];
    // Every game folder, in order; in a map of the project too.
    assert_eq!(ws.game_folders(&p.join("maps/a.w3x/war3map.w3u")), both);
    assert_eq!(ws.game_folders(&p.join("src/war3map.w3a")), both);
    // Below the manifest but not in `sources`: still the project's, as a
    // map next to its `wc3.bni` is.
    assert_eq!(ws.game_folders(&p.join("war3map.w3a")), both);
    assert_eq!(ws.game_folders(&p.join("other.w3x/war3map.w3a")), both);
    // No `wc3.bni` above: no game.
    assert_eq!(ws.game_folders(&tmp.0.join("war3map.w3u")), Vec::<PathBuf>::new());
}

#[test]
fn object_data_files_are_not_analyzed() {
    // Binary object data in the project's sources isn't text: nothing to
    // report for it.
    let tmp = project("ws-objects", &[("wc3.bni", "[code]\nsources=.\n"), ("war3map.w3a", "\u{3}\0\0\0garbage"), ("a.j", OK)]);
    let mut ws = init(&tmp.0);
    assert_eq!(names(&tmp.0, &reports(&mut ws)), vec!["a.j", "wc3.bni"]);
}

#[test]
fn object_text_is_checked_with_its_projects_game() {
    let meta = "C;X1;Y1;K\"ID\"\nC;X2;K\"type\"\nC;X3;K\"field\"\nC;X1;Y2;K\"umvs\"\nC;X2;K\"int\"\nC;X3;K\"Speed\"\n";
    let tmp = project(
        "ws-object-text",
        &[
            ("p/wc3.bni", "[project]\ngame=wc3\n[code]\nsources=src\n[lint]\nobject-value-range=off\n"),
            ("p/wc3/Units/UnitMetaData.slk", meta),
        ],
    );
    let p = tmp.0.join("p");
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    // The editor's text form of src/war3map.w3u: its id is the text's,
    // its path the file's.
    let text = "[w3u]\nversion=2\n[hfoo]\numvs=1.5\n";
    ws.open("wc3obj:/x".into(), Some(p.join("src/war3map.w3u")), Language::Bni, 1, text.into());
    let found: Vec<_> = ws
        .take_reports()
        .into_iter()
        .filter_map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } if id == "wc3obj:/x" => Some(diagnostics),
            _ => None,
        })
        .flatten()
        .map(|d| (d.rule, d.range.start.line))
        .collect();
    assert_eq!(found, vec![("object-value-type", 3)]);

    // Below the manifest but outside `sources`: still the project's game.
    ws.open("wc3obj:/y".into(), Some(p.join("war3map.w3u")), Language::Bni, 1, text.into());
    let found = ws.take_reports().into_iter().any(|m| matches!(m, ServerMsg::File { id, diagnostics, .. } if id == "wc3obj:/y" && !diagnostics.is_empty()));
    assert!(found);
    // No `wc3.bni` above: no game, no checks.
    ws.open("wc3obj:/z".into(), Some(tmp.0.join("war3map.w3u")), Language::Bni, 1, text.into());
    let found = ws.take_reports().into_iter().any(|m| matches!(m, ServerMsg::File { id, diagnostics, .. } if id == "wc3obj:/z" && !diagnostics.is_empty()));
    assert!(!found);
}

#[test]
fn hover_on_an_object_field() {
    let meta = "C;X1;Y1;K\"ID\"\nC;X2;K\"type\"\nC;X3;K\"field\"\nC;X1;Y2;K\"umvs\"\nC;X2;K\"int\"\nC;X3;K\"Speed\"\n";
    let tmp = project("ws-object-hover", &[("p/wc3.bni", "[project]\ngame=wc3\n[code]\nsources=src\n"), ("p/wc3/Units/UnitMetaData.slk", meta)]);
    let mut ws = init(&tmp.0);
    ws.open("wc3obj:/x".into(), Some(tmp.0.join("p/src/war3map.w3u")), Language::Bni, 1, "[w3u]\nversion=2\n[hfoo]\numvs=1\n".into());
    ws.take_reports();
    let answer = crate::index::answer(&ws, crate::index::QueryKind::Hover, "wc3obj:/x", crate::document::Position::new(3, 1), "");
    assert_eq!(answer.text, "**Speed** `umvs`\n\n`int`: a whole number");
}

#[test]
fn a_root_replaces_the_games_scripts_like_any_file() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const CALLS: &str = "function F takes nothing returns nothing\n    call Stock()\n    call Ours()\n    call N()\nendfunction\n";
    let tmp = project("ws-root-scripts", &[
        ("game/Scripts/common.j", "native N takes nothing returns nothing\n"),
        ("game/Scripts/Blizzard.j", "function Stock takes nothing returns nothing\nendfunction\n"),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=src\n[map]\nroot=map\n"),
        ("p/map/scripts/BLIZZARD.J", "function Ours takes nothing returns nothing\nendfunction\n"),
        ("p/src/main.j", CALLS),
    ]);
    let mut ws = init(&tmp.0.join("p"));
    reports(&mut ws);
    let ours = path_id(&tmp.0.join("p/map/scripts/BLIZZARD.J"));
    let common = path_id(&tmp.0.join("game/Scripts/common.j"));
    assert!(ws.is_game(&ours), "the root's Blizzard.j is the project's game script");
    assert!(!ws.is_game(&path_id(&tmp.0.join("game/Scripts/Blizzard.j"))));
    let main = path_id(&tmp.0.join("p/src/main.j"));
    let definition = |ws: &Workspace, line: u32| -> Vec<String> {
        answer(ws, QueryKind::Definition, &main, Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    assert!(definition(&ws, 1).is_empty(), "the game's Blizzard.j is shadowed");
    assert_eq!(definition(&ws, 2), vec![ours.clone()]);
    assert_eq!(definition(&ws, 3), vec![common]);

    // Deleted from the root: the game's comes back.
    std::fs::remove_file(tmp.0.join("p/map/scripts/BLIZZARD.J")).unwrap();
    ws.disk_changed(&[tmp.0.join("p/map/scripts/BLIZZARD.J")]);
    reports(&mut ws);
    assert!(ws.is_game(&path_id(&tmp.0.join("game/Scripts/Blizzard.j"))));
    assert_eq!(definition(&ws, 1), vec![path_id(&tmp.0.join("game/Scripts/Blizzard.j"))]);
}

#[test]
fn a_map_in_the_roots_goes_through_the_whole_chain_any_other_stands_alone() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const CALLS: &str = "function F takes nothing returns nothing\n    call Stock()\n    call Base()\n    call Kept()\n    call N()\n    call M()\nendfunction\n";
    let tmp = project("ws-root-map", &[
        ("game/Scripts/common.j", "native N takes nothing returns nothing\n"),
        ("game/Scripts/Blizzard.j", "function Stock takes nothing returns nothing\nendfunction\n"),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=src,kept\n[map]\nroot=base.w3x\nroot=map\n"),
        ("p/map/README", ""),
        ("p/src/main.j", CALLS),
    ]);
    let base = tmp.0.join("p/base.w3x");
    crate::map::tests::make_map(&base, &[
        ("war3map.j", CALLS),
        ("Scripts\\Blizzard.j", "function Base takes nothing returns nothing\nendfunction\n"),
    ]);
    std::fs::create_dir_all(tmp.0.join("p/kept")).unwrap();
    let kept = tmp.0.join("p/kept/Old.w3x");
    crate::map::tests::make_map(&kept, &[
        ("war3map.j", CALLS),
        ("Scripts\\Blizzard.j", "function Kept takes nothing returns nothing\nendfunction\n"),
        ("Scripts\\common.j", "native M takes nothing returns nothing\n"),
    ]);
    let mut ws = init(&tmp.0.join("p"));
    reports(&mut ws);
    let base_blizzard = path_id(&base.join("Scripts/Blizzard.j"));
    let kept_blizzard = path_id(&kept.join("Scripts/Blizzard.j"));
    let kept_common = path_id(&kept.join("Scripts/common.j"));
    let definition = |ws: &Workspace, file: &Path, line: u32| -> Vec<String> {
        answer(ws, QueryKind::Definition, &path_id(file), Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    // The root map's Blizzard.j is the project's: every file sees it,
    // the code in src and the root map's own script alike.
    assert!(ws.is_game(&base_blizzard));
    assert!(!ws.is_map_script(&base_blizzard));
    for file in [tmp.0.join("p/src/main.j"), base.join("war3map.j")] {
        assert!(definition(&ws, &file, 1).is_empty(), "{}", file.display());
        assert_eq!(definition(&ws, &file, 2), vec![base_blizzard.clone()], "{}", file.display());
        assert!(definition(&ws, &file, 3).is_empty(), "{}", file.display());
    }
    // A map that isn't a root: the game, then the map itself. Its own
    // Blizzard.j and common.j replace the game's for its scripts only.
    assert!(ws.is_map_script(&kept_blizzard) && ws.is_map_script(&kept_common));
    let old = kept.join("war3map.j");
    assert!(definition(&ws, &old, 1).is_empty());
    assert!(definition(&ws, &old, 2).is_empty(), "the root map isn't in its chain");
    assert_eq!(definition(&ws, &old, 3), vec![kept_blizzard]);
    assert!(definition(&ws, &old, 4).is_empty(), "its common.j replaces the game's");
    assert_eq!(definition(&ws, &old, 5), vec![kept_common]);
    assert!(definition(&ws, &tmp.0.join("p/src/main.j"), 5).is_empty());

    // Lookups for other files follow the same two rules.
    let game = vec![tmp.0.join("game")];
    let lookup = ws.lookup(&kept.join("war3map.w3r"));
    assert_eq!((lookup.game, lookup.roots), (game.clone(), vec![kept.clone()]));
    let full = vec![base.clone(), tmp.0.join("p/map")];
    let lookup = ws.lookup(&base.join("war3map.w3r"));
    assert_eq!((lookup.game.clone(), lookup.roots.clone()), (game.clone(), full.clone()));
    let lookup = ws.lookup(&tmp.0.join("p/map/war3map.w3r"));
    assert_eq!((lookup.game.clone(), lookup.roots.clone()), (game.clone(), full));
    // A map the project doesn't name at all, only opened: the short chain.
    let other = tmp.0.join("p/other/Other.W3M");
    let lookup = ws.lookup(&other.join("war3map.w3r"));
    assert_eq!((lookup.game, lookup.roots), (game, vec![other]));
}

/// A map no project takes in (a copy in `.backup`), opened to look at: its
/// code and the project's see nothing of each other, and opening or
/// closing it checks none of the project's files again.
#[test]
fn a_map_kept_aside_and_the_project_see_nothing_of_each_other() {
    let tmp = project("ws-apart", &[
        ("game/Scripts/common.j", "native N takes nothing returns nothing\n"),
        ("game/Scripts/Blizzard.j", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=src\n"),
        ("p/src/main.j", "function Mine takes nothing returns nothing\n    call Theirs()\nendfunction\nfunction Same takes integer i returns nothing\n    call Same(1)\nendfunction\n"),
    ]);
    std::fs::create_dir_all(tmp.0.join("p/.backup")).unwrap();
    let map = tmp.0.join("p/.backup/Old.w3x");
    let theirs = "function Theirs takes nothing returns nothing\n    call Mine()\nendfunction\nfunction Same takes nothing returns nothing\n    call Same()\nendfunction\n";
    crate::map::tests::make_map(&map, &[("old.j", theirs)]);
    let mut ws = init(&tmp.0.join("p"));
    let said = |out: &[ServerMsg], end: &str| -> Option<Vec<String>> {
        out.iter().find_map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } if id.ends_with(end) => Some(diagnostics.iter().filter(|d| d.level == parser_rs::Level::Error).map(|d| d.message.clone()).collect()),
            _ => None,
        })
    };
    let first = said(&ws.take_reports(), "main.j").expect("read");
    assert!(first.len() == 1 && first[0].contains("'Theirs' is declared nowhere"), "{first:?}");
    let file = map.join("old.j");
    ws.open(path_id(&file), Some(file.clone()), Language::Jass, 1, theirs.into());
    let out = ws.take_reports();
    let its = said(&out, "old.j").expect("opened");
    assert!(its.len() == 1 && its[0].contains("'Mine' is declared nowhere"), "{its:?}");
    assert_eq!(said(&out, "main.j"), None);
    ws.close(&path_id(&file));
    assert_eq!(said(&ws.take_reports(), "main.j"), None);
}

#[test]
fn terrain_text_counts_its_files_points_until_the_file_changes() {
    use w3e_rs::{Point, Rawcode, Terrain, Version, ZERO_HEIGHT};
    let tmp = project("ws-terrain-usage", &[("p/wc3.bni", "[map]\nroot=map\n"), ("p/map/README", "")]);
    let path = tmp.0.join("p/map/war3map.w3e");
    let file = |grass: usize| {
        let v = Version::of(11);
        let points = (0..4)
            .map(|i| {
                let mut p = Point { height: ZERO_HEIGHT, layer: 0xF0, ..Point::default() };
                p.set_texture(v, u16::from(i < grass));
                p
            })
            .collect();
        let t = Terrain {
            version: 11,
            tileset: b'L',
            custom_tilesets: 0,
            ground: vec![Rawcode(*b"Ldrt"), Rawcode(*b"Lgrs")],
            cliffs: vec![],
            width: 2,
            height: 2,
            offset_x: 0.0,
            offset_y: 0.0,
            points,
        };
        t.to_bytes().unwrap()
    };
    std::fs::write(&path, file(1)).unwrap();
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let text = String::from_utf8(crate::terrain::convert(crate::objects::TO_TEXT, &path.to_string_lossy(), &file(1)).unwrap()).unwrap();
    ws.open("wc3obj:/t".into(), Some(path.clone()), Language::Bni, 1, text);
    ws.take_reports();
    let usage = |ws: &Workspace| ws.names_text("wc3obj:/t").and_then(|(_, _, u)| u.cloned()).unwrap();
    assert_eq!(usage(&ws).ground, [3, 1]);

    // Saved again with more grass: counted again once the disk says so.
    std::fs::write(&path, file(3)).unwrap();
    ws.take_reports();
    assert_eq!(usage(&ws).ground, [3, 1], "the cache answers until the change is reported");
    ws.disk_changed(std::slice::from_ref(&path));
    ws.take_reports();
    assert_eq!(usage(&ws).ground, [1, 3]);
}

#[test]
fn a_roots_custom_script_is_code_of_the_project() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-wct", &[
        ("p/wc3.bni", "[code]\nsources=src\n[map]\nroot=map\nroot=base.w3x\n"),
        ("p/map/README", ""),
        ("p/src/main.j", "function F takes nothing returns nothing\n    call Helper()\n    call FromBase()\nendfunction\n"),
    ]);
    let wct = |name: &str| {
        wct_rs::CustomText {
            version: 1,
            header: wct_rs::Code::new(format!("function {name} takes nothing returns nothing\r\nendfunction\r\n").as_bytes()),
            ..wct_rs::CustomText::default()
        }
        .to_bytes()
        .unwrap()
    };
    let disk = tmp.0.join("p/map/war3map.wct");
    std::fs::write(&disk, wct("Helper")).unwrap();
    let base = tmp.0.join("p/base.w3x");
    crate::map::tests::make_map_bytes(&base, &[("war3map.wct", wct("FromBase"))]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let main = path_id(&tmp.0.join("p/src/main.j"));
    let definition = |ws: &Workspace, line: u32| -> Vec<String> {
        answer(ws, QueryKind::Definition, &main, Position::new(line, 10), "")
            .locations
            .into_iter()
            .map(|l| l.id)
            .collect()
    };
    // Both custom scripts are in the model, as JASS.
    assert_eq!(definition(&ws, 1), vec![path_id(&disk)]);
    assert_eq!(definition(&ws, 2), vec![path_id(&base.join("war3map.wct"))]);
    assert!(ws.file(&path_id(&disk)).unwrap().0.text.starts_with("// @wct version=1\n"));

    // Opened as text: the text stands for the file, once.
    let text = ws.file(&path_id(&disk)).unwrap().0.text.clone().replace("Helper", "Helper2");
    ws.open("wc3obj:/w".into(), Some(disk.clone()), Language::Jass, 1, text);
    reports(&mut ws);
    assert!(ws.file(&path_id(&disk)).is_none());
    assert!(definition(&ws, 1).is_empty(), "the open text renamed it");
    ws.disk_changed(std::slice::from_ref(&disk));
    reports(&mut ws);
    assert!(ws.file(&path_id(&disk)).is_none(), "the disk doesn't bring it back while open");
    // Closed: back to the file.
    ws.close("wc3obj:/w");
    reports(&mut ws);
    assert_eq!(definition(&ws, 1), vec![path_id(&disk)]);
    assert!(ws.file("wc3obj:/w").is_none());

    // Open before its project is loaded (VS Code started with it open):
    // in the model once too; deleted and closed, it's gone.
    let text = ws.file(&path_id(&disk)).unwrap().0.text.clone();
    let mut ws = Workspace::default();
    ws.open("wc3obj:/w".into(), Some(disk.clone()), Language::Jass, 1, text);
    ws.set_roots(vec![tmp.0.clone()]);
    reports(&mut ws);
    assert!(ws.file(&path_id(&disk)).is_none(), "the text stands for it");
    assert_eq!(definition(&ws, 1), vec!["wc3obj:/w".to_string()]);
    std::fs::remove_file(&disk).unwrap();
    ws.disk_changed(std::slice::from_ref(&disk));
    ws.close("wc3obj:/w");
    reports(&mut ws);
    assert!(ws.file(&path_id(&disk)).is_none() && ws.file("wc3obj:/w").is_none());
    assert!(definition(&ws, 1).is_empty());
}

#[test]
fn names_are_checked_across_the_project() {
    const COMMON: &str = "type unit extends handle\nnative KillUnit takes unit u returns nothing\n";
    let tmp = project("ws-names", &[
        ("game/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/a.j", "function Helper takes integer n returns nothing\nendfunction\n"),
        ("p/b.j", "function F\n    Helper(1, 2)\n    Missing()\n    KillUnit(null)\nendfunction\n"),
    ]);
    crate::map::tests::make_map(&tmp.0.join("game/War3Patch.mpq"), &[("Scripts\\common.j", COMMON)]);
    let mut ws = init(&tmp.0);
    let b = path_id(&tmp.0.join("p/b.j"));
    let messages = |ws: &mut Workspace| -> HashMap<String, Vec<String>> {
        ws.take_reports()
            .into_iter()
            .map(|m| match m {
                ServerMsg::File { id, diagnostics, .. } => (id, used(diagnostics).into_iter().map(|d| format!("{}: {}", d.rule, d.message)).collect()),
                _ => unreachable!(),
            })
            .collect()
    };
    let r = messages(&mut ws);
    // Helper of a.j, KillUnit of the game's common.j; Missing nowhere.
    assert_eq!(
        r[&b],
        ["argument-count: 'Helper' takes 1 argument, not 2", "unknown-name: the function 'Missing' is declared nowhere"],
        "{r:?}"
    );
    // a.j changes: b.j is checked again and reported, its text unchanged.
    let a = path_id(&tmp.0.join("p/a.j"));
    ws.open(a.clone(), Some(tmp.0.join("p/a.j")), Language::Jass, 2, "function Helper takes integer n, integer m returns nothing\nendfunction\nfunction Missing\nendfunction\n".into());
    let r = messages(&mut ws);
    assert_eq!(r.get(&b), Some(&Vec::new()), "{r:?}");
    // A change that declares nothing new reports a.j alone.
    ws.open(a.clone(), Some(tmp.0.join("p/a.j")), Language::Jass, 3, "function Helper takes integer n, integer m returns nothing\n    KillUnit(null)\n    KillUnit(null)\nendfunction\nfunction Missing\nendfunction\n".into());
    let r = messages(&mut ws);
    assert_eq!(r.keys().collect::<Vec<_>>(), [&a], "{r:?}");
}

#[test]
fn names_are_not_checked_without_the_games_common_j() {
    let tmp = project("ws-names-none", &[("p/wc3.bni", "[code]\nsources=.\n"), ("p/b.j", "function F\n    Missing()\nendfunction\n")]);
    let mut ws = init(&tmp.0);
    for m in ws.take_reports() {
        let ServerMsg::File { diagnostics, .. } = m else { unreachable!() };
        assert!(!diagnostics.iter().any(|d| d.rule == parser_rs::rule::UNKNOWN_NAME), "{diagnostics:?}");
    }
}

#[test]
fn frame_files_link_to_each_other_and_the_games() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const TOC: &str = "UI\\FrameDef\\GlobalStrings.fdf\r\nUI\\FrameDef\\UI\\Dialog.fdf\r\n";
    const STRINGS: &str = "StringList {\n    OK \"Okay\",\n}\n";
    const DIALOG: &str = "IncludeFile \"UI\\FrameDef\\UI\\Templates.fdf\",\nFrame \"BACKDROP\" \"Dialog\" {\n}\n";
    const TEMPLATES: &str = "Frame \"GLUETEXTBUTTON\" \"ButtonTemplate\" {\n    Width 0.1,\n}\n";
    const MINE: &str = concat!(
        "IncludeFile \"UI\\FrameDef\\UI\\Templates.fdf\",\n",
        "Frame \"GLUETEXTBUTTON\" \"MyButton\" INHERITS \"ButtonTemplate\" {\n",
        "    Text \"OK\",\n",
        "    ControlBackdrop \"MyBack\",\n",
        "    Frame \"BACKDROP\" \"MyBack\" INHERITS \"Nope\" {\n",
        "    }\n",
        "}\n",
    );
    let tmp = project("ws-fdf", &[("game/README", ""), ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"), ("p/UI/FrameDef/My.fdf", MINE)]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[
        ("UI\\FrameDef\\FrameDef.toc", TOC),
        ("UI\\FrameDef\\GlobalStrings.fdf", STRINGS),
        ("UI\\FrameDef\\UI\\Dialog.fdf", DIALOG),
        ("UI\\FrameDef\\UI\\Templates.fdf", TEMPLATES),
        ("UI\\FrameDef\\UI\\Unlisted.fdf", "Frame \"TEXT\" \"OtherTemplate\" {\n}\n"),
    ]);
    let mut ws = init(&tmp.0);
    let reported = reports(&mut ws);
    let in_game = |name: &str| path_id(&patch.join(name));
    let mine = path_id(&tmp.0.join("p/UI/FrameDef/My.fdf"));
    // The game's: the listed ones and what they include, and the others
    // under UI\FrameDef too (a map's file may include one the list doesn't).
    for name in ["UI/FrameDef/GlobalStrings.fdf", "UI/FrameDef/UI/Dialog.fdf", "UI/FrameDef/UI/Templates.fdf", "UI/FrameDef/UI/Unlisted.fdf"] {
        assert!(ws.is_game(&in_game(name)), "{name}");
    }
    // One problem: the frame inherited that's declared nowhere.
    assert_eq!(reported.iter().find(|r| r.0 == mine).map(|r| r.2), Some(1), "{reported:?}");
    let ask = |kind: QueryKind, line: u32, character: u32| answer(&ws, kind, &mine, Position::new(line, character), "");
    let ids = |a: crate::index::Answer| a.locations.into_iter().map(|l| (l.id, l.range.start.line, l.range.start.character)).collect::<Vec<_>>();
    // INHERITS "ButtonTemplate" → the game's template; Text "OK" → its key.
    assert_eq!(ids(ask(QueryKind::Definition, 1, 50)), [(in_game("UI/FrameDef/UI/Templates.fdf"), 0, 24)]);
    assert_eq!(ids(ask(QueryKind::Definition, 2, 11)), [(in_game("UI/FrameDef/GlobalStrings.fdf"), 1, 4)]);
    // A frame of the file: its declaration, its references.
    assert_eq!(ids(ask(QueryKind::References, 3, 22)), [(mine.clone(), 3, 21), (mine.clone(), 4, 22)]);
    assert!(ask(QueryKind::Hover, 3, 22).text.contains("Frame \"BACKDROP\" \"MyBack\""));
    // A string that names nothing: no hover.
    assert_eq!(ask(QueryKind::Hover, 4, 41).text, "");
    // The outline: the frames, a child in its parent.
    let outline: Vec<(String, String)> = ask(QueryKind::DocumentSymbols, 0, 0).locations.into_iter().map(|l| (l.name, l.container)).collect();
    assert_eq!(outline, [("MyButton".to_string(), String::new()), ("MyBack".to_string(), "MyButton".to_string())]);
    // IncludeFile's path → the game's file.
    assert_eq!(ids(ask(QueryKind::PathLinks, 0, 0)), [(in_game("UI/FrameDef/UI/Templates.fdf"), 0, 13)]);
    // Renaming the file's own frame renames its uses; the game's can't be.
    let renamed = answer(&ws, QueryKind::Rename, &mine, Position::new(3, 22), "MyBackdrop");
    assert_eq!(renamed.text, "");
    assert_eq!(renamed.locations.len(), 2);
    assert!(!answer(&ws, QueryKind::Rename, &mine, Position::new(1, 50), "Other").text.is_empty());
    // In a string: every frame and key, once, replacing the string's text.
    let completion = ask(QueryKind::Completion, 1, 46);
    let names: Vec<&str> = completion.locations.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["ButtonTemplate", "Dialog", "MyBack", "MyButton", "OK", "OtherTemplate"]);
    let r = completion.locations[0].range;
    assert_eq!((r.start.line, r.start.character, r.end.character), (1, 44, 58));
    // Not in a string, or in a comment: nothing.
    assert!(ask(QueryKind::Completion, 1, 2).locations.is_empty());
}

#[test]
fn code_strings_name_frames_by_their_text() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const TOC: &str = "UI\\FrameDef\\UI\\Templates.fdf\r\n";
    const TEMPLATES: &str = "Frame \"GLUETEXTBUTTON\" \"ButtonTemplate\" {\n}\nStringList {\n    ACCEPT \"Accept\",\n}\n";
    const MINE: &str = "Frame \"BACKDROP\" \"MyBack\" {\n}\n";
    const MAIN: &str = concat!(
        "function F takes nothing returns nothing\n",
        "    call Make(\"ButtonTemplate\", Other(\"MyBack\"))\n",
        "    call Print(\"MyBack is a frame\", \"\")\n",
        "endfunction\n",
        "//! zinc\n",
        "library L { function G() { Make(\"MyBack\"); } }\n",
        "//! endzinc\n",
    );
    let tmp = project("ws-code-frames", &[
        ("game/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/UI/FrameDef/My.fdf", MINE),
        ("p/main.j", &format!("// vJASS\n{MAIN}")),
        ("p/z.zn", "library Z { function H() { Make(\"MyBack\"); } }\n"),
        ("p/a.lua", "local f = Make('ACCEPT', \"MyBack\")\n"),
        ("p/b.as", "void H() { Make(\"ButtonTemplate\"); }\n"),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("UI\\FrameDef\\FrameDef.toc", TOC), ("UI\\FrameDef\\UI\\Templates.fdf", TEMPLATES)]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let file = |name: &str| path_id(&tmp.0.join("p").join(name));
    let templates = path_id(&patch.join("UI/FrameDef/UI/Templates.fdf"));
    let ids = |a: crate::index::Answer| a.locations.into_iter().map(|l| (l.id, l.range.start.line, l.range.start.character)).collect::<Vec<_>>();
    let def = |ws: &Workspace, name: &str, line: u32, character: u32| ids(answer(ws, QueryKind::Definition, &file(name), Position::new(line, character), ""));
    // Any string whose text is a name, whatever it's passed to, in every language.
    assert_eq!(def(&ws, "main.j", 2, 18), [(templates.clone(), 0, 24)]);
    assert_eq!(def(&ws, "main.j", 2, 42), [(file("UI/FrameDef/My.fdf"), 0, 18)]);
    assert_eq!(def(&ws, "main.j", 6, 34), [(file("UI/FrameDef/My.fdf"), 0, 18)]);
    assert_eq!(def(&ws, "z.zn", 0, 33), [(file("UI/FrameDef/My.fdf"), 0, 18)]);
    assert_eq!(def(&ws, "a.lua", 0, 17), [(templates.clone(), 3, 4)]);
    assert_eq!(def(&ws, "a.lua", 0, 28), [(file("UI/FrameDef/My.fdf"), 0, 18)]);
    assert_eq!(def(&ws, "b.as", 0, 19), [(templates.clone(), 0, 24)]);
    // A string that isn't a name: nothing.
    assert!(def(&ws, "main.j", 3, 18).is_empty());
    // From the frame: every use, renamed with it.
    let uses = ids(answer(&ws, QueryKind::References, &file("UI/FrameDef/My.fdf"), Position::new(0, 20), ""));
    assert_eq!(uses.len(), 5, "{uses:?}");
    let renamed = answer(&ws, QueryKind::Rename, &file("UI/FrameDef/My.fdf"), Position::new(0, 20), "MyBackdrop");
    assert_eq!((renamed.text.as_str(), renamed.locations.len()), ("", 5));
    // In any string of code: every frame and key (asked for: Ctrl+Space).
    let names: Vec<String> = answer(&ws, QueryKind::Completion, &file("main.j"), Position::new(3, 37), "").locations.into_iter().map(|l| l.name).collect();
    assert_eq!(names, ["ACCEPT", "ButtonTemplate", "MyBack"]);
    // The frame renamed in its file: its uses follow, as soon as it's analyzed.
    ws.open(file("UI/FrameDef/My.fdf"), Some(tmp.0.join("p/UI/FrameDef/My.fdf")), crate::document::Language::Fdf, 1, MINE.replace("MyBack", "Gone"));
    reports(&mut ws);
    assert!(def(&ws, "z.zn", 0, 33).is_empty());
}

#[test]
fn toc_files_list_frame_files() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const TOC: &str = "UI\\FrameDef\\UI\\Templates.fdf\r\n";
    const TEMPLATES: &str = "Frame \"GLUETEXTBUTTON\" \"ButtonTemplate\" {\n}\n";
    const MY_TOC: &str = "UI\\FrameDef\\UI\\Templates.fdf\nwar3mapImported\\My.fdf\nwar3mapImported\\Nope.fdf";
    const MAIN: &str = "function F takes nothing returns nothing\n    call BlzLoadTOCFile(\"war3mapImported\\\\My.toc\")\nendfunction\n";
    let tmp = project("ws-toc", &[
        ("game/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/war3mapImported/My.toc", MY_TOC),
        ("p/war3mapImported/My.fdf", "Frame \"BACKDROP\" \"MyBack\" INHERITS \"ButtonTemplate\" {\n}\n"),
        ("p/main.j", MAIN),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("UI\\FrameDef\\FrameDef.toc", TOC), ("UI\\FrameDef\\UI\\Templates.fdf", TEMPLATES)]);
    let mut ws = init(&tmp.0);
    let reported = ws.take_reports();
    let file = |name: &str| path_id(&tmp.0.join("p").join(name));
    // The game's list is in the model, a list too.
    let game_toc = path_id(&patch.join("UI/FrameDef/FrameDef.toc"));
    assert!(ws.is_game(&game_toc));
    assert_eq!(ws.file(&game_toc).map(|(d, _)| d.language), Some(crate::document::Language::Toc));
    // The project's list: a file that's nowhere, and its last line unread.
    let diags: Vec<(u32, &str)> = reported
        .iter()
        .find_map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } if *id == file("war3mapImported/My.toc") => Some(diagnostics.iter().map(|d| (d.range.start.line, d.rule)).collect()),
            _ => None,
        })
        .expect("reported");
    assert_eq!(diags, [(2, "toc-last-line"), (2, "missing-file")]);
    let links = |id: &str| -> Vec<(u32, String)> {
        answer(&ws, QueryKind::PathLinks, id, Position::new(0, 0), "").locations.into_iter().map(|l| (l.range.start.line, l.id)).collect()
    };
    // Each line → its file: the game's, the project's.
    assert_eq!(links(&file("war3mapImported/My.toc")), [(0, path_id(&patch.join("UI/FrameDef/UI/Templates.fdf"))), (1, file("war3mapImported/My.fdf"))]);
    // A path in a string of code → the file.
    assert_eq!(links(&file("main.j")), [(1, file("war3mapImported/My.toc"))]);
}

/// What a map's custom script names that World Editor's script declares
/// (its triggers' `gg_trg_`, its variables' `udg_`), and a trigger's code
/// that's off left out, with the map's triggers read from the map's own
/// `war3map.wtg` when the editor hasn't it open.
#[test]
fn a_custom_scripts_world_editor_names_from_the_maps_triggers() {
    let data = "[TriggerEvents]\nMapInitializationEvent=0,nothing\n[TriggerActions]\nDoNothing=0,nothing\n";
    let tmp = project("ws-we-names", &[
        ("game/Scripts/common.j", "type unit extends handle\ntype trigger extends handle\nnative DisableTrigger takes trigger t returns nothing\nnative KillUnit takes unit u returns nothing\n"),
        ("game/UI/TriggerData.txt", data),
        ("p/map/README", ""),
    ]);
    std::fs::write(tmp.0.join("p/wc3.bni"), format!("[project]\ngame={}\n[map]\nroot=map\n", tmp.0.join("game").display())).unwrap();
    let wtg = "[wtg]\nversion=7\ngame=2\n\n[variable]\nname=\"hero\"\ntype=\"unit\"\nsize=1\n\n[trigger]\nname=\"Use\"\ncategory=0\ncustom_text=1\n\n[trigger]\nname=\"Off\"\ncategory=0\nenabled=0\ncustom_text=1\n";
    let bytes = crate::triggers::convert(crate::objects::TO_BYTES, "war3map.wtg", wtg.as_bytes(), &wtg_rs::TriggerData::parse(data)).unwrap();
    std::fs::write(tmp.0.join("p/map/war3map.wtg"), bytes).unwrap();
    let code = |s: &str| wct_rs::Code::new(s.as_bytes());
    let wct = wct_rs::CustomText {
        version: 1,
        header: code(""),
        triggers: vec![
            code("function Trig_Use takes nothing returns nothing\r\n    call KillUnit(udg_hero)\r\n    call DisableTrigger(gg_trg_Use)\r\n    call DisableTrigger(gg_trg_Off)\r\n    call KillUnit(udg_typo)\r\nendfunction\r\n"),
            code("function Trig_Off takes nothing returns nothing\r\n    call Missing(udg_nothing)\r\nendfunction\r\n"),
        ],
        ..wct_rs::CustomText::default()
    };
    let path = tmp.0.join("p/map/war3map.wct");
    std::fs::write(&path, wct.to_bytes().unwrap()).unwrap();
    let mut ws = init(&tmp.0);
    let errors: Vec<String> = ws
        .take_reports()
        .into_iter()
        .filter_map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } if id == path_id(&path) => Some(diagnostics),
            _ => None,
        })
        .flatten()
        .filter(|d| d.level == Level::Error)
        .map(|d| d.message)
        .collect();
    // `gg_trg_Off` is declared all the same (World Editor declares every
    // trigger's); the code of the trigger that's off isn't code; a name
    // the map has nowhere is unknown.
    assert_eq!(errors, ["the variable 'udg_typo' is declared nowhere"]);
}

/// A project's code names what its map's roots place as a build declares
/// it (`gg_rct_`, ...): Edemium's, whose main.j had them from World
/// Editor's script and now has them from the build.
#[test]
fn a_projects_code_sees_what_its_map_places() {
    let tmp = project("ws-placed", &[
        ("game/Scripts/common.j", "type rect extends handle\nnative RemoveRect takes rect r returns nothing\n"),
        ("p/src/a.j", "function F takes nothing returns nothing\n    call RemoveRect(gg_rct_Spawn)\n    call RemoveRect(gg_rct_Typo)\nendfunction\n"),
    ]);
    std::fs::write(tmp.0.join("p/wc3.bni"), format!("[project]\ngame={}\n[map]\nroot=map\n[code]\nsources=src\n", tmp.0.join("game").display())).unwrap();
    let mut regions = w3r_rs::Regions::new();
    regions.regions.push(w3r_rs::Region::new("Spawn", -256.0, -256.0, 256.0, 256.0, 0));
    std::fs::create_dir_all(tmp.0.join("p/map")).unwrap();
    std::fs::write(tmp.0.join("p/map/war3map.w3r"), regions.to_bytes().unwrap()).unwrap();
    let path = tmp.0.join("p/src/a.j");
    let mut ws = init(&tmp.0);
    let errors: Vec<String> = ws
        .take_reports()
        .into_iter()
        .filter_map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } if id == path_id(&path) => Some(diagnostics),
            _ => None,
        })
        .flatten()
        .filter(|d| d.level == Level::Error)
        .map(|d| d.message)
        .collect();
    assert_eq!(errors, ["the variable 'gg_rct_Typo' is declared nowhere"]);
}

/// A project that builds for jvm (`[build] script=jvm`) sees jvm's
/// declarations (`.wc3/jvm.j`, one of the game's files) declaring none;
/// one that doesn't, doesn't.
#[test]
fn jvms_natives_for_a_project_that_builds_for_it() {
    let errors = |script: &str| {
        let tmp = project(&format!("ws-jvm-{script}"), &[
            ("game/Scripts/common.j", "type agent extends handle\ntype handle extends handle\n"),
            ("p/map/README", ""),
            ("p/src/a.j", "function F takes nothing returns nothing\n    call BlzFrameSetVisible(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0), false)\nendfunction\n"),
        ]);
        std::fs::write(tmp.0.join("p/wc3.bni"), format!("[project]\ngame={}\n[map]\nroot=map\n[code]\nsources=src\n[build]\nscript={script}\n", tmp.0.join("game").display())).unwrap();
        let path = tmp.0.join("p/src/a.j");
        let mut ws = init(&tmp.0);
        let errors: Vec<String> = ws
            .take_reports()
            .into_iter()
            .filter_map(|m| match m {
                ServerMsg::File { id, diagnostics, .. } if id == path_id(&path) => Some(diagnostics),
                _ => None,
            })
            .flatten()
            .filter(|d| d.level == Level::Error)
            .map(|d| d.message)
            .collect();
        (errors, tmp.0.join("p/.wc3/jvm.j").is_file())
    };
    assert_eq!(errors("jvm"), (vec![], true));
    let (j, written) = errors("j");
    assert!(!written);
    assert!(j.iter().any(|e| e.contains("'BlzGetOriginFrame'")), "{j:?}");
}

/// A project's strict program (`[jass] strict=1`, `file=` lines): its
/// files are one glued in their order, each seeing those before it (the
/// game knows a function from its declaration down), wherever they are.
#[test]
fn a_strict_program_s_files_see_those_before_them() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    const COMMON: &str = "native CreateTimer takes nothing returns timer\n";
    let tmp = project("ws-strict-program", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[jass]\nstrict=1\nfile=lib/first.j\nfile=second.j\n"),
        ("lib/first.j", "function First takes nothing returns nothing\n    call Second()\nendfunction\n"),
        ("second.j", "function Second takes nothing returns nothing\n    call First()\nendfunction\n"),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", COMMON)]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let definition = |file: &str, line: u32| -> Vec<String> {
        answer(&ws, QueryKind::Definition, &id(file), Position::new(line, 10), "").locations.into_iter().map(|l| l.id).collect()
    };
    // The second sees the first; the first doesn't see the second.
    assert_eq!(definition("second.j", 1), vec![id("lib/first.j")]);
    assert!(definition("lib/first.j", 1).is_empty());
}

/// Code a textmacro makes is code (the editor reads through the build's
/// engine, `parser_rs::expand`): what it declares is seen by its
/// neighbours, and a problem in it is said where the macro is used, or at
/// the macro when its body alone causes it.
#[test]
fn code_a_textmacro_makes_is_code() {
    const COMMON: &str = "native CreateTimer takes nothing returns timer\n";
    let tmp = project("ws-textmacro", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[code]\nsources=src\n"),
        ("src/macros.j", "//! textmacro Getter takes NAME, TYPE\nfunction Get$NAME$ takes nothing returns $TYPE$\n    call Undefined()\n    return Nope$NAME$\nendfunction\n//! endtextmacro\n"),
        ("src/gold.j", "globals\n    integer Gold = 0\nendglobals\n//! runtextmacro Getter(\"Gold\", \"integer\")\n"),
        ("src/use.j", "function Use takes nothing returns integer\n    return GetGold()\nendfunction\n"),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", COMMON)]);
    let mut ws = init(&tmp.0);
    let msgs: Vec<_> = ws.take_reports().into_iter().filter_map(|m| match m {
        crate::protocol::ServerMsg::File { id, diagnostics, .. } => Some((id, used(diagnostics))),
        _ => None,
    }).collect();
    let of = |f: &str| msgs.iter().find(|(id, _)| *id == path_id(&tmp.0.join(f))).map(|(_, d)| d.iter().map(|d| (d.range.start.line, d.message.clone())).collect::<Vec<_>>()).unwrap_or_default();
    // GetGold is declared by the macro: its user sees it.
    assert!(of("src/use.j").is_empty(), "{:?}", of("src/use.j"));
    // `NopeGold` is declared nowhere: the body's `Nope` with the argument
    // `Gold`, so it's said where the macro is used, naming the macro.
    let gold = of("src/gold.j");
    assert_eq!(gold.len(), 1, "{gold:?}");
    assert_eq!(gold[0].0, 3);
    assert!(gold[0].1.contains("NopeGold") && gold[0].1.contains("textmacro Getter"), "{gold:?}");
    // `Undefined` is the body's alone: said once at the macro, where it's
    // written, with where the macro is used.
    let at_macro: Vec<_> = msgs.iter().filter(|(id, _)| *id == path_id(&tmp.0.join("src/macros.j"))).flat_map(|(_, d)| d.iter()).collect();
    assert_eq!(at_macro.len(), 1, "{at_macro:?}");
    let d = at_macro[0];
    // A problem of the whole statement: from `call`.
    assert_eq!((d.range.start.line, d.range.start.character), (2, 4));
    assert!(d.message.contains("Undefined") && d.message.contains("textmacro Getter"), "{}", d.message);
    assert_eq!(d.related.iter().map(|r| (r.id.clone(), r.range.start.line)).collect::<Vec<_>>(), [(path_id(&tmp.0.join("src/gold.j")), 3)]);
    // Hover on the runtextmacro: what it makes; Expand Macro: the file made.
    use crate::index::{answer, QueryKind};
    let gold = path_id(&tmp.0.join("src/gold.j"));
    let hover = answer(&ws, QueryKind::Hover, &gold, crate::document::Position::new(3, 6), "").text;
    assert!(hover.starts_with("textmacro **Getter** (macros.j:1) makes:") && hover.contains("function GetGold takes nothing returns integer\n    call Undefined()\n    return NopeGold\nendfunction"), "{hover}");
    let made = answer(&ws, QueryKind::Content, &gold, crate::document::Position::new(0, 0), "expanded").text;
    assert!(made.starts_with("globals\n    integer Gold = 0\nendglobals\nfunction GetGold"), "{made}");
}

/// What a project's JASS imports (`//! import "path"`, JassHelper's) is a
/// file of the project wherever it is: read, and what it declares seen;
/// an import that leads nowhere is said.
#[test]
fn imported_files_are_the_project_s() {
    const COMMON: &str = "type timer extends handle\nnative CreateTimer takes nothing returns timer\n";
    let tmp = project("ws-import", &[
        ("game/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=src\n"),
        ("p/src/main.j", "//! import \"../../lib/Timers.j\"\n//! import \"nowhere.j\"\nfunction Main takes nothing returns timer\n    return NewTimer()\nendfunction\n"),
        ("lib/Timers.j", "function NewTimer takes nothing returns timer\n    local timer t = CreateTimer()\n    return t\nendfunction\n"),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", COMMON)]);
    let mut ws = init(&tmp.0.join("p"));
    let msgs: Vec<_> = ws.take_reports().into_iter().filter_map(|m| match m {
        crate::protocol::ServerMsg::File { id, diagnostics, .. } => Some((id, used(diagnostics))),
        _ => None,
    }).collect();
    let main = path_id(&tmp.0.join("p/src/main.j"));
    let d: Vec<_> = msgs.iter().filter(|(id, _)| *id == main).flat_map(|(_, d)| d.iter().map(|d| (d.range.start.line, d.message.clone()))).collect();
    // NewTimer is known (the imported file's); nowhere.j is said.
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].0, 1);
    assert!(d[0].1.contains("no file \"nowhere.j\""), "{d:?}");
    // The imported file is read, as the project's.
    assert!(msgs.iter().any(|(id, _)| *id == path_id(&tmp.0.join("lib/Timers.j"))));
}

/// cJass (`[cjass] enable=1`): a file read through its preprocessor, its
/// includes put in place (units); what an included file declares is the
/// unit's, its problems said in it with where it's included; an include
/// cycle is an error.
#[test]
fn cjass_includes_are_units() {
    const COMMON: &str = "type timer extends handle\nnative CreateTimer takes nothing returns timer\n";
    let tmp = project("ws-cjass", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[code]\nsources=src\n[cjass]\nenable=1\n"),
        ("src/a.j", "include \"lib.j\"\ndefine TIMER = NewTimer()\nfunction Main takes nothing returns timer\n    return TIMER\nendfunction\n"),
        ("src/lib.j", "#guard lib_j\nfunction NewTimer takes nothing returns timer\n    call Missing()\n    return CreateTimer()\nendfunction\n"),
        ("src/c.j", "include \"d.j\"\n"),
        ("src/d.j", "include \"c.j\"\n"),
    ]);
    let patch = tmp.0.join("game/War3Patch.mpq");
    crate::map::tests::make_map(&patch, &[("Scripts\\common.j", COMMON)]);
    let mut ws = init(&tmp.0);
    let mut all: HashMap<String, Vec<crate::analysis::Diagnostic>> = HashMap::new();
    // Twice: the first round finds which files are included.
    for _ in 0..2 {
        for m in ws.take_reports() {
            if let crate::protocol::ServerMsg::File { id, diagnostics, .. } = m {
                all.insert(id, used(diagnostics));
            }
        }
    }
    let of = |f: &str| all.get(&path_id(&tmp.0.join(f))).cloned().unwrap_or_default();
    // a.j: NewTimer known, TIMER expanded: nothing wrong.
    assert!(of("src/a.j").is_empty(), "{:?}", of("src/a.j"));
    // lib.j: `Missing` said in it, where it's written, with where it's included.
    let lib = of("src/lib.j");
    assert_eq!(lib.len(), 1, "{lib:?}");
    assert_eq!(lib[0].range.start.line, 2);
    assert!(lib[0].message.contains("Missing") && lib[0].message.contains("include"), "{}", lib[0].message);
    assert_eq!(lib[0].related.iter().map(|r| (r.id.clone(), r.range.start.line)).collect::<Vec<_>>(), [(path_id(&tmp.0.join("src/a.j")), 0)]);
    // The cycle: said.
    let c: Vec<String> = of("src/c.j").iter().chain(of("src/d.j").iter()).map(|d| d.message.clone()).collect();
    assert!(c.iter().any(|m| m.starts_with("include cycle:")), "{c:?}");
}

/// A call of an overloaded function (jass-vm): definition and hover
/// go to the overload its arguments fit, wherever it's declared.
#[test]
fn a_call_goes_to_its_overload() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-overload", &[
        ("wc3.bni", "[code]\nsources=src\n"),
        ("src/log.j", "function Log takes string s returns nothing\nendfunction\nfunction Log takes integer i returns nothing\nendfunction\n"),
        ("src/more.j", "function Log takes real r returns real\n    return r\nendfunction\n"),
        ("src/use.j", "function Use takes nothing returns nothing\n    call Log(\"a\")\n    call Log(1)\n    set x = Log(1.5)\nendfunction\n"),
    ]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let def = |line: u32, character: u32| -> Vec<(String, u32)> {
        answer(&ws, QueryKind::Definition, &id("src/use.j"), Position::new(line, character), "").locations.into_iter().map(|l| (l.id, l.range.start.line)).collect()
    };
    assert_eq!(def(1, 10), [(id("src/log.j"), 0)]);
    assert_eq!(def(2, 10), [(id("src/log.j"), 2)]);
    assert_eq!(def(3, 13), [(id("src/more.j"), 0)]);
    let hover = answer(&ws, QueryKind::Hover, &id("src/use.j"), Position::new(2, 10), "").text;
    assert!(hover.contains("takes integer i") && !hover.contains("takes string s"), "{hover}");
}

/// The overload of a call in a file read through cJass or textmacros: as
/// they make it, its places back where they're written.
#[test]
fn a_call_goes_to_its_overload_through_cjass_and_textmacros() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-overload-cjass", &[
        ("wc3.bni", "[code]\nsources=src\n[cjass]\nenable=1\n"),
        ("src/log.j", "nothing Log(string s) {\n}\nnothing Log(integer i) {\n}\nnothing Use() {\n    Log(\"a\"); Log(1)\n}\n"),
        ("src/macros.j", "// @cjass.enable=0\n//! textmacro Empty\n//! endtextmacro\n"),
        ("src/tm.j", "// @cjass.enable=0\n//! runtextmacro Empty()\nfunction T takes nothing returns nothing\n    call Log(1)\nendfunction\n"),
    ]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let def = |file: &str, line: u32, character: u32| -> Vec<(String, u32)> {
        answer(&ws, QueryKind::Definition, &id(file), Position::new(line, character), "").locations.into_iter().map(|l| (l.id, l.range.start.line)).collect()
    };
    // cJass: two calls on a line (`;`), each its overload.
    assert_eq!(def("src/log.j", 5, 5), [(id("src/log.j"), 0)]);
    assert_eq!(def("src/log.j", 5, 15), [(id("src/log.j"), 2)]);
    // A textmacro run before it: the lines made aren't the lines written.
    assert_eq!(def("src/tm.j", 3, 10), [(id("src/log.j"), 2)]);
}

/// cJass's library in the editor: a file using it has no problem, and a
/// format's wrong type is said at the call.
#[test]
fn cjass_library_in_the_editor() {
    let natives = "type player extends handle\nnative I2S takes integer i returns string\nnative Player takes integer n returns player\nnative GetPlayerId takes player p returns integer\nnative GetLocalPlayer takes nothing returns player\nnative DisplayTimedTextToPlayer takes player p, real x, real y, real t, string s returns nothing\nnative GetPlayerName takes player p returns string\n";
    let main = format!("{natives}include \"cj_print.j\"\nvoid f(int i) {{\n    printf(\"%i\", i)\n    printf(\"%q\", i)\n}}\n");
    let tmp = project("ws-cjass-lib", &[("wc3.bni", "[code]\nsources=src\n[cjass]\nenable=1\n"), ("src/main.j", &main)]);
    let mut ws = init(&tmp.0);
    let id = path_id(&tmp.0.join("src/main.j"));
    let mut found: Vec<(u32, String)> = Vec::new();
    for msg in ws.take_reports() {
        if let ServerMsg::File { id: f, diagnostics, .. } = msg
            && f == id
        {
            found = diagnostics.iter().filter(|d| d.level == Level::Error).map(|d| (d.range.start.line, d.message.clone())).collect();
        }
    }
    // Line 11 alone (0-based 10): the type said, and what the game would
    // say of the `(***unknown type***)` AdicHelper writes in its place.
    assert!(found.iter().all(|(l, _)| *l == 10) && found.iter().any(|(_, m)| m.contains("an unknown type in the format: %q")), "{found:?}");
}

/// vJASS's `//! import`: the file's text in the importing one's place (in
/// a library, the library's): the imported file isn't read alone; a
/// problem in it is said in it; what it declares is the importer's.
#[test]
fn an_import_is_its_text_in_place() {
    let tmp = project("ws-import-in-place", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[code]\nsources=src\n"),
        // `private` in a library: only an import into one can be.
        ("src/a.j", "library A\n//! import \"part.j\"\nfunction UseA takes nothing returns nothing\n    call Helper()\nendfunction\nendlibrary\n"),
        ("src/part.j", "private function Helper takes nothing returns nothing\n    call Missing()\nendfunction\n"),
    ]);
    crate::map::tests::make_map(&tmp.0.join("game/War3Patch.mpq"), &[("Scripts\\common.j", "type handle extends handle\n")]);
    let mut ws = init(&tmp.0);
    let mut all: HashMap<String, Vec<crate::analysis::Diagnostic>> = HashMap::new();
    // Twice: the first round finds which files are imported.
    for _ in 0..2 {
        for m in ws.take_reports() {
            if let crate::protocol::ServerMsg::File { id, diagnostics, .. } = m {
                all.insert(id, used(diagnostics));
            }
        }
    }
    let of = |f: &str| all.get(&path_id(&tmp.0.join(f))).cloned().unwrap_or_default();
    // a.j: Helper is its library's: nothing wrong.
    assert!(of("src/a.j").is_empty(), "{:?}", of("src/a.j"));
    // part.j: `Missing` said in it, with where it's imported.
    let part = of("src/part.j");
    assert_eq!(part.len(), 1, "{part:?}");
    assert_eq!(part[0].range.start.line, 1);
    assert!(part[0].message.contains("Missing") && part[0].message.contains("import"), "{}", part[0].message);
    assert_eq!(part[0].related.iter().map(|r| (r.id.clone(), r.range.start.line)).collect::<Vec<_>>(), [(path_id(&tmp.0.join("src/a.j")), 1)]);
}

/// An imported file edited (open, not saved): the file importing it reads
/// its text as it's edited, at once.
#[test]
fn an_import_follows_its_file_s_edits() {
    let tmp = project("ws-import-edits", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[code]\nsources=src\n"),
        ("src/a.j", "library A\n//! import \"part.j\"\nfunction UseA takes nothing returns nothing\n    call Helper()\nendfunction\nendlibrary\n"),
        ("src/part.j", "private function Helper takes nothing returns nothing\nendfunction\n"),
    ]);
    crate::map::tests::make_map(&tmp.0.join("game/War3Patch.mpq"), &[("Scripts\\common.j", "type handle extends handle\n")]);
    let mut ws = init(&tmp.0);
    let mut all: HashMap<String, Vec<crate::analysis::Diagnostic>> = HashMap::new();
    let take = |ws: &mut Workspace, all: &mut HashMap<String, Vec<crate::analysis::Diagnostic>>| {
        for _ in 0..2 {
            for m in ws.take_reports() {
                if let crate::protocol::ServerMsg::File { id, diagnostics, .. } = m {
                    all.insert(id, used(diagnostics));
                }
            }
        }
    };
    take(&mut ws, &mut all);
    let a = path_id(&tmp.0.join("src/a.j"));
    assert!(all[&a].is_empty(), "{:?}", all[&a]);
    // Helper renamed in part.j, not saved: a.j's call of it is wrong now.
    let part = tmp.0.join("src/part.j");
    ws.open(path_id(&part), Some(part.clone()), Language::Jass, 2, "private function Helper2 takes nothing returns nothing\nendfunction\n".into());
    take(&mut ws, &mut all);
    assert!(all[&a].iter().any(|d| d.message.contains("Helper")), "{:?}", all[&a]);
}

/// vJASS: a struct's member is its struct's: two structs' `path` are two
/// symbols, told by what each is of; an interface's method and a struct's
/// implementing it are one; across files.
#[test]
fn members_of_two_structs_are_two() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-members", &[
        ("wc3.bni", "[code]\nsources=src\n"),
        ("src/types.j", "interface I\n    method go takes nothing returns nothing\nendinterface\nstruct A extends I\n    integer path\n    method go takes nothing returns nothing\n    endmethod\nendstruct\nstruct B\n    integer path\nendstruct\n"),
        ("src/use.j", "function F takes A a, B b, I i returns nothing\n    set a.path = 1\n    set b.path = 2\n    call i.go()\nendfunction\n"),
    ]);
    let mut ws = init(&tmp.0);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let refs = |file: &str, line: u32, character: u32| -> Vec<(String, u32)> {
        let mut v: Vec<(String, u32)> = answer(&ws, QueryKind::References, &id(file), Position::new(line, character), "").locations.into_iter().map(|l| (l.id, l.range.start.line)).collect();
        v.sort();
        v
    };
    // `a.path`: A's alone (its declaration, line 4 of types.j).
    assert_eq!(refs("src/use.j", 1, 11), [(id("src/types.j"), 4), (id("src/use.j"), 1)]);
    assert_eq!(refs("src/use.j", 2, 11), [(id("src/types.j"), 9), (id("src/use.j"), 2)]);
    // `i.go()`: I's and A's (A implements it).
    assert_eq!(refs("src/use.j", 3, 12), [(id("src/types.j"), 1), (id("src/types.j"), 5), (id("src/use.j"), 3)]);
}

/// vJASS: a module's method names the members of the struct implementing
/// it alone, another file's struct too: its field's uses there found; and
/// read again when that struct changes.
#[test]
fn a_module_sees_another_file_s_struct() {
    use crate::document::Position;
    use crate::index::{answer, QueryKind};
    let tmp = project("ws-module-around", &[
        ("wc3.bni", "[code]\nsources=src\n"),
        ("src/m.j", "module M\n    method bump takes nothing returns nothing\n        set count = count + 1\n    endmethod\nendmodule\n"),
        ("src/s.j", "struct S\n    integer count\n    implement M\nendstruct\n"),
    ]);
    let mut ws = init(&tmp.0);
    // Twice: the first round finds what the modules' structs have.
    reports(&mut ws);
    reports(&mut ws);
    let id = |f: &str| path_id(&tmp.0.join(f));
    let refs = |ws: &Workspace| -> Vec<(String, u32)> {
        let mut v: Vec<(String, u32)> = answer(ws, QueryKind::References, &id("src/s.j"), Position::new(1, 13), "").locations.into_iter().map(|l| (l.id, l.range.start.line)).collect();
        v.sort();
        v.dedup();
        v
    };
    assert_eq!(refs(&ws), [(id("src/m.j"), 2), (id("src/s.j"), 1)]);
}

/// A module's bare names of its struct's members (another file's): no
/// unknown name.
#[test]
fn a_module_s_bare_names_of_another_file_s_struct_are_known() {
    let tmp = project("ws-module-names", &[
        ("game/README", ""),
        ("wc3.bni", "[project]\ngame=game\n[code]\nsources=src\n"),
        ("src/m.j", "module M\n    method bump takes nothing returns nothing\n        set count = count + 1\n        call step()\n    endmethod\nendmodule\n"),
        ("src/s.j", "struct S\n    integer count\n    method step takes nothing returns nothing\n    endmethod\n    implement M\nendstruct\n"),
    ]);
    crate::map::tests::make_map(&tmp.0.join("game/War3Patch.mpq"), &[("Scripts\\common.j", "type handle extends handle\n")]);
    let mut ws = init(&tmp.0);
    let mut all: HashMap<String, Vec<crate::analysis::Diagnostic>> = HashMap::new();
    for _ in 0..3 {
        for m in ws.take_reports() {
            if let crate::protocol::ServerMsg::File { id, diagnostics, .. } = m {
                all.insert(id, used(diagnostics));
            }
        }
    }
    let m = all.get(&path_id(&tmp.0.join("src/m.j"))).cloned().unwrap_or_default();
    assert!(m.iter().all(|d| d.level != Level::Error), "{m:?}");
}

#[test]
fn an_objects_id_that_no_object_has() {
    let unit_data = "ID;PWXL;N;E\nC;X1;Y1;K\"unitID\"\nC;X1;Y2;K\"hfoo\"\nE\n";
    let main = "// @param t @rawcode unit\nfunction Make takes integer t returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Make('hfoo')\n    call Make('h999') // '0000'\n    call Make(\"'h998'\")\nendfunction\n";
    let tmp = project("ws-objects", &[
        ("game/UI/TriggerData.txt", "[TriggerActions]\nDoNothing=0,nothing\n"),
        ("game/Units/UnitData.slk", unit_data),
        ("game/Units/HumanUnitStrings.txt", "[hfoo]\nName=Footman\n"),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/main.j", main),
    ]);
    let mut ws = init(&tmp.0.join("p"));
    let main_id = path_id(&tmp.0.join("p/main.j"));
    let found: Vec<(u32, u32, String)> = ws
        .take_reports()
        .into_iter()
        .filter_map(|m| if let ServerMsg::File { id, diagnostics, .. } = m { (id == main_id).then_some(diagnostics) } else { None })
        .flatten()
        .filter(|d| d.rule == parser_rs::rule::UNKNOWN_OBJECT)
        .map(|d| (d.range.start.line, d.range.start.character, d.message))
        .collect();
    assert_eq!(found, [(5, 14, "'h999' is no unit of the game's or the map's (`t` of `Make`)".to_string())]);
}

#[test]
fn files_and_frames_where_a_declaration_says_one_goes() {
    let main = "// @param path @file\nfunction Load takes string path returns nothing\nendfunction\n// @param name @frame\nfunction Make takes string name returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Load(\"Units\\\\Footman\")\n    call Load(\"src\\\\my.toc\")\n    call Load(\"Units\\\\Gone.mdx\")\n    call Make(\"EscMenuButtonTemplate\")\n    call Make(\"Nope\")\n    call Main()\nendfunction\n";
    let tmp = project("ws-strings", &[
        ("game/UI/FrameDef/FrameDef.toc", "UI\\FrameDef\\UI\\EscMenuTemplates.fdf\r\n\r\n"),
        ("game/UI/FrameDef/UI/EscMenuTemplates.fdf", "Frame \"GLUETEXTBUTTON\" \"EscMenuButtonTemplate\" {\n}\n"),
        ("game/Units/Footman.mdl", "Version {}\n"),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/src/my.toc", "a.fdf\r\n\r\n"),
        ("p/main.j", main),
    ]);
    let mut ws = init(&tmp.0.join("p"));
    let main_id = path_id(&tmp.0.join("p/main.j"));
    let mut found: Vec<(u32, String)> = ws
        .take_reports()
        .into_iter()
        .filter_map(|m| if let ServerMsg::File { id, diagnostics, .. } = m { (id == main_id).then_some(diagnostics) } else { None })
        .flatten()
        .map(|d| (d.range.start.line, d.message))
        .collect();
    found.sort();
    // Footman as the game finds a model (its .mdl), the project's .toc, the game's template: there.
    assert_eq!(found, [
        (9, "'Units\\Gone.mdx' is neither the project's nor the game's (`path` of `Load`: a file's path)".to_string()),
        (11, "frame 'Nope' is declared nowhere: the project's or the game's frame files (`name` of `Make`)".to_string()),
    ]);
}

#[test]
fn a_maps_own_script_without_its_style_said() {
    let tmp = project("ws-built-script", &[("p/wc3.bni", "[map]\nroot=Map.w3x\n")]);
    let script = "function F takes nothing returns nothing\n    local integer unused = 0\n    if true then\n        call Nope()\n    else\n    endif\nendfunction\n";
    crate::map::tests::make_map(&tmp.0.join("p/Map.w3x"), &[("war3map.j", script)]);
    let mut ws = init(&tmp.0.join("p"));
    let rules: Vec<String> = ws
        .take_reports()
        .into_iter()
        .filter_map(|m| if let ServerMsg::File { id, diagnostics, .. } = m { id.ends_with("war3map.j").then_some(diagnostics) } else { None })
        .flatten()
        .map(|d| d.rule.to_string())
        .collect();
    assert!(!rules.iter().any(|r| r == parser_rs::rule::EMPTY_BRANCH || r == parser_rs::rule::UNUSED_LOCAL), "{rules:?}");
}

/// The map's AngelScript built by AngelScript's own compiler: its
/// `#include`d file's problems said in it (`[as] natives=` its `Jass::`),
/// with the editor's text; none in the script that includes it.
#[test]
fn angelscript_built_by_its_compiler() {
    let tmp = project("ws-as", &[
        ("wc3.bni", "[map]\nroot=root\n[code]\nsources=root\n[as]\nnatives=common.j\n"),
        ("root/common.j", "type agent extends handle\ntype unit extends agent\nnative GetUnitX takes unit u returns real\n"),
        ("root/war3map.as", "#include \"AS\\\\a.as\"\nvoid main() { }\n"),
        ("root/AS/a.as", "void f() {\n    unit u = nil;\n    float x = Jass::GetUnitX(u);\n    int y = missing;\n}\n"),
    ]);
    let mut ws = init(&tmp.0);
    let compiler = |ws: &mut Workspace, file: &str| -> Vec<(u32, String)> {
        let id = path_id(&tmp.0.join(file));
        let mut found = Vec::new();
        for m in ws.take_reports_waiting() {
            if let ServerMsg::File { id: i, diagnostics, .. } = m
                && i == id
            {
                found = diagnostics.iter().filter(|d| d.rule == crate::angelscript::RULE).map(|d| (d.range.start.line, d.message.clone())).collect();
            }
        }
        found
    };
    // Its `#include`: a link to the file.
    let links = crate::index::answer(&ws, crate::index::QueryKind::PathLinks, &path_id(&tmp.0.join("root/war3map.as")), crate::document::Position::new(0, 0), "").locations;
    assert_eq!(links.iter().map(|l| (l.id.clone(), l.range.start.character, l.range.end.character)).collect::<Vec<_>>(), [(path_id(&tmp.0.join("root/AS/a.as")), 10, 18)]);
    let a = compiler(&mut ws, "root/AS/a.as");
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].0, 3);
    assert!(a[0].1.contains("missing"), "{a:?}");
    // Fixed in the editor: nothing said.
    let id = path_id(&tmp.0.join("root/AS/a.as"));
    ws.open(id, Some(tmp.0.join("root/AS/a.as")), Language::AngelScript, 2, "void f() {\n    unit u = nil;\n    float x = Jass::GetUnitX(u);\n}\n".into());
    assert_eq!(compiler(&mut ws, "root/AS/a.as"), Vec::new());
    // The natives changed on disk: registered again (GetUnitX gone).
    let common = tmp.0.join("root/common.j");
    std::fs::write(&common, "type agent extends handle\ntype unit extends agent\nnative GetUnitY takes unit u returns real\n").unwrap();
    ws.disk_changed(std::slice::from_ref(&common));
    let a = compiler(&mut ws, "root/AS/a.as");
    assert!(a.iter().any(|(line, m)| *line == 2 && m.contains("GetUnitX")), "{a:?}");
}

/// AngelScript in `[code] sources=`, apart from the root: the same script,
/// its includes linked and checked.
#[test]
fn angelscript_of_the_sources_is_the_maps() {
    let tmp = project("ws-as-sources", &[
        ("wc3.bni", "[map]\nroot=root\n[code]\nsources=src\n[as]\nnatives=common.j\n"),
        ("root/common.j", "type agent extends handle\ntype unit extends agent\nnative GetUnitX takes unit u returns real\n"),
        ("src/war3map.as", "#include \"as\\\\a.as\"\nvoid main() { }\n"),
        ("src/AS/a.as", "void f() {\n    unit u = nil;\n    float x = Jass::GetUnitX(u);\n    int y = missing;\n}\n"),
    ]);
    let mut ws = init(&tmp.0);
    let a = path_id(&tmp.0.join("src/AS/a.as"));
    let compiler = |ws: &mut Workspace| -> Vec<u32> {
        let mut found = Vec::new();
        for m in ws.take_reports_waiting() {
            if let ServerMsg::File { id, diagnostics, .. } = m
                && id == a
            {
                found = diagnostics.iter().filter(|d| d.rule == crate::angelscript::RULE).map(|d| d.range.start.line).collect();
            }
        }
        found
    };
    assert_eq!(compiler(&mut ws), [3]);
    // Its `#include`: a link to the file, case aside.
    let links = crate::index::answer(&ws, crate::index::QueryKind::PathLinks, &path_id(&tmp.0.join("src/war3map.as")), crate::document::Position::new(0, 0), "").locations;
    assert_eq!(links.iter().map(|l| l.id.clone()).collect::<Vec<_>>(), [a.clone()]);
    // script=as: one script with what a build makes of the project's JASS.
    std::fs::write(tmp.0.join("src/b.j"), "globals\ninteger Count = 0\nendglobals\nfunction Add takes integer i returns integer\nreturn i\nendfunction\n").unwrap();
    std::fs::write(tmp.0.join("src/AS/a.as"), "void f() {\n    int x = Add(Count);\n    int y = missing;\n}\n").unwrap();
    for (bni, lines) in [("[build]\nscript=as\n", vec![2]), ("[build]\nscript=j\n", vec![1, 2])] {
        std::fs::write(tmp.0.join("wc3.bni"), format!("[map]\nroot=root\n[code]\nsources=src\n[as]\nnatives=common.j\n{bni}")).unwrap();
        assert_eq!(compiler(&mut init(&tmp.0)), lines, "{bni}");
    }
    // The editor's text, not the disk's.
    ws.open(a.clone(), Some(tmp.0.join("src/AS/a.as")), Language::AngelScript, 2, "void f() {\n    unit u = nil;\n}\n".into());
    assert_eq!(compiler(&mut ws), Vec::<u32>::new());
}

/// The author's own map (UjAPI's example, beside the repo), a file open
/// from inside it: `#include "acf.as"` a link to the map's file, the
/// root's names from `Scripts\\` too.
#[test]
fn an_include_inside_a_map() {
    let map = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../WC3_AngelScript-main/Maps/Anime Character Fight v3.1d_Rework.w3x");
    if !map.is_file() {
        return;
    }
    let map = std::fs::canonicalize(map).unwrap();
    let tmp = project("ws-as-map", &[]);
    let mut ws = init(&tmp.0);
    let mut links = |file: &str| -> Vec<String> {
        let path = map.join(file);
        let text = crate::document::decode(crate::map::bytes(&path).unwrap());
        ws.open(path_id(&path), Some(path.clone()), Language::AngelScript, 1, text);
        crate::index::answer(&ws, crate::index::QueryKind::PathLinks, &path_id(&path), crate::document::Position::new(0, 0), "").locations.into_iter().filter(|l| l.name.ends_with(".as")).map(|l| l.id).collect()
    };
    assert_eq!(links("war3map.as"), [path_id(&map.join("acf.as"))]);
    assert_eq!(links("acf.as").len(), 20);
    assert_eq!(links("Scripts/Characters/Character.as"), ["General", "SpellInstance", "Trigger"].map(|n| path_id(&map.join(format!("Scripts/API/{n}.as")))));
    assert_eq!(links("Scripts/war3map.as"), links("acf.as"));
}

/// as-rs reads a map's AngelScript knowing its types (its natives', the
/// add-ons', its files'): a declaration of a type that's none an error,
/// gone once another file declares it.
#[test]
fn angelscript_types_known_to_as_rs() {
    let tmp = project("ws-as-types", &[
        ("wc3.bni", "[map]\nroot=root\n[code]\nsources=root\n[as]\nnatives=common.j\n"),
        ("root/common.j", "type agent extends handle\ntype unit extends agent\n"),
        ("root/war3map.as", "#include \"b.as\"\n#include \"a.as\"\nvoid main() { }\n"),
        ("root/a.as", "void f() {\n    unit u = nil;\n    array<string> s;\n    Foo x;\n    Bar y;\n}\n"),
        ("root/b.as", "class Foo {}\n"),
    ]);
    let mut ws = init(&tmp.0);
    let a = path_id(&tmp.0.join("root/a.as"));
    let parse_errors = |ws: &mut Workspace| -> Vec<(u32, String)> {
        let mut found = Vec::new();
        for m in ws.take_reports_waiting() {
            if let ServerMsg::File { id, diagnostics, .. } = m
                && id == a
            {
                // (as-rs's, or the compiler's at its line: said once)
                found = diagnostics.iter().filter(|d| d.message.contains("data type")).map(|d| (d.range.start.line, d.message.to_lowercase())).collect();
            }
        }
        found
    };
    assert_eq!(parse_errors(&mut ws), [(4, "identifier 'bar' is not a data type".to_string())]);
    // Bar declared in b.as (edited, not saved): a.as read again.
    let b = tmp.0.join("root/b.as");
    ws.open(path_id(&b), Some(b.clone()), Language::AngelScript, 2, "class Foo {}\nclass Bar {}\n".into());
    assert_eq!(parse_errors(&mut ws), Vec::new());
}

/// AngelScript's compiler's error on a line where as-rs says one: left
/// out, as-rs's said (the compiler's alone: a case as-rs misses).
#[test]
fn angelscript_errors_said_once() {
    let tmp = project("ws-as-once", &[
        ("wc3.bni", "[map]\nroot=root\n[code]\nsources=root\n[as]\nnatives=common.j\n"),
        ("root/common.j", "type agent extends handle\n"),
        ("root/war3map.as", "void main() {\n    int a = ;\n}\n"),
    ]);
    let mut ws = init(&tmp.0);
    let id = path_id(&tmp.0.join("root/war3map.as"));
    let mut said = Vec::new();
    for m in ws.take_reports_waiting() {
        if let ServerMsg::File { id: i, diagnostics, .. } = m
            && i == id
        {
            said = diagnostics.iter().filter(|d| d.level == parser_rs::Level::Error).map(|d| (d.range.start.line, d.rule == crate::angelscript::RULE)).collect();
        }
    }
    assert!(!said.is_empty() && said.iter().all(|(line, compiler)| *line == 1 && !*compiler), "{said:?}");
}

#[test]
fn a_named_folder_made_checks_the_manifest_again() {
    let tmp = project("ws-folder-made", &[("wc3.bni", "[code]\nsources=src\n")]);
    let mut ws = init(&tmp.0);
    let missing = |ws: &mut Workspace| {
        ws.take_reports().into_iter().filter_map(|msg| match msg {
            ServerMsg::File { id, diagnostics, .. } if id.ends_with("wc3.bni") => Some(diagnostics.iter().any(|d| d.message.contains("does not exist"))),
            _ => None,
        }).collect::<Vec<bool>>()
    };
    assert_eq!(missing(&mut ws), vec![true]);
    let src = tmp.0.join("src");
    std::fs::create_dir(&src).unwrap();
    ws.disk_changed(std::slice::from_ref(&src));
    assert_eq!(missing(&mut ws), vec![false]);
    std::fs::remove_dir(&src).unwrap();
    ws.disk_changed(std::slice::from_ref(&src));
    assert_eq!(missing(&mut ws), vec![true]);
    // Another folder: nothing to check again.
    let other = tmp.0.join("build");
    std::fs::create_dir(&other).unwrap();
    ws.disk_changed(std::slice::from_ref(&other));
    assert!(missing(&mut ws).is_empty());
}

/// A global a build makes of the map's files (a region's `gg_rct_*`)
/// declared in the code again: an error at its name; a private one, which
/// JassHelper renames, isn't.
#[test]
fn a_global_the_build_makes_is_said() {
    let tmp = project("ws-made-global", &[("wc3.bni", "[map]\nroot=map\n[code]\nsources=src\n")]);
    let info = w3i_rs::Info { version: 25, name: "Arena".into(), flags: 0x40, players: vec![w3i_rs::Player { number: 0, kind: 1, ..Default::default() }], forces: vec![w3i_rs::Force { players: 1, ..Default::default() }], ..Default::default() }.to_bytes().unwrap();
    std::fs::create_dir_all(tmp.0.join("map")).unwrap();
    std::fs::write(tmp.0.join("map/war3map.w3i"), info).unwrap();
    let mut regions = w3r_rs::Regions::new();
    regions.regions.push(w3r_rs::Region::new("Spawn", -256.0, -256.0, 256.0, 256.0, 0));
    std::fs::write(tmp.0.join("map/war3map.w3r"), regions.to_bytes().unwrap()).unwrap();
    std::fs::create_dir_all(tmp.0.join("src")).unwrap();
    let src = tmp.0.join("src/a.j");
    std::fs::write(&src, "globals\n    rect gg_rct_Spawn = null\n    rect gg_rct_Other = null\nendglobals\nlibrary L\n    globals\n        private rect gg_rct_Spawn = null\n    endglobals\nendlibrary\n").unwrap();
    let mut ws = init(&tmp.0);
    let mut said = Vec::new();
    for msg in ws.take_reports() {
        if let ServerMsg::File { id, diagnostics, .. } = msg
            && id == path_id(&src)
        {
            said = diagnostics.into_iter().filter(|d| d.rule == parser_rs::rule::MADE_BY_BUILD).map(|d| (d.range.start.line, d.range.start.character)).collect();
        }
    }
    assert_eq!(said, vec![(1, 9)]);
}

/// A function of the code a build makes of the map's files (a map's
/// script deprotected into the sources): an error at its name; in `main`
/// and `config` the lines the build puts there itself (its callees' too,
/// however written); the lens; what the build makes; the file without it.
#[test]
fn a_function_the_build_makes_is_said_and_merged() {
    let tmp = project("ws-made", &[("wc3.bni", "[map]\nroot=map\n[code]\nsources=src\n")]);
    let info = w3i_rs::Info { version: 25, name: "Arena".into(), flags: 0x40, players: vec![w3i_rs::Player { number: 0, kind: 1, ..Default::default() }], forces: vec![w3i_rs::Force { players: 1, ..Default::default() }], ..Default::default() }.to_bytes().unwrap();
    std::fs::create_dir_all(tmp.0.join("map")).unwrap();
    std::fs::write(tmp.0.join("map/war3map.w3i"), info).unwrap();
    std::fs::create_dir_all(tmp.0.join("src")).unwrap();
    let code = [
        "globals",
        "    integer g = 0",
        "endglobals",
        "function InitCustomTeams takes nothing returns nothing",
        "    local integer i = 0",
        "    SetPlayerTeam(Player(i), 0)",
        "endfunction",
        "function Mine takes nothing returns nothing",
        "endfunction",
        "function InitGlobals takes nothing returns nothing",
        "    set g = 1",
        "endfunction",
        "function config",
        "    SetMapName(\"Arena\")",
        "    call Mine()",
        "    call InitCustomTeams()",
        "endfunction",
        "function main takes nothing returns nothing",
        "    call InitBlizzard()",
        "    call InitGlobals()",
        "    call Mine()",
        "endfunction",
        "",
    ]
    .join("\n");
    let src = tmp.0.join("src/main.j");
    std::fs::write(&src, &code).unwrap();
    let mut ws = init(&tmp.0);
    let mut said = Vec::new();
    for msg in ws.take_reports() {
        if let ServerMsg::File { id, diagnostics, .. } = msg
            && id == path_id(&src)
        {
            said = diagnostics.into_iter().filter(|d| d.rule == parser_rs::rule::MADE_BY_BUILD).map(|d| (d.range.start.line, d.range.start.character)).collect();
        }
    }
    // The function the build makes, by its name: main's, config's lines aren't.
    assert_eq!(said, vec![(3, 9)]);
    // Your own InitGlobals (no triggers' variables: the build makes none)
    // put in on both sides, after InitBlizzard as World Editor's main has it.
    let id = path_id(&src);
    let (left, right) = ws.merge_views(&id).unwrap();
    // Yours: what config calls of the map's part put in.
    let mine = left.lines().skip(1).collect::<Vec<_>>().join("\n");
    assert_eq!(
        mine,
        "function config\n    local integer i\n    SetMapName(\"Arena\")\n    call Mine()\n    set i = 0\n    SetPlayerTeam(Player(i), 0)\nendfunction\nfunction main takes nothing returns nothing\n    call InitBlizzard()\n    set g = 1\n    call Mine()\nendfunction"
    );
    // The build's: the same, written as yours where alike.
    assert!(right.contains("function config\n") && right.contains("    SetMapName(\"Arena\")\n") && right.contains("SetPlayerTeam(Player(0), 0)") && right.contains("    call InitBlizzard()\n    set g = 1\n"), "{right}");
    assert!(!right.contains("call InitCustomTeams()"), "{right}");
    // Merged: the build's taken out, a function added.
    let merged = format!("{}\nfunction Added takes nothing returns nothing\nendfunction\nfunction config\n    call Mine()\nendfunction\nfunction main takes nothing returns nothing\n    call Mine()\nendfunction\n", left.lines().next().unwrap());
    let text = ws.merge_apply(&id, &merged).unwrap();
    assert_eq!(
        text,
        // InitGlobals' lines taken out: called again.
        "globals\n    integer g = 0\nendglobals\nfunction Mine takes nothing returns nothing\nendfunction\nfunction InitGlobals takes nothing returns nothing\n    set g = 1\nendfunction\nfunction Added takes nothing returns nothing\nendfunction\nfunction config\n    call Mine()\nendfunction\nfunction main takes nothing returns nothing\n    call InitGlobals()\n    call Mine()\nendfunction\n"
    );
}

/// A native another file declares (the game's common.j, UjAPI's) is the
/// game's library where it's named, in every language: a theme colors
/// `function.defaultLibrary`.
#[test]
fn natives_named_elsewhere_are_the_default_library() {
    let tmp = project("ws-natives", &[("wc3.bni", "[code]\nsources=.\n"), ("natives.j", "native Foo takes nothing returns nothing\n")]);
    let mut ws = init(&tmp.0);
    while !ws.is_idle() {
        ws.take_reports();
    }
    let library = parser_rs::SemanticModifier::DefaultLibrary.bit();
    for (name, text) in [("a.j", "function A takes nothing returns nothing\n    call Foo()\n    call A()\nendfunction\n"), ("b.lua", "Foo()\n"), ("c.zn", "//! zinc\nlibrary C { function c() { Foo(); } }\n//! endzinc\n")] {
        let file = tmp.0.join(name);
        let lang = match name.rsplit('.').next() { Some("lua") => Language::Lua, Some("zn") => Language::Zinc, _ => Language::Jass };
        ws.open(path_id(&file), Some(file.clone()), lang, 1, text.into());
        let mut tokens = Vec::new();
        while !ws.is_idle() || tokens.is_empty() {
            for msg in ws.take_reports() {
                if let ServerMsg::File { id, tokens: t, .. } = msg
                    && id == path_id(&file)
                {
                    tokens = t;
                }
            }
            if ws.is_idle() { break; }
        }
        // Each token: its line and column, and whether it's the library's.
        let (mut line, mut at) = (0, 0);
        let mut found = Vec::new();
        for t in tokens.chunks(5) {
            if t[0] > 0 { at = 0; }
            line += t[0];
            at += t[1];
            found.push((line, at, t[2], t[4] & library != 0));
        }
        let foo = text.lines().enumerate().find_map(|(l, s)| s.find("Foo").map(|c| (l as u32, c as u32))).unwrap();
        assert!(found.contains(&(foo.0, foo.1, 3, true)), "{name}: {found:?}");
        assert!(found.iter().filter(|f| f.3).count() == 1, "{name}: only Foo: {found:?}");
    }
}

/// A function or a global of the project's code nothing uses, in any of
/// its files or a string: a warning at its name; used from another file,
/// it isn't, as soon as that file says so. A function of no parameters
/// (an `ExecuteFunc` told only as the game runs may call it) only when
/// `unused-function-takes-nothing` is on.
#[test]
fn what_nothing_uses_is_said() {
    let a_text = "globals\n    integer used = 0\n    integer lonely = 0\nendglobals\nfunction Called takes nothing returns nothing\nendfunction\nfunction ByName takes nothing returns nothing\nendfunction\nfunction Nobody takes integer x returns nothing\n    set used = x\nendfunction\nfunction Maybe takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\nendfunction\n";
    let b_text = "globals\n    constant string PART = \"By\"\nendglobals\nfunction B takes nothing returns nothing\n    call Called()\n    call ExecuteFunc(PART + \"Name\")\nendfunction\nfunction config takes nothing returns nothing\n    call B()\nendfunction\n";
    let tmp = project("ws-unused", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", a_text), ("b.j", b_text)]);
    let (a, b) = (tmp.0.join("a.j"), tmp.0.join("b.j"));
    let mut ws = init(&tmp.0);
    let unused = |ws: &mut Workspace| {
        let mut said = None;
        while !ws.is_idle() {
            for msg in ws.take_reports() {
                if let ServerMsg::File { id, diagnostics, .. } = msg
                    && id == path_id(&a)
                {
                    said = Some(diagnostics.into_iter().filter(|d| [parser_rs::rule::UNUSED_FUNCTION, parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING, parser_rs::rule::UNUSED_GLOBAL].contains(&d.rule)).map(|d| d.message).collect::<Vec<_>>());
                }
            }
        }
        said.expect("a.j said again")
    };
    assert_eq!(unused(&mut ws), ["global 'lonely' is never used", "function 'Nobody' is never used"]);
    ws.open(path_id(&b), Some(b.clone()), Language::Jass, 2, format!("{b_text}function C takes nothing returns nothing\n    call Nobody(1)\n    set lonely = 2\nendfunction\n"));
    assert_eq!(unused(&mut ws), Vec::<String>::new());
    // On: the function of no parameters is said too.
    let tmp = project("ws-unused-nothing", &[("wc3.bni", "[code]\nsources=.\n[lint]\nunused-function-takes-nothing=warning\n"), ("a.j", a_text), ("b.j", b_text)]);
    let a = tmp.0.join("a.j");
    let mut ws = init(&tmp.0);
    let mut said = None;
    while !ws.is_idle() {
        for msg in ws.take_reports() {
            if let ServerMsg::File { id, diagnostics, .. } = msg
                && id == path_id(&a)
            {
                said = Some(diagnostics.into_iter().filter(|d| d.rule == parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING).map(|d| d.message).collect::<Vec<_>>());
            }
        }
    }
    assert_eq!(said.expect("a.j said"), ["function 'Maybe' is never used"]);
}

/// A library's private names nothing in its file uses; a struct's method
/// by JassHelper's name; a local set to one of some names.
#[test]
fn private_names_member_names_and_locals_of_names() {
    let text = "native ExecuteFunc takes string funcName returns nothing\nlibrary L\n    globals\n        private integer T = 0\n        private integer K = 1\n    endglobals\n    private function Hidden takes integer x returns nothing\n    endfunction\n    function LF takes nothing returns integer\n        return K\n    endfunction\nendlibrary\nstruct S\n    static method m takes nothing returns nothing\n    endmethod\nendstruct\nfunction Pick takes boolean b returns nothing\n    local string s = \"Called\"\n    if b then\n        set s = \"Gone\"\n    endif\n    call ExecuteFunc(s)\n    call ExecuteFunc(\"s__S_m\")\nendfunction\nfunction Called takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\n    call LF()\n    call Pick(true)\nendfunction\n";
    let tmp = project("ws-private-unused", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", text)]);
    let a = tmp.0.join("a.j");
    let mut ws = init(&tmp.0);
    let rules = [parser_rs::rule::UNUSED_FUNCTION, parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING, parser_rs::rule::UNUSED_GLOBAL, parser_rs::rule::UNKNOWN_NAME, parser_rs::rule::DYNAMIC_EXECUTE_FUNC];
    let mut said = Vec::new();
    while !ws.is_idle() {
        for msg in ws.take_reports() {
            if let ServerMsg::File { id, diagnostics, .. } = msg
                && id == path_id(&a)
            {
                said = diagnostics.into_iter().filter(|d| rules.contains(&d.rule)).map(|d| format!("{} {}", d.range.start.line + 1, d.message)).collect();
            }
        }
    }
    said.sort();
    assert_eq!(said, ["22 ExecuteFunc(\"Gone\"): no function 'Gone' is declared: it calls nothing", "4 global 'T' is never used", "7 function 'Hidden' is never used"]);
}

/// An `ExecuteFunc` of a global: what any file gives it, or an error when
/// one is told only as the game runs.
#[test]
fn execute_func_of_a_global_by_what_the_project_gives_it() {
    let a = "native ExecuteFunc takes string funcName returns nothing\nnative I2S takes integer i returns string\nglobals\n    string On = \"Called\"\n    string Dyn\nendglobals\nfunction Run takes nothing returns nothing\n    call ExecuteFunc(On)\n    call ExecuteFunc(Dyn)\nendfunction\nfunction Called takes nothing returns nothing\nendfunction\n";
    let b = "function Set takes nothing returns nothing\n    set On = \"Gone\"\n    set Dyn = I2S(1)\nendfunction\nfunction main takes nothing returns nothing\n    call Run()\n    call Set()\nendfunction\n";
    let tmp = project("ws-execute-global", &[("wc3.bni", "[code]\nsources=.\n[lint]\nunused-function-takes-nothing=warning\n"), ("a.j", a), ("b.j", b)]);
    let path = tmp.0.join("a.j");
    let mut ws = init(&tmp.0);
    let rules = [parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING, parser_rs::rule::UNKNOWN_NAME, parser_rs::rule::DYNAMIC_EXECUTE_FUNC];
    let mut said = Vec::new();
    while !ws.is_idle() {
        for msg in ws.take_reports() {
            if let ServerMsg::File { id, diagnostics, .. } = msg
                && id == path_id(&path)
            {
                said = diagnostics.into_iter().filter(|d| rules.contains(&d.rule)).map(|d| format!("{} {}", d.range.start.line + 1, d.rule)).collect();
            }
        }
    }
    said.sort();
    // `Called` is what `On` holds: used; "Gone" calls nothing; `Dyn` can't be told.
    assert_eq!(said, ["8 unknown-name", "9 dynamic-execute-func"]);
}

/// An `ExecuteFunc` whose name is told only as the game runs: an error at
/// its argument, on by default.
#[test]
fn a_dynamic_execute_func_is_an_error() {
    let text = "function Run takes string s returns nothing\n    call ExecuteFunc(s)\nendfunction\nfunction main takes nothing returns nothing\n    call Run(\"main\")\nendfunction\n";
    let tmp = project("ws-dynamic-execute", &[("wc3.bni", "[code]\nsources=.\n"), ("a.j", text)]);
    let a = tmp.0.join("a.j");
    let mut ws = init(&tmp.0);
    let mut said = Vec::new();
    while !ws.is_idle() {
        for msg in ws.take_reports() {
            if let ServerMsg::File { id, diagnostics, .. } = msg
                && id == path_id(&a)
            {
                said = diagnostics.into_iter().filter(|d| d.rule == parser_rs::rule::DYNAMIC_EXECUTE_FUNC).map(|d| format!("{:?} {}", d.level, d.range.start.line)).collect();
            }
        }
    }
    assert_eq!(said, ["Error 1"]);
}

/// Diagnostics but what nothing uses and functions that needn't be
/// (`unused-*`, `empty-function`, `inline-function`): the tests' small
/// projects have such functions.
fn used(d: Vec<crate::analysis::Diagnostic>) -> Vec<crate::analysis::Diagnostic> {
    d.into_iter().filter(|d| ![parser_rs::rule::UNUSED_FUNCTION, parser_rs::rule::UNUSED_GLOBAL, parser_rs::rule::EMPTY_FUNCTION, parser_rs::rule::INLINE_FUNCTION].contains(&d.rule)).collect()
}

#[test]
fn common_ais_natives_in_a_maps_code() {
    const COMMON: &str = "type agent extends handle\ntype widget extends agent\ntype unit extends widget\nnative KillUnit takes unit whichUnit returns nothing\n";
    const COMMON_AI: &str = "native UnitAlive takes unit id returns boolean\nfunction InitAI takes nothing returns nothing\nendfunction\n";
    let tmp = project("ws-ai-natives", &[
        ("game/README", ""),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/b.j", "function F takes unit u returns boolean\n    InitAI()\n    return UnitAlive(u)\nendfunction\n"),
        ("p/s.j", "// @jass.strict=1\nfunction S takes unit u returns boolean\n    return UnitAlive(u)\nendfunction\n"),
        ("p/t.j", "// @jass.strict=1\nnative UnitAlive takes unit id returns boolean\nfunction T takes unit u returns boolean\n    return UnitAlive(u)\nendfunction\n"),
    ]);
    crate::map::tests::make_map(&tmp.0.join("game/War3Patch.mpq"), &[("Scripts\\common.j", COMMON), ("Scripts\\common.ai", COMMON_AI)]);
    let mut ws = init(&tmp.0);
    let r: HashMap<String, Vec<String>> = ws
        .take_reports()
        .into_iter()
        .map(|m| match m {
            ServerMsg::File { id, diagnostics, .. } => (id, used(diagnostics).into_iter().map(|d| format!("{}: {}", d.rule, d.message)).collect()),
            _ => unreachable!(),
        })
        .collect();
    let of = |f: &str| r.get(&path_id(&tmp.0.join(f))).cloned().unwrap_or_default();
    // jass-vm: common.ai's natives known, its functions not.
    assert_eq!(of("p/b.j"), ["unknown-name: the function 'InitAI' is declared nowhere"], "{r:?}");
    // Strict: declared before the first function, or an error.
    let s = of("p/s.j");
    assert!(s.len() == 1 && s[0].starts_with("ai-native: 'UnitAlive' is common.ai's native"), "{s:?}");
    assert!(of("p/t.j").is_empty(), "{r:?}");
}

/// Merge on the map's own script (a root's war3map.j, the build keeping
/// it): says to move it into the project's code (Edemium's: the button
/// did nothing to see).
#[test]
fn merge_on_the_map_s_own_script_says_to_move_it() {
    let tmp = project("ws-merge-own", &[("wc3.bni", "[map]\nroot=map\n")]);
    let info = w3i_rs::Info { version: 25, name: "Arena".into(), flags: 0x40, players: vec![w3i_rs::Player { number: 0, kind: 1, ..Default::default() }], forces: vec![w3i_rs::Force { players: 1, ..Default::default() }], ..Default::default() }.to_bytes().unwrap();
    std::fs::create_dir_all(tmp.0.join("map")).unwrap();
    std::fs::write(tmp.0.join("map/war3map.w3i"), info).unwrap();
    let script = tmp.0.join("map/war3map.j");
    std::fs::write(&script, "function config takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\nendfunction\n").unwrap();
    let mut ws = init(&tmp.0);
    ws.take_reports();
    let e = ws.merge_views(&path_id(&script)).unwrap_err();
    assert!(e.contains("the map's own script") && e.contains("sources=src"), "{e}");
    // The manifest to move it with (the extension's Merge).
    assert_eq!(ws.map_script_manifest(&path_id(&script)), Some(tmp.0.join("wc3.bni")));
}

#[test]
fn what_the_trigger_files_declare_is_kept_until_one_changes() {
    let tmp = project("trgkeep", &[
        ("wc3.bni", "[code]\nsources=.\n"),
        ("a.trg", "[trigger]\nname=\"A\"\n"),
        ("b.trg", "[variable]\nname=\"x\"\ntype=\"integer\"\n"),
    ]);
    let mut ws = init(&tmp.0);
    ws.take_reports();
    let a = tmp.0.join("a.trg");
    let b = tmp.0.join("b.trg");
    let a_id = path_id(&a);
    let first = ws.project_triggers(&a_id);
    assert_eq!(first.globals.iter().map(|(_, d)| d.variable.name.as_str()).collect::<Vec<_>>(), ["x"]);
    // Kept, also when the file looked from changes.
    ws.open(a_id.clone(), Some(a.clone()), Language::Bni, 1, "[trigger]\nname=\"A2\"\n".into());
    ws.take_reports();
    assert!(Arc::ptr_eq(&first, &ws.project_triggers(&a_id)));
    // Another trigger file changed: worked out again.
    ws.open(path_id(&b), Some(b.clone()), Language::Bni, 1, "[variable]\nname=\"y\"\ntype=\"integer\"\n".into());
    ws.take_reports();
    let after = ws.project_triggers(&a_id);
    assert_eq!(after.globals.iter().map(|(_, d)| d.variable.name.as_str()).collect::<Vec<_>>(), ["y"]);
}
