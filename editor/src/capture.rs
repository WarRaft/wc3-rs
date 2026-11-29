//! An animation's frames as files, as WhiteoutFlakes' viewer exports them
//! (its capture sinks): the frames the model viewer's page drew (RGBA, top
//! to bottom), each a PNG, or a sheet of them (a PNG, a row of each angle
//! when there are more than one), or a GIF going round; cut to the box
//! all of them draw in when asked (their alpha above none: a transparent
//! background's).

/// What the frames become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Sheet,
    Gif,
}

impl Format {
    pub fn of(name: &str) -> Option<Format> {
        Some(match name {
            "png" => Format::Png,
            "sheet" => Format::Sheet,
            "gif" => Format::Gif,
            _ => return None,
        })
    }
}

/// One frame: its size and pixels (RGBA, top to bottom).
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// How they're written: as what, how many a second (a GIF's delay), cut
/// to what they draw, a sheet's columns (0: the frames of an angle, all
/// on its row; or about square with one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub format: Format,
    pub fps: u32,
    pub crop: bool,
    pub angles: u32,
}

/// The box all `frames` draw in (alpha above 0): x, y, width, height.
fn drawn_box(frames: &[Frame]) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for f in frames {
        for y in 0..f.height {
            for x in 0..f.width {
                if f.rgba[((y * f.width + x) * 4 + 3) as usize] > 0 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
    }
    (x0 <= x1).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

fn cut(f: &Frame, (x, y, w, h): (u32, u32, u32, u32)) -> Frame {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        let at = ((row * f.width + x) * 4) as usize;
        rgba.extend_from_slice(&f.rgba[at..at + (w * 4) as usize]);
    }
    Frame { width: w, height: h, rgba }
}

/// `frames` (all one size) as files named after `base`: each its name
/// and bytes; and what was done.
pub fn pack(mut frames: Vec<Frame>, base: &str, o: Options) -> Result<(Vec<(String, Vec<u8>)>, Vec<String>), String> {
    let first = frames.first().ok_or("no frames")?.clone();
    if frames.iter().any(|f| f.width != first.width || f.height != first.height || f.rgba.len() != (f.width * f.height * 4) as usize) {
        return Err("the frames aren't all one size".into());
    }
    let mut notes = Vec::new();
    if o.crop {
        match drawn_box(&frames) {
            Some(b) => {
                frames = frames.iter().map(|f| cut(f, b)).collect();
                notes.push(format!("cut to {}x{} (what they draw)", b.2, b.3));
            }
            None => notes.push("nothing drawn: not cut".into()),
        }
    }
    let (w, h) = (frames[0].width, frames[0].height);
    let n = frames.len();
    let out = match o.format {
        Format::Png => frames.iter().enumerate().map(|(i, f)| (format!("{base}_{i:03}.png"), crate::png::encode(f.width, f.height, &f.rgba))).collect(),
        Format::Sheet => {
            let angles = o.angles.max(1) as usize;
            let cols = if angles > 1 { n.div_ceil(angles) } else { (n as f64).sqrt().ceil() as usize };
            let rows = n.div_ceil(cols);
            let (sw, sh) = (w as usize * cols, h as usize * rows);
            let mut sheet = vec![0u8; sw * sh * 4];
            for (i, f) in frames.iter().enumerate() {
                let (cx, cy) = ((i % cols) * w as usize, (i / cols) * h as usize);
                for y in 0..h as usize {
                    let src = &f.rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
                    let at = ((cy + y) * sw + cx) * 4;
                    sheet[at..at + src.len()].copy_from_slice(src);
                }
            }
            notes.push(format!("a sheet of {cols} by {rows}, {w}x{h} each"));
            vec![(format!("{base}_sheet.png"), crate::png::encode(sw as u32, sh as u32, &sheet))]
        }
        Format::Gif => {
            use blp::image::codecs::gif::{GifEncoder, Repeat};
            let mut bytes = Vec::new();
            {
                let mut enc = GifEncoder::new_with_speed(&mut bytes, 10);
                enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
                let delay = blp::image::Delay::from_numer_denom_ms(1000, o.fps.max(1));
                for f in &frames {
                    let img = blp::image::RgbaImage::from_raw(f.width, f.height, f.rgba.clone()).ok_or("a frame's size")?;
                    enc.encode_frame(blp::image::Frame::from_parts(img, 0, 0, delay)).map_err(|e| e.to_string())?;
                }
            }
            notes.push(format!("a GIF of {n} frames at {} a second, going round", o.fps));
            vec![(format!("{base}.gif"), bytes)]
        }
    };
    Ok((out, notes))
}

#[cfg(test)]
#[path = "capture.test.rs"]
mod tests;
