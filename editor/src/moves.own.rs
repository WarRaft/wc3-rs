//! The game's own frames, as code finds them: the tree its UI is as a
//! map starts (1.26a), made by its code, of its FDF files and not
//! (`game-frames.txt`: wc3-run's `tests/maps/game-frames.sh` and `.py`
//! read it from the game).

use std::collections::HashMap;
use std::sync::LazyLock;

use super::{Key, by_name};

pub(super) struct Own {
    pub parent: Option<usize>,
    pub simple: bool,
    pub level: i64,
    /// How code asks for it, as [`crate::console`] has it: as an origin
    /// frame, by its name, else as its parent's child.
    pub key: Key,
    pub name: &'static str,
    pub context: Option<i64>,
    /// Its width, its height; whether its definition's.
    pub size: [(Option<f64>, bool); 2],
    /// None: changes with what's picked.
    pub shown: Option<bool>,
    pub enabled: Option<bool>,
    pub alpha: i64,
    pub value: Option<f64>,
    /// Its text; whether its definition's (in the game's language). None:
    /// the game's code sets it.
    pub text: Option<(&'static str, bool)>,
    /// The game puts more in it as it goes.
    pub more: bool,
    /// Not there in the map's initialization: made after it.
    pub late: bool,
    pub children: Vec<usize>,
}

/// The table, and each by every way code asks for it.
pub(super) static OWN: LazyLock<(Vec<Own>, HashMap<Key, usize>)> = LazyLock::new(|| {
    let (mut all, mut by, mut at) = (Vec::<Own>::new(), HashMap::new(), HashMap::new());
    for line in include_str!("game-frames.txt").lines() {
        let c: Vec<&'static str> = line.splitn(14, ';').collect();
        let place = c[0].trim_end_matches(['+', '!']);
        let parent = place.rsplit_once('.').map(|(p, i)| (at[p], i));
        let [class, name, text] = [c[1], c[5], c[13]];
        let context = c[6].parse().ok();
        let origin = c[4].split_once(' ').map(|(kind, i)| format!("BlzGetOriginFrame(ORIGIN_FRAME_{kind}, {i})"));
        let named = context.filter(|_| !name.is_empty()).map(|c| by_name(name, c));
        let i = all.len();
        let child = parent.map(|(p, i): (usize, &str)| format!("BlzFrameGetChild({}, {i})", all[p].key));
        by.extend([&origin, &named, &child].into_iter().flatten().map(|k| (k.clone(), i)));
        at.insert(place, i);
        if let Some((p, _)) = parent {
            all[p].children.push(i);
        }
        let size = |c: &str| (c.trim_end_matches('=').parse().ok(), c.ends_with('='));
        let is = |c: &str| (c != "?").then_some(c == "1");
        all.push(Own {
            parent: parent.map(|p| p.0),
            simple: c[2] == "S",
            level: c[3].parse().unwrap_or(0),
            key: origin.or(named).or(child).unwrap_or_default(),
            name,
            context,
            size: [size(c[7]), size(c[8])],
            shown: is(c[9]),
            enabled: is(c[10]),
            alpha: c[11].parse().unwrap_or(255),
            value: c[12].parse().ok(),
            text: if let Some(t) = text.strip_prefix('=') { Some((t, true)) } else { (text.is_empty() && !["CTextFrame", "CEditBox", "CTextArea"].contains(&class)).then_some(("", false)) },
            more: c[0].ends_with('+'),
            late: c[0].ends_with('!'),
            children: Vec::new(),
        });
    }
    (all, by)
});
