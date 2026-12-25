use super::*;
use crate::project::tests::TempDir;

fn workspace(name: &str, manifest: &str, files: &[(&str, &str)]) -> (TempDir, Workspace) {
    let tmp = TempDir::new(name);
    std::fs::write(tmp.0.join("wc3.bni"), manifest).unwrap();
    for (file, text) in files {
        let path = tmp.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut ws = Workspace::default();
    ws.set_roots(vec![tmp.0.clone()]);
    ws.take_reports();
    (tmp, ws)
}

fn id(tmp: &TempDir, file: &str) -> String {
    tmp.0.join(file).to_string_lossy().into_owned()
}

/// Each file changed (its name) and its text fixed.
fn fixed_files(answer: &Answer, ws: &Workspace) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = answer
        .locations
        .iter()
        .map(|l| {
            // A new file: its text.
            let Some((doc, _)) = ws.file(&l.id) else {
                return (std::path::Path::new(&l.id).file_name().unwrap().to_string_lossy().into_owned(), l.name.clone());
            };
            let lines: Vec<&str> = parser_rs::lines::split_inclusive(&doc.text).collect();
            let text = format!("{}{}{}", lines[..l.range.start.line as usize].concat(), l.name, lines[l.range.end.line as usize..].concat());
            (std::path::Path::new(&l.id).file_name().unwrap().to_string_lossy().into_owned(), text)
        })
        .collect();
    out.sort();
    out
}

const VM: &str = "// @vjass.enable=0\nfunction F takes nothing returns nothing\n    local integer i = 0\n    if (i > 0) then\n        call F()\n    else\n    endif\nendfunction\n";
const VM_FIXED: &str = "// @vjass.enable=0\nfunction F\n    integer i = 0\n    if i > 0 then\n        F()\n    endif\nendfunction\n";
const MAP: &str = "function main takes nothing returns nothing\n    if (true) then\n        call main()\n    endif\nendfunction\n";
const MAP_FIXED: &str = "function main takes nothing returns nothing\n    if true then\n        call main()\n    endif\nendfunction\n";

#[test]
fn a_source_is_fixed_with_the_code_it_goes_with_never_the_maps_script() {
    let (tmp, ws) = workspace(
        "fix-sources",
        "[map]\nroot=map\n[code]\nsources=src\n",
        &[("src/a.j", VM), ("src/b.j", &VM.replace("F", "G")), ("map/war3map.j", MAP)],
    );
    let answer = fix(&ws, &id(&tmp, "src/a.j"));
    assert_eq!(
        fixed_files(&answer, &ws),
        vec![("a.j".to_string(), VM_FIXED.to_string()), ("b.j".to_string(), VM_FIXED.replace("F", "G"))]
    );
    let said: serde_json::Value = serde_json::from_str(&answer.text).unwrap();
    assert_eq!(said["files"], 2);
    assert_eq!(said["counts"]["redundant-call"], 2);
    assert_eq!(said["counts"]["empty-else"], 2);
}

#[test]
fn the_maps_script_is_fixed_alone_and_stays_strict() {
    let (tmp, ws) = workspace("fix-map", "[map]\nroot=map\n[code]\nsources=src\n", &[("src/a.j", VM), ("map/war3map.j", MAP)]);
    let answer = fix(&ws, &id(&tmp, "map/war3map.j"));
    assert_eq!(fixed_files(&answer, &ws), vec![("war3map.j".to_string(), MAP_FIXED.to_string())]);
}

#[test]
fn a_fix_turned_off_in_the_manifest_is_not_made() {
    let (tmp, ws) = workspace("fix-off", "[code]\nsources=src\n[fix]\nredundant-call=0\nempty-else=0\n", &[("src/a.j", VM)]);
    let answer = fix(&ws, &id(&tmp, "src/a.j"));
    let text = &fixed_files(&answer, &ws)[0].1;
    assert!(text.contains("call F()") && text.contains("else") && text.contains("if i > 0 then"), "{text}");
}

#[test]
fn a_fix_whose_lint_rule_is_on_is_not_made() {
    let (tmp, ws) = workspace("fix-lint", "[code]\nsources=src\n[lint]\nimplicit-keyword=error\n", &[("src/a.j", VM)]);
    let answer = fix(&ws, &id(&tmp, "src/a.j"));
    let text = &fixed_files(&answer, &ws)[0].1;
    assert!(text.contains("call F()") && text.contains("local integer") && text.starts_with("// @vjass.enable=0\nfunction F\n"), "{text}");
}

#[test]
fn the_manifest_says_what_it_cannot_read_in_fix() {
    let (_, issues) = crate::project::load(std::path::Path::new("/p"), "[fix]\nempty-else=0\nnothing-such=0\nredundant-set=no\n");
    let messages: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
    assert!(messages.iter().any(|m| m.contains("unknown fix 'nothing-such'")), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("'redundant-set' is 1 or 0")), "{messages:?}");
    let (project, _) = crate::project::load(std::path::Path::new("/p"), "[fix]\nempty-else=0\n");
    assert!(project.fixes_off.contains("empty-else"));
}

#[test]
fn actions_at_the_lines_asked() {
    let (tmp, ws) = workspace("fix-actions", "[code]\nsources=src\n", &[("src/a.j", "function F takes nothing returns nothing\n    if (1 < 2) then\n        call F()\n    else\n    endif\nendfunction\n")]);
    let id = id(&tmp, "src/a.j");
    let got: serde_json::Value = serde_json::from_str(&actions(&ws, &id, 1, 1)).unwrap();
    let names: Vec<_> = got.as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap().to_string()).collect();
    assert!(names.contains(&"redundant-parentheses".to_string()), "{got}");
    let p = got.as_array().unwrap().iter().find(|a| a["name"] == "redundant-parentheses").unwrap();
    assert_eq!(p["title"], "Remove the redundant parentheses");
    assert_eq!(p["edits"][0], serde_json::json!([1, 7, 1, 8, ""]));
    let none: serde_json::Value = serde_json::from_str(&actions(&ws, &id, 2, 2)).unwrap();
    assert!(none.as_array().unwrap().iter().all(|a| a["name"] != "redundant-parentheses"), "{none}");
}

#[test]
fn actions_in_zinc_lua_and_angelscript() {
    let (tmp, ws) = workspace(
        "fix-actions-langs",
        "[code]\nsources=src\n",
        &[
            ("src/a.zn", "//! zinc\nlibrary A {\n    function F() {\n        integer a = 1;\n        if (true) { F(); } else {}\n    }\n}\n//! endzinc\n"),
            ("src/b.lua", "local function f()\n  local a = 1\n  if x then f() else end\nend\nf()\n"),
            ("src/c.as", "void f() {\n  int a = 1;\n  if (true) { f(); } else {}\n}\n"),
        ],
    );
    let names = |file: &str, line: u32| -> Vec<String> {
        let got: serde_json::Value = serde_json::from_str(&actions(&ws, &id(&tmp, file), line, line)).unwrap();
        got.as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(names("src/a.zn", 3), ["unused-local"]);
    assert_eq!(names("src/a.zn", 4), ["empty-else"]);
    assert_eq!(names("src/b.lua", 1), ["unused-local"]);
    assert_eq!(names("src/b.lua", 2), ["empty-else"]);
    assert_eq!(names("src/c.as", 1), ["unused-local"]);
    assert_eq!(names("src/c.as", 2), ["empty-else"]);
    assert!(names("src/c.as", 0).is_empty());
}

/// What the project finds unused goes with Fix, in every file of it; one
/// whose warning is suppressed stays, and `[fix] unused-function=0` keeps
/// functions. One of no parameters (`unused-function-takes-nothing`, off
/// by default: an `ExecuteFunc` may call it) stays too.
#[test]
fn what_nothing_uses_is_removed() {
    let a = "integer used = 0\ninteger lonely = 0\n// @lint-ignore unused-global\ninteger kept = 0\nfunction Nobody takes integer x\n    used = x\nendfunction\nfunction Maybe\n    used = 3\nendfunction\nfunction Called\n    used = 2\nendfunction\nfunction main\nendfunction\n";
    let b = "integer alone = 0\nfunction config\n    Called()\nendfunction\n";
    let (tmp, mut ws) = workspace("fix-unused", "[code]\nsources=.\n", &[("a.j", a), ("b.j", b)]);
    while !ws.is_idle() {
        ws.take_reports();
    }
    let answer = fix(&ws, &id(&tmp, "a.j"));
    assert_eq!(
        fixed_files(&answer, &ws),
        vec![
            ("a.j".into(), "integer used = 0\n// @lint-ignore unused-global\ninteger kept = 0\nfunction Maybe\n    used = 3\nendfunction\nfunction Called\n    used = 2\nendfunction\nfunction main\nendfunction\n".into()),
            ("b.j".into(), "function config\n    Called()\nendfunction\n".into()),
        ]
    );
    let (tmp, mut ws) = workspace("fix-unused-off", "[code]\nsources=.\n[fix]\nunused-function=0\n", &[("a.j", a), ("b.j", b)]);
    while !ws.is_idle() {
        ws.take_reports();
    }
    let answer = fix(&ws, &id(&tmp, "a.j"));
    assert!(fixed_files(&answer, &ws)[0].1.contains("function Nobody"));
}

/// A function doing one thing called once goes into its call; an empty
/// one goes with its calls; one given as code (`function F`) stays.
#[test]
fn functions_that_neednt_be_go() {
    let a = "function Trig_A_Func001C returns boolean\n    return udg_n >= 1\nendfunction\nfunction Nothing\nendfunction\nfunction Trig_A_Actions\n    if Trig_A_Func001C() then\n        Nothing()\n    endif\nendfunction\nfunction Hit\n    udg_n = 2\nendfunction\nfunction main\n    TriggerAddAction(CreateTrigger(), function Trig_A_Actions)\n    TriggerAddAction(CreateTrigger(), function Hit)\nendfunction\ninteger udg_n = 0\n";
    let (tmp, mut ws) = workspace("fix-inline", "[code]\nsources=.\n", &[("a.j", a)]);
    while !ws.is_idle() {
        ws.take_reports();
    }
    let answer = fix(&ws, &id(&tmp, "a.j"));
    assert_eq!(
        fixed_files(&answer, &ws),
        // (the if left empty, its condition only reading: empty-if's)
        vec![("a.j".into(), "function Trig_A_Actions\nendfunction\nfunction Hit\n    udg_n = 2\nendfunction\nfunction main\n    TriggerAddAction(CreateTrigger(), function Trig_A_Actions)\n    TriggerAddAction(CreateTrigger(), function Hit)\nendfunction\ninteger udg_n = 0\n".into())]
    );
}

#[test]
fn the_same_functions_of_triggers_are_one_in_functions() {
    // Split's layout: two triggers' callbacks the same; the one kept used by both: to functions/.
    let a = "function Trig_A_Func001A\n    call RemoveUnit(GetEnumUnit())\nendfunction\nfunction Trig_A_Actions\n    call ForGroup(null, function Trig_A_Func001A)\nendfunction\n";
    let b = "function Trig_B_Func004A\n    // gone\n    call RemoveUnit( GetEnumUnit() )\nendfunction\nfunction Trig_B_Actions\n    call ForGroup(null, function Trig_B_Func004A)\nendfunction\n";
    let tmp = TempDir::new("fix-same");
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=src\n").unwrap();
    std::fs::create_dir_all(tmp.0.join("src/triggers")).unwrap();
    std::fs::write(tmp.0.join("src/triggers/A.j"), a).unwrap();
    std::fs::write(tmp.0.join("src/triggers/B.j"), b).unwrap();
    // main's calls (the layout's map.j): uses, not another file's.
    std::fs::write(tmp.0.join("src/map.j"), "function main\n    Trig_A_Actions()\n    Trig_B_Actions()\nendfunction\n").unwrap();
    let mut ws = Workspace::default();
    ws.set_roots(vec![tmp.0.clone()]);
    // Said first: the copy, and the one kept as used by another file once its uses are.
    let mut rules: Vec<(String, &str)> = Vec::new();
    for msg in ws.take_reports() {
        if let crate::protocol::ServerMsg::File { id, diagnostics, .. } = msg {
            let file = std::path::Path::new(&id).file_name().unwrap().to_string_lossy().into_owned();
            rules.extend(diagnostics.iter().filter(|d| d.rule.ends_with("-function") && d.rule != "unused-function").map(|d| (file.clone(), d.rule)));
        }
    }
    rules.sort();
    assert_eq!(rules, [("B.j".to_string(), "duplicate-function")]);
    let answer = fix(&ws, &id(&tmp, "src/triggers/A.j"));
    let files = fixed_files(&answer, &ws);
    assert_eq!(
        files,
        vec![
            ("A.j".to_string(), "function Trig_A_Actions\n    ForGroup(null, function Trig_A_Func001A)\nendfunction\n".to_string()),
            ("B.j".to_string(), "function Trig_B_Actions\n    ForGroup(null, function Trig_A_Func001A)\nendfunction\n".to_string()),
            ("Trig_A_Func001A.j".to_string(), "function Trig_A_Func001A\n    RemoveUnit(GetEnumUnit())\nendfunction\n".to_string()),
            // A's Actions only pass on: written there; B's name the copy gone: kept.
            ("map.j".to_string(), "function main\n    ForGroup(null, function Trig_A_Func001A)\n    Trig_B_Actions()\nendfunction\n".to_string()),
        ]
    );
    assert!(answer.locations.iter().any(|l| l.id == id(&tmp, "src/functions/Trig_A_Func001A.j")));
    let said: serde_json::Value = serde_json::from_str(&answer.text).unwrap();
    assert_eq!((said["counts"]["duplicate-function"].as_u64(), said["counts"]["shared-function"].as_u64()), (Some(1), Some(1)));
}

/// What an `ExecuteFunc` of a name made as the game runs may call stays:
/// an empty function, one the same as another, one called once.
#[test]
fn what_a_name_made_as_the_game_runs_may_call_stays() {
    let text = "function a_start takes nothing returns nothing\nendfunction\nfunction b_stop takes nothing returns nothing\nendfunction\nfunction c_start takes nothing returns nothing\n    call BJDebugMsg(\"x\")\n    call BJDebugMsg(\"y\")\nendfunction\nfunction d_start takes nothing returns nothing\n    call BJDebugMsg(\"x\")\n    call BJDebugMsg(\"y\")\nendfunction\nfunction main takes nothing returns nothing\n    local string id = I2S(1)\n    call ExecuteFunc(id + \"_start\")\n    call c_start()\nendfunction\n";
    let (tmp, ws) = workspace("fix-computed", "[code]\nsources=src\n", &[("src/a.j", text)]);
    let out = &fixed_files(&fix(&ws, &id(&tmp, "src/a.j")), &ws)[0].1;
    for (name, there) in [("a_start", true), ("b_stop", false), ("c_start", true), ("d_start", true)] {
        assert_eq!(out.contains(&format!("function {name}")), there, "{name}: {out}");
    }
}

/// An `ExecuteFunc` of a field only ever given told names calls those: no
/// other function is kept for it.
#[test]
fn a_fields_names_are_what_it_calls() {
    let text = "struct Spell\n    string onEnd = null\nendstruct\nfunction Ended takes nothing returns nothing\nendfunction\nfunction Other takes nothing returns nothing\nendfunction\nfunction main takes nothing returns nothing\n    local Spell s = Spell.create()\n    set s.onEnd = \"Ended\"\n    call ExecuteFunc(s.onEnd)\nendfunction\n";
    let (tmp, ws) = workspace("fix-field", "[code]\nsources=src\n", &[("src/a.j", text)]);
    let out = &fixed_files(&fix(&ws, &id(&tmp, "src/a.j")), &ws)[0].1;
    assert!(out.contains("function Ended") && !out.contains("function Other"), "{out}");
}
