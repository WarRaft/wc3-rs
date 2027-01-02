//! The doodad palette's brush: how many doodads or destructables a click
//! puts, and where each stands about the mouse, as World Editor's
//! (worldedit.exe `DoodadCursor::Spread`, 0x5218D0). A size n is 2n - 1 rows
//! of 2n - 1; how far apart is its type's own size: its pathing texture's
//! longer side, else its model's (`Session::spread_gap`). The circle's every
//! other row is half a place aside, as bricks are, and only what's within
//! an ellipse a little over the brush stays; the other shapes take the rows'
//! places they reach (`edit::Shape::reach`). Units, items and special
//! doodads are always one.

use crate::edit::Shape;

/// The palette's sizes in World Editor (its table at 0x7EC7E0); any of 1 to
/// [`MOST`] works.
pub const MOST: u32 = 8;

/// The palette's `BrushSizes` and `BrushShapes`: 1 (of any shape) is one.
/// The shapes are every brush's (`edit::Shape`): World Editor's palette has
/// the circle and the square.
#[derive(Debug, Clone, PartialEq)]
pub struct Spread {
    /// 1 to [`MOST`].
    pub size: u32,
    pub shape: Shape,
    /// A drawn shape's cells, as `edit::Brush::mask`.
    pub mask: Vec<u8>,
    /// The type's variation every one is (its last, if it hasn't so many);
    /// none: each by chance.
    pub variation: Option<u8>,
}

impl Default for Spread {
    fn default() -> Spread {
        Spread { size: 1, shape: Shape::Circle, mask: Vec::new(), variation: None }
    }
}

impl Spread {
    /// The variation of one of a type that has `variations` (at least 1).
    pub fn variation(&self, variations: u32, chance: impl FnOnce() -> f32) -> u32 {
        match self.variation {
            Some(v) => (v as u32).min(variations - 1),
            None => (chance() * variations as f32) as u32 % variations,
        }
    }

    /// Where each stands, from the mouse, `gap` apart; the one under the
    /// mouse first (what the rest has to make room for).
    pub fn spots(&self, gap: f32) -> Vec<(f32, f32)> {
        if self.size <= 1 || gap <= 0.0 {
            return vec![(0.0, 0.0)];
        }
        let n = self.size as i32;
        let reach = (n - 1) as f32;
        // Of the square of the brush's reach.
        let most = if n == 2 { 1.4 } else { 1.2 };
        let mut out = Vec::new();
        for column in 0..2 * n - 1 {
            for row in 0..2 * n - 1 {
                let (mut x, y) = (column as f32 - reach, row as f32 - reach);
                let within = if self.shape == Shape::Circle {
                    if (row + n) % 2 == 0 {
                        x -= 0.5;
                    }
                    (x * x + y * y) / (reach * reach) <= most
                } else {
                    // (To the middle of its last row; a drawn one's cells over the whole rows.)
                    let edge = if self.shape == Shape::Mask { reach + 0.5 } else { reach };
                    self.shape.reach(&self.mask, x, y, edge).is_some()
                };
                if !within {
                    continue;
                }
                out.push((x * gap, y * gap));
            }
        }
        out.sort_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
        out
    }
}

#[cfg(test)]
#[path = "spread.test.rs"]
mod tests;
