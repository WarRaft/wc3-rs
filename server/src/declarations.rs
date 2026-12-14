//! The game's declarations from warraft.org, as the editor gives them: it
//! keeps those it got and asks the site for the rest a few at a time
//! (`extension/declarations.js`). Read into jass-rs's base
//! (`jass_rs::declarations`): what its lints know of the game's natives
//! (`@pure`), the posts hovers link. A name looked up and not there is
//! wanted ([`wanted`]): sent to the editor once (`ServerMsg::Wanted`).

use std::collections::HashSet;
use std::sync::Mutex;

/// `json` (rows of the site's `lookup`: `{name, declaration, post,
/// text}`, `declaration` null for one no post says) added to the base:
/// the names whose declarations are other than before (a post's tags or
/// its title changed: none). None when it isn't such an array.
pub fn add(site: &str, json: &str) -> Option<Vec<String>> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    add_rows(site, v.as_array().map(|a| a.iter()))
}

/// The editor's kept copy (`WC3_DECLARATIONS`, VS Code's: `{site,
/// version, names: {name: row or null}}`) added: for `wc3 mcp` (the
/// editor's path, else the one it finds in the extension's storage).
/// False without it.
pub fn load(path: &std::path::Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    let site = v.get("site").and_then(|s| s.as_str()).unwrap_or("https://warraft.org");
    add_rows(site, v.get("names").and_then(|n| n.as_object()).map(|o| o.values())).is_some()
}

fn add_rows<'a>(site: &str, rows: Option<impl Iterator<Item = &'a serde_json::Value>>) -> Option<Vec<String>> {
    let rows = rows?;
    let field = |r: &serde_json::Value, k: &str| r.get(k).and_then(|v| v.as_str()).map(str::to_string);
    let given = rows.filter_map(|r| {
        let name = field(r, "name").filter(|n| !n.is_empty())?;
        let d = field(r, "declaration").map(|declaration| jass_rs::declarations::Declaration {
            declaration,
            text: jass_rs::declarations::doc_of_post(&field(r, "text").unwrap_or_default()),
            post: field(r, "post").unwrap_or_default(),
        });
        Some((name, d))
    });
    Some(jass_rs::declarations::add(site, given))
}

static ASKED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// The names wanted since the last call and not asked for before.
pub fn wanted() -> Vec<String> {
    let names = jass_rs::declarations::take_wanted();
    if names.is_empty() {
        return names;
    }
    let mut asked = ASKED.lock().unwrap();
    let asked = asked.get_or_insert_with(HashSet::new);
    names.into_iter().filter(|n| asked.insert(n.clone())).collect()
}

#[cfg(test)]
#[path = "declarations.test.rs"]
pub(crate) mod tests;
