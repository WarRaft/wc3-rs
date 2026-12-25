//! Brushes saved: a tool and its settings under a name, taken again by a
//! click (or its number key) instead of setting them over each time.
//! Kept in the project's folder beside `wc3.bni`, in `brushes.bni`, never
//! in the map, as the groups and the symmetry are.
//!
//! A brush's keys are the `brush` command's (`tool` in its names, `size`,
//! `shape`, `strength`, `texture`, `cliff`, `variation`, `pull`, `again`), the pathing's
//! (`op`, `flags`) and placing's (`tool=place`, `kind`, `id`, `player`,
//! `random`); the editor keeps what it's given, in its order, and only
//! the page and the command read their meaning.
//!
//! ```text
//! [Grass, wide]
//! tool=texture
//! texture=Lgrs
//! size=8
//! shape=circle
//! ```

/// A brush saved: its name, its settings (key, value) in their order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Brush {
    pub name: String,
    pub fields: Vec<(String, String)>,
}

impl Brush {
    /// The value of `key`, if it has one.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// A key the file holds: letters, digits and `_`, not empty.
pub fn key_ok(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A value the file holds: one line, no comma (a field of its own), kept
/// without the spaces around it.
pub fn value(v: &str) -> String {
    v.chars().filter(|c| !c.is_control() && *c != ',').collect::<String>().trim().to_string()
}

/// The brushes a `brushes.bni` holds, in its order; sections of one name
/// (any case) are one, a key given again its last value.
pub fn read(text: &str) -> Vec<Brush> {
    let doc = bni_rs::parse(text);
    let mut out: Vec<Brush> = Vec::new();
    for s in &doc.sections {
        let at = match out.iter().position(|b| b.name.eq_ignore_ascii_case(&s.name.text)) {
            Some(i) => i,
            None => {
                out.push(Brush { name: s.name.text.clone(), fields: Vec::new() });
                out.len() - 1
            }
        };
        for item in &s.items {
            let Some(key) = item.key.as_ref().map(|k| k.text.trim().to_string()).filter(|k| key_ok(k)) else { continue };
            let v = value(&item.fields.iter().map(|f| f.text()).collect::<Vec<_>>().join(""));
            let fields = &mut out[at].fields;
            match fields.iter_mut().find(|(k, _)| *k == key) {
                Some(f) => f.1 = v,
                None => fields.push((key, v)),
            }
        }
    }
    out
}

/// `brushes` as a `brushes.bni`'s text: the sections alone.
pub fn write(brushes: &[Brush]) -> String {
    let mut out = String::new();
    for b in brushes {
        if !out.is_empty() {
            out += "\n";
        }
        out += &format!("[{}]\n", b.name);
        for (k, v) in &b.fields {
            out += &format!("{k}={v}\n");
        }
    }
    out
}

#[cfg(test)]
#[path = "brushes.test.rs"]
mod tests;
