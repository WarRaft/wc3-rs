//! The game's own sums (its software floats: 24 bits, the rest cut; roots,
//! sines, angles by tables), as much of them as tells how units go: which way
//! one heads, a tenth of a degree off near the axes, who's a hair quicker. As
//! wc3-run's src/game/softfloat.rs and softmath.rs have them, checked against
//! Game.dll 1.26a there; the tables here are made by what they hold.

use std::sync::LazyLock;

struct Tables {
    /// 1 / (1 + i/1024), the mantissas.
    over: Vec<u32>,
    /// A quarter of a sine, of 2^31.
    sine: Vec<u32>,
    /// An arc's cosine: of 2^29, by 1024ths; near 1 of 2^34, by the leading
    /// zeros of what's left to 1 and three bits more.
    arc: Vec<u32>,
    edge: Vec<u32>,
}

/// What the table of [] has over the number cut.
const OVER: &str = "\
    02221222222222212222222122222222212222222222212222221222222222222121212111112221222212222222121222221222211222221222221212222222\
    22222212121222211221121111221111222112212212121121111222122212112222222121211112111111211121121121111212212221111121221212111212\
    21211121221111112111211111121121112121111212111111221212111121211211111111111121111111212111111112111211111111111121111111111111\
    11111111211111111111111111111111111111111111111111111111111111111111111111111111011111111111111111111111111111111111011111111111\
    11011101111110111111011111110111101111111100111101111011010101111111111110110111010111100001000111111111111101111011111101101011\
    11111111111110001100101111011110111111001111110110111111000111011101011101110100101010011100100100101101111011111010111111111001\
    11111110101100110010011111011111111111111111010111101000001100000100111000100011110111010000111011110010110101101011011000001010\
    11101011101111000011101101101101100100110101111001100111101111010100010001101101110100111010010111101000101011110010101110000000\
    0\
    ";

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let part = |i: u32| f64::from(i) / 1024.0;
    let over = OVER.trim().bytes().zip(0u32..).map(|(more, i)| ((1u64 << 34) / u64::from(1024 + i)) as u32 - (1 << 23) + u32::from(more - b'0')).collect();
    let sine = (0..=1024).map(|i| ((part(i) * std::f64::consts::FRAC_PI_2).sin() * 2f64.powi(31)).min(2f64.powi(31) - 1.0) as u32).collect();
    let arc = (0..=1024).map(|i| (part(i).acos() * 2f64.powi(29)) as u32).collect();
    let edge = (0..=144u32).map(|i| {
        // (Two and one left: a whole bit each.)
        let i = match i {
            121..=123 => 120,
            125..=127 => 124,
            _ => i,
        };
        let left = if i == 124 { 2.0 } else { 2f64.powi(16 - (i >> 3) as i32) * (2.0 - f64::from(i & 7) / 8.0) };
        (((left * 2f64.powi(-25)).sqrt().asin() * 2f64.powi(35)) as f32 as f64).min(2f64.powi(31) - 1.0) as u32
    });
    Tables { over, sine, arc, edge: edge.collect() }
});

fn sar(v: u32, n: u32) -> u32 {
    ((v as i32) >> n) as u32
}

/// The high word of a product.
fn high(a: u32, b: u32) -> u32 {
    ((u64::from(a) * u64::from(b)) >> 32) as u32
}

fn mantissa(f: u32) -> u32 {
    let s = sar(f, 31);
    (((f & 0x7F_FFFF) | 0x80_0000) << 1 ^ s).wrapping_sub(s)
}

fn add_bits(a: u32, b: u32) -> u32 {
    let (ea, eb) = (a & 0x7F80_0000, b & 0x7F80_0000);
    if ea == 0 {
        return b;
    }
    if eb == 0 {
        return a;
    }
    let (mut ma, mut mb) = (mantissa(a), mantissa(b));
    let by = (eb as i32 - ea as i32) >> 23;
    if by >= 23 {
        return b;
    }
    if by <= -23 {
        return a;
    }
    if by > 0 {
        ma = sar(ma, by as u32);
    } else {
        mb = sar(mb, -by as u32);
    }
    let sum = ma.wrapping_add(mb);
    if sum == 0 {
        return 0;
    }
    let sign = sum & 0x8000_0000;
    let sum = if sign != 0 { sum.wrapping_neg() } else { sum };
    let shift = 8 - sum.leading_zeros() as i32;
    let sum = if shift >= 0 { sum >> shift } else { sum << -shift };
    (((shift - 1) as u32) << 23).wrapping_add(ea.max(eb)) | (sum & 0x7F_FFFF) | sign
}

fn mul_bits(a: u32, b: u32) -> u32 {
    let sign = (a ^ b) & 0x8000_0000;
    let (fa, fb) = (a & 0x7F_FFFF, b & 0x7F_FFFF);
    let (ea, eb) = (a & 0x7F80_0000, b & 0x7F80_0000);
    if (fa == 0 || fb == 0) && (ea == 0 || eb == 0) {
        return 0;
    }
    let e = eb.wrapping_add(ea).wrapping_sub(0x3F80_0000);
    let keep = !sar(e.wrapping_sub(0x80_0000), 31);
    if fa == 0 || fb == 0 {
        return (e | fb | fa | sign) & keep;
    }
    let p = high((fa | 0x80_0000) << 8, (fb | 0x80_0000) << 8);
    let top = p >> 31;
    ((p >> top) >> 7 & 0x7F_FFFF | (top << 23).wrapping_add(e) | sign) & keep
}

fn over_bits(a: u32) -> u32 {
    let f = a & 0x7F_FFFF;
    let i = (f >> 13) as usize;
    let (t0, t1) = (TABLES.over[i], TABLES.over[i + 1]);
    let low = f << 19;
    let x = ((low >> 13 | low) >> 13) | low;
    let e = t0.wrapping_sub(high(t0 - t1, x)).wrapping_sub(a & 0x7F80_0000).wrapping_add(0x7E80_0000);
    ((a & 0x8000_0000) | e) & !sar(e.wrapping_sub(0x80_0000), 31)
}

fn of_int(v: u32) -> u32 {
    if v == 0 {
        return 0;
    }
    let sign = v & 0x8000_0000;
    let m = if sign != 0 { v.wrapping_neg() } else { v };
    let z = m.leading_zeros();
    let m = if z >= 8 { m << (z - 8) } else { m >> (8 - z) };
    (31 - z + 0x7F) << 23 | (m & 0x7F_FFFF) | sign
}

fn divided(f: u32, by: u32) -> u32 {
    if f & 0x7F80_0000 != 0 { f.wrapping_sub(by << 23) } else { f }
}

fn on(a: f32, b: f32, by: fn(u32, u32) -> u32) -> f32 {
    f32::from_bits(by(a.to_bits(), b.to_bits()))
}

fn add(a: f32, b: f32) -> f32 {
    on(a, b, add_bits)
}

fn mul(a: f32, b: f32) -> f32 {
    on(a, b, mul_bits)
}

fn div(a: f32, b: f32) -> f32 {
    if a.to_bits() == b.to_bits() { 1.0 } else { f32::from_bits(mul_bits(a.to_bits(), over_bits(b.to_bits()))) }
}

fn sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let x = x.to_bits();
    let f = x & 0x7F_FFFF;
    let e = (x >> 23 & 0xFF) as i32 - 0x7F;
    let root = ((f | 0x80_0000) << 8 | f >> 15).isqrt();
    let m = (root.wrapping_sub(0xB504).wrapping_mul(0xB505) >> 8) | 0x3F80_0000;
    let odd = (e << 31) >> 31;
    let scale = (((odd + e) / 2 + 0x7F) as u32) << 23 | (odd as u32 & 0x35_04F3);
    f32::from_bits(mul_bits(scale, m))
}

/// A sine; a cosine a quarter on.
fn sine(angle: f32, quarter: u32) -> f32 {
    let n = mul(angle, (f64::from(1 << 20) / std::f64::consts::TAU) as f32) as i32;
    let q = ((n >> 18) as u32).wrapping_add(quarter) & 3;
    let i = ((n >> 8) & 0x3FF) as usize;
    let step = (n as u32 & 0xFF) * 0x0101_0101;
    let t = &TABLES.sine;
    let v = if q & 1 != 0 { t[1024 - i] - high(t[1024 - i] - t[1023 - i], step) } else { t[i] + high(t[i + 1] - t[i], step) };
    f32::from_bits(divided(of_int(if q & 2 != 0 { v.wrapping_neg() } else { v }), 31))
}

/// A cosine's arc.
fn arc(x: f32) -> f32 {
    let a = x.to_bits() & 0x7FFF_FFFF;
    if a <= 0x3F7E_8000 {
        let n = (x * 2f32.powi(30)) as i32;
        let step = ((n as u32) << 12) | ((n as u32) << 12) >> 20;
        let i = (n >> 20) as u32 & 0x3FF;
        let t = |i: u32| TABLES.arc[i as usize];
        let (d, base) = if n >= 0 { (t(i) - t(i + 1), t(i)) } else { (t(1023 - i) - t(1024 - i), 0x6487_ED51 - t(1024 - i)) };
        return f32::from_bits(divided(of_int(base - high(d, step)), 29));
    }
    let e = 0x3F80_0000u32.saturating_sub(a);
    let z = e.leading_zeros();
    let m = if z < 32 { !e << z } else { 0 };
    let i = ((8 * z - 0x78) | m >> 28) as usize;
    let (t0, t1) = (TABLES.edge[i], TABLES.edge.get(i + 1).copied().unwrap_or(0));
    let f = f32::from_bits(divided(of_int(t0 - high(t0.saturating_sub(t1), m << 4)), 34));
    if x < 0.0 { add(std::f32::consts::PI, -f) } else { f }
}

/// Which way a place is, in radians: none when it's here.
pub(super) fn way_to(by: [f64; 2]) -> f32 {
    let by = by.map(|v| v as f32);
    angle(by, sqrt(squared(by)))
}

fn angle([x, y]: [f32; 2], long: f32) -> f32 {
    if long <= 1e-5 {
        return 0.0;
    }
    let angle = arc(div(x, long));
    if angle.abs() <= 1e-5 {
        0.0
    } else if y < 0.0 {
        add(std::f32::consts::TAU, -angle)
    } else {
        angle
    }
}

/// Is a place so near: a corner; `goal`: what one goes to (by a root, off a
/// little).
pub(super) fn near(by: [f32; 2], near: f32, goal: bool) -> bool {
    let long = squared(by);
    if goal { sqrt(long) <= near } else { long <= mul(near, near) }
}

/// How far one has to turn.
pub(super) fn turn(from: f32, to: f32) -> f32 {
    let by = add(to, -from);
    let by = if by > std::f32::consts::PI {
        add(by, -std::f32::consts::TAU)
    } else if by < -std::f32::consts::PI {
        add(by, std::f32::consts::TAU)
    } else {
        by
    };
    if by.abs() < 2e-7 { 0.0 } else { by }
}

pub(super) fn turned(from: f32, by: f32) -> f32 {
    add(from, by)
}

/// The same way, from none to a whole turn.
pub(super) fn whole(to: f32) -> f32 {
    if to < 0.0 {
        add(to, std::f32::consts::TAU)
    } else if to >= std::f32::consts::TAU {
        add(to, -std::f32::consts::TAU)
    } else {
        to
    }
}

/// Which way one goes by its velocity: None: it stands.
pub(super) fn heads(velocity: [f32; 2]) -> Option<f32> {
    let long = sqrt(squared(velocity));
    (long > 4e-7).then(|| angle(velocity, long))
}

/// The velocity changed to so quick that way, as the game does: by what's
/// between; no quicker than that, so a hair slower.
pub(super) fn velocity(was: [f32; 2], long: f32, facing: f32) -> [f32; 2] {
    let new = step(long, facing);
    let is = [0, 1].map(|i| add(was[i], add(new[i], -was[i])));
    let squared = squared(is);
    if squared.abs() < 2e-7 {
        return [0.0; 2];
    }
    if sqrt(squared) <= long {
        return is;
    }
    let by = mul(long, div(1.0, sqrt(squared)));
    is.map(|v| mul(v, by))
}

/// How long a tick is by the game's clock: five thousandths added on and on,
/// each sum cut, so ever shorter; the ticks are due by sums of their own, 0.03
/// added on, so once the clock's a step behind one's a step longer (each 327
/// ticks, after 128 s each 82).
pub(super) fn tick(nth: i64) -> f32 {
    const STEP: f32 = 0.005;
    const EVERY: f32 = 0.03;
    /// So much before it's due it comes.
    const EARLY: f32 = 0.00499;
    // (When each came; when the next's due.)
    static CLOCK: LazyLock<std::sync::Mutex<(Vec<f32>, f32)>> = LazyLock::new(|| (vec![0.0], EVERY).into());
    let nth = usize::try_from(nth).unwrap_or(0).min(1 << 20);
    let Ok(mut clock) = CLOCK.lock() else { return EVERY };
    let (came, due) = &mut *clock;
    while came.len() <= nth + 1 {
        let mut is = came[came.len() - 1];
        while is < *due - EARLY {
            is = add(is, STEP);
        }
        came.push(is);
        *due = add(*due, EVERY);
    }
    add(came[nth + 1], -came[nth])
}

/// Where one is a tick on (in cells).
pub(super) fn moved(at: [f32; 2], velocity: [f32; 2], time: f32) -> [f32; 2] {
    [0, 1].map(|i| add(at[i], mul(velocity[i], time)))
}

/// So far that way.
pub(super) fn step(long: f32, facing: f32) -> [f32; 2] {
    [1, 0].map(|quarter| mul(long, sine(facing, quarter)))
}

/// A place turned by an angle.
pub(super) fn turned_by([x, y]: [f32; 2], angle: f32) -> [f32; 2] {
    let (c, s) = (sine(angle, 1), sine(angle, 0));
    [add(mul(x, c), -mul(y, s)), add(mul(x, s), mul(y, c))]
}

/// How quick it goes, squared.
pub(super) fn squared([x, y]: [f32; 2]) -> f32 {
    add(mul(x, x), mul(y, y))
}

#[test]
fn the_sums_are_the_games() {
    // (Near an axis the game's angles are off; far from it they aren't.)
    for i in 0..3600 {
        let a = f64::from(i) / 10.0;
        let (sin, cos) = a.to_radians().sin_cos();
        let is = f64::from(way_to([cos * 12.0, sin * 12.0])).to_degrees();
        let off = ((is - a + 180.0).rem_euclid(360.0) - 180.0).abs();
        assert!(off < if i % 1800 < 60 || i % 1800 > 1740 { 0.4 } else { 0.02 }, "{a} {is}");
        let [x, y] = step(1.0, a.to_radians() as f32).map(f64::from);
        assert!((x - cos).abs() < 1e-5 && (y - sin).abs() < 1e-5, "{a} {x} {y}");
    }
    for v in [2.0f32, 3.0, 10.0, 0.1, 1.0] {
        assert!((sqrt(v) - v.sqrt()).abs() < 3e-5, "{v} {}", sqrt(v));
        assert!((div(1.0, v) - 1.0 / v).abs() < 2e-6, "{v}");
    }
}
