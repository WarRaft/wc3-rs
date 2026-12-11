use super::*;

fn end(text: &str, language: Language, kind: SymbolKind, name: &str, line: usize) -> Option<usize> {
    let l = parser_rs::lines::lines(text).nth(line - 1).unwrap();
    let col = l.find(name).unwrap() + name.chars().count() + 1;
    let _ = name;
    end_line(text, language, kind, line, col)
}

#[test]
fn jass_blocks_by_their_words() {
    let src = "library A requires B\n    private struct S\n        static method create takes nothing returns thistype\n            return 0\n        endmethod\n    endstruct\n    function F takes nothing returns nothing\n        // endfunction in a comment\n        call G(\"endfunction\")\n    endfunction\n    scope In\n        scope Deeper\n        endscope\n    endscope\nendlibrary\n";
    assert_eq!(end(src, Language::Jass, SymbolKind::Library, "A", 1), Some(15));
    assert_eq!(end(src, Language::Jass, SymbolKind::Struct, "S", 2), Some(6));
    assert_eq!(end(src, Language::Jass, SymbolKind::Method, "create", 3), Some(5));
    assert_eq!(end(src, Language::Jass, SymbolKind::Function, "F", 7), Some(10));
    assert_eq!(end(src, Language::Jass, SymbolKind::Namespace, "In", 11), Some(14));
    // Not a block's kind.
    assert_eq!(end(src, Language::Jass, SymbolKind::Global, "A", 1), None);
}

#[test]
fn an_interfaces_methods_have_no_block() {
    let src = "interface I\n    method a takes nothing returns nothing\n    method b takes nothing returns nothing\nendinterface\nfunction F takes nothing returns nothing\nendfunction\n";
    assert_eq!(end(src, Language::Jass, SymbolKind::Method, "a", 2), None);
    assert_eq!(end(src, Language::Jass, SymbolKind::Method, "b", 3), None);
    assert_eq!(end(src, Language::Jass, SymbolKind::Interface, "I", 1), Some(4));
    // An unclosed function: none.
    assert_eq!(end("function F takes nothing returns nothing\n    call X()\nfunction G takes nothing returns nothing\nendfunction\n", Language::Jass, SymbolKind::Function, "F", 1), None);
}

#[test]
fn braces_and_lua() {
    let zinc = "library A {\n    function f() {\n        if (x) { y = \"}\"; } // }\n    }\n    function g();\n}\n";
    assert_eq!(end(zinc, Language::Zinc, SymbolKind::Library, "A", 1), Some(6));
    assert_eq!(end(zinc, Language::Zinc, SymbolKind::Function, "f", 2), Some(4));
    assert_eq!(end(zinc, Language::Zinc, SymbolKind::Function, "g", 5), None);
    let cjass = "void F() {\n    /* } */\n}\n";
    assert_eq!(end(cjass, Language::Jass, SymbolKind::Function, "F", 1), Some(3));
    let lua = "function f()\n    for i = 1, 2 do\n        if x then s = \"end\" end -- end\n    end\n    repeat until y\nend\nlocal function g() end\n";
    assert_eq!(end(lua, Language::Lua, SymbolKind::Function, "f", 1), Some(6));
    assert_eq!(end(lua, Language::Lua, SymbolKind::Function, "g", 7), Some(7));
}

#[test]
fn jass_folds() {
    let src = "globals\n    integer a\nendglobals\n//! textmacro T\nfunction $N$ takes nothing returns nothing\nendfunction\n//! endtextmacro\nfunction F takes nothing returns nothing\n    if a then\n        set a = 1\n    elseif b then\n        set a = 2\n    else\n        set a = 3\n    endif\n    loop\n        exitwhen true\n    endloop\nendfunction\ninterface I\n    method m takes nothing returns nothing\nendinterface\n/*\n comment\n*/\n";
    assert_eq!(folds(src, Language::Jass, jass_rs::Dialect::VJass), vec![(1, 3), (4, 7), (8, 19), (9, 11), (11, 13), (13, 15), (16, 18), (20, 22), (23, 25)]);
}

#[test]
fn brace_and_lua_folds() {
    assert_eq!(folds("library A {\n    function f() {\n        x = \"{\";\n    }\n}\n", Language::Zinc, jass_rs::Dialect::VJass), vec![(1, 5), (2, 4)]);
    assert_eq!(folds("function f()\n    for i = 1, 2 do\n        x = 1\n    end\nend\n--[[\nnote\n]]\n", Language::Lua, jass_rs::Dialect::VJass), vec![(1, 5), (2, 4), (6, 8)]);
}

/// Worked out once with a file's symbols: each declaration's end, the
/// function a line is in, what folds.
#[test]
fn a_files_blocks_with_its_symbols() {
    let text = "library L\nfunction A takes nothing returns nothing\n    call B()\nendfunction\nfunction B takes nothing returns nothing\n    if true then\n        call A()\n    endif\nendfunction\nendlibrary\n";
    let symbols = jass_rs::symbols(text, jass_rs::Dialect::VJass);
    let b = Blocks::of(text, Language::Jass, jass_rs::Dialect::VJass, 3, &symbols);
    let end = |name: &str| symbols.iter().find(|o| o.declaration && o.name == name).and_then(|o| b.end(o));
    assert_eq!((end("L"), end("A"), end("B")), (Some(10), Some(4), Some(9)));
    assert_eq!((b.function_at(&symbols, 3), b.function_at(&symbols, 7), b.function_at(&symbols, 10)), (Some((2, 4)), Some((5, 9)), None));
    assert_eq!(b.version, 3);
    assert_eq!(b.folds, folds(text, Language::Jass, jass_rs::Dialect::VJass));
}
