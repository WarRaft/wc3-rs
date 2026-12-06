use super::*;

#[test]
fn a_folder_read_by_name() {
    let dir = std::env::temp_dir().join(format!("wc3-jassdoc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("common.j"), "/** A widget. */\ntype widget extends handle\n/**\n@param u @rawcode unit\n*/\nnative A takes integer u returns nothing\n/** Max. */\nconstant integer bj_MAX = 12\nnative B takes nothing returns nothing\n").unwrap();
    std::fs::write(dir.join("Blizzard.j"), "/** Twice. */\nfunction A takes nothing returns nothing\nendfunction\n// Its own.\nfunction C takes nothing returns nothing\nendfunction\n").unwrap();
    let b = Base::load(&dir);
    assert_eq!(b.len(), 4);
    assert_eq!(b.get("A").unwrap().meaning("u"), Some(&jass_rs::doc::Meaning::Rawcode(vec![jass_rs::doc::ObjectKind::Unit])));
    assert_eq!((b.get("widget").unwrap().text, b.get("bj_MAX").unwrap().text, b.get("C").unwrap().text), ("A widget.".into(), "Max.".into(), "Its own.".into()));
    assert_eq!((b.get("B"), b.place("C")), (None, Some(("Blizzard.j", 5))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_sites_base_is_built_in() {
    // No folder: a native's description and tags from the base.
    let d = Base::default().get("Sin").expect("Sin in the base");
    assert!(d.text.contains("sine") && d.tags.iter().any(|(t, _)| t == "pure"), "{d:?}");
    assert!(bundled("NoSuchNative").is_none());
}
