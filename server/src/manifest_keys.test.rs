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
    assert!(h.starts_with("**window** ([test])") && h.contains("Left out: 1 (0 on Windows for Reforged"), "{h}");
    assert!(hover(text, 3, 3).unwrap().contains("The game's slots"));
    // The value, a comment, an unknown section: nothing.
    assert_eq!(hover(text, 2, 7), None);
    assert_eq!(hover(text, 0, 3), None);
    assert_eq!(hover(text, 5, 0), None);
    assert!(json().as_array().unwrap().iter().any(|s| s["name"] == "build" && s["many"] == true));
}

#[test]
fn every_language_setting_explained_is_one_the_project_reads() {
    for s in LANGUAGES {
        for k in s.keys {
            let (_, issues) = crate::project::load(std::path::Path::new("/p"), &format!("[{}]\n{}=1\n", s.name, k.name));
            assert!(!issues.iter().any(|i| i.message.starts_with("unknown")), "[{}] {}: {issues:?}", s.name, k.name);
        }
    }
    assert!(hover("[build]\nvm=1\n", 1, 0).unwrap().contains("jass-vm"));
}

#[test]
fn every_setting_written_out_with_the_manifests_over_the_defaults() {
    let text = "[project]\ngame=\"/g\"\n[map]\nroot=map\n[cjass]\nenable=1\nmacros=0\n[lint]\nunused-local=off\n[fix]\nempty-else=0\n[build]\nname=release\nvm=0\nuglify=1\n[build]\nname=debug\n[nope]\nx=1\n[test]\nodd=2\n";
    let full = full(text);
    let f = &full.text;
    let has = |l: &str| f.lines().any(|x| x == l);
    // A default's hint: on its line.
    let hint = |l: &str| f.lines().position(|x| x == l).and_then(|n| full.hints.iter().find(|(h, _)| *h == n)).map(|(_, h)| h.as_str());
    // As written.
    assert!(has("game=\"/g\"") && has("vm=0") && has("macros=0") && has("unused-local=off") && has("uglify=1"), "{f}");
    // The defaults.
    assert!(has("strict=0") && has("string_limit=1023") && has("enable=1"), "{f}");
    assert_eq!((hint("strict=0"), hint("vm=0")), (Some("default"), None));
    // cJass's features follow its enable; a rule off by default is off.
    assert!(has("increment=1"), "{f}");
    let off = parser_rs::diagnostic::RULES.iter().find(|r| !r.enabled).unwrap();
    assert!(has(&format!("{}=off", off.id)), "{f}");
    // Every fix: as written, the rest on.
    assert!(has("[fix]") && has("empty-else=0") && has("redundant-call=1"), "{f}");
    assert_eq!((hint("redundant-call=1"), hint("empty-else=0")), (Some("default"), None));
    // Each build its own, its out by its name; not a value: a comment.
    assert!(has("out=build/release.w3x") && has("out=build/debug.w3x"), "{f}");
    assert_eq!(hint("// locale="), Some("default: the installed one"));
    // No comment after a value: BNI has none.
    assert!(!f.lines().any(|l| !l.trim_start().starts_with("//") && l.contains("//")), "{f}");
    assert!(has("build=default") && has("// window_size="), "{f}");
    // Not known: kept.
    assert!(has("[nope]") && has("x=1") && has("odd=2"), "{f}");
    // Read as a manifest: nothing set differently.
    let (a, _) = crate::project::load(std::path::Path::new("/p"), text);
    let (b, _) = crate::project::load(std::path::Path::new("/p"), f);
    assert_eq!((a.builds.iter().map(|b| b.vm.unwrap_or(true)).collect::<Vec<_>>(), a.builds.len(), a.settings.strict, &a.fixes_off), (b.builds.iter().map(|b| b.vm.unwrap_or(true)).collect::<Vec<_>>(), b.builds.len(), b.settings.strict, &b.fixes_off));
}

#[test]
fn fix_and_its_fixes_hovered() {
    let text = "[fix]\nredundant-call=0\n";
    assert!(hover(text, 0, 2).is_some_and(|h| h.contains("Fix button")));
    let h = hover(text, 1, 3).unwrap();
    assert!(h.contains("'call' before a call removed") && h.contains("Not in strict JASS"), "{h}");
}
