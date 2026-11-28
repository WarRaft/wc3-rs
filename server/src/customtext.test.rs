use super::*;

fn file() -> Vec<u8> {
    let f = wct_rs::CustomText {
        version: 1,
        header: wct_rs::Code::new(b"function Helper takes nothing returns nothing\r\nendfunction\r\n"),
        triggers: vec![wct_rs::Code(None), wct_rs::Code::new(b"function T takes nothing returns nothing\r\n    call Helper()\r\nendfunction\r\n")],
        ..wct_rs::CustomText::default()
    };
    f.to_bytes().unwrap()
}

#[test]
fn text_and_back_and_lua_maps() {
    let tmp = crate::project::tests::TempDir::new("customtext");
    let path = tmp.0.join("war3map.wct");
    let name = path.to_string_lossy();
    let text = String::from_utf8(convert(TO_TEXT, &name, &file()).unwrap()).unwrap();
    assert!(text.starts_with("// @wct version=1\n// @wct comment \"\"\n// @wct header\nfunction Helper"), "{text}");
    assert_eq!(convert(TO_BYTES, &name, text.as_bytes()).unwrap(), file());
    let err = convert(TO_BYTES, &name, b"call X()\n").unwrap_err();
    assert!(err.starts_with("Can't save war3map.wct: line 1: code goes after"), "{err}");
    assert_eq!(document(&path, &file()).unwrap().language, Language::Jass);

    // A Lua map's: `--` markers, Lua.
    let mut info = w3i_rs::Info::new(28);
    info.script = 1;
    std::fs::write(tmp.0.join("war3map.w3i"), info.to_bytes().unwrap()).unwrap();
    let doc = document(&path, &file()).unwrap();
    assert_eq!(doc.language, Language::Lua);
    assert!(doc.text.starts_with("-- @wct version=1\n"));
}

#[test]
fn marker_errors_and_trigger_hints() {
    let path = Path::new("war3map.wct");
    let text = "// @wct version=1\n// @wct header\n// @wct trigger none\n// @wct trigger\ncall X()\n// @wct oops\n";
    let errors = diagnostics(Some(path), text);
    assert_eq!(errors.len(), 1);
    assert_eq!((errors[0].line, errors[0].col, errors[0].end_col), (6, 1, 13));
    assert!(diagnostics(Some(Path::new("a.j")), text).is_empty());
    assert_eq!(hints(text, 0, 10), r#"[[2,20,"trigger 1"],[3,15,"trigger 2"]]"#);
    assert_eq!(hints(text, 3, 10), r#"[[3,15,"trigger 2"]]"#);
}

#[test]
fn pieces_by_markers_and_put_in_a_new_order() {
    let text = "// @wct version=1\n// @wct header\nfunction H takes nothing returns nothing\nendfunction\n// @wct trigger none\n// @wct trigger\nfunction A takes nothing returns nothing\nendfunction\n// @wct trigger none\n";
    let p = pieces(text);
    assert_eq!(p.header, Some((1, 4)));
    assert_eq!(p.triggers, vec![(4, 5, true), (5, 8, false), (8, 9, true)]);
    // The custom one first, a new one after it, the last gone.
    let r = reorder(text, &[Some(1), None, Some(0)]).unwrap();
    assert_eq!(r, "// @wct version=1\n// @wct header\nfunction H takes nothing returns nothing\nendfunction\n// @wct trigger\nfunction A takes nothing returns nothing\nendfunction\n// @wct trigger none\n// @wct trigger none\n");
    assert_eq!(reorder(text, &[Some(3)]), None);
    assert_eq!(pieces("-- @wct trigger none\n").comment, "--");
}

/// A disabled trigger's custom text no code: its lines empty, the rest as
/// it is; the pieces going with the `.wtg`'s triggers (a comment's none in
/// 1.31's layout).
#[test]
fn disabled_triggers_text_is_no_code() {
    let wtg = "[wtg]\nversion=7\n\n[trigger]\nname=\"On\"\ncustom_text=1\n\n[trigger]\nname=\"Off\"\nenabled=0\ncustom_text=1\n\n[trigger]\nname=\"Notes\"\nenabled=0\n";
    let wct = "// @wct version=1\n// @wct header\ncall H()\n// @wct trigger\ncall On()\n// @wct trigger\nJust some notes, no code.\nfunction )\n// @wct trigger none\n";
    let made = super::enabled_only(wct, wtg).expect("one is off");
    assert_eq!(made, "// @wct version=1\n// @wct header\ncall H()\n// @wct trigger\ncall On()\n// @wct trigger\n\n\n// @wct trigger none\n");
    // None off: nothing to change; pieces that don't go with them: none.
    assert_eq!(super::enabled_only(wct, "[wtg]\n[trigger]\n[trigger]\n[trigger]\n"), None);
    assert_eq!(super::enabled_only(wct, "[wtg]\n[trigger]\nenabled=0\n"), None);
}
