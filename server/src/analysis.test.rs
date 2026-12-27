use super::*;
use crate::project::tests::TempDir;
use crate::document::Position;

fn doc(language: Language, text: &str, path: Option<&Path>) -> Document {
    Document::new(language, 0, text.into(), path.map(Path::to_path_buf))
}

fn diags(language: Language, text: &str) -> Vec<Diagnostic> {
    diagnostics(&doc(language, text, None), None)
}

fn tokens(language: Language, text: &str) -> Vec<u32> {
    semantic_tokens(&doc(language, text, None), None)
}

#[test]
fn clean_jass_has_no_diagnostics() {
    assert!(diags(Language::Jass, "function Foo takes nothing returns nothing\n    call Foo()\nendfunction").is_empty());
}

#[test]
fn lint_warnings_cover_their_whole_line() {
    let src = "function Foo takes nothing returns nothing\n    local integer x = 1\nendfunction";
    let d = diags(Language::Jass, src);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].range, Range::new(Position::new(1, 0), Position::new(1, 23)));
    assert_eq!(d[0].level, Level::Warning);
    assert!(d[0].message.contains("unused local variable 'x'"));
}

#[test]
fn parse_errors_are_exact() {
    let src = "function Foo takes nothing returns nothing\n    local integer x = 1 +\nendfunction";
    let d = diags(Language::Jass, src);
    assert_eq!(d.len(), 1);
    // `endfunction` is the offending token.
    assert_eq!(d[0].range, Range::new(Position::new(2, 0), Position::new(2, 11)));
    assert_eq!(d[0].level, Level::Error);
}

#[test]
fn zinc_errors_use_utf16_columns() {
    // `😀` costs two UTF-16 units, so the `;` after it shifts right by one.
    let src = "library L {\n    function F() { s = \"😀\" ; x = ; }\n}";
    let d = diags(Language::Zinc, src);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].range, Range::new(Position::new(1, 34), Position::new(1, 35)));
}

#[test]
fn vjass_documents_hand_zinc_blocks_to_zinc() {
    let src = "// a vJASS file\n//! zinc\nlibrary L {\n    function F() {\n        integer unused;\n    }\n}\n//! endzinc\nfunction G takes nothing returns nothing\n    call G()\nendfunction";
    let d = diags(Language::Jass, src);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].range.start.line, 4);
    assert!(d[0].message.contains("unused local variable 'unused'"));
    // and highlighting covers the block: `library` is a Zinc keyword token
    let t = tokens(Language::Jass, src);
    assert!(t.chunks(5).any(|t| t[3] == parser_rs::SemanticType::Namespace.index()));
}

#[test]
fn jass_is_vjass_unless_its_settings_turn_it_off() {
    // `library` is a vJASS keyword: vJASS by default.
    let src = "globals\n    integer library = 1\nendglobals";
    assert_eq!(diags(Language::Jass, src)[0].level, Level::Error);
    assert!(diags(Language::Jass, &format!("// @vjass.enable=0\n{src}")).is_empty());
}

#[test]
fn jass_takes_the_project_s_settings_under_its_header() {
    let tmp = TempDir::new("analysis-dialect");
    std::fs::write(tmp.0.join(project::MANIFEST), "[vjass]\nenable=0\n").unwrap();
    let path = tmp.0.join("src").join("x.j");
    let project = crate::project::Projects::default().for_file(&path);
    let project = project.as_deref();

    // `library` is a name in the project's plain JASS.
    let src = "globals\n    integer library = 1\nendglobals";
    assert!(diagnostics(&doc(Language::Jass, src, Some(&path)), project).is_empty());

    // A header still wins over the project.
    let vjass = format!("// @vjass.enable=1\n{src}");
    let d = diagnostics(&doc(Language::Jass, &vjass, Some(&path)), project);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].level, Level::Error);
}

#[test]
fn a_header_s_problems_and_a_language_off() {
    // A bad setting: said at its line, the file still read.
    let d = diags(Language::Jass, "// @jass.strict=maybe\nfunction F takes nothing returns nothing\n    call F()\nendfunction\n");
    assert_eq!(d.iter().map(|d| (d.range.start.line, d.message.as_str())).collect::<Vec<_>>(), [(0, "'strict' is 1 or 0")]);
    // JASS off for the file: nothing else is said.
    assert!(diags(Language::Jass, "// @jass.enable=0\nthis isn't JASS\n").is_empty());
    assert!(diags(Language::Lua, "-- @lua.enable=0\nbreak\n").is_empty());
    // Zinc off: its blocks aren't read.
    let src = "// @zinc.enable=0\n//! zinc\nlibrary L {}\n//! endzinc\n";
    let d = diags(Language::Jass, src);
    assert!(d.iter().any(|d| d.range.start.line == 1 && d.message == "Zinc is off (zinc.enable=0): this block isn't read"), "{d:?}");
}

#[test]
fn lua_and_angelscript_are_analyzed() {
    let d = diags(Language::Lua, "local unused = 1\nbreak");
    assert_eq!(d.len(), 2);
    assert_eq!(d[1].level, Level::Error); // break outside a loop
    assert!(!tokens(Language::Lua, "local x = 1").is_empty());

    let d = diags(Language::AngelScript, "int f() {\n}");
    assert!(d[0].message.contains("not all paths"));
}

#[test]
fn bni_reports_syntax_errors_and_lint() {
    let d = diags(Language::Bni, "[A]\nno equals sign\n[A]\n");
    let got: Vec<_> = d.iter().map(|d| (d.range.start.line, d.level)).collect();
    assert_eq!(got, vec![(1, Level::Error), (2, Level::Warning)]);
    assert_eq!(d[0].range.start.character, 0);
    assert!(!tokens(Language::Bni, "[A]\nk=1").is_empty());
}

#[test]
fn manifest_settings_are_checked_from_the_edited_text() {
    let src = "[jass]\nstrict=maybe\n";
    let manifest = doc(Language::Bni, src, Some(Path::new("/nowhere/wc3.bni")));
    let d = diagnostics(&manifest, None);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].range, Range::new(Position::new(1, 0), Position::new(1, 6)));
    assert_eq!(d[0].level, Level::Error);

    // Any other BNI file is just data: no settings to check.
    let data = doc(Language::Bni, src, Some(Path::new("/x/Data.txt")));
    assert!(diagnostics(&data, None).is_empty());
}

#[test]
fn semantic_tokens_are_per_language() {
    assert_eq!(tokens(Language::Jass, "set x = 1").len(), 4 * 5);
    // x (variable), = (operator), 1 (number); `;` isn't highlighted
    assert_eq!(tokens(Language::Zinc, "x = 1;").len(), 3 * 5);
}

#[test]
fn lint_diagnostics_carry_their_rule() {
    let src = "function F takes nothing returns nothing\n    local integer x = 1\nendfunction";
    let d = diags(Language::Jass, src);
    assert_eq!(d[0].rule, "unused-local");
    // A parse error has none.
    assert_eq!(diags(Language::Jass, "function")[0].rule, "");
}

#[test]
fn infinite_loops_are_off_unless_the_project_turns_them_on() {
    let src = "function F takes nothing returns nothing\n    loop\n        call Sleep(1)\n    endloop\nendfunction";
    assert!(diags(Language::Jass, src).is_empty());

    let tmp = TempDir::new("analysis-lint");
    std::fs::write(tmp.0.join(project::MANIFEST), "[lint]\ninfinite-loop=error\n").unwrap();
    let path = tmp.0.join("x.j");
    let project = crate::project::Projects::default().for_file(&path);
    let d = diagnostics(&doc(Language::Jass, src, Some(&path)), project.as_deref());
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].rule, d[0].level), ("infinite-loop", Level::Error));
}

#[test]
fn strict_jass_reports_left_out_takes_and_returns() {
    let src = "function main
endfunction";
    assert!(diags(Language::Jass, src).is_empty());

    let tmp = TempDir::new("analysis-lint-strict");
    std::fs::write(tmp.0.join(project::MANIFEST), "[lint]
strict=error
").unwrap();
    let path = tmp.0.join("x.j");
    let project = crate::project::Projects::default().for_file(&path);
    let d = diagnostics(&doc(Language::Jass, src, Some(&path)), project.as_deref());
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].rule, d[0].level), ("implicit-signature", Level::Error));
    assert!(d[0].message.contains("'takes nothing returns nothing'"), "{}", d[0].message);

    // The rest of the group: a global outside `globals`, after a function.
    let src = "function main takes nothing returns nothing\nendfunction\ninteger late\n";
    assert!(diags(Language::Jass, src).is_empty());
    let rules: Vec<_> = diagnostics(&doc(Language::Jass, src, Some(&path)), project.as_deref())
        .iter()
        .map(|d| d.rule)
        .collect();
    assert_eq!(rules, vec!["global-outside-globals", "declaration-after-function"]);
}

/// Strict JASS (a map's `war3map.j`, a `// @jass.strict=1` file): the
/// group `strict`'s rules are errors, whatever the project says.
#[test]
fn strict_dialect_reports_the_strict_group_as_errors() {
    let tmp = TempDir::new("analysis-strict-dialect");
    std::fs::write(tmp.0.join(project::MANIFEST), "[lint]\nstrict=off\n").unwrap();
    let src = "function main\n    x = 1\nendfunction\n";
    // A build's war3map.j (code alone: build/war3map.j), and a file that
    // says it's strict.
    for (name, text) in [("build/war3map.j", src.to_string()), ("a.j", format!("// @jass.strict=1\n{src}"))] {
        let path = tmp.0.join(name);
        let project = crate::project::Projects::default().for_file(&path);
        let d = diagnostics(&doc(Language::Jass, &text, Some(&path)), project.as_deref());
        let rules: Vec<_> = d.iter().map(|d| (d.rule, d.level)).collect();
        assert!(rules.contains(&("implicit-signature", Level::Error)) && rules.contains(&("implicit-keyword", Level::Error)), "{name}: {rules:?}");
    }
    // jass-vm: the project's choice.
    let path = tmp.0.join("b.j");
    let project = crate::project::Projects::default().for_file(&path);
    assert!(diagnostics(&doc(Language::Jass, src, Some(&path)), project.as_deref()).iter().all(|d| d.rule != "implicit-signature"));
}

#[test]
fn bni_lint_follows_the_project_too() {
    let tmp = TempDir::new("analysis-lint-bni");
    std::fs::write(tmp.0.join(project::MANIFEST), "[lint]\nduplicate-section=off\n").unwrap();
    let path = tmp.0.join("Data.bni");
    let project = crate::project::Projects::default().for_file(&path);
    let src = "[A]\n[A]\n";
    assert_eq!(diags(Language::Bni, src)[0].rule, "duplicate-section");
    assert!(diagnostics(&doc(Language::Bni, src, Some(&path)), project.as_deref()).is_empty());
}

#[test]
fn a_file_s_dialect_by_its_settings_and_its_path() {
    let file = |name: &str, text: &str| doc(Language::Jass, text, Some(Path::new(name)));
    assert_eq!(jass_dialect(&file("/p/a.j", ""), None), jass_rs::Dialect::VJass);
    assert_eq!(jass_dialect(&file("/p/a.j", "// @vjass.enable=0\n"), None), jass_rs::Dialect::JassVm);
    assert_eq!(jass_dialect(&file("/p/a.j", "// @jass.strict=1\n"), None), jass_rs::Dialect::Strict);
    // The old header is a comment.
    assert_eq!(jass_dialect(&file("/p/a.j", "// @dialect jass\n"), None), jass_rs::Dialect::VJass);
    // A war3map.j that's in no map nor a project's build: code like any.
    assert_eq!(jass_dialect(&file("/p/map/war3map.j", ""), None), jass_rs::Dialect::VJass);
    // A file named as a game's script needn't be the game's: the game's
    // own see only the game anyway.
    assert_eq!(jass_dialect(&file("/p/Blizzard.j", ""), None), jass_rs::Dialect::VJass);
    // A map's script is strict whatever its settings say: the game knows
    // none.
    let tmp = TempDir::new("analysis-map-script");
    std::fs::create_dir_all(tmp.0.join("A/Models")).unwrap();
    std::fs::write(tmp.0.join(project::MANIFEST), "[map]\nroot=A/Models\n").unwrap();
    let path = tmp.0.join("A/Models/war3map.j");
    let project = crate::project::Projects::default().for_file(&path);
    assert_eq!(jass_dialect(&file(path.to_str().unwrap(), "// @vjass.enable=1\n"), project.as_deref()), jass_rs::Dialect::Strict);
    let ai = tmp.0.join("A/Models/elf.ai");
    assert_eq!(jass_dialect(&file(ai.to_str().unwrap(), ""), project.as_deref()), jass_rs::Dialect::Strict);
    // No `.vj`: vJASS is written in `.j`.
    assert_eq!(Language::from_path(Path::new("/p/a.vj")), None);
    assert_eq!(Language::from_id("vjass"), None);
}

#[test]
fn an_empty_else_is_marked_on_else_with_a_fix_that_deletes_it() {
    let text = "function F takes nothing returns nothing\n    if true then\n        call F()\n    else\n    endif\nendfunction\n";
    let d = diags(Language::Jass, text).into_iter().find(|d| d.message == "empty 'else' branch").expect("reported");
    assert_eq!(d.range, Range::new(Position::new(3, 4), Position::new(3, 8)));
    let fix = d.fix.expect("a fix");
    assert_eq!(fix.edits, vec![(Range::new(Position::new(3, 0), Position::new(4, 0)), String::new())]);
}

#[test]
fn object_text_errors() {
    let doc = doc(Language::Bni, "[w3u]\nversion=2\n[hfoo]\nuhpm=x\n", None);
    let d = diagnostics(&doc, None);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].range, Range::new(Position::new(3, 5), Position::new(3, 6)));
    assert!(d[0].message.starts_with("expected a value"));
}

#[test]
fn string_table_errors_lint_and_tokens() {
    let text = "STRING 1\n{\nKnight\n}\nSTRING 1\n{\nx\n}\nhello\n";
    let d = diagnostics(&doc(Language::Wts, text, None), None);
    let found: Vec<(u32, &str, &str)> = d.iter().map(|d| (d.range.start.line, d.rule, d.message.as_str())).collect();
    assert_eq!(
        found,
        vec![
            (4, "duplicate-string", "STRING 1 is already defined at line 1"),
            (8, "", "expected `STRING <number>`, a `// comment`, '{' or '}', found 'hello'"),
        ]
    );
    assert!(!semantic_tokens(&doc(Language::Wts, text, None), None).is_empty());
}

#[test]
fn text_forms_repeat_sections_without_a_warning() {
    let text = "[wtg]\nversion=7\n\n[variable]\nname=\"a\"\ntype=\"string\"\n\n[variable]\nname=\"b\"\ntype=\"string\"\n";
    let wtg = diagnostics(&doc(Language::Bni, text, Some(Path::new("/m/war3map.wtg"))), None);
    assert!(wtg.is_empty(), "{wtg:?}");
    let ini = diagnostics(&doc(Language::Bni, "[a]\n[a]\n", Some(Path::new("/m/x.txt"))), None);
    assert!(ini.iter().any(|d| d.message.contains("duplicate section")), "{ini:?}");
}

#[test]
fn fdf_is_highlighted_and_checked() {
    let d = diags(Language::Fdf, "Frame \"TEXT\" \"T\" {\n    Width 0.1\n}\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].range.start.line, 1);
    assert!(d[0].message.contains("expected ','"));
    assert!(!tokens(Language::Fdf, "Frame \"TEXT\" \"T\" {\n}\n").is_empty());
    assert_eq!(Language::from_path(Path::new("/a/UI/FrameDef/Glue/MainMenu.fdf")), Some(Language::Fdf));
}

#[test]
fn txt2_is_highlighted_and_checked() {
    let d = diags(Language::Txt2, "**bold**\n((кат open\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].range.start.line, 1);
    assert!(d[0].message.contains("has no `))`"));
    assert!(!tokens(Language::Txt2, "**bold** ++green++\n").is_empty());
    assert_eq!(Language::from_path(Path::new("/a/w3.txt2")), Some(Language::Txt2));
}

#[test]
fn a_manifest_has_a_build_section_per_build() {
    let doc = |text: &str| Document::new(Language::Bni, 0, text.into(), Some(std::path::PathBuf::from("/nowhere/wc3.bni")));
    let two_builds = diagnostics(&doc("[build]\nname=a\n\n[build]\nname=b\n"), None);
    assert!(!two_builds.iter().any(|d| d.message.contains("duplicate section")), "{two_builds:?}");
    let two_projects = diagnostics(&doc("[project]\n[project]\n"), None);
    assert!(two_projects.iter().any(|d| d.message.contains("duplicate section [project]")), "{two_projects:?}");
}

/// A rawcode's bytes that aren't UTF-8 are lost to the text (U+FFFD); its
/// fix writes it as `0x...` from the file's own bytes, before an editor
/// saving it changes them.
#[test]
fn a_rawcodes_lost_bytes_come_from_the_file() {
    let tmp = TempDir::new("analysis-rawcode-bytes");
    let path = tmp.0.join("x.j");
    let bytes: &[u8] = b"globals\n    integer x = 'a\x95b\x95'\n    integer y = 'ab\x01c'\nendglobals\n";
    std::fs::write(&path, bytes).unwrap();
    let text = crate::document::decode(bytes.to_vec());
    let d = diagnostics(&doc(Language::Jass, &text, Some(&path)), None);
    let fixes: Vec<String> = d.iter().filter(|d| d.rule == "unsafe-rawcode").filter_map(|d| d.fix.as_ref()).flat_map(|f| f.edits.iter().map(|(_, t)| t.clone())).collect();
    assert_eq!(fixes, ["0x61956295", "0x61620163"], "{d:?}");
}

#[test]
fn a_header_s_settings_are_highlighted_and_a_stray_one_said_to_set_nothing() {
    let src = "// @vjass.enable=0\nfunction F takes nothing returns nothing\n    // @jass.strict=1\nendfunction\n";
    let t = tokens(Language::Jass, src);
    // Line 0: `//` a comment, then `@vjass` a decorator.
    let decorator = parser_rs::SemanticType::Decorator.index();
    assert_eq!(t.chunks(5).find(|t| t[3] == decorator).map(|t| (t[0], t[1], t[2])), Some((0, 3, 6)));
    // Only the header's: the one in the function is a comment.
    assert_eq!(t.chunks(5).filter(|t| t[3] == decorator).count(), 1);
    assert_eq!(stray_settings(&doc(Language::Jass, src, None), 0, 10), r#"[[2,21,"sets nothing: settings are read in the header alone"]]"#);
    // Lua's comment.
    let t = tokens(Language::Lua, "-- @lua.enable=1\nlocal x = 1\n");
    assert!(t.chunks(5).any(|t| t[3] == decorator));
}

#[test]
fn lint_in_comments() {
    // A header's `@lint.rule=off`: the file's.
    let src = "function F takes nothing returns nothing\n    local integer a\nendfunction\n";
    assert!(diags(Language::Jass, src).iter().any(|d| d.rule == "unused-local"));
    assert!(diags(Language::Jass, &format!("// @lint.unused-local=off\n{src}")).iter().all(|d| d.rule != "unused-local"));
    // `@lint-ignore`: its line, or alone the next; one that suppresses
    // nothing, and a name that's no rule, said.
    let src = "function F takes nothing returns nothing\n    local integer a // @lint-ignore unused-local\n    // @lint-ignore unused-local\n    local integer b\n    local integer c // @lint-ignore missing-return,nope\nendfunction\n";
    let d = suppress(&doc(Language::Jass, src, None), None, diags(Language::Jass, src));
    let got: Vec<_> = d.iter().map(|d| (d.range.start.line, d.rule, d.message.as_str())).collect();
    assert_eq!(
        got,
        [
            (4, "unused-local", "unused local variable 'c'"),
            (4, "", "unknown lint rule or group 'nope' (they are listed in wc3-rs's docs/lint.md)"),
            (4, "unused-lint-ignore", "'missing-return' suppresses nothing: no such problem on its line"),
        ]
    );
    // The tokens: `@lint-ignore` a decorator wherever it stands.
    let t = tokens(Language::Jass, src);
    assert_eq!(t.chunks(5).filter(|t| t[3] == parser_rs::SemanticType::Decorator.index()).count(), 3);
}

/// cJass's syntax with cJass off: an error naming it where it's first
/// used, with a fix turning it on in the header; a feature off alone:
/// each named.
#[test]
fn cjass_features_used_while_off() {
    let text = "function f takes nothing returns nothing\n    enum{ A, B }\n    i++\n    j++\nendfunction\n";
    let d = diags(Language::Jass, text);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].range.start.line, 1);
    assert!(d[0].message.starts_with("cJass is off (cjass.enable=0), and this is its enum"), "{}", d[0].message);
    let fix = d[0].fix.as_ref().expect("a fix");
    assert_eq!(fix.edits[0].1, "// @cjass.enable=1\n");
    // cJass on, increment off: only it, its count.
    let text = format!("// @cjass.enable=1\n// @cjass.increment=0\n{text}");
    let d = diags(Language::Jass, &text);
    assert_eq!(d.iter().map(|d| (d.range.start.line, d.message.as_str())).collect::<Vec<_>>(), [(4, "cJass's increment (`++` and `--`) is off (cjass.increment=0): used 2 times, first here")], "{d:?}");
    assert_eq!(d[0].fix.as_ref().unwrap().edits[0].1, "// @cjass.increment=1\n");
}

#[test]
fn angelscript_types_of_the_project_are_highlighted() {
    let d = doc(Language::AngelScript, "ItemBase@ a = ItemBase();", None);
    let types = std::collections::HashSet::from(["ItemBase".to_string()]);
    let call = |as_types| {
        let a = analyze_with(&d, None, true, None, None, &jass_rs::Around::new(), Seen { as_types, ..Seen::default() });
        // (`ItemBase @ a = ItemBase`: each token's third number after its place.)
        let types: Vec<u32> = a.tokens.chunks(5).map(|t| t[3]).collect();
        (types[0], types[4])
    };
    let (ty, known) = call(Some(&types));
    assert_eq!(ty, known);
    assert_ne!(ty, call(None).1);
}
