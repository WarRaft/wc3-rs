//! Groups of things placed: named sets of doodads, destructables, units
//! and items, the editor's alone (a landscaper's "complex building":
//! picked again by one button, however much stands around it). Kept in
//! the project's folder beside `wc3.bni`, in `groups.bni`, never in the
//! map: the game has no use for them.
//!
//! A thing is kept by its file and its number there (`war3map.doo`'s
//! doodads and destructables, `war3mapUnits.doo`'s units and items: the
//! number World Editor gives each, the script's `gg_dest_..._0012`), not by
//! its place in the file, which a deletion before it changes. A thing
//! deleted stays in its group (an undo puts it back, and it's in it
//! again); the page is told how many aren't there.
//!
//! ```text
//! [Tower by the river]
//! doodads=12,13,40
//! units=5
//! ```

/// A group: its name and its things, (`u8` file: 0 `war3map.doo`, 1
/// `war3mapUnits.doo`; `i32` the thing's number there), in the order added.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    pub name: String,
    pub things: Vec<(u8, i32)>,
}

/// The keys of the two files' numbers.
const KEYS: [&str; 2] = ["doodads", "units"];

/// The groups a `groups.bni` holds; what isn't a number is left out.
pub fn read(text: &str) -> Vec<Group> {
    let doc = bni_rs::parse(text);
    let mut out: Vec<Group> = Vec::new();
    for s in &doc.sections {
        // Sections of one name, any case, are one (as the game reads them).
        let at = match out.iter().position(|g| g.name.eq_ignore_ascii_case(&s.name.text)) {
            Some(i) => i,
            None => {
                out.push(Group { name: s.name.text.clone(), things: Vec::new() });
                out.len() - 1
            }
        };
        for (file, key) in KEYS.iter().enumerate() {
            for item in s.get(key) {
                for f in &item.fields {
                    if let Ok(n) = f.text().trim().parse::<i32>() {
                        let t = (file as u8, n);
                        if !out[at].things.contains(&t) {
                            out[at].things.push(t);
                        }
                    }
                }
            }
        }
    }
    out
}

/// `groups` as a `groups.bni`'s text.
pub fn write(groups: &[Group]) -> String {
    let mut out = String::from("; Groups of things placed (the World Editor's): each a file's numbers.\n");
    for g in groups {
        out += &format!("\n[{}]\n", g.name);
        for (file, key) in KEYS.iter().enumerate() {
            let numbers: Vec<String> = g.things.iter().filter(|t| t.0 as usize == file).map(|t| t.1.to_string()).collect();
            if !numbers.is_empty() {
                out += &format!("{key}={}\n", numbers.join(","));
            }
        }
    }
    out
}

/// A name a section holds: one line, no brackets (a space for each, spaces
/// in a row one), not empty; `taken` ones (any case) get a number after them.
pub fn name(wanted: &str, taken: &[&str]) -> String {
    let clean: String = wanted.chars().map(|c| if c == ']' || c == '[' || c.is_control() { ' ' } else { c }).collect();
    let base = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let base = base.as_str();
    let base = if base.is_empty() { "Group" } else { base };
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if free(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base} {i}")).find(|n| free(n)).unwrap()
}

#[cfg(test)]
#[path = "groups.test.rs"]
mod tests;
