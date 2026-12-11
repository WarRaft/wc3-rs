use super::*;

/// The tests' base (one base for all: the tests that need it give this).
pub(crate) const JSON: &str = r#"[{"name":"Mine","declaration":"native Mine takes real x returns real","post":"abc","text":"<title>Mine</title>\n\nMine.\n\n> [!PURE]"},{"name":"GetUnitX","declaration":"native GetUnitX takes unit whichUnit returns real","post":"6b12adc54d36e3a5897e2f3a","text":"The unit's X."}]"#;

#[test]
fn the_sites_declarations_read_as_jass_rss_base() {
    assert!(set("https://warraft.org", JSON));
    let base = jass_rs::declarations::current();
    assert_eq!(base.by_name["Mine"].text, "Mine.\n@pure");
    assert_eq!(jass_rs::declarations::post_url("Mine").as_deref(), Some("https://warraft.org/post/abc"));
    assert!(!set("https://warraft.org", "{}"), "not an array: kept");
    assert!(jass_rs::declarations::current().by_name.contains_key("Mine"));
}

#[test]
fn the_editors_kept_copy_loaded() {
    let dir = std::env::temp_dir().join(format!("wc3-declarations-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("declarations.json");
    std::fs::write(&file, format!(r#"{{"site":"https://warraft.org","declarations":{JSON}}}"#)).unwrap();
    assert!(load(&file));
    assert!(jass_rs::declarations::current().by_name.contains_key("GetUnitX"));
    assert!(!load(&dir.join("none.json")));
    std::fs::remove_dir_all(&dir).unwrap();
}
