//! The doodad palette's brush: how many doodads or destructables a click
//! puts, and where each stands about the mouse, as World Editor's
//! (worldedit.exe `DoodadCursor::Spread`, 0x5218D0). A size n is 2n - 1 rows
//! of 2n - 1; how far apart is its type's own size: its pathing texture's
//! longer side, else its model's (`Session::spread_gap`). The circle's every
//! other row is half a place aside, as bricks are, and only what's within
//! an ellipse a little over the brush stays. Units, items and special
//! doodads are always one.

/// The palette's sizes in World Editor (its table at 0x7EC7E0); any of 1 to
/// [`MOST`] works.
pub const MOST: u32 = 8;

/// The palette's `BrushSizes` and `BrushShapes`: 1 (either shape) is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spread {
    pub size: u32,
    pub square: bool,
}

impl Default for Spread {
    fn default() -> Spread {
        Spread { size: 1, square: false }
    }
}

impl Spread {
    /// From its bytes: the size, the shape (0 circle, 1 square).
    pub fn from_bytes(size: u8, shape: u8) -> Spread {
        Spread { size: (size as u32).clamp(1, MOST), square: shape == 1 }
    }

    pub fn to_bytes(self) -> [u8; 2] {
        [self.size as u8, self.square as u8]
    }

    /// Where each stands, from the mouse, `gap` apart; the one under the
    /// mouse first (what the rest has to make room for).
    pub fn spots(self, gap: f32) -> Vec<(f32, f32)> {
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
                if !self.square {
                    if (row + n) % 2 == 0 {
                        x -= 0.5;
                    }
                    if (x * x + y * y) / (reach * reach) > most {
                        continue;
                    }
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
