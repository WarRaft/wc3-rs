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

const A: &str = "globals\n    integer Count = 0\nendglobals\n// Counts.\nfunction Up takes nothing returns nothing\n    set Count = Count + 1\nendfunction\nstruct Point\n    real x\nendstruct\nlibrary L\n    function G takes nothing returns nothing\n    endfunction\nendlibrary\n";

#[test]
fn what_moves_where_the_cursor_is() {
    let (tmp, ws) = workspace("refactor-movable", &[("a.j", A), ("b.j", "function B takes nothing returns nothing\nendfunction\n")]);
    let a = id(&tmp, "a.j");
    assert_eq!(movable(&ws, &a, 5).unwrap().name, "Up");
    assert_eq!(movable(&ws, &a, 4).unwrap().name, "Up");
    assert_eq!(movable(&ws, &a, 2).unwrap().name, "Count");
    assert_eq!(movable(&ws, &a, 9).unwrap().name, "Point");
    assert!(movable(&ws, &a, 12).unwrap_err().starts_with("in L:"));
    assert_eq!(movable(&ws, &a, 11).unwrap().name, "L");
    assert_eq!(targets(&ws, &a), vec![tmp.0.join("b.j")]);
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a, Position::new(4, 0), "movable").unwrap()).unwrap();
    assert_eq!(v, serde_json::json!({"name": "Up", "first": 3, "last": 6}));
}

#[test]
fn moved_with_its_comments_into_a_file_made_or_there() {
    let (tmp, ws) = workspace("refactor-move", &[("a.j", A), ("b.j", "globals\n    integer B = 1\nendglobals\nfunction B takes nothing returns nothing\nendfunction\n")]);
    let a = id(&tmp, "a.j");
    let m = move_to_file(&ws, &a, "Up", Path::new("b.j")).unwrap();
    assert!(m.to_text.ends_with("endfunction\n\n// Counts.\nfunction Up takes nothing returns nothing\n    set Count = Count + 1\nendfunction\n"), "{}", m.to_text);
    assert!(!m.from_text.contains("Up") && !m.from_text.contains("Counts"));
    assert_eq!(m.lines, 4);
    // A global into the target's globals block.
    let g = move_to_file(&ws, &a, "Count", Path::new("b.j")).unwrap();
    assert!(g.to_text.starts_with("globals\n    integer B = 1\n    integer Count = 0\nendglobals\n"), "{}", g.to_text);
    // A struct into a file made; a library whole.
    let s = move_to_file(&ws, &a, "Point", Path::new("sub/point.j")).unwrap();
    assert_eq!((s.to_was.as_deref(), s.to_text.as_str()), (None, "struct Point\n    real x\nendstruct\n"));
    assert!(move_to_file(&ws, &a, "L", Path::new("b.j")).unwrap().to_text.ends_with("library L\n    function G takes nothing returns nothing\n    endfunction\nendlibrary\n"));
    // Refused, saying why.
    assert!(move_to_file(&ws, &a, "G", Path::new("b.j")).unwrap_err().contains("is in L"));
    assert!(move_to_file(&ws, &a, "Up", Path::new("a.j")).unwrap_err().contains("already"));
    assert!(move_to_file(&ws, &a, "Up", Path::new("x.txt")).unwrap_err().contains("ends in .j"));
    assert!(move_to_file(&ws, &a, "Up", Path::new("/elsewhere/c.j")).unwrap_err().contains("isn't in the project"));
    // Outside the code's sources: nothing would see it.
    let (tmp2, ws2) = workspace("refactor-sources", &[("a.j", A)]);
    std::fs::write(tmp2.0.join("wc3.bni"), "[code]\nsources=a.j\n").unwrap();
    let mut ws2 = ws2;
    ws2.disk_changed(&[tmp2.0.join("wc3.bni")]);
    ws2.take_reports();
    assert!(move_to_file(&ws2, &id(&tmp2, "a.j"), "Up", Path::new("b.j")).unwrap_err().contains("[code] sources="));
}

#[test]
fn the_editors_unsaved_text_is_what_moves() {
    let (tmp, mut ws) = workspace("refactor-unsaved", &[("a.j", A), ("b.j", "")]);
    let a = id(&tmp, "a.j");
    let typed = format!("{A}function New takes nothing returns nothing\nendfunction\n");
    ws.open(a.clone(), Some(tmp.0.join("a.j")), Language::Jass, 2, typed);
    ws.take_reports();
    let m = move_to_file(&ws, &a, "New", Path::new("b.j")).unwrap();
    assert_eq!(m.to_text, "function New takes nothing returns nothing\nendfunction\n");
    assert_eq!(m.from_text, A);
}

#[test]
fn lines_extracted_into_a_function_with_a_free_name() {
    let src = "function Up takes integer n returns nothing\n    call BJDebugMsg(I2S(n))\n    call BJDebugMsg(I2S(n + 1))\nendfunction\nfunction UpPart takes nothing returns nothing\nendfunction\n";
    let (tmp, ws) = workspace("refactor-extract", &[("a.j", src)]);
    let a = id(&tmp, "a.j");
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a, Position::new(1, 0), "extractable\n2").unwrap()).unwrap();
    assert_eq!(v, serde_json::json!({"name": "UpPart2", "params": ["n"], "returns": null}));
    let e = extract_function(&ws, &a, 2, 3, "Show").unwrap();
    assert!(e.text.starts_with("function Show takes integer n returns nothing\n    call BJDebugMsg(I2S(n))\n"), "{}", e.text);
    assert!(extract_function(&ws, &a, 2, 3, "UpPart").unwrap_err().contains("'UpPart' is taken: a.j"));
    let bad: serde_json::Value = serde_json::from_str(&answer(&ws, &a, Position::new(0, 0), "extractable\n0").unwrap()).unwrap();
    assert!(bad["error"].is_string(), "{bad}");
}

#[test]
fn an_expression_made_a_local_named_for_what_it_is() {
    let b = "globals\n    real Speed = 2.0\nendglobals\nnative GetUnitX takes unit u returns real\n";
    let a = "function Go takes unit u returns real\n    return Speed * GetUnitX(u)\nendfunction\n";
    let (tmp, ws) = workspace("refactor-local", &[("a.j", a), ("b.j", b)]);
    let a_id = id(&tmp, "a.j");
    // `Speed`, of another file: its type known.
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a_id, Position::new(1, 11), "extractable local\n1 16").unwrap()).unwrap();
    assert_eq!(v, serde_json::json!({"name": "speed", "type": "real"}));
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a_id, Position::new(1, 19), "extract local\n1 30\nx").unwrap()).unwrap();
    assert_eq!(v["text"], "function Go takes unit u returns real\n    local real x\n    set x = GetUnitX(u)\n    return Speed * x\nendfunction\n", "{v}");
    assert_eq!(local_name("GetUnitX(u)", (1, 1), (1, 12)), "unitX");
    assert_eq!(local_name("a + b", (1, 1), (1, 6)), "value");
    assert_eq!(local_name("Twice(w) * h", (1, 1), (1, 13)), "value");
    assert_eq!(local_name("Ids[i]", (1, 1), (1, 7)), "ids");
}

#[test]
fn a_functions_calls_inlined_in_every_file_and_it_taken_away() {
    let a = "// Doubles.\nfunction Twice takes integer n returns integer\n    return n * 2\nendfunction\n\nfunction A takes integer x returns integer\n    local integer y = Twice(x)\n    return y\nendfunction\n";
    let b = "function B takes nothing returns integer\n    return Twice(3) + 1\nendfunction\n";
    let (tmp, ws) = workspace("refactor-inline", &[("a.j", a), ("b.j", b)]);
    let a_id = id(&tmp, "a.j");
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a_id, Position::new(6, 23), "inlinable").unwrap()).unwrap();
    assert_eq!(v, serde_json::json!({"kind": "call", "name": "Twice"}));
    // The local first.
    let l = inline(&ws, &a_id, 7, 20).unwrap();
    assert_eq!(l.kind, "local");
    assert!(l.files[0].2.contains("    return Twice(x)\n"), "{}", l.files[0].2);
    // At its name: everywhere, and gone.
    let i = inline(&ws, &a_id, 2, 12).unwrap();
    assert_eq!((i.kind, i.count, i.removed), ("function", 2, true), "{:?}", i.kept);
    let texts: std::collections::HashMap<_, _> = i.files.iter().map(|(p, _, t)| (p.file_name().unwrap().to_string_lossy().into_owned(), t.clone())).collect();
    assert_eq!(texts["a.j"], "function A takes integer x returns integer\n    local integer y = x * 2\n    return y\nendfunction\n");
    assert_eq!(texts["b.j"], "function B takes nothing returns integer\n    return 3 * 2 + 1\nendfunction\n");
    assert!(inline(&ws, &a_id, 7, 10).unwrap_err().contains("put the cursor"));
}
