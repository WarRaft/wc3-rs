//! What publishing a map (the extension's "Publish to WarRaft") shows of
//! it besides the file: its name (the HM3W header's, what the game's
//! lobby shows, colour codes taken off) and its pictures, the preview
//! (`war3mapPreview`, a map may have none) and the minimap
//! (`war3mapMap`), as WebP (lossless: what the map has, nothing lost) for
//! the site.

use std::path::Path;

/// A map's name and pictures (WebP).
pub struct Info {
    pub name: String,
    pub preview: Option<Vec<u8>>,
    pub minimap: Option<Vec<u8>>,
}

/// The map at `map`.
pub fn info(map: &Path) -> Result<Info, String> {
    let bytes = std::fs::read(map).map_err(|e| format!("{}: {e}", map.display()))?;
    let mpq = storm_rs::MpqArchive::open(map).map_err(|e| format!("{}: {e}", map.display()))?;
    let picture = |stem: &str| -> Result<Option<Vec<u8>>, String> {
        // Tried as the game tries a texture: .dds, .tga, .blp.
        for ext in ["dds", "tga", "blp"] {
            let name = format!("{stem}.{ext}");
            if !mpq.has_file(&name) {
                continue;
            }
            let data = mpq.read_file(&name).map_err(|e| format!("{name}: {e}"))?;
            let img = crate::icons::source_image(&name, &data).map_err(|e| format!("{name}: {e}"))?;
            return webp(&img).map(Some).map_err(|e| format!("{name}: {e}"));
        }
        Ok(None)
    };
    Ok(Info { name: header_name(&bytes), preview: picture("war3mapPreview")?, minimap: picture("war3mapMap")? })
}

/// The header's name (`HM3W`, 4 bytes unused, the name): '' when it has
/// none.
pub fn header_name(bytes: &[u8]) -> String {
    if bytes.len() < 9 || &bytes[..4] != b"HM3W" {
        return String::new();
    }
    let raw = &bytes[8..];
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    plain(&String::from_utf8_lossy(&raw[..end]))
}

/// A game's text without its colour codes (`|cAARRGGBB`, `|r`) and line
/// breaks (`|n`).
pub fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '|' {
            match it.peek().map(char::to_ascii_lowercase) {
                Some('c') => {
                    let hex: String = it.clone().skip(1).take(8).collect();
                    if hex.len() == 8 && hex.chars().all(|h| h.is_ascii_hexdigit()) {
                        it.nth(8);
                        continue;
                    }
                }
                Some('r') => {
                    it.next();
                    continue;
                }
                Some('n') => {
                    it.next();
                    out.push(' ');
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out.trim().to_string()
}

/// A picture as lossless WebP.
fn webp(img: &image::RgbaImage) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
#[path = "publish.test.rs"]
mod tests;
