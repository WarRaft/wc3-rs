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
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a, 4, "movable").unwrap()).unwrap();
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
    let v: serde_json::Value = serde_json::from_str(&answer(&ws, &a, 1, "extractable\n2").unwrap()).unwrap();
    assert_eq!(v, serde_json::json!({"name": "UpPart2", "params": ["n"], "returns": null}));
    let e = extract_function(&ws, &a, 2, 3, "Show").unwrap();
    assert!(e.text.starts_with("function Show takes integer n returns nothing\n    call BJDebugMsg(I2S(n))\n"), "{}", e.text);
    assert!(extract_function(&ws, &a, 2, 3, "UpPart").unwrap_err().contains("'UpPart' is taken: a.j"));
    let bad: serde_json::Value = serde_json::from_str(&answer(&ws, &a, 0, "extractable\n0").unwrap()).unwrap();
    assert!(bad["error"].is_string(), "{bad}");
}
