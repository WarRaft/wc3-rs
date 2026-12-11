use super::*;

/// The tests' declarations (given by the tests that need them).
pub(crate) const JSON: &str = r#"[{"name":"Mine","declaration":"native Mine takes real x returns real","post":"abc","rev":2,"text":"<title>Mine</title>\n\nMine.\n\n> [!PURE]"},{"name":"GetUnitX","declaration":"native GetUnitX takes unit whichUnit returns real","post":"6b12adc54d36e3a5897e2f3a","rev":1,"text":"The unit's X."}]"#;

#[test]
fn the_sites_declarations_added_to_jass_rss_base() {
    assert!(add("https://warraft.org", JSON));
    let base = jass_rs::declarations::current();
    assert_eq!(base.by_name["Mine"].text, "Mine.\n@pure");
    assert_eq!(jass_rs::declarations::post_url("Mine").as_deref(), Some("https://warraft.org/post/abc"));
    assert!(!add("https://warraft.org", "{}"), "not an array");
    // One gone: no post says it.
    assert!(add("https://warraft.org", r#"[{"name":"Gone1","declaration":"native Gone1 takes nothing returns nothing","post":"x"}]"#));
    assert!(add("https://warraft.org", r#"[{"name":"Gone1","declaration":null}]"#));
    assert!(!jass_rs::declarations::current().by_name.contains_key("Gone1"));
}

#[test]
fn a_name_wanted_once() {
    jass_rs::declarations::missed("NoSuchNative_w1");
    assert!(wanted().contains(&"NoSuchNative_w1".to_string()));
    jass_rs::declarations::missed("NoSuchNative_w1");
    assert!(!wanted().contains(&"NoSuchNative_w1".to_string()));
}

#[test]
fn the_editors_kept_copy_loaded() {
    let dir = std::env::temp_dir().join(format!("wc3-declarations-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("declarations.json");
    std::fs::write(&file, r#"{"site":"https://warraft.org","version":3,"names":{"GetUnitX":{"name":"GetUnitX","declaration":"native GetUnitX takes unit whichUnit returns real","post":"6b12adc54d36e3a5897e2f3a","rev":1,"text":""},"Nope":null}}"#).unwrap();
    assert!(load(&file));
    assert!(jass_rs::declarations::current().by_name.contains_key("GetUnitX"));
    assert!(!load(&dir.join("none.json")));
    std::fs::remove_dir_all(&dir).unwrap();
}
