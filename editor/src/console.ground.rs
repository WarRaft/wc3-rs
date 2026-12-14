//! What the map's ground is for those who go on it: its pathing's cells,
//! what trees, buildings, units take of them ([`crate::moves`]'s ways).

use super::trees::Tree;
use super::units::id_of;
use super::*;

/// A pathing texture.
#[derive(Debug)]
pub(crate) struct Print {
    /// Its sides, in cells of 32.
    sides: [usize; 2],
    /// Where it's shut, the rows from the top.
    shut: Vec<bool>,
}

type Cell = [i64; 2];

impl Print {
    /// The cells shut, those that aren't, laid round a place (in cells),
    /// turned by quarters.
    fn laid(&self, at: [f64; 2], quarters: i64) -> (Vec<Cell>, Vec<Cell>) {
        let [w, h] = self.sides.map(|s| s as i64);
        let (across, up) = if quarters % 2 != 0 { (h, w) } else { (w, h) };
        let from = [at[0] as i64 - across / 2, at[1] as i64 - up / 2];
        let (mut shut, mut free) = (Vec::new(), Vec::new());
        for (i, is) in self.shut.iter().enumerate() {
            let (i, j) = (i as i64 % w, h - 1 - i as i64 / w);
            let (x, y) = match quarters {
                1 => (h - 1 - j, i),
                2 => (w - 1 - i, h - 1 - j),
                3 => (j, w - 1 - i),
                _ => (i, j),
            };
            if *is { &mut shut } else { &mut free }.push([from[0] + x, from[1] + y]);
        }
        (shut, free)
    }

    pub(super) fn half(&self) -> [f64; 2] {
        self.sides.map(|s| s as f64 * 16.0)
    }
}

/// The buildings' and destructables' pathing textures, by their names.
pub(super) fn prints(game: &Game, types: &Types) -> HashMap<String, Print> {
    let mut all = HashMap::new();
    for (kind, id) in [Kind::Unit, Kind::Destructable].into_iter().flat_map(|k| types.ids(k).map(move |id| (k, id))) {
        for key in ["pathTex", "pathTexDeath"] {
            let Some(path) = types.get(kind, id, key).map(str::trim).filter(|p| p.contains('.')) else { continue };
            all.entry(path.to_ascii_lowercase()).or_insert_with(|| match crate::textures::capped(game, path, 1 << 16) {
                Ok((w, h, rgba)) => Print { sides: [w as usize, h as usize], shut: rgba.chunks(4).map(|p| p[0] > 250).collect() },
                // (As big as most.)
                Err(_) => Print { sides: [4; 2], shut: vec![true; 16] },
            });
        }
    }
    all
}

impl Map {
    /// The pathing map: its corner, how many cells, their flags; None: the
    /// map has no terrain.
    pub(crate) fn ground_cells(&self) -> Option<([f64; 2], Cell, Vec<u8>)> {
        let t = self.grounds.terrain.as_ref()?;
        let from = [t.offset_x, t.offset_y].map(f64::from);
        let sides = [t.width, t.height].map(|s| i64::from(s.saturating_sub(1)) * 4);
        let n = (sides[0] * sides[1]) as usize;
        let flags = self.grounds.pathing.as_ref().filter(|p| p.cells.len() == n).map_or_else(|| vec![0; n], |p| p.cells.clone());
        Some((from, sides, flags))
    }

    /// The cells one takes, dead or alive, from where its pathing's middle
    /// is; of one that's walked on, its deck's. One just removed still takes
    /// what it does dead: so the game has it.
    pub(crate) fn tree_takes(&self, t: &Tree, cells: impl Fn([f64; 2]) -> [f64; 2]) -> Option<(Vec<Cell>, Vec<Cell>)> {
        let id = id_of(t.id);
        let alive = t.life > 0.0 && !t.gone;
        let path = self.text(Kind::Destructable, &id, if alive { "pathtex" } else { "pathtexdeath" }).trim().to_ascii_lowercase();
        let print = self.footprints.get(&path)?;
        let [w, h] = print.half();
        let at = if alive { t.at } else { super::making::on_64(if t.quarters % 2 != 0 { [h, w] } else { [w, h] }, t.put) };
        let (shut, free) = print.laid(cells(at), t.quarters);
        let walked = self.number(Kind::Destructable, &id, "walkable") != 0.0;
        // (One walked on that's all shut isn't in the way, as the tree bridge
        // and a small one dead tell.)
        if walked && free.is_empty() {
            return None;
        }
        Some((shut, if walked && alive { free } else { Vec::new() }))
    }

    pub(crate) fn building_takes(&self, id: &str, at: [f64; 2]) -> (Vec<Cell>, Vec<Cell>) {
        let print = self.footprints.get(&self.text(Kind::Unit, id, "pathtex").trim().to_ascii_lowercase());
        print.map_or_else(Default::default, |p| (p.laid(at, 0).0, Vec::new()))
    }

    /// How near one comes to another it follows, from middle to middle.
    pub(crate) fn follows(&self, u: &Stands, to: &Stands) -> f64 {
        if self.built(to) {
            return f64::from(self.constant("StructureFollowRange", 100.0));
        }
        f64::from(self.constant("FollowRange", 300.0)) + self.collision(u) + self.collision(to)
    }

    /// How big a unit is on the ground (its side less one, in cells), by
    /// which of the pathing's flags it's stopped; None: it's in no one's
    /// way.
    pub(crate) fn takes_ground(&self, u: &Stands) -> Option<(usize, u8)> {
        let by = match self.text(Kind::Unit, &u.placed.id, "movetp") {
            "fly" => return None,
            "float" => wpm_rs::NO_WATER,
            "amph" => wpm_rs::BOUNDARY,
            _ => wpm_rs::NO_WALK,
        };
        let wide = self.collision(u) / 32.0;
        (!self.built(u)).then_some((if wide < 0.5 { 0 } else if wide < 1.0 { 1 } else if wide < 1.5 { 2 } else { 3 }, by))
    }
}

impl Stands {
    pub(crate) fn type_id(&self) -> &str {
        &self.placed.id
    }
}
