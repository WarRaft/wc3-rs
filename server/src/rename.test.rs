use super::*;
use crate::project::tests::TempDir;

fn workspace(name: &str, files: &[(&str, &str)]) -> (TempDir, Workspace) {
    let tmp = TempDir::new(name);
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=.\n").unwrap();
    for (file, text) in files {
        std::fs::write(tmp.0.join(file), text).unwrap();
    }
    let mut ws = Workspace::default();
    ws.set_roots(vec![tmp.0.clone()]);
    ws.take_reports();
    (tmp, ws)
}

fn id(tmp: &TempDir, file: &str) -> String {
    tmp.0.join(file).to_string_lossy().into_owned()
}

/// (file, line, character) of each edit.
fn edits(answer: &Answer) -> Vec<(String, u32, u32)> {
    assert!(answer.text.is_empty(), "refused: {}", answer.text);
    answer
        .locations
        .iter()
        .map(|l| (file_name(&l.id).to_string(), l.range.start.line, l.range.start.character))
        .collect()
}

fn ren(ws: &Workspace, tmp: &TempDir, file: &str, line: u32, ch: u32, new: &str) -> Answer {
    rename(ws, &id(tmp, file), Position::new(line, ch), new)
}

const LIB: &str = "\
function Helper takes integer n returns integer
    local integer twice = n * 2
    return twice
endfunction
";

const USER: &str = "\
function Main takes nothing returns nothing
    call Helper(1)
endfunction
";

#[test]
fn renames_a_function_in_every_file() {
    let (tmp, ws) = workspace("ren-fn", &[("lib.j", LIB), ("main.j", USER)]);
    let a = ren(&ws, &tmp, "main.j", 1, 10, "Assist");
    assert_eq!(edits(&a), vec![("lib.j".into(), 0, 9), ("main.j".into(), 1, 9)]);
}

#[test]
fn renames_a_local_in_its_function_only() {
    let (tmp, ws) = workspace("ren-local", &[("lib.j", LIB)]);
    let a = ren(&ws, &tmp, "lib.j", 2, 12, "doubled");
    assert_eq!(edits(&a), vec![("lib.j".into(), 1, 18), ("lib.j".into(), 2, 11)]);
}

#[test]
fn prepare_returns_the_name_under_the_cursor() {
    let (tmp, ws) = workspace("ren-prepare", &[("lib.j", LIB), ("main.j", USER)]);
    let a = prepare(&ws, &id(&tmp, "main.j"), Position::new(1, 12));
    assert_eq!(edits(&a), vec![("main.j".into(), 1, 9)]);
    assert_eq!(a.locations[0].name, "Helper");
}

#[test]
fn refuses_what_isnt_declared_anywhere() {
    let (tmp, ws) = workspace("ren-foreign", &[("main.j", USER)]);
    let a = ren(&ws, &tmp, "main.j", 1, 10, "X");
    assert!(a.text.contains("isn't declared anywhere"), "{}", a.text);
    assert!(a.locations.is_empty());
}

const COMMON: &str = "native GetUnitX takes unit u returns real\n";
const CALL: &str = "function F takes nothing returns real\n    return GetUnitX(null)\nendfunction\n";

/// A native's uses renamed, the native as it was (a hook: its uses
/// redirected to the hook).
#[test]
fn a_natives_uses_are_redirected_never_the_native() {
    let (tmp, ws) = workspace("ren-native", &[("common.j", COMMON), ("f.j", CALL)]);
    let a = ren(&ws, &tmp, "f.j", 1, 12, "GetUnitXHook");
    assert_eq!(edits(&a), vec![("f.j".into(), 1, 11)]);
    assert!(prepare(&ws, &id(&tmp, "f.j"), Position::new(1, 12)).text.is_empty());
}

/// The hook written first: its own call of the native stays (it would
/// call itself), the rest are redirected to it.
#[test]
fn a_hook_written_first_keeps_its_own_call() {
    let hook = "function GetUnitXHook takes unit u returns real\n    return GetUnitX(u)\nendfunction\n";
    let (tmp, ws) = workspace("ren-hook", &[("common.j", COMMON), ("f.j", CALL), ("hook.j", hook)]);
    let a = ren(&ws, &tmp, "f.j", 1, 12, "GetUnitXHook");
    assert_eq!(edits(&a), vec![("f.j".into(), 1, 11)]);
}

/// The project's own function of a native's name (the native came
/// after it): it and its uses renamed, the native as it was.
#[test]
fn the_projects_function_of_a_natives_name_renamed_alone() {
    let own = "function GetUnitX takes unit u returns real\n    return 0.0\nendfunction\n";
    let (tmp, ws) = workspace("ren-shadow", &[("common.j", COMMON), ("own.j", own), ("f.j", CALL)]);
    let a = ren(&ws, &tmp, "f.j", 1, 12, "MyUnitX");
    let mut got = edits(&a);
    got.sort();
    assert_eq!(got, vec![("f.j".into(), 1, 11), ("own.j".into(), 0, 9)]);
}

#[test]
fn refuses_nothing_under_the_cursor() {
    let (tmp, ws) = workspace("ren-nothing", &[("lib.j", LIB)]);
    assert!(ren(&ws, &tmp, "lib.j", 3, 2, "x").text.contains("no symbol"));
}

#[test]
fn refuses_invalid_names_and_keywords_of_every_language_involved() {
    let lua = "function main()\n  Helper(1)\nend\n";
    let (tmp, ws) = workspace("ren-names", &[("lib.j", LIB), ("main.lua", lua)]);
    let try_name = |new: &str| ren(&ws, &tmp, "lib.j", 0, 10, new).text;
    assert!(try_name("2fast").contains("isn't a valid name"));
    assert!(try_name("has space").contains("isn't a valid name"));
    assert!(try_name("_hidden").contains("must start with a letter"));
    assert!(try_name("Trailing_").contains("can't end with `_`"));
    assert!(try_name("endfunction").contains("keyword in JASS"));
    assert!(try_name("library").contains("keyword in JASS")); // vJASS counts
    assert!(try_name("repeat").contains("keyword in Lua")); // used from Lua too
    assert!(try_name("Fine_Name2").is_empty());
}

#[test]
fn refuses_a_name_already_declared_in_the_same_scope() {
    let (tmp, ws) = workspace("ren-conflict", &[("lib.j", LIB), ("main.j", USER)]);
    let a = ren(&ws, &tmp, "main.j", 1, 10, "Main");
    assert_eq!(a.text, "`Main` is already declared in main.j:1.");
    // A local may take a name used elsewhere in the project.
    assert!(ren(&ws, &tmp, "lib.j", 2, 12, "Main").text.is_empty());
    // ...but not one of its own function's.
    assert!(ren(&ws, &tmp, "lib.j", 2, 12, "n").text.contains("already declared"));
}

#[test]
fn members_are_renamed_only_when_declared_once() {
    let zinc = "\
library L {
    public struct A { integer x; method get() -> integer { return this.x; } }
}
";
    let (tmp, ws) = workspace("ren-member", &[("a.zn", zinc)]);
    let a = ren(&ws, &tmp, "a.zn", 1, 71, "y");
    assert_eq!(edits(&a), vec![("a.zn".into(), 1, 30), ("a.zn".into(), 1, 71)]);

    let two = format!("{zinc}library M {{ public struct B {{ integer x; }} }}\n");
    let (tmp, ws) = workspace("ren-member-two", &[("a.zn", &two)]);
    let a = ren(&ws, &tmp, "a.zn", 1, 71, "y");
    assert!(a.text.contains("declared 2 times"), "{}", a.text);
}

#[test]
fn an_angelscript_class_takes_its_constructors_along() {
    let src = "class Unit {\n    Unit() { }\n    ~Unit() { }\n}\nvoid f() { Unit u; Unit@ p = Unit(); }\n";
    let (tmp, ws) = workspace("ren-class", &[("u.as", src)]);
    let expected: Vec<(String, u32, u32)> = vec![
        ("u.as".into(), 0, 6),
        ("u.as".into(), 1, 4),
        ("u.as".into(), 2, 5),
        ("u.as".into(), 4, 11),
        ("u.as".into(), 4, 19),
        ("u.as".into(), 4, 29),
    ];
    // From the class name...
    let mut got = edits(&ren(&ws, &tmp, "u.as", 0, 7, "Hero"));
    got.sort();
    assert_eq!(got, expected);
    // ...or from the constructor.
    let mut got = edits(&ren(&ws, &tmp, "u.as", 1, 5, "Hero"));
    got.sort();
    assert_eq!(got, expected);
}

#[test]
fn the_same_name_is_no_edit() {
    let (tmp, ws) = workspace("ren-same", &[("lib.j", LIB)]);
    assert_eq!(ren(&ws, &tmp, "lib.j", 0, 10, "Helper"), Answer::default());
}

#[test]
fn angelscript_rename_conflicts_only_within_the_namespace() {
    let src = "namespace A { class X { } }\nnamespace B { class Y { } }\nvoid f() { A::X@ x; }\n";
    let (tmp, ws) = workspace("ren-as-ns", &[("n.as", src)]);
    // B already has a `Y`, A doesn't: renaming A::X to Y is fine.
    let a = ren(&ws, &tmp, "n.as", 0, 21, "Y");
    assert_eq!(edits(&a), vec![("n.as".into(), 0, 20), ("n.as".into(), 2, 14)]);
    // ...but not B::Y to... a name B already has.
    let src2 = format!("{src}namespace B {{ class Z {{ }} }}\n");
    let (tmp, ws) = workspace("ren-as-ns2", &[("n.as", &src2)]);
    let a = ren(&ws, &tmp, "n.as", 1, 21, "Z");
    assert_eq!(a.text, "`Z` is already declared in n.as:4.");
}

#[test]
fn a_maps_script_is_left_out_of_renames_and_archives_say_if_they_can_be_written() {
    let (tmp, mut ws) = workspace("ren-map", &[("lib.j", LIB)]);
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=.\n").unwrap();
    ws.disk_changed(&[tmp.0.join("wc3.bni")]);
    crate::map::tests::make_map(&tmp.0.join("Test.w3x"), &[("war3map.j", USER)]);
    ws.disk_changed(&[tmp.0.join("Test.w3x")]);
    ws.take_reports();
    // A map's war3map.j is an earlier build's, strict JASS: a whole
    // program, which sees nothing of the project's and isn't renamed with it.
    let a = ren(&ws, &tmp, "lib.j", 0, 10, "Assist");
    let files: Vec<String> = edits(&a).into_iter().map(|(f, _, _)| f).collect();
    assert!(files.contains(&"lib.j".to_string()) && !files.contains(&"war3map.j".to_string()), "{files:?}");
    assert!(!a.locations.iter().any(|l| l.id.contains("Test.w3x")));

    // An archive that can't be written refuses.
    assert!(crate::mapfs::readonly(&tmp.0.join("Test.w3x")).is_none());
    assert!(crate::mapfs::readonly(&tmp.0.join("Missing.w3x")).is_some());
}

#[test]
fn content_answers_with_the_text_of_a_file_in_a_map() {
    let (tmp, mut ws) = workspace("content-map", &[]);
    let map = tmp.0.join("Test.w3x");
    crate::map::tests::make_map(&map, &[("war3map.j", USER)]);
    ws.disk_changed(std::slice::from_ref(&map));
    ws.take_reports();
    let answer = |id: &std::path::Path| crate::index::answer(&ws, crate::index::QueryKind::Content, &id.to_string_lossy(), Position::new(0, 0), "");
    assert_eq!(answer(&map.join("war3map.j")).text, USER);
    assert_eq!(answer(&map.join("missing.j")).text, "");
}

#[test]
fn a_maps_script_renames_in_itself_and_init_trig_follows_its_trigger() {
    let (tmp, mut ws) = workspace("ren-we", &[]);
    let custom = wct_rs::CustomText {
        magic: false,
        version: 1,
        comment: vec![],
        header: wct_rs::Code::new(b"function Shared takes nothing returns nothing\nendfunction\n"),
        triggers: vec![wct_rs::Code::new(b"function InitTrig_A takes nothing returns nothing\n    call Shared()\nendfunction\n")],
    };
    let script = "globals\n    integer udg_Count = 0\nendglobals\nfunction Shared takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\n    set udg_Count = 1\n    call Shared()\nendfunction\n";
    let map = tmp.0.join("Test.w3x");
    let wct = custom.to_bytes().unwrap();
    crate::map::tests::make_map_bytes(&map, &[("war3map.j", script.as_bytes().to_vec()), ("war3map.wct", wct), ("war3map.wtg", b"WTG!".to_vec())]);
    ws.disk_changed(std::slice::from_ref(&map));
    ws.take_reports();
    // By a declaration's name in a file of the map.
    let by_name = |file: &str, name: &str, new: &str| -> Answer {
        let id = map.join(file).to_string_lossy().into_owned();
        let (doc, occ) = ws.file(&id).unwrap_or_else(|| panic!("{id}"));
        let o = occ.iter().find(|o| o.declaration && o.name == name).unwrap();
        let line = doc.text.lines().nth(o.line - 1).unwrap();
        let ch = line.chars().take(o.col - 1).collect::<String>().encode_utf16().count() as u32;
        rename(&ws, &id, Position::new(o.line as u32 - 1, ch), new)
    };
    // In the map's script (strict JASS, a whole program apart): renamed in
    // it alone, a hotfix the next build makes anew.
    let files: Vec<String> = edits(&by_name("war3map.j", "udg_Count", "udg_Total")).into_iter().map(|(f, _, _)| f).collect();
    assert_eq!(files, ["war3map.j", "war3map.j"]);
    // A trigger's InitTrig_: the trigger's name.
    let a = by_name("war3map.wct", "InitTrig_A", "InitTrig_B");
    assert!(a.text.starts_with("`InitTrig_A` is what World Editor's script calls for the trigger `A`"), "{}", a.text);
    // The custom script's own: in it only; its copy in war3map.j, in that
    // file only. Neither reaches the other.
    let files: Vec<String> = edits(&by_name("war3map.wct", "Shared", "Common")).into_iter().map(|(f, _, _)| f).collect();
    assert_eq!(files, ["war3map.wct", "war3map.wct"]);
    let files: Vec<String> = edits(&by_name("war3map.j", "Shared", "Common")).into_iter().map(|(f, _, _)| f).collect();
    assert_eq!(files, ["war3map.j", "war3map.j"]);
    // Without triggers beside it, a war3map.j is the map's own code.
    let plain = tmp.0.join("Plain.w3x");
    crate::map::tests::make_map(&plain, &[("war3map.j", script)]);
    ws.disk_changed(std::slice::from_ref(&plain));
    ws.take_reports();
    let id = plain.join("war3map.j").to_string_lossy().into_owned();
    assert!(rename(&ws, &id, Position::new(1, 12), "udg_Total").text.is_empty());
}

/// vJASS: a library's public name renamed everywhere it's spelled: alone
/// inside it, `Lib_` and it outside (`Lib_Start` to `Lib_Go`, its own part
/// replaced); another library's `Start` left.
#[test]
fn a_public_name_renamed_with_its_library_s_spelling() {
    let (tmp, ws) = workspace("rename-public", &[
        ("lib.j", "library Lib\n    public function Start takes nothing returns nothing\n    endfunction\n    function Use takes nothing returns nothing\n        call Start()\n    endfunction\nendlibrary\nlibrary Other\n    public function Start takes nothing returns nothing\n    endfunction\nendlibrary\n"),
        ("out.j", "function Out takes nothing returns nothing\n    call Lib_Start()\n    call Other_Start()\nendfunction\n"),
    ]);
    // From the use outside: its own part to edit.
    let prep = prepare(&ws, &id(&tmp, "out.j"), Position::new(1, 12));
    assert_eq!(prep.locations.iter().map(|l| (l.range.start.line, l.range.start.character, l.range.end.character)).collect::<Vec<_>>(), [(1, 13, 18)], "{}", prep.text);
    let mut got: Vec<(String, u32, u32, u32)> = ren(&ws, &tmp, "out.j", 1, 12, "Go").locations.into_iter().map(|l| (file_name(&l.id).to_string(), l.range.start.line, l.range.start.character, l.range.end.character)).collect();
    got.sort();
    assert_eq!(got, [("lib.j".to_string(), 1, 20, 25), ("lib.j".to_string(), 4, 13, 18), ("out.j".to_string(), 1, 13, 18)]);
}

/// `ExecuteFunc("Helper")` (or of a constant of "Helper") is a call of
/// it: renamed with it, in the string, from the string too.
#[test]
fn execute_funcs_string_is_renamed_with_its_function() {
    let user = "globals\n    constant string NAME = \"Helper\"\nendglobals\nfunction Main takes nothing returns nothing\n    call ExecuteFunc(\"Helper\")\n    call ExecuteFunc(NAME)\nendfunction\n";
    let (tmp, ws) = workspace("ren-exec", &[("lib.j", LIB), ("main.j", user)]);
    let want = vec![("lib.j".into(), 0, 9), ("main.j".into(), 1, 28), ("main.j".into(), 4, 22)];
    assert_eq!(edits(&ren(&ws, &tmp, "lib.j", 0, 10, "Assist")), want);
    assert_eq!(edits(&ren(&ws, &tmp, "main.j", 4, 24, "Assist")), want);
}
