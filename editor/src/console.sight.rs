//! How far units see ([`crate::moves`]'s sight).

use super::*;

impl Map {
    /// By day, by night.
    pub(crate) fn sees(&self, u: &Stands, night: bool) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, if night { "nsight" } else { "sight" }))
    }

    /// How near it sees those not seen.
    pub(crate) fn detects(&self, u: &Stands) -> Option<f64> {
        let all = self.abilities(u.placed());
        all.iter().filter(|a| matches!(self.code(a), "Adet" | "Atru" | "Adts" | "Agyv")).map(|a| self.cast_range(a)).reduce(f64::max)
    }

    /// Is it seen only by those who detect it?
    pub(crate) fn hidden(&self, u: &Stands) -> bool {
        self.unseen(u) || self.abilities(u.placed()).iter().any(|a| self.code(a) == "Apiv")
    }
}
