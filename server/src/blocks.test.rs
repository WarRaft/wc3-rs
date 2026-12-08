use super::*;

fn end(text: &str, language: Language, kind: SymbolKind, name: &str, line: usize) -> Option<usize> {
    let l = parser_rs::lines::lines(text).nth(line - 1).unwrap();
    let col = l.find(name).unwrap() + name.chars().count() + 1;
    end_line(text, language, kind, name, line, col)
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
