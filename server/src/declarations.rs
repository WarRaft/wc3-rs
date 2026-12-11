//! The game's declarations from warraft.org, as the editor gives them
//! (it downloads the site's `/api/declarations/all` and keeps it): read
//! into jass-rs's base (`jass_rs::declarations`), what its lints know of
//! the game's natives (`@pure`) and the posts hovers link.

/// `json` (the site's array of `{name, declaration, post, text}`) the
/// base from now on. False when it isn't such an array (the base kept).
pub fn set(site: &str, json: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json).is_ok_and(|v| set_rows(site, &v))
}

/// The editor's kept copy (`WC3_DECLARATIONS`, VS Code's: `{site,
/// declarations}`, `declarations` the site's array) the base: for `wc3
/// mcp`, which the editor starts with it. False without it.
pub fn load(path: &std::path::Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    let site = v.get("site").and_then(|s| s.as_str()).unwrap_or("https://warraft.org");
    v.get("declarations").is_some_and(|rows| set_rows(site, rows))
}

fn set_rows(site: &str, rows: &serde_json::Value) -> bool {
    let Some(rows) = rows.as_array() else { return false };
    let field = |r: &serde_json::Value, k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let all = rows.iter().filter_map(|r| {
        let name = field(r, "name");
        (!name.is_empty()).then(|| {
            let declaration = jass_rs::declarations::Declaration { declaration: field(r, "declaration"), text: jass_rs::declarations::doc_of_post(&field(r, "text")), post: field(r, "post") };
            (name, declaration)
        })
    });
    jass_rs::declarations::set(site, all);
    true
}

#[cfg(test)]
#[path = "declarations.test.rs"]
pub(crate) mod tests;
