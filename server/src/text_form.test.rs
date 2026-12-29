use super::*;

/// Objects with no game: the ids stand for the fields' names, so a
/// table of a few of them.
fn meta() -> Metadata {
    let slk = "ID;PWXL;N;E\nB;X4;Y4;D0\nC;X1;Y1;K\"ID\"\nC;X2;K\"field\"\nC;X3;K\"type\"\nC;X4;K\"displayName\"\n\
        C;X1;Y2;K\"uhpm\"\nC;X2;K\"HP\"\nC;X3;K\"int\"\nC;X4;K\"Hit Points\"\n\
        C;X1;Y3;K\"unam\"\nC;X2;K\"Name\"\nC;X3;K\"string\"\nC;X4;K\"Name\"\n\
        C;X1;Y4;K\"umvs\"\nC;X2;K\"spd\"\nC;X3;K\"int\"\nC;X4;K\"Speed\"\nE\n";
    let m = Metadata::load(Kind::Unit, |n| n.eq_ignore_ascii_case(Kind::Unit.metadata_file()).then(|| slk.to_string()));
    assert!(!m.is_empty());
    m
}

const TEXT: &str = "// the units of my map\n[w3u]\nversion=2\n\n// the hero\n[h000] // Alice\n_parent=hfoo\n// strong\nHP=500 // was 400\nName=\"Alice\"\n\n// the peasant\n[h001]\n_parent=hpea\nName=\"Bob\"\n";

fn changed(old: &str, f: impl FnOnce(&mut w3abdhqtu_rs::ObjectData)) -> String {
    let m = meta();
    let mut data = w3abdhqtu_rs::parse(&to_bytes("war3map.w3u.bni", old.as_bytes(), &m).unwrap(), Kind::Unit).unwrap();
    f(&mut data);
    let bytes = data.to_bytes().unwrap();
    let text = updated("war3map.w3u.bni", old, &bytes, &m).unwrap();
    assert_eq!(to_bytes("war3map.w3u.bni", text.as_bytes(), &m).unwrap(), bytes, "{text}");
    text
}

#[test]
fn names_of_the_forms() {
    assert_eq!(binary_of("root/war3map.W3U.BNI"), Some("root/war3map.W3U"));
    assert_eq!((binary_of("wc3.bni"), binary_of("war3map.w3u"), binary_of("é.bni")), (None, None, None));
    assert_eq!(kind_of("war3map.w3a.bni"), Some(Kind::Ability));
}

#[test]
fn only_the_lines_that_change() {
    use w3abdhqtu_rs::Value;
    assert_eq!(changed(TEXT, |_| {}), TEXT);
    let one = changed(TEXT, |d| d.customs[0].sets[0].mods[0].value = Value::Int(650));
    assert_eq!(one, TEXT.replace("HP=500", "HP=650"));
    // Windows' line ends stay.
    let crlf = TEXT.replace('\n', "\r\n");
    assert_eq!(changed(&crlf, |d| d.customs[0].sets[0].mods[0].value = Value::Int(650)), one.replace('\n', "\r\n"));
    // One gone with its comment; one new at the end.
    let gone = changed(TEXT, |d| {
        d.customs.remove(0);
    });
    assert_eq!(gone, TEXT.replace(&TEXT[TEXT.find("// the hero").unwrap()..TEXT.find("// the peasant").unwrap()], ""));
    let new = changed(TEXT, |d| {
        let mut o = d.customs[1].clone();
        o.id = w3abdhqtu_rs::Rawcode::parse("h002").unwrap();
        d.customs.push(o);
    });
    assert!(new.starts_with(TEXT) && new.ends_with("\n\n[h002]\n_parent=hpea\nName=\"Bob\"\n"), "{new}");
    // A field gone, a field new.
    let field = changed(TEXT, |d| {
        let mods = &mut d.customs[0].sets[0].mods;
        let mut m = mods.remove(0);
        m.field = w3abdhqtu_rs::Rawcode::parse("umvs").unwrap();
        mods.push(m);
    });
    // The ids after the fields (`_tail`): a line of the object's.
    let foot = w3abdhqtu_rs::Rawcode::parse("hfoo").unwrap();
    let some = changed(TEXT, |d| d.customs[0].sets[0].mods[0].end = foot);
    assert_eq!(some, TEXT.replace("_parent=hfoo\n", "_parent=hfoo\n_tail=hfoo,HP\n"));
    let all = changed(&some, |d| d.customs[0].sets[0].mods[1].end = foot);
    assert_eq!(all, TEXT.replace("_parent=hfoo\n", "_parent=hfoo\n_tail=hfoo\n"));
    assert!(!field.contains("HP=500") && field.contains("// strong\nName=\"Alice\"\nspd=500\n"), "{field}");
}

#[test]
fn a_broken_text_is_kept() {
    let m = meta();
    let bytes = to_bytes("war3map.w3u.bni", TEXT.as_bytes(), &m).unwrap();
    let broken = TEXT.replace("HP=500", "HP=many");
    let e = updated("war3map.w3u.bni", &broken, &bytes, &m).unwrap_err();
    assert!(e.starts_with("war3map.w3u.bni:9: ") && e.contains("mend it first"), "{e}");
}

#[test]
fn converted_there_and_back() {
    let dir = std::env::temp_dir().join(format!("wc3-text-form-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let m = std::sync::Arc::new(meta());
    let (bin, text) = (dir.join("war3map.w3u"), dir.join("war3map.w3u.bni"));
    let bytes = to_bytes("war3map.w3u", TEXT.as_bytes(), &m).unwrap();
    std::fs::write(&bin, &bytes).unwrap();
    let run = |p: &Path, t, r| convert(p, t, r, &mut |_, _| m.clone()).unwrap();
    let done = run(&dir, true, false);
    assert!(done.len() == 1 && done[0].error.is_none() && !bin.exists() && text.exists(), "{:?}", done[0].error);
    let head = std::fs::read_to_string(&text).unwrap();
    assert!(head.starts_with("//") && head.lines().next().unwrap().ends_with("the build makes the binary."), "{head}");
    // Both there: neither touched, unless asked.
    std::fs::write(&bin, b"other").unwrap();
    let done = run(&text, false, false);
    assert!(done[0].both && std::fs::read(&bin).unwrap() == b"other" && text.exists());
    let done = run(&text, false, true);
    assert!(done[0].error.is_none() && std::fs::read(&bin).unwrap() == bytes && !text.exists());
    // One that doesn't read stays.
    std::fs::write(&bin, b"broken").unwrap();
    assert!(run(&dir, true, false)[0].error.is_some() && bin.exists() && !text.exists());
    assert!(attributes(&dir).unwrap() && !attributes(&dir).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}
