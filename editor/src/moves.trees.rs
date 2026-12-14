//! The destructables (trees, gates, bridges) the map places and the code
//! makes, for the Console view. As 1.26a has them (wc3-run's
//! `tests/maps/code-trees`): put on the grid of 64 by their pathing's sides;
//! a death told within the native, and once more as one's removed; those in
//! a rect by cells of 256, from the south west, the last made first in each.

use super::told::WIDGET_DEATH as DEATH;
use super::*;
use crate::console::trees::Tree;

/// The ground's cells they lie in.
const CELL: f64 = 256.0;

#[derive(Debug, Default)]
pub(super) struct Trees {
    pub(super) all: Vec<Tree>,
    /// `GetFilterDestructable`, `GetEnumDestructable`.
    filtered: Vec<usize>,
    counted: Vec<usize>,
}

impl Run<'_> {
    pub(super) fn trees_stand(&mut self) {
        self.trees.all = self.defs.map().map_or_else(Vec::new, |m| m.trees().to_vec());
    }

    /// The editor's, by its variable.
    pub(super) fn own_tree(&self, name: &str) -> Option<Val> {
        self.defs.map()?.tree_named(name).map(Val::Tree)
    }

    /// A native of these; None: it's none.
    pub(super) fn tree(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        let widget = name.contains("Widget") && matches!(first, Some(Val::Tree(_)));
        if !widget && !name.contains("Destructable") || name == "GetTriggerDestructable" || name.starts_with("Save") || name.starts_with("Load") || name.contains("OrderTarget") || name.contains("SpellTarget") || name.starts_with("Issue") {
            return None;
        }
        let map = self.defs.map()?;
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        match name {
            "GetFilterDestructable" => return Some(self.trees.filtered.last().map(|t| Val::Tree(*t))),
            "GetEnumDestructable" => return Some(self.trees.counted.last().map(|t| Val::Tree(*t))),
            "EnumDestructablesInRect" => {
                self.each_tree(v, line);
                return Some(None);
            }
            "CreateDestructable" | "CreateDestructableZ" | "CreateDeadDestructable" | "CreateDeadDestructableZ" => {
                let (Some(Val::Int(id)), Some(x), Some(y)) = (first, real(1), real(2)) else {
                    self.note(line, "which is made, or where, isn't known without the game: none here");
                    return Some(None);
                };
                let Some(t) = map.tree(id, [x, y], real(if name.ends_with('Z') { 4 } else { 3 }).unwrap_or(270.0), name.contains("Dead")) else { return Some(Some(Val::Null)) };
                self.trees.all.push(t);
                let t = self.trees.all.len() - 1;
                self.in_the_way(t);
                return Some(Some(Val::Tree(t)));
            }
            _ => {}
        }
        let t = match first {
            Some(Val::Tree(t)) if !self.trees.all[t].gone => t,
            Some(Val::Tree(_) | Val::Null) => return Some(none(name)),
            _ => return Some(None),
        };
        let is = &mut self.trees.all[t];
        Some(match name {
            "GetDestructableTypeId" => Some(Val::Int(is.id)),
            "GetDestructableName" => Some(Val::Text(map.object_name(is.id))),
            "GetDestructableX" | "GetWidgetX" => Some(Val::Real(is.at[0])),
            "GetDestructableY" | "GetWidgetY" => Some(Val::Real(is.at[1])),
            "GetDestructableLife" | "GetWidgetLife" => Some(Val::Real(is.life)),
            "GetDestructableMaxLife" => Some(Val::Real(is.max)),
            "GetDestructableOccluderHeight" => Some(Val::Real(is.high)),
            "IsDestructableInvulnerable" => Some(Val::Bool(is.safe)),
            "SetDestructableInvulnerable" => {
                is.safe = matches!(v.get(1), Some(Some(Val::Bool(true))));
                None
            }
            "SetDestructableOccluderHeight" => {
                is.high = real(1)?;
                self.way_is(t);
                None
            }
            // (Its life's the same part of it.)
            "SetDestructableMaxLife" => {
                let max = real(1)?;
                if is.max > 0.0 {
                    is.life *= max / is.max;
                }
                is.max = max;
                None
            }
            "SetDestructableLife" | "SetWidgetLife" | "KillDestructable" | "DestructableRestoreLife" => {
                let was = is.life;
                let to = match name {
                    "KillDestructable" => 0.0,
                    // (One that stands stays as it was.)
                    "DestructableRestoreLife" if was > 0.0 => was,
                    _ => {
                        let Some(to) = real(1) else {
                            self.note(line, "what its life is set to isn't known without the game");
                            return Some(None);
                        };
                        to.clamp(0.0, is.max)
                    }
                };
                is.life = to;
                match (was > 0.0, to > 0.0) {
                    (true, false) => {
                        self.out_of_the_way(t);
                        self.tell_widget(t, DEATH, line);
                    }
                    (false, true) => self.in_the_way(t),
                    _ => {}
                }
                None
            }
            "RemoveDestructable" => {
                is.life = 0.0;
                self.out_of_the_way(t);
                self.tell_widget(t, DEATH, line);
                self.trees.all[t].gone = true;
                self.tree_changed(t);
                None
            }
            // (`ShowDestructable`: it's in sight's way hidden too; its looks.)
            _ => None,
        })
    }

    fn each_tree(&mut self, v: &[Option<Val>], line: usize) {
        let Some(r) = self.sides(v.first()) else {
            self.note(line, "which destructables are there isn't known without the game");
            return;
        };
        let at = |run: &Self, t: usize| run.trees.all[t].at;
        let mut all: Vec<usize> = (0..self.trees.all.len()).rev().filter(|t| !self.trees.all[*t].gone && (0..2).all(|i| (r[i]..=r[i + 2]).contains(&at(self, *t)[i]))).collect();
        all.sort_by_key(|t| at(self, *t).map(|v| (v / CELL).floor() as i64).into_iter().rev().collect::<Vec<_>>());
        let Some(Some(Val::Code(does))) = v.get(2) else { return };
        for t in all {
            if let Some(Some(Val::Code(f))) = v.get(1) {
                self.trees.filtered.push(t);
                let is = self.condition(*f, line);
                self.trees.filtered.pop();
                if !matches!(is, Some(Val::Bool(true))) {
                    continue;
                }
            }
            self.trees.counted.push(t);
            self.apart(Some("a destructable's function"), |run| run.run(*does, Vec::new(), Vec::new(), line, None));
            self.trees.counted.pop();
        }
    }
}

/// What's asked of none, of one removed.
fn none(name: &str) -> Option<Val> {
    Some(match name {
        "GetDestructableTypeId" => Val::Int(0),
        "GetDestructableName" => Val::Text(String::new()),
        "IsDestructableInvulnerable" => Val::Bool(false),
        _ if name.starts_with("Get") => Val::Real(0.0),
        _ => return None,
    })
}
