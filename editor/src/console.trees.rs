//! The map's destructables: trees, gates, bridges ([`crate::moves::trees`]).

use super::units::{id_of, number_of};
use super::*;

/// One, as it stands.
#[derive(Debug, Clone)]
pub(crate) struct Tree {
    pub(crate) id: i64,
    pub(crate) at: [f64; 2],
    /// Where it was given.
    pub(super) put: [f64; 2],
    pub(crate) life: f64,
    pub(crate) max: f64,
    /// How high it is in sight's way.
    pub(crate) high: f64,
    pub(crate) safe: bool,
    pub(crate) gone: bool,
    /// How far its pathing goes from its middle, turned as it is.
    half: [f64; 2],
    /// How it's turned, by quarters.
    pub(super) quarters: i64,
    /// How high over the ground one walks on it, if one does.
    deck: Option<f64>,
    /// World Editor's number for it.
    number: Option<i32>,
}

/// How high a cliff's level is.
const LEVEL: f64 = 128.0;

impl Tree {
    /// How high over the ground one walks on it, there; None: one doesn't.
    pub(crate) fn deck(&self, at: [f64; 2]) -> Option<f64> {
        self.deck_was(at).filter(|_| !self.gone)
    }

    /// The same, though it's removed.
    pub(crate) fn deck_was(&self, at: [f64; 2]) -> Option<f64> {
        self.deck.filter(|_| (0..2).all(|i| (at[i] - self.at[i]).abs() <= self.half[i]))
    }
}

impl Map {
    /// One made there; None: there's no such type.
    pub(crate) fn tree(&self, id: i64, at: [f64; 2], angle: f64, dead: bool) -> Option<Tree> {
        let code = id_of(id);
        let of = |key| f64::from(self.number(Kind::Destructable, &code, key));
        let max = of("HP");
        // (Its pathing's drawn for one that looks down; some look one way.)
        let one_way = self.get(Kind::Destructable, &code, "fixedRot").and_then(|v| v.parse::<f64>().ok()).filter(|a| *a >= 0.0);
        let [w, h] = self.half(&self.text(Kind::Destructable, &code, "pathtex").to_ascii_lowercase());
        let quarters = (one_way.unwrap_or(angle) / 90.0 + 1.0).round().rem_euclid(4.0) as i64;
        let half = if quarters % 2 != 0 { [h, w] } else { [w, h] };
        let (put, at) = (at, making::on_64(half, at));
        self.types.has(Kind::Destructable, &code).then(|| Tree { id, at, put, life: if dead { 0.0 } else { max }, max, high: of("occH"), safe: false, gone: false, half, quarters, deck: (of("walkable") != 0.0).then(|| of("cliffHeight") * LEVEL), number: None })
    }

    /// Those World Editor placed: at their places, with their parts of life.
    pub(super) fn planted(&self, game: &Game) -> Vec<Tree> {
        let placed = game.read("war3map.doo").and_then(|(b, _)| doo_rs::parse_doodads_any(&b).ok());
        let all = placed.into_iter().flat_map(|d| d.doodads);
        all.filter_map(|d| {
            let p = &d.placement;
            let t = self.tree(number_of(&p.id.to_string()), [0.0; 2], f64::from(p.angle).to_degrees(), false)?;
            let at = [p.x, p.y].map(f64::from);
            Some(Tree { at, put: at, life: t.max * f64::from(d.life.min(100)) / 100.0, number: Some(d.number), ..t })
        })
        .collect()
    }

    pub(crate) fn trees(&self) -> &[Tree] {
        &self.trees
    }

    /// The one World Editor named so (`gg_dest_LTlt_0012`).
    pub(crate) fn tree_named(&self, name: &str) -> Option<usize> {
        let (id, number) = name.strip_prefix("gg_dest_")?.rsplit_once('_')?;
        let number = number.parse().ok()?;
        self.trees.iter().position(|t| t.number == Some(number) && id_of(t.id) == id)
    }

    /// How high a unit is in sight's way (the creeps' buildings are).
    pub(crate) fn unit_high(&self, u: &Stands) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, "occH"))
    }
}
