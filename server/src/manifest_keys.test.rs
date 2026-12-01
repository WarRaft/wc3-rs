use super::*;

#[test]
fn every_setting_explained_is_one_the_project_reads() {
    for s in SECTIONS {
        for k in s.keys {
            let name = if k.kind == Kind::Player { "player1".to_string() } else { k.name.to_string() };
            let (_, issues) = crate::project::load(std::path::Path::new("/p"), &format!("[{}]\n{name}=x\n", s.name));
            assert!(!issues.iter().any(|i| i.message.starts_with("unknown")), "[{}] {name}: {issues:?}", s.name);
        }
    }
    // And the other way: a key the project doesn't know is said unknown.
    let (_, issues) = crate::project::load(std::path::Path::new("/p"), "[test]\nnope=1\n");
    assert!(issues[0].message.starts_with("unknown setting"));
}

#[test]
fn the_hover_of_a_section_and_a_key() {
    let text = "// a comment\n[test]\nwindow=1\nplayer2=computer,orc\n[nope]\nx=1\n";
    assert!(hover(text, 1, 2).unwrap().starts_with("**[test]** — Test Map"));
    let h = hover(text, 2, 1).unwrap();
    assert!(h.starts_with("**window** ([test])") && h.contains("Left out: 1 on macOS"), "{h}");
    assert!(hover(text, 3, 3).unwrap().contains("The game's slots"));
    // The value, a comment, an unknown section: nothing.
    assert_eq!(hover(text, 2, 7), None);
    assert_eq!(hover(text, 0, 3), None);
    assert_eq!(hover(text, 5, 0), None);
    assert!(json().as_array().unwrap().iter().any(|s| s["name"] == "build" && s["many"] == true));
}
