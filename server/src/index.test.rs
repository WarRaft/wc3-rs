use super::*;
use crate::document::Language;
use crate::project::tests::TempDir;

/// A workspace with `files` (name, text) in one project, all on disk.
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

/// (file name, line, character) of each location.
fn places(answer: &Answer) -> Vec<(String, u32, u32)> {
    answer
        .locations
        .iter()
        .map(|l| {
            let file = std::path::Path::new(&l.id).file_name().unwrap().to_string_lossy().into_owned();
            (file, l.range.start.line, l.range.start.character)
        })
        .collect()
}

const COMMON: &str = "\
type unit extends handle
native GetUnitX takes unit whichUnit returns real
";

const MAIN: &str = "\
globals
    unit hero = null
endglobals
function Helper takes unit u returns real
    local real x = GetUnitX(u)
    return x
endfunction
function Main takes nothing returns nothing
    local real x = Helper(hero)
endfunction
";

fn ask(ws: &Workspace, tmp: &TempDir, kind: QueryKind, line: u32, character: u32) -> Answer {
    answer(ws, kind, &id(tmp, "main.j"), Position::new(line, character), "")
}

#[test]
fn definition_crosses_files() {
    let (tmp, ws) = workspace("index-def", &[("common.j", COMMON), ("main.j", MAIN)]);
    // `GetUnitX` in Helper's body → its native in common.j.
    let a = ask(&ws, &tmp, QueryKind::Definition, 4, 22);
    assert_eq!(places(&a), vec![("common.j".into(), 1, 7)]);
    assert_eq!(a.locations[0].kind, SymbolKind::Native);
    // `unit` (a type) in main.j → its `type` in common.j.
    let a = ask(&ws, &tmp, QueryKind::Definition, 1, 5);
    assert_eq!(places(&a), vec![("common.j".into(), 0, 5)]);
}

#[test]
fn locals_resolve_within_their_own_function() {
    let (tmp, ws) = workspace("index-locals", &[("main.j", MAIN)]);
    // `x` in Helper's `return x` → Helper's local, not Main's.
    let a = ask(&ws, &tmp, QueryKind::Definition, 5, 11);
    assert_eq!(places(&a), vec![("main.j".into(), 4, 15)]);
    let a = ask(&ws, &tmp, QueryKind::References, 5, 11);
    assert_eq!(places(&a), vec![("main.j".into(), 4, 15), ("main.j".into(), 5, 11)]);
}

#[test]
fn references_include_every_file_and_the_declaration() {
    let (tmp, ws) = workspace("index-refs", &[
        ("common.j", COMMON),
        ("main.j", MAIN),
        ("other.j", "function O takes nothing returns real\n    return GetUnitX(null)\nendfunction\n"),
    ]);
    let a = ask(&ws, &tmp, QueryKind::References, 4, 22);
    assert_eq!(
        places(&a),
        vec![("common.j".into(), 1, 7), ("main.j".into(), 4, 19), ("other.j".into(), 1, 11)]
    );
}

#[test]
fn hover_shows_the_declaration_line() {
    let (tmp, ws) = workspace("index-hover", &[("common.j", COMMON), ("main.j", MAIN)]);
    let a = ask(&ws, &tmp, QueryKind::Hover, 4, 22);
    assert_eq!(a.text, "```jass\nnative GetUnitX takes unit whichUnit returns real\n```\n*common.j:2*");

    // Its doc comment (jassdoc's format) under it.
    let documented = "type unit extends handle\n/**\nWhere it stands.\n@param whichUnit The unit.\n@async\n*/\nnative GetUnitX takes unit whichUnit returns real\n";
    let (tmp, ws) = workspace("index-hover-doc", &[("common.j", documented), ("main.j", MAIN)]);
    let a = ask(&ws, &tmp, QueryKind::Hover, 4, 22);
    assert!(a.text.ends_with("*common.j:7*\n\nWhere it stands.\n\n- `whichUnit` — The unit.\n\n*Asynchronous: its result may differ between players.*"), "{}", a.text);

    // Undeclared: said so.
    let (tmp, ws) = workspace("index-hover-none", &[("main.j", MAIN)]);
    let a = ask(&ws, &tmp, QueryKind::Hover, 4, 22);
    assert!(a.text.contains("`GetUnitX`") && a.text.contains("not declared"));
}

#[test]
fn a_games_native_links_its_post_on_the_site() {
    let tmp = TempDir::new("index-game-native");
    for (file, text) in [
        ("game/Scripts/common.j", COMMON),
        ("p/wc3.bni", "[project]\ngame=../game\n[code]\nsources=.\n"),
        ("p/main.j", MAIN),
    ] {
        let path = tmp.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut ws = Workspace::default();
    ws.set_roots(vec![tmp.0.join("p")]);
    ws.take_reports();
    let main = tmp.0.join("p/main.j").to_string_lossy().into_owned();
    let a = answer(&ws, QueryKind::Hover, &main, Position::new(4, 22), "");
    assert!(a.text.starts_with("```jass\nnative GetUnitX"), "{}", a.text);
    // Its post on the site (the base the editor gives): its comments.
    assert!(crate::declarations::add("https://warraft.org", crate::declarations::tests::JSON).is_some());
    let a = answer(&ws, QueryKind::Hover, &main, Position::new(4, 22), "");
    let url = jass_rs::declarations::post_url("GetUnitX").expect("the base has GetUnitX");
    assert!(a.text.ends_with(&format!("\n\n[warraft.org: GetUnitX, comments]({url})")), "{}", a.text);
    assert!(url.starts_with("https://warraft.org/post/"), "{url}");
}

#[test]
fn a_rawcode_where_an_objects_id_goes() {
    let src = "// Makes one.\n// @param t @rawcode unit|item The type.\nfunction Make takes integer n, integer t returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Make(Max(1, 2), 'hfoo')\n    call Make('hfoo', 'zzzz')\nendfunction\nfunction Max takes integer a, integer b returns integer\n    return a\nendfunction\n";
    let (tmp, ws) = workspace("index-rawcode", &[("main.j", src)]);
    let main = id(&tmp, "main.j");
    let arg = rawcode_argument(&ws, &main, Position::new(5, 27)).unwrap();
    assert_eq!((arg.code.as_str(), arg.param.as_str(), arg.function.as_str()), ("hfoo", "t", "Make"));
    // The first argument isn't one; nor is anything but a literal.
    assert_eq!(rawcode_argument(&ws, &main, Position::new(6, 15)), None);
    assert_eq!(rawcode_argument(&ws, &main, Position::new(5, 15)), None);
    let mut names = crate::names::Names::default();
    let named = |name: &str, custom| w3abdhqtu_rs::names::Named { name: name.into(), suffix: String::new(), custom, hero: false };
    names.objects.of.insert(w3abdhqtu_rs::Kind::Item, [("hfoo".to_string(), named("Hat", true))].into());
    assert!(rawcode_hover(&arg, &names).starts_with("`'hfoo'`: **Hat**, an item of the map's"), "{}", rawcode_hover(&arg, &names));
    // Its link, to the object: its id, its kinds.
    let links = answer(&ws, QueryKind::PathLinks, &main, Position::new(0, 0), "");
    let objects: Vec<(u32, u32, &str, &str)> = links.locations.iter().map(|l| (l.range.start.line, l.range.start.character, l.name.as_str(), l.container.as_str())).collect();
    assert_eq!(objects, [(5, 26, "hfoo", "object:unit,item"), (6, 23, "zzzz", "object:unit,item")]);
    // Typed: the objects of its kinds, over what's typed (not the closing quote).
    let (typed, range) = rawcode_typed(&ws, &main, Position::new(5, 28)).unwrap();
    assert_eq!((typed.code.as_str(), range.start.character, range.end.character), ("hf", 26, 30));
    let a = rawcode_completion(&typed, range, &names);
    assert_eq!(a.locations.iter().map(|l| (l.name.as_str(), l.container.as_str())).collect::<Vec<_>>(), [("hfoo", "Hat · item of the map's")]);
    // Not in a string; not where no object goes.
    assert_eq!(rawcode_typed(&ws, &main, Position::new(6, 15)).map(|t| t.0), None);
    assert_eq!(object_names("hfoo, zzzz,", &names), r#"{"hfoo":["Hat","item"]}"#);
    let missing = rawcode_argument(&ws, &main, Position::new(6, 24)).unwrap();
    assert!(rawcode_hover(&missing, &names).contains("**no such object**: neither the game's nor the map's unit or item"));
}

#[test]
fn colors_of_calls_whose_declaration_says_so() {
    let src = "// @color r g b a\nfunction Tint takes unit u, integer r, integer g, integer b, integer a returns nothing\nendfunction\n// @color r g b\nfunction Paint takes integer r, integer g, integer b returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Tint(null, 255, $80, 0x10, 128)\n    call Paint(1, 2, 3) // Paint(9, 9, 9)\n    call Tint(null, 255, x, 0, 0)\n    call Paint(300, 0, 0)\nendfunction\n";
    let (tmp, ws) = workspace("index-colors", &[("main.j", src)]);
    let main = id(&tmp, "main.j");
    assert_eq!(code_colors(&ws, &main), "[[7,20,7,39,255,128,16,128],[8,15,8,22,1,2,3,255]]");
    assert_eq!(answer(&ws, QueryKind::Colors, &main, Position::new(0, 0), "").text, code_colors(&ws, &main));
}

#[test]
fn nothing_under_the_cursor_is_an_empty_answer() {
    let (tmp, ws) = workspace("index-empty", &[("main.j", MAIN)]);
    assert_eq!(ask(&ws, &tmp, QueryKind::Definition, 3, 0), Answer::default()); // `function`
    assert_eq!(answer(&ws, QueryKind::Definition, "nope", Position::new(0, 0), ""), Answer::default());
}

#[test]
fn document_symbols_are_the_files_project_wide_declarations() {
    let (tmp, ws) = workspace("index-doc", &[("main.j", MAIN)]);
    let a = ask(&ws, &tmp, QueryKind::DocumentSymbols, 0, 0);
    let names: Vec<_> = a.locations.iter().map(|l| (l.name.as_str(), l.kind)).collect();
    assert_eq!(
        names,
        vec![("hero", SymbolKind::Global), ("Helper", SymbolKind::Function), ("Main", SymbolKind::Function)]
    );
}

#[test]
fn workspace_symbols_match_case_insensitively_across_files() {
    let (tmp, ws) = workspace("index-ws", &[("common.j", COMMON), ("main.j", MAIN)]);
    let a = answer(&ws, QueryKind::WorkspaceSymbols, "", Position::default(), "unit");
    let names: Vec<_> = a.locations.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, vec!["GetUnitX", "unit"]);
    let _ = tmp;
}

#[test]
fn open_documents_answer_from_the_editor_text() {
    let (tmp, mut ws) = workspace("index-open", &[("common.j", COMMON), ("main.j", MAIN)]);
    // In the editor, main.j now declares its own GetUnitX.
    let main = tmp.0.join("main.j");
    let text = format!("{MAIN}function GetUnitX takes unit u returns real\n    return 0.\nendfunction\n");
    ws.open(id(&tmp, "main.j"), Some(main), Language::Jass, 2, text);
    ws.take_reports();
    let a = ask(&ws, &tmp, QueryKind::Definition, 4, 22);
    assert_eq!(places(&a), vec![("common.j".into(), 1, 7), ("main.j".into(), 10, 9)]);
}

const ZINC: &str = "\
library Timers {
    public function StartTimer(real t) { Tick(); }
    function Tick() { }
    public struct Clock {
        real elapsed;
        method reset() { this.elapsed = 0.; }
    }
}
";

const USES_ZINC: &str = "\
function Go takes nothing returns nothing
    call StartTimer(1.)
    call Tick()
endfunction
";

fn ask_in(ws: &Workspace, tmp: &TempDir, file: &str, kind: QueryKind, line: u32, character: u32) -> Answer {
    answer(ws, kind, &id(tmp, file), Position::new(line, character), "")
}

#[test]
fn jass_reaches_public_zinc_but_not_private() {
    let (tmp, ws) = workspace("index-zinc-vis", &[("timers.zn", ZINC), ("go.j", USES_ZINC)]);
    // `StartTimer` in go.j → the public function in timers.zn.
    let a = ask_in(&ws, &tmp, "go.j", QueryKind::Definition, 1, 10);
    assert_eq!(places(&a), vec![("timers.zn".into(), 1, 20)]);
    // `Tick` is private to the library: go.j's `Tick` finds nothing...
    assert!(ask_in(&ws, &tmp, "go.j", QueryKind::Definition, 2, 10).locations.is_empty());
    // ...and the library's own call finds its declaration only.
    let a = ask_in(&ws, &tmp, "timers.zn", QueryKind::References, 2, 13);
    assert_eq!(places(&a), vec![("timers.zn".into(), 1, 41), ("timers.zn".into(), 2, 13)]);
}

#[test]
fn struct_members_resolve_by_name() {
    let (tmp, ws) = workspace("index-zinc-members", &[("timers.zn", ZINC)]);
    // `.elapsed` in reset() → the field.
    let a = ask_in(&ws, &tmp, "timers.zn", QueryKind::Definition, 5, 30);
    assert_eq!(places(&a), vec![("timers.zn".into(), 4, 13)]);
    assert_eq!(a.locations[0].kind, SymbolKind::Field);
}

#[test]
fn zinc_outline_lists_libraries_types_and_members() {
    let (tmp, ws) = workspace("index-zinc-outline", &[("timers.zn", ZINC)]);
    let a = ask_in(&ws, &tmp, "timers.zn", QueryKind::DocumentSymbols, 0, 0);
    let names: Vec<_> = a.locations.iter().map(|l| (l.name.as_str(), l.kind)).collect();
    assert_eq!(
        names,
        vec![
            ("Timers", SymbolKind::Library),
            ("StartTimer", SymbolKind::Function),
            ("Tick", SymbolKind::Function),
            ("Clock", SymbolKind::Struct),
            ("elapsed", SymbolKind::Field),
            ("reset", SymbolKind::Method),
        ]
    );
}

#[test]
fn zinc_inside_vjass_is_indexed() {
    let vjass = format!("// vJASS\n//! zinc\n{ZINC}//! endzinc\n");
    let (tmp, ws) = workspace("index-zinc-embedded", &[("map.j", &vjass), ("go.j", USES_ZINC)]);
    let a = ask_in(&ws, &tmp, "go.j", QueryKind::Definition, 1, 10);
    assert_eq!(places(&a), vec![("map.j".into(), 3, 20)]);
}

const LUA_UTIL: &str = "\
Util = {}
function Util.clamp(v, lo, hi) return math.max(lo, math.min(hi, v)) end
function StartGame()
  local t = CreateTimer()
  return Util.clamp(1, 0, 2)
end
";

const LUA_MAIN: &str = "\
function main()
  StartGame()
  local t = 0
end
";

#[test]
fn lua_globals_cross_files_and_reach_jass_natives() {
    let (tmp, ws) = workspace("index-lua", &[("common.j", COMMON_TIMER), ("util.lua", LUA_UTIL), ("main.lua", LUA_MAIN)]);
    // `StartGame` in main.lua → util.lua.
    let a = ask_in(&ws, &tmp, "main.lua", QueryKind::Definition, 1, 4);
    assert_eq!(places(&a), vec![("util.lua".into(), 2, 9)]);
    // `CreateTimer` in Lua → the JASS native.
    let a = ask_in(&ws, &tmp, "util.lua", QueryKind::Definition, 3, 14);
    assert_eq!(places(&a), vec![("common.j".into(), 0, 7)]);
    // Field `clamp`: defined by `function Util.clamp`.
    let a = ask_in(&ws, &tmp, "util.lua", QueryKind::Definition, 4, 16);
    assert_eq!(places(&a), vec![("util.lua".into(), 1, 14)]);
}

#[test]
fn lua_locals_stay_in_their_file_and_binding() {
    let (tmp, ws) = workspace("index-lua-locals", &[("util.lua", LUA_UTIL), ("main.lua", LUA_MAIN)]);
    // main.lua's `t` has nothing to do with util.lua's.
    let a = ask_in(&ws, &tmp, "main.lua", QueryKind::References, 2, 8);
    assert_eq!(places(&a), vec![("main.lua".into(), 2, 8)]);
    // `v` in clamp's body → its parameter.
    let a = ask_in(&ws, &tmp, "util.lua", QueryKind::Definition, 1, 65);
    assert_eq!(places(&a), vec![("util.lua".into(), 1, 20)]);
}

#[test]
fn lua_outline_lists_globals_functions_and_fields() {
    let (tmp, ws) = workspace("index-lua-outline", &[("util.lua", LUA_UTIL)]);
    let a = ask_in(&ws, &tmp, "util.lua", QueryKind::DocumentSymbols, 0, 0);
    let names: Vec<_> = a.locations.iter().map(|l| (l.name.as_str(), l.kind)).collect();
    assert_eq!(
        names,
        vec![("Util", SymbolKind::Global), ("clamp", SymbolKind::Function), ("StartGame", SymbolKind::Function)]
    );
}

const COMMON_TIMER: &str = "native CreateTimer takes nothing returns timer\n";

const AS_UNIT: &str = "\
class Unit {
    int hp;
    void damage(int amount) { hp -= amount; }
}
enum Color { Red, Green }
";

const AS_MAIN: &str = "\
void main() {
    Unit u;
    u.damage(2);
    Color c = Red;
}
";

#[test]
fn angelscript_classes_members_and_enums_cross_files() {
    let (tmp, ws) = workspace("index-as", &[("unit.as", AS_UNIT), ("main.as", &format!("{}#include \"unit.as\"\n", AS_MAIN))]);
    // `Unit` as a type in main.as → the class.
    let a = ask_in(&ws, &tmp, "main.as", QueryKind::Definition, 1, 5);
    assert_eq!(places(&a), vec![("unit.as".into(), 0, 6)]);
    assert_eq!(a.locations[0].kind, SymbolKind::Class);
    // `.damage` → the method.
    let a = ask_in(&ws, &tmp, "main.as", QueryKind::Definition, 2, 8);
    assert_eq!(places(&a), vec![("unit.as".into(), 2, 9)]);
    // `Red` → the enum member.
    let a = ask_in(&ws, &tmp, "main.as", QueryKind::Definition, 3, 15);
    assert_eq!(places(&a), vec![("unit.as".into(), 4, 13)]);
    assert_eq!(a.locations[0].kind, SymbolKind::EnumMember);
}

#[test]
fn angelscript_implicit_this_reaches_the_field() {
    let (tmp, ws) = workspace("index-as-this", &[("unit.as", AS_UNIT)]);
    // `hp` in damage's body (no `this.`) → the field.
    let a = ask_in(&ws, &tmp, "unit.as", QueryKind::Definition, 2, 30);
    assert_eq!(places(&a), vec![("unit.as".into(), 1, 8)]);
}

#[test]
fn angelscript_outline() {
    let (tmp, ws) = workspace("index-as-outline", &[("unit.as", AS_UNIT)]);
    let a = ask_in(&ws, &tmp, "unit.as", QueryKind::DocumentSymbols, 0, 0);
    let names: Vec<_> = a.locations.iter().map(|l| (l.name.as_str(), l.kind)).collect();
    assert_eq!(
        names,
        vec![
            ("Unit", SymbolKind::Class),
            ("hp", SymbolKind::Field),
            ("damage", SymbolKind::Method),
            ("Color", SymbolKind::Enum),
            ("Red", SymbolKind::EnumMember),
            ("Green", SymbolKind::EnumMember),
        ]
    );
}

const AS_NS: &str = "\
namespace Game {
    class Unit { }
    namespace AI {
        class Unit { }
        void think() { Unit@ mine; Game::Unit@ outer; ::Spawn(); }
    }
    void play() { Unit@ u; AI::Unit@ bot; }
}
void Spawn() { Game::Unit@ a; Game::AI::Unit@ b; }
";

/// (line, character) of each location in `file`.
fn lines(answer: &Answer) -> Vec<(u32, u32)> {
    answer.locations.iter().map(|l| (l.range.start.line, l.range.start.character)).collect()
}

#[test]
fn angelscript_names_resolve_in_their_namespace() {
    let (tmp, ws) = workspace("index-as-ns", &[("ns.as", AS_NS)]);
    // `Unit` inside AI → AI's own class, not Game's.
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::Definition, 4, 24);
    assert_eq!(lines(&a), vec![(3, 14)]);
    assert_eq!(a.locations[0].container, "Game::AI");
    // `Game::Unit` inside AI → the outer class.
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::Definition, 4, 43);
    assert_eq!(lines(&a), vec![(1, 10)]);
    // References of Game's `Unit`: its declaration, `Game::Unit` in AI,
    // plain `Unit` in Game::play, `Game::Unit` at the top level.
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::References, 1, 11);
    assert_eq!(lines(&a), vec![(1, 10), (4, 41), (6, 18), (8, 21)]);
    // ... and of AI's: `Unit` in AI, `AI::Unit` in Game, the full path.
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::References, 3, 15);
    assert_eq!(lines(&a), vec![(3, 14), (4, 23), (6, 31), (8, 40)]);
    // `::Spawn` → the global function.
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::Definition, 4, 60);
    assert_eq!(lines(&a), vec![(8, 5)]);
}

#[test]
fn angelscript_hover_and_outline_show_the_namespace() {
    let (tmp, ws) = workspace("index-as-ns-hover", &[("ns.as", AS_NS)]);
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::Hover, 4, 24);
    assert!(a.text.ends_with("*ns.as:4, in `Game::AI`*"), "{}", a.text);
    let a = ask_in(&ws, &tmp, "ns.as", QueryKind::DocumentSymbols, 0, 0);
    let outline: Vec<_> = a.locations.iter().map(|l| (l.name.as_str(), l.container.as_str())).collect();
    assert_eq!(
        outline,
        vec![
            ("Game", ""),
            ("Unit", "Game"),
            ("AI", "Game"),
            ("Unit", "Game::AI"),
            ("think", "Game::AI"),
            ("play", "Game"),
            ("Spawn", ""),
        ]
    );
}

#[test]
fn angelscript_namespaces_split_across_files_are_one() {
    let a = "namespace Game { void Start() { } }\n";
    let b = "namespace Game { void Run() { Start(); } }\nvoid main() { Game::Start(); }\n#include \"a.as\"\n";
    let (tmp, ws) = workspace("index-as-ns-files", &[("a.as", a), ("b.as", b)]);
    let r = ask_in(&ws, &tmp, "a.as", QueryKind::References, 0, 23);
    assert_eq!(places(&r), vec![("a.as".into(), 0, 22), ("b.as".into(), 0, 30), ("b.as".into(), 1, 20)]);
    // `Game` itself: declared in both files.
    let r = ask_in(&ws, &tmp, "b.as", QueryKind::Definition, 1, 15);
    assert_eq!(places(&r), vec![("a.as".into(), 0, 10), ("b.as".into(), 0, 10)]);
}

#[test]
fn a_texts_links_open_and_its_color_codes_pick() {
    let skin = "[FrameDef]\nUPKEEP=Полная информация: |cffffcc00http://xgm.ru/forum|r\n";
    let (tmp, ws) = workspace("markup-links", &[("war3mapskin.txt", skin)]);
    let file = id(&tmp, "war3mapskin.txt");
    let links = answer(&ws, QueryKind::PathLinks, &file, Position::new(0, 0), "");
    let url = links.locations.iter().find(|l| l.container == "url").expect("a link");
    assert_eq!(url.name, "http://xgm.ru/forum");
    assert_eq!((url.range.start, url.range.end), (Position::new(1, 36), Position::new(1, 55)));
    let colors = answer(&ws, QueryKind::Colors, &file, Position::new(0, 0), "");
    assert_eq!(colors.text, "[[1,26,1,36,255,204,0,255]]");
    // In a JASS string too.
    let (tmp, ws) = workspace("markup-jass", &[("a.j", "function F takes nothing returns nothing\n    call BJDebugMsg(\"|c80102030x|r\")\nendfunction\n")]);
    let colors = answer(&ws, QueryKind::Colors, &id(&tmp, "a.j"), Position::new(0, 0), "");
    assert_eq!(colors.text, "[[1,21,1,31,16,32,48,128]]");
}

#[test]
fn names_complete_what_the_file_sees() {
    let main = "globals\n    integer Count = 0\nendglobals\nfunction A takes integer p returns nothing\n    local real x = 0\n    set x = \n    // here\nendfunction\nfunction B takes nothing returns nothing\n    local real y\nendfunction\n";
    let (tmp, ws) = workspace("index-names", &[("common.j", COMMON), ("main.j", main)]);
    let at = |line, character| answer(&ws, QueryKind::Completion, &id(&tmp, "main.j"), Position::new(line, character), "");
    let a = at(5, 12);
    assert_eq!(a.text, "names");
    let names: Vec<&str> = a.locations.iter().map(|l| l.name.as_str()).collect();
    for n in ["GetUnitX", "Count", "A", "B", "p", "x", "set", "endfunction"] {
        assert!(names.contains(&n), "{n}: {names:?}");
    }
    // B's local isn't A's.
    assert!(!names.contains(&"y"), "{names:?}");
    let native = a.locations.iter().find(|l| l.name == "GetUnitX").unwrap();
    assert_eq!(native.container, "native GetUnitX takes unit whichUnit returns real");
    // In a comment: nothing.
    assert!(at(6, 10).locations.is_empty());
}

#[test]
fn a_private_name_completes_only_in_its_library() {
    let lib = "library A\n    private function Hidden takes nothing returns nothing\n    endfunction\n    function Open takes nothing returns nothing\n        call \n    endfunction\nendlibrary\nfunction Outside takes nothing returns nothing\n    call \nendfunction\n";
    let other = "library B\n    function Elsewhere takes nothing returns nothing\n        call \n    endfunction\nendlibrary\n";
    let (tmp, ws) = workspace("index-private", &[("a.j", lib), ("b.j", other)]);
    let names = |file: &str, line, character| -> Vec<String> {
        answer(&ws, QueryKind::Completion, &id(&tmp, file), Position::new(line, character), "").locations.into_iter().map(|l| l.name).collect()
    };
    let inside = names("a.j", 4, 13);
    assert!(inside.contains(&"Hidden".to_string()) && inside.contains(&"Open".to_string()), "{inside:?}");
    let after = names("a.j", 8, 9);
    assert!(!after.contains(&"Hidden".to_string()) && after.contains(&"Open".to_string()), "{after:?}");
    let elsewhere = names("b.j", 2, 13);
    assert!(!elsewhere.contains(&"Hidden".to_string()) && elsewhere.contains(&"Open".to_string()), "{elsewhere:?}");
}

#[test]
fn signature_help_in_a_call() {
    let main = "// Moves it.\n// @param who The unit.\n// @param x Where to.\nfunction Move takes unit who, real x returns nothing\nendfunction\nfunction F takes unit u returns nothing\n    call Move(u, GetUnitX(u) + 1)\n    call Move(\n    // Move(\nendfunction\n";
    let (tmp, ws) = workspace("index-signature", &[("common.j", COMMON), ("main.j", main)]);
    let at = |line, character| -> serde_json::Value {
        let t = answer(&ws, QueryKind::SignatureHelp, &id(&tmp, "main.j"), Position::new(line, character), "").text;
        if t.is_empty() { serde_json::Value::Null } else { serde_json::from_str(&t).unwrap() }
    };
    // After the comma: the second, x.
    let h = at(6, 17);
    assert_eq!(h["label"], "function Move takes unit who, real x returns nothing");
    assert_eq!(h["params"], serde_json::json!([[20, 28], [30, 36]]));
    assert_eq!(h["active"], 1);
    assert_eq!(h["paramDocs"][1], "Where to.");
    assert_eq!(h["doc"], "Moves it.");
    // Inside GetUnitX(: its own.
    let h = at(6, 26);
    assert_eq!(h["label"], "native GetUnitX takes unit whichUnit returns real");
    assert_eq!(h["active"], 0);
    // Just opened; a comment: none.
    assert_eq!(at(7, 14)["active"], 0);
    assert!(at(8, 12).is_null());
}

/// UjAPI's common.j: in columns by tabs, a declaration commented out above.
#[test]
fn a_declaration_in_columns() {
    let common = "// native EnableUIAutoPosition\t\ttakes boolean flag returns nothing // not active for now\r\nnative HideOriginFrames\t\t\ttakes boolean flag returns nothing // hides\r\nnative EditBlackBorders\t\t\ttakes real upperHeight, real bottomHeight returns nothing\r\n";
    let main = "function F takes nothing returns nothing\n    call HideOriginFrames()\n    call EditBlackBorders(1, 2)\nendfunction\n";
    let (tmp, ws) = workspace("index-columns", &[("common.j", common), ("main.j", main)]);
    let at = |line, character| -> serde_json::Value { serde_json::from_str(&answer(&ws, QueryKind::SignatureHelp, &id(&tmp, "main.j"), Position::new(line, character), "").text).unwrap() };
    let h = at(1, 26);
    assert_eq!((h["label"].clone(), h["params"].clone(), h["doc"].clone()), (serde_json::json!("native HideOriginFrames takes boolean flag returns nothing"), serde_json::json!([[30, 42]]), serde_json::json!("")));
    let h = at(2, 29);
    assert_eq!((h["label"].clone(), h["active"].clone()), (serde_json::json!("native EditBlackBorders takes real upperHeight, real bottomHeight returns nothing"), serde_json::json!(1)));
    let text = answer(&ws, QueryKind::Hover, &id(&tmp, "main.j"), Position::new(1, 12), "").text;
    assert_eq!(text, "```jass\nnative HideOriginFrames takes boolean flag returns nothing // hides\n```\n*common.j:2*");
    assert_eq!(squeezed("  constant string  A\t= \"a  \\\"  b\"   //  c "), "constant string A = \"a  \\\"  b\" // c");
}

#[test]
fn parameters_of_each_form() {
    let names = |w: &str, n: &str| {
        let (label, ps) = parameters(w, n).unwrap();
        (label.clone(), ps.iter().map(|(a, b, n)| (label.encode_utf16().collect::<Vec<_>>()[*a..*b].iter().map(|u| char::from_u32(*u as u32).unwrap()).collect::<String>(), n.clone())).collect::<Vec<_>>())
    };
    assert_eq!(names("native   Foo  takes integer a, real b returns nothing", "Foo"), ("native Foo takes integer a, real b returns nothing".into(), vec![("integer a".into(), "a".into()), ("real b".into(), "b".into())]));
    assert_eq!(names("function Bar takes nothing returns nothing", "Bar").1, vec![]);
    assert_eq!(names("    private function f(integer a, real b) -> real {", "f"), ("private function f(integer a, real b) -> real".into(), vec![("integer a".into(), "a".into()), ("real b".into(), "b".into())]));
    assert_eq!(names("local function g(x, y)", "g").1, vec![("x".into(), "x".into()), ("y".into(), "y".into())]);
    assert_eq!(names("void h(dictionary<int, string> &in d, float k = 1.0) {", "h").1, vec![("dictionary<int, string> &in d".into(), "d".into()), ("float k = 1.0".into(), "k".into())]);
    assert_eq!(names("void e() {", "e").1, vec![]);
}

#[test]
fn signature_help_in_zinc_lua_and_angelscript() {
    let (tmp, ws) = workspace(
        "index-signature-langs",
        &[
            ("common.j", COMMON),
            ("a.zn", "//! zinc\nlibrary A {\n    // Moves.\n    // @param x Where.\n    function Move(integer x, real y) {}\n    function F() { Move(1, ); }\n}\n//! endzinc\n"),
            ("b.lua", "function Move2(x, y)\nend\nMove2(1, )\n-- Move2(\n"),
            ("c.as", "void Move3(int x, float y = 1) {}\nvoid G() { Move3(1, ); }\n"),
        ],
    );
    let at = |file: &str, line, character| -> serde_json::Value {
        let t = answer(&ws, QueryKind::SignatureHelp, &id(&tmp, file), Position::new(line, character), "").text;
        if t.is_empty() { serde_json::Value::Null } else { serde_json::from_str(&t).unwrap() }
    };
    let z = at("a.zn", 5, 27);
    assert_eq!(z["label"], "function Move(integer x, real y)", "{z}");
    assert_eq!((z["active"].clone(), z["paramDocs"][0].clone()), (serde_json::json!(1), serde_json::json!("Where.")));
    let l = at("b.lua", 2, 9);
    assert_eq!((l["label"].clone(), l["active"].clone()), (serde_json::json!("function Move2(x, y)"), serde_json::json!(1)), "{l}");
    assert!(at("b.lua", 3, 9).is_null());
    let c = at("c.as", 1, 20);
    assert_eq!((c["label"].clone(), c["active"].clone()), (serde_json::json!("void Move3(int x, float y = 1)"), serde_json::json!(1)), "{c}");
}

#[test]
fn a_declaration_over_lines() {
    let zinc = "function Move(\n    integer x, // across\n    real y\n) -> real {\n}\n";
    assert_eq!(parameters(&declaration_text(&Document::new(Language::Jass, 0, zinc.to_string(), None), 1, false), "Move").map(|(l, p)| (l, p.len())), Some(("function Move(integer x, real y) -> real".to_string(), 2)));
    let lua = "function Move2(a, -- the first\n  b)\nend\n";
    assert_eq!(parameters(&declaration_text(&Document::new(Language::Jass, 0, lua.to_string(), None), 1, true), "Move2").unwrap().0, "function Move2(a, b)");
    // JASS's one line; one already closed, alone.
    assert_eq!(declaration_text(&Document::new(Language::Jass, 0, "native A takes integer a returns nothing\nnative B takes nothing returns nothing\n".to_string(), None), 1, false), "native A takes integer a returns nothing");
    assert_eq!(declaration_text(&Document::new(Language::Jass, 0, "void f(int a) {\n    g(1);\n}\n".to_string(), None), 1, false).trim(), "void f(int a) {");
    let (tmp, ws) = workspace("index-signature-lines", &[("c.as", "void Move3(int x,\n           float y = 1) {}\nvoid G() { Move3(1, ); }\n")]);
    let t = answer(&ws, QueryKind::SignatureHelp, &id(&tmp, "c.as"), Position::new(2, 20), "").text;
    let c: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!((c["label"].clone(), c["active"].clone()), (serde_json::json!("void Move3(int x, float y = 1)"), serde_json::json!(1)));
}

#[test]
fn a_line_break_closes_by_the_files_blocks() {
    let (tmp, mut ws) = workspace("close-blocks", &[
        ("a.j", "function F takes nothing returns nothing\n    if x\n    \nendfunction\n"),
        ("b.lua", "function f()\n    while x\n    \nend\n"),
        ("c.zn", "library A {\n    function f() {\n    \n}\n"),
    ]);
    for f in ["a.j", "b.lua", "c.zn"] {
        let path = tmp.0.join(f);
        let lang = match f { "a.j" => Language::Jass, "b.lua" => Language::Lua, _ => Language::Zinc };
        ws.open(id(&tmp, f), Some(path.clone()), lang, 1, std::fs::read_to_string(&path).unwrap());
    }
    ws.take_reports();
    let close = |ws: &Workspace, f: &str, line: u32| answer(ws, QueryKind::Content, &id(&tmp, f), Position { line, character: 0 }, "close").text;
    assert_eq!(close(&ws, "a.j", 1), r#"{"at":8,"closer":"endif","insert":" then"}"#);
    assert_eq!(close(&ws, "b.lua", 1), r#"{"at":11,"closer":"end","insert":" do"}"#);
    assert_eq!(close(&ws, "c.zn", 1), r#"{"at":null,"closer":"}","insert":null}"#);
    // Closed already: nothing.
    assert_eq!(close(&ws, "a.j", 0), "");
}

/// An AngelScript file sees its module: the script and all its includes
/// reach, whoever includes it; no file no script of its includes.
#[test]
fn angelscript_files_are_linked_by_their_includes() {
    let (tmp, ws) = workspace("index-as-modules", &[
        ("war3map.as", "#include \"b.as\"\nnamespace X {\n#include \"c.as\"\n}\nvoid main() { InC(); Lone(); }\n"),
        ("b.as", "void InB() { InC(); }\n"),
        ("c.as", "void InC() { }\n"),
        // In no script: a script of its own, c.as in both.
        ("lone.as", "#include \"C.as\"\nvoid Lone() { InC(); InB(); }\n"),
        ("round1.as", "#include \"round2.as\"\nvoid R1() { R2(); }\n"),
        ("round2.as", "#include \"round1.as\"\nvoid R2() { R1(); }\n"),
    ]);
    let definition = |file: &str, line, col| places(&ask_in(&ws, &tmp, file, QueryKind::Definition, line, col));
    // Neither includes the other; `c.as` in a namespace is outside of it.
    assert_eq!(definition("b.as", 0, 14), vec![("c.as".into(), 0, 5)]);
    assert_eq!(definition("war3map.as", 4, 15), vec![("c.as".into(), 0, 5)]);
    assert_eq!(definition("war3map.as", 4, 23), vec![]);
    assert_eq!(definition("lone.as", 1, 15), vec![("c.as".into(), 0, 5)]);
    assert_eq!(definition("lone.as", 1, 22), vec![]);
    assert_eq!(definition("round2.as", 1, 13), vec![("round1.as".into(), 1, 5)]);
    assert_eq!(definition("round1.as", 1, 13), vec![("round2.as".into(), 1, 5)]);
    // From one module, the uses in the other its declaration is in too.
    let all = vec![("b.as".into(), 0, 13), ("c.as".into(), 0, 5), ("lone.as".into(), 1, 14), ("war3map.as".into(), 4, 14)];
    assert_eq!(places(&ask_in(&ws, &tmp, "lone.as", QueryKind::References, 1, 15)), all);
}

/// `using namespace`: for the namespace it's in, in all the module's files,
/// before it too; in a function its block's.
#[test]
fn angelscript_using_namespace_shows_names() {
    let (tmp, ws) = workspace("index-as-using", &[
        ("war3map.as", "#include \"n.as\"\n#include \"u.as\"\nvoid main() { h(); ::h(); }\nnamespace P {\n  void g() { deep(); }\n  using namespace N::M;\n}\nvoid o() { deep(); }\nvoid i() {\n  using namespace N::M;\n  deep();\n}\n"),
        ("n.as", "namespace N {\n  void h() { }\n  namespace M { void deep() { } }\n}\n"),
        ("u.as", "using namespace N;\n"),
    ]);
    let definition = |file: &str, line, col| places(&ask_in(&ws, &tmp, file, QueryKind::Definition, line, col));
    let (h, deep) = (vec![("n.as".into(), 1, 7)], vec![("n.as".into(), 2, 21)]);
    assert_eq!(definition("war3map.as", 2, 14), h);
    assert_eq!(definition("war3map.as", 2, 21), vec![]);
    assert_eq!(definition("war3map.as", 4, 14), deep);
    assert_eq!(definition("war3map.as", 7, 12), vec![]);
    assert_eq!(definition("war3map.as", 10, 3), deep);
    // The namespace it names.
    assert_eq!(definition("u.as", 0, 16), vec![("n.as".into(), 0, 10)]);
    assert_eq!(places(&ask_in(&ws, &tmp, "n.as", QueryKind::References, 1, 8)), vec![("n.as".into(), 1, 7), ("war3map.as".into(), 2, 14)]);
}

/// `Jass::X`, or `X` where `using namespace Jass` is: the native of
/// `common.j`, from JASS too; the script's own `X` another.
#[test]
fn angelscript_natives_are_in_jass() {
    let (tmp, ws) = workspace("index-as-natives", &[
        ("common.j", "type timer extends handle\nnative CreateTimer takes nothing returns timer\nnative Sin takes real r returns real\n"),
        ("a.j", "function A takes nothing returns nothing\n    call CreateTimer()\nendfunction\n"),
        ("war3map.as", "#include \"b.as\"\nfloat Sin(float r) { return r; }\nvoid main() { timer t = Jass::CreateTimer(); Sin(1); Jass::Sin(1); }\n"),
        ("b.as", "namespace P { using namespace Jass; void f() { CreateTimer(); } }\n"),
    ]);
    let definition = |file: &str, line, col| places(&ask_in(&ws, &tmp, file, QueryKind::Definition, line, col));
    let native = vec![("common.j".into(), 1, 7)];
    assert_eq!(definition("war3map.as", 2, 32), native);
    assert_eq!(definition("b.as", 0, 49), native);
    assert_eq!(definition("war3map.as", 2, 15), vec![("common.j".into(), 0, 5)]);
    assert_eq!(definition("war3map.as", 2, 46), vec![("war3map.as".into(), 1, 6)]);
    assert_eq!(definition("war3map.as", 2, 60), vec![("common.j".into(), 2, 7)]);
    let uses = vec![("a.j".into(), 1, 9), ("b.as".into(), 0, 47), ("common.j".into(), 1, 7), ("war3map.as".into(), 2, 30)];
    assert_eq!(places(&ask_in(&ws, &tmp, "a.j", QueryKind::References, 1, 10)), uses);
}
