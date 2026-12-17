//! Icons made from their sources: a picture (`icons/Fireball.png`) and a
//! `.bni` of the same name beside it (`icons/Fireball.bni`, optional)
//! saying which set makes it and the set's parameters; the set makes
//! each of its variants (`BTN`, `DISBTN`, …) by its steps.
//!
//! # Sets
//!
//! A set is a folder with a `set.bni` and the pictures its steps use. The
//! built-in ones (`classic`, `reforged`) are in the binary; a project's
//! own are folders with a `set.bni` anywhere in its icons' folder
//! (`[icons] source=`). A set file:
//!
//! ```ini
//! [set]
//! name=rare               // what icons and [icons] set= call it
//! title=Rare
//! extends=classic         // another set's variants and parameters, then these
//!
//! [params]
//! grade=common,rare,epic  // a parameter: its default, then the other values
//! glow=                   // any value; empty by default
//!
//! [BTN]                   // a variant: its name
//! path=ReplaceableTextures\CommandButtons\BTN%name%.blp
//! fit=64                  // the steps, in order
//! mask=masks/%grade%.png
//! overlay=frames/%grade%/BTN.png
//! ```
//!
//! Every section but `[set]` and `[params]` is a variant: `path=` where it
//! goes in the map (`%name%` the source's name, `%param%` a parameter's
//! value; its extension the format: `.blp`, `.tga`, `.png`), `quality=`
//! (BLP's, else the project's), `off=1` (a variant of the set extended
//! left out), and the steps. A variant of the same name as one of the set
//! it extends takes its place. A step's file is the set's own, else the
//! one of the set it extends (so a set extending another with frames of
//! its own, of the same names, changes them alone); `%param%` in it too.
//!
//! The steps, on the picture as it is so far (the source's, RGBA):
//!
//! - `fit=W[,H]`: the middle of it of that shape, scaled to W×H (H = W).
//! - `resize=W[,H]`: scaled to W×H, its shape changed.
//! - `crop=X,Y,W,H`: that part of it.
//! - `key=#RRGGBB[,tolerance]`: that colour clear (a black backdrop:
//!   `key=#000000,24`); tolerance 0 to 255, 16 when left out.
//! - `mask=file[,alpha|luma]`: its alpha times the file's (its alpha
//!   when it has any, else its brightness; or as said).
//! - `overlay=file[,X,Y]`, `underlay=file[,X,Y]`: the file drawn over it,
//!   or under it; scaled to its size when it's the same shape and no
//!   place is given.
//! - `desaturate=amount`: that much of its colour gone (1: grey).
//! - `brightness=factor`, `contrast=factor`, `opacity=factor`.
//! - `tint=#RRGGBB[,amount]`: that colour over it (amount 0.5 when left
//!   out), its brightness kept.
//!
//! # An icon's `.bni`
//!
//! ```ini
//! [icon]
//! set=classic     // the set; [icons] set= when left out
//! grade=rare      // the set's parameters
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use image::{imageops, RgbaImage};
#[cfg(test)]
use image::Rgba;

/// The built-in sets' files, by set and name.
const BUILTIN: &[(&str, &str, &[u8])] = &[
    ("classic", "set.bni", include_bytes!("../icons/classic/set.bni")),
    ("classic", "BTN.png", include_bytes!("../icons/classic/BTN.png")),
    // One with a store icon's disabled button (wc3-build `assets`).
    ("classic", "DISBTN.png", wc3_build::assets::DISBTN),
    ("classic", "PAS.png", include_bytes!("../icons/classic/PAS.png")),
    ("classic", "DISPAS.png", include_bytes!("../icons/classic/DISPAS.png")),
    ("classic", "ATC.png", include_bytes!("../icons/classic/ATC.png")),
    ("classic", "DISATC.png", include_bytes!("../icons/classic/DISATC.png")),
    ("reforged", "set.bni", include_bytes!("../icons/reforged/set.bni")),
];

/// Where a set's files are.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    /// In the binary, by the set's folder name.
    Builtin(String),
    /// A folder on disk.
    Folder(PathBuf),
}

impl Origin {
    /// Its files (a folder's, not in its folders), for what a made icon
    /// depends on.
    fn files(&self) -> Vec<(String, Vec<u8>)> {
        match self {
            Origin::Builtin(set) => BUILTIN.iter().filter(|(s, _, _)| s == set).map(|(_, n, b)| (n.to_string(), b.to_vec())).collect(),
            Origin::Folder(dir) => {
                let mut out: Vec<(String, Vec<u8>)> = Vec::new();
                let mut stack = vec![dir.clone()];
                while let Some(d) = stack.pop() {
                    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                        let p = e.path();
                        if p.is_dir() {
                            stack.push(p);
                        } else if let Ok(b) = std::fs::read(&p) {
                            out.push((p.to_string_lossy().into_owned(), b));
                        }
                    }
                }
                out.sort();
                out
            }
        }
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        match self {
            Origin::Builtin(set) => BUILTIN.iter().find(|(s, n, _)| s == set && n.eq_ignore_ascii_case(name)).map(|(_, _, b)| b.to_vec()),
            Origin::Folder(dir) => std::fs::read(crate::project::resolve(dir, name)).ok(),
        }
    }
}

/// A parameter a set declares: its default and the values offered (none:
/// any value).
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub default: String,
    pub values: Vec<String>,
}

/// One of a set's variants.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub name: String,
    /// Where it goes, `%name%` and parameters not yet put in.
    pub path: String,
    pub quality: Option<u8>,
    pub steps: Vec<Step>,
    /// Where its steps' files are: the set's that wrote it, then the sets
    /// that one extends.
    pub origins: Vec<Origin>,
}

/// A step, its values as written (`%param%` put in when it runs).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub op: String,
    pub args: Vec<String>,
    /// Its line in the set file, for what's wrong with it.
    pub line: usize,
}

/// The steps there are.
pub const STEPS: &[&str] = &["fit", "resize", "crop", "key", "mask", "overlay", "underlay", "desaturate", "brightness", "contrast", "opacity", "tint"];

/// A set, the one it extends put in.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    pub name: String,
    pub title: String,
    pub origin: Origin,
    /// Where its files are looked for: its own, then the sets it extends.
    pub chain: Vec<Origin>,
    pub params: Vec<Param>,
    pub variants: Vec<Variant>,
    /// What's wrong in its file (and the files it extends), each with its line.
    pub issues: Vec<(usize, String)>,
}

/// Reads a set file `src` of the set at `origin`; `parent` gives the set
/// it extends by name.
pub fn parse_set(src: &str, origin: Origin, parent: &dyn Fn(&str) -> Option<Set>) -> Set {
    let doc = bni_rs::parse_text(src);
    let fallback = match &origin {
        Origin::Builtin(n) => n.clone(),
        Origin::Folder(d) => d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    let mut set = Set { name: fallback, title: String::new(), origin: origin.clone(), chain: vec![origin.clone()], params: Vec::new(), variants: Vec::new(), issues: Vec::new() };
    let one = |item: &bni_rs::ast::Item| item.value_text().trim().to_string();
    if let Some(head) = doc.section("set") {
        for item in &head.items {
            match item.key.as_ref().map(|k| k.text.trim()) {
                Some("name") => set.name = one(item),
                Some("title") => set.title = one(item),
                Some("extends") => {
                    let name = one(item);
                    match parent(&name) {
                        Some(p) if p.name != set.name || p.origin != origin => {
                            set.chain.extend(p.chain);
                            set.params = p.params;
                            // Its files first: a set may change the one it
                            // extends by its files alone.
                            set.variants = p.variants.into_iter().map(|v| Variant { origins: set.chain.clone(), ..v }).collect();
                            set.issues.extend(p.issues);
                        }
                        _ => set.issues.push((item.line, format!("no set '{name}' to extend"))),
                    }
                }
                Some(k) => set.issues.push((item.line, format!("unknown key '{k}' in [set] (name, title, extends)"))),
                None => {}
            }
        }
    }
    if set.title.is_empty() {
        set.title = set.name.clone();
    }
    if let Some(params) = doc.section("params") {
        for item in &params.items {
            let Some(name) = item.key.as_ref().map(|k| k.text.trim().to_string()) else { continue };
            let mut values: Vec<String> = item.fields.iter().map(|f| f.text().trim().to_string()).collect();
            let default = if values.is_empty() { String::new() } else { values[0].clone() };
            if values.len() < 2 {
                values.clear();
            }
            set.params.retain(|p| p.name != name);
            set.params.push(Param { name, default, values });
        }
    }
    for section in doc.sections.iter().filter(|s| s.name.text != "set" && s.name.text != "params") {
        let name = section.name.text.clone();
        let mut variant = Variant { name: name.clone(), path: String::new(), quality: None, steps: Vec::new(), origins: set.chain.clone() };
        let mut off = false;
        for item in &section.items {
            let Some(key) = item.key.as_ref().map(|k| k.text.trim().to_ascii_lowercase()) else { continue };
            let args: Vec<String> = item.fields.iter().map(|f| f.text().trim().to_string()).collect();
            match key.as_str() {
                "path" => variant.path = one(item),
                "quality" => match one(item).parse::<u8>() {
                    Ok(q @ 1..=100) => variant.quality = Some(q),
                    _ => set.issues.push((item.line, "'quality' is a number from 1 to 100".into())),
                },
                "off" => off = one(item) == "1",
                op if STEPS.contains(&op) => variant.steps.push(Step { op: op.to_string(), args, line: item.line }),
                other => set.issues.push((item.line, format!("unknown step '{other}' ({})", STEPS.join(", ")))),
            }
        }
        let place = set.variants.iter().position(|v| v.name == name);
        if off || variant.path.is_empty() {
            if let Some(i) = place {
                set.variants.remove(i);
            }
            if !off {
                set.issues.push((section.line, format!("[{name}] has no path=")));
            }
            continue;
        }
        // One of the set extended in its place; a new one after the rest.
        match place {
            Some(i) => set.variants[i] = variant,
            None => set.variants.push(variant),
        }
    }
    set
}

/// The built-in sets.
pub fn builtin() -> Vec<Set> {
    let mut out: Vec<Set> = Vec::new();
    for (folder, _, src) in BUILTIN.iter().filter(|(_, n, _)| *n == "set.bni") {
        let known = out.clone();
        out.push(parse_set(&String::from_utf8_lossy(src), Origin::Builtin(folder.to_string()), &|n| known.iter().find(|s| s.name == n).cloned()));
    }
    out
}

/// Every set a project's icons can use: the built-in ones, then its own
/// (folders with a `set.bni` under `source`), a set extending another by
/// its name (a project's may extend a built-in one, or another of the
/// project's). A project's set of a built-in one's name takes its place.
pub fn sets(source: &Path) -> Vec<Set> {
    let mut out = builtin();
    let mut files = Vec::new();
    set_files(source, &mut files);
    files.sort();
    // Each read once; one extending another not yet read waits for it.
    let mut left: Vec<(PathBuf, String)> = files.into_iter().filter_map(|f| std::fs::read_to_string(&f).ok().map(|s| (f, s))).collect();
    while !left.is_empty() {
        let before = left.len();
        left.retain(|(file, src)| {
            let wants = bni_rs::parse_text(src).section("set").and_then(|s| s.get("extends").next().map(|i| i.value_text().trim().to_string()));
            let own = bni_rs::parse_text(src).section("set").and_then(|s| s.get("name").next().map(|i| i.value_text().trim().to_string()));
            if wants.as_ref().is_some_and(|w| !out.iter().any(|s| &s.name == w) && own.as_ref() != Some(w)) {
                return true;
            }
            let known = out.clone();
            let set = parse_set(src, Origin::Folder(file.parent().unwrap_or(Path::new("")).to_path_buf()), &|n| known.iter().find(|s| s.name == n).cloned());
            out.retain(|s| s.name != set.name);
            out.push(set);
            false
        });
        if left.len() == before {
            // What's left extends what isn't there: read as it is, saying so.
            for (file, src) in left.drain(..) {
                let set = parse_set(&src, Origin::Folder(file.parent().unwrap_or(Path::new("")).to_path_buf()), &|_| None);
                out.retain(|s| s.name != set.name);
                out.push(set);
            }
        }
    }
    out
}

fn set_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            set_files(&p, out);
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("set.bni")) {
            out.push(p);
        }
    }
}

/// An icon's own settings (its `.bni`): the set, and the parameters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IconSettings {
    pub set: Option<String>,
    pub params: BTreeMap<String, String>,
}

/// Reads an icon's `.bni` text.
pub fn parse_icon(src: &str) -> IconSettings {
    let doc = bni_rs::parse_text(src);
    let mut out = IconSettings::default();
    for item in doc.section("icon").map(|s| s.items.as_slice()).unwrap_or_default() {
        let Some(key) = item.key.as_ref().map(|k| k.text.trim().to_string()) else { continue };
        let value = item.value_text().trim().to_string();
        if key == "set" {
            out.set = Some(value).filter(|v| !v.is_empty());
        } else {
            out.params.insert(key, value);
        }
    }
    out
}

/// The `.bni` of an icon whose source is `picture`.
pub fn settings_file(picture: &Path) -> PathBuf {
    picture.with_extension("bni")
}

/// `text` with `%name%` and the parameters put in.
fn fill(text: &str, name: &str, set: &Set, params: &BTreeMap<String, String>) -> String {
    let mut out = text.replace("%name%", name);
    for p in &set.params {
        out = out.replace(&format!("%{}%", p.name), params.get(&p.name).filter(|v| !v.is_empty()).unwrap_or(&p.default));
    }
    out
}

/// Where `variant` of `set` goes for the icon `name`.
pub fn variant_path(set: &Set, variant: &Variant, name: &str, params: &BTreeMap<String, String>) -> String {
    fill(&variant.path, name, set, params)
}

/// `variant` of `set` made from `source`: the steps run.
pub fn render(set: &Set, variant: &Variant, source: &RgbaImage, name: &str, params: &BTreeMap<String, String>) -> Result<RgbaImage, String> {
    let mut img = source.clone();
    for step in &variant.steps {
        let args: Vec<String> = step.args.iter().map(|a| fill(a, name, set, params)).collect();
        img = run(&img, &step.op, &args, &variant.origins).map_err(|e| format!("[{}] {}= (line {}): {e}", variant.name, step.op, step.line))?;
    }
    Ok(img)
}

fn num<T: std::str::FromStr>(args: &[String], i: usize, what: &str) -> Result<T, String> {
    args.get(i).filter(|a| !a.is_empty()).ok_or_else(|| format!("needs {what}"))?.parse().map_err(|_| format!("{what} isn't a number: {}", args[i]))
}

fn opt<T: std::str::FromStr>(args: &[String], i: usize, what: &str, default: T) -> Result<T, String> {
    if args.get(i).is_none_or(|a| a.is_empty()) { Ok(default) } else { num(args, i, what) }
}

fn color(text: &str) -> Result<[u8; 3], String> {
    let hex = text.trim_start_matches('#');
    let v = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6).ok_or_else(|| format!("{text} isn't a colour: #RRGGBB"))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// A picture of the set's (its own, then the ones it extends).
fn picture(name: &str, origins: &[Origin]) -> Result<RgbaImage, String> {
    let bytes = origins.iter().find_map(|o| o.read(name)).ok_or_else(|| format!("no {name} in the set"))?;
    let t = crate::texture::decode_file(name, &bytes);
    let mip = t.mips.first().filter(|m| t.error.is_empty() && !m.rgba.is_empty()).ok_or_else(|| format!("{name}: {}", t.error))?;
    RgbaImage::from_raw(mip.width, mip.height, mip.rgba.clone()).ok_or_else(|| format!("{name}: its pixels don't fit its size"))
}

/// `over` drawn on `under`, scaled to it when no place is given.
fn draw(under: &mut RgbaImage, over: &RgbaImage, at: Option<(i64, i64)>) {
    let (x, y) = at.unwrap_or((0, 0));
    if at.is_none() && over.dimensions() != under.dimensions() {
        let scaled = imageops::resize(over, under.width(), under.height(), imageops::FilterType::Lanczos3);
        imageops::overlay(under, &scaled, 0, 0);
    } else {
        imageops::overlay(under, over, x, y);
    }
}

fn place(args: &[String]) -> Result<Option<(i64, i64)>, String> {
    if args.len() < 3 {
        return Ok(None);
    }
    Ok(Some((num(args, 1, "X")?, num(args, 2, "Y")?)))
}

fn map_rgb(img: &RgbaImage, f: impl Fn([f32; 3]) -> [f32; 3]) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let c = f([p[0] as f32, p[1] as f32, p[2] as f32]);
        for i in 0..3 {
            p[i] = c[i].round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn run(img: &RgbaImage, op: &str, args: &[String], origins: &[Origin]) -> Result<RgbaImage, String> {
    let (w, h) = img.dimensions();
    Ok(match op {
        "fit" | "resize" => {
            let tw: u32 = num(args, 0, "the width")?;
            let th: u32 = opt(args, 1, "the height", tw)?;
            if tw == 0 || th == 0 || tw > 4096 || th > 4096 {
                return Err("a size is 1 to 4096".into());
            }
            if op == "resize" {
                imageops::resize(img, tw, th, imageops::FilterType::Lanczos3)
            } else {
                // The middle of it of the target's shape.
                let (cw, ch) = if (w as u64) * (th as u64) > (h as u64) * (tw as u64) { ((h as u64 * tw as u64 / th as u64) as u32, h) } else { (w, (w as u64 * th as u64 / tw as u64) as u32) };
                let cut = imageops::crop_imm(img, (w - cw.max(1)) / 2, (h - ch.max(1)) / 2, cw.max(1), ch.max(1)).to_image();
                imageops::resize(&cut, tw, th, imageops::FilterType::Lanczos3)
            }
        }
        "crop" => {
            let (x, y, cw, ch): (u32, u32, u32, u32) = (num(args, 0, "X")?, num(args, 1, "Y")?, num(args, 2, "the width")?, num(args, 3, "the height")?);
            if cw == 0 || ch == 0 || x + cw > w || y + ch > h {
                return Err(format!("{x},{y} {cw}x{ch} isn't inside {w}x{h}"));
            }
            imageops::crop_imm(img, x, y, cw, ch).to_image()
        }
        "key" => {
            let c = color(args.first().map(String::as_str).unwrap_or("#000000"))?;
            let tolerance: f32 = opt(args, 1, "the tolerance", 16.0)?;
            let mut out = img.clone();
            for p in out.pixels_mut() {
                let d = (0..3).map(|i| (p[i] as f32 - c[i] as f32).abs()).fold(0.0, f32::max);
                if d <= tolerance {
                    p[3] = 0;
                }
            }
            out
        }
        "mask" => {
            let file = args.first().filter(|a| !a.is_empty()).ok_or("needs a file")?;
            let mut mask = picture(file, origins)?;
            if mask.dimensions() != (w, h) {
                mask = imageops::resize(&mask, w, h, imageops::FilterType::Lanczos3);
            }
            let by_alpha = match args.get(1).map(String::as_str) {
                Some("alpha") => true,
                Some("luma") => false,
                None | Some("") => mask.pixels().any(|p| p[3] != 255),
                Some(other) => return Err(format!("'{other}': alpha or luma")),
            };
            let mut out = img.clone();
            for (p, m) in out.pixels_mut().zip(mask.pixels()) {
                let k = if by_alpha { m[3] as f32 } else { luma([m[0] as f32, m[1] as f32, m[2] as f32]) };
                p[3] = (p[3] as f32 * k / 255.0).round() as u8;
            }
            out
        }
        "overlay" | "underlay" => {
            let file = args.first().filter(|a| !a.is_empty()).ok_or("needs a file")?;
            let other = picture(file, origins)?;
            let at = place(args)?;
            if op == "overlay" {
                let mut out = img.clone();
                draw(&mut out, &other, at);
                out
            } else {
                let mut out = RgbaImage::new(w, h);
                draw(&mut out, &other, at);
                imageops::overlay(&mut out, img, 0, 0);
                out
            }
        }
        "desaturate" => {
            let a: f32 = opt(args, 0, "the amount", 1.0)?;
            map_rgb(img, |c| {
                let l = luma(c);
                c.map(|v| v + (l - v) * a)
            })
        }
        "brightness" => {
            let k: f32 = num(args, 0, "the factor")?;
            map_rgb(img, |c| c.map(|v| v * k))
        }
        "contrast" => {
            let k: f32 = num(args, 0, "the factor")?;
            map_rgb(img, |c| c.map(|v| (v - 128.0) * k + 128.0))
        }
        "opacity" => {
            let k: f32 = num(args, 0, "the factor")?;
            let mut out = img.clone();
            for p in out.pixels_mut() {
                p[3] = (p[3] as f32 * k).round().clamp(0.0, 255.0) as u8;
            }
            out
        }
        "tint" => {
            let c = color(args.first().map(String::as_str).unwrap_or(""))?;
            let a: f32 = opt(args, 1, "the amount", 0.5)?;
            let tl = luma(c.map(|v| v as f32)).max(1.0);
            map_rgb(img, |p| {
                let l = luma(p);
                [0, 1, 2].map(|i| p[i] + (c[i] as f32 * l / tl - p[i]) * a)
            })
        }
        other => return Err(format!("no step '{other}'")),
    })
}

/// An icon's picture as RGBA (anything the viewer reads).
pub fn source_image(name: &str, bytes: &[u8]) -> Result<RgbaImage, String> {
    let t = crate::texture::decode_file(name, bytes);
    let mip = t.mips.iter().find(|m| !m.rgba.is_empty()).filter(|_| t.error.is_empty()).ok_or_else(|| if t.error.is_empty() { "no mip of it decodes".to_string() } else { t.error.clone() })?;
    RgbaImage::from_raw(mip.width, mip.height, mip.rgba.clone()).ok_or_else(|| "its pixels don't fit its size".into())
}

/// A made variant in the format its path's extension says.
pub fn encode(img: &RgbaImage, path: &str, quality: u8) -> Result<Vec<u8>, String> {
    let ext = Path::new(&path.replace('\\', "/")).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let target = crate::texture::Target::of(&ext, quality, 0).ok_or_else(|| format!("{path}: can't write a .{ext} (.blp, .tga, .png, .jpg)"))?;
    let png = {
        use image::ImageEncoder;
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out).write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
        out
    };
    crate::texture::convert("made.png", &png, target)
}

/// The project settings an icon at `picture` is made with: its project's
/// `[icons]`, the defaults (the built-in sets alone) without a project.
pub fn settings_for(picture: &Path) -> crate::project::Icons {
    crate::project::find_manifest(picture)
        .and_then(|m| Some((m.parent()?.to_path_buf(), std::fs::read_to_string(&m).ok()?)))
        .map(|(root, src)| crate::project::load(&root, &src).0.icons)
        .unwrap_or_else(|| crate::project::Icons { source: PathBuf::new(), ..crate::project::Icons::default() })
}

/// What the viewer's As Icon shows for the picture `path` (its bytes
/// `bytes`, its `.bni`'s text `settings`, maybe not saved): every set its
/// project's icons can use, each variant made from it, as JSON:
/// `{name, set, source, inSource, sets: [{name, title, own, issues,
/// params: [{name, default, values, value}], variants: [{name, path,
/// png, error}]}]}`, `png` a data URL.
pub fn preview(path: &Path, bytes: &[u8], settings: &str) -> serde_json::Value {
    use serde_json::json;
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let project = settings_for(path);
    let icon = parse_icon(settings);
    let current = icon.set.clone().unwrap_or_else(|| project.set.clone());
    let source = match source_image(&path.to_string_lossy(), bytes) {
        Ok(s) => s,
        Err(e) => return json!({"error": e}),
    };
    let sets: Vec<serde_json::Value> = sets(&project.source)
        .iter()
        .map(|set| {
            let params: BTreeMap<String, String> = icon.params.clone();
            let variants: Vec<serde_json::Value> = set
                .variants
                .iter()
                .map(|v| {
                    let at = variant_path(set, v, &name, &params);
                    match render(set, v, &source, &name, &params) {
                        Ok(img) => json!({"name": v.name, "path": at, "width": img.width(), "height": img.height(), "png": data_url(&img)}),
                        Err(e) => json!({"name": v.name, "path": at, "error": e}),
                    }
                })
                .collect();
            json!({
                "name": set.name,
                "title": set.title,
                "own": matches!(set.origin, Origin::Folder(_)),
                "issues": set.issues.iter().map(|(l, m)| format!("line {l}: {m}")).collect::<Vec<_>>(),
                "params": set.params.iter().map(|p| json!({"name": p.name, "default": p.default, "values": p.values, "value": params.get(&p.name).cloned().unwrap_or_default()})).collect::<Vec<_>>(),
                "variants": variants,
            })
        })
        .collect();
    let in_source = !project.source.as_os_str().is_empty() && path.starts_with(&project.source);
    json!({"name": name, "set": current, "source": project.source, "inSource": in_source, "sets": sets})
}

/// `img` as a `data:image/png;base64,` URL.
fn data_url(img: &RgbaImage) -> String {
    use image::ImageEncoder;
    let mut png = Vec::new();
    let _ = image::codecs::png::PngEncoder::new(&mut png).write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8);
    format!("data:image/png;base64,{}", crate::texture::base64(&png))
}

/// One icon variant the project's icons make: its source, its set, which
/// variant, the icon's parameters.
#[derive(Debug, Clone)]
struct Entry {
    path: String,
    name: String,
    source: PathBuf,
    settings: String,
    set: std::sync::Arc<Set>,
    variant: usize,
    params: BTreeMap<String, String>,
}

/// Every variant a project's icons make, by its path in the map (as the
/// game looks files up: any case, `\`), and where they're kept made.
#[derive(Debug, Default)]
pub struct Catalog {
    entries: std::collections::HashMap<String, Entry>,
    /// `<project>/.wc3/icons`.
    cache: PathBuf,
    quality: u8,
}

/// A path as the catalog keys it.
fn key(path: &str) -> String {
    path.replace('/', "\\").to_ascii_lowercase()
}

/// Is `path` a picture an icon is made of?
fn is_source(path: &Path) -> bool {
    path.extension().is_some_and(|e| matches!(e.to_string_lossy().to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "tga" | "blp" | "dds" | "bmp" | "gif" | "webp" | "tif" | "tiff" | "psd"))
}

impl Catalog {
    /// The icons of a project in `root` with these `[icons]` settings: the
    /// pictures in its icons folder (not in a set's folder), each with its
    /// `.bni`, by every variant of its set. A picture whose set isn't
    /// there makes nothing.
    pub fn new(root: &Path, icons: &crate::project::Icons) -> Catalog {
        let mut out = Catalog { entries: Default::default(), cache: root.join(".wc3").join("icons"), quality: icons.quality };
        if !icons.source.is_dir() {
            return out;
        }
        let sets: Vec<std::sync::Arc<Set>> = sets(&icons.source).into_iter().map(std::sync::Arc::new).collect();
        let mut pictures = Vec::new();
        sources(&icons.source, &mut pictures);
        pictures.sort();
        for picture in pictures {
            let settings = std::fs::read_to_string(settings_file(&picture)).unwrap_or_default();
            let icon = parse_icon(&settings);
            let wanted = icon.set.clone().unwrap_or_else(|| icons.set.clone());
            let Some(set) = sets.iter().find(|s| s.name == wanted) else { continue };
            let name = picture.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            for (i, v) in set.variants.iter().enumerate() {
                let path = variant_path(set, v, &name, &icon.params);
                // The first of a name: the folder's order.
                out.entries.entry(key(&path)).or_insert(Entry { path, name: name.clone(), source: picture.clone(), settings: settings.clone(), set: set.clone(), variant: i, params: icon.params.clone() });
            }
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The paths it makes, as their sets write them.
    pub fn paths(&self) -> Vec<String> {
        let mut out: Vec<String> = self.entries.values().map(|e| e.path.clone()).collect();
        out.sort();
        out
    }

    /// Does it make `path`?
    pub fn has(&self, path: &str) -> bool {
        self.entries.contains_key(&key(path))
    }

    /// `path` made (kept in the cache by what it's made of: made again
    /// only when its source, its `.bni`, its set or the quality change),
    /// and where it's kept.
    pub fn make(&self, path: &str) -> Result<(PathBuf, Vec<u8>), String> {
        let e = self.entries.get(&key(path)).ok_or_else(|| format!("no icon makes {path}"))?;
        let source = std::fs::read(&e.source).map_err(|err| format!("{}: {err}", e.source.display()))?;
        let variant = &e.set.variants[e.variant];
        let quality = variant.quality.unwrap_or(self.quality);
        let ext = Path::new(&e.path.replace('\\', "/")).extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (&source, &e.settings, format!("{variant:?}"), &e.params, quality, &e.path).hash(&mut h);
            for origin in &variant.origins {
                for (name, bytes) in origin.files() {
                    (name, bytes).hash(&mut h);
                }
            }
            h.finish()
        };
        let kept = self.cache.join(format!("{}-{hash:016x}.{ext}", e.path.rsplit(['\\', '/']).next().unwrap_or("icon").trim_end_matches(&format!(".{ext}"))));
        if let Ok(bytes) = std::fs::read(&kept) {
            return Ok((kept, bytes));
        }
        let img = render(&e.set, variant, &source_image(&e.source.to_string_lossy(), &source)?, &e.name, &e.params)?;
        let bytes = encode(&img, &e.path, quality)?;
        if let Some(wc3) = self.cache.parent() {
            let _ = std::fs::create_dir_all(&self.cache);
            // Never in the repository: it's made again from the sources.
            let ignore = wc3.join(".gitignore");
            if !ignore.exists() {
                let _ = std::fs::write(&ignore, "*\n");
            }
        }
        std::fs::write(&kept, &bytes).map_err(|err| format!("{}: {err}", kept.display()))?;
        Ok((kept, bytes))
    }

    /// The variants the files `texts` name (a map's files and its script:
    /// a path anywhere in them, in any case, `\` or `/`, `\\` in a
    /// string; its extension or another the game tries for a picture),
    /// and each one's disabled button the game asks for by itself
    /// (`CommandButtonsDisabled\DIS` and its name), sorted.
    pub fn named<'a>(&self, texts: impl IntoIterator<Item = &'a [u8]>) -> Vec<String> {
        let stems: std::collections::HashMap<String, &str> = self.entries.iter().map(|(k, e)| (k.rsplit_once('.').map_or(k.as_str(), |(s, _)| s).to_string(), e.path.as_str())).collect();
        let mut found = std::collections::BTreeSet::new();
        for text in texts {
            let lower = text.to_ascii_lowercase();
            for token in lower.split(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'\\' | b'/' | b'-'))) {
                if token.len() < 4 || !token.iter().any(|b| matches!(b, b'\\' | b'/')) {
                    continue;
                }
                let mut path = String::from_utf8_lossy(token).replace('/', "\\");
                while path.contains("\\\\") {
                    path = path.replace("\\\\", "\\");
                }
                let stem = match path.rsplit_once('.') {
                    Some((s, ext)) if !ext.contains('\\') => s.to_string(),
                    _ => path.clone(),
                };
                if let Some(p) = stems.get(&stem) {
                    found.insert(p.to_string());
                }
            }
        }
        for p in found.clone() {
            let file = p.rsplit('\\').next().unwrap_or(&p);
            let disabled = format!("ReplaceableTextures\\CommandButtonsDisabled\\DIS{file}");
            if let Some(e) = self.entries.get(&key(&disabled)) {
                found.insert(e.path.clone());
            }
        }
        found.into_iter().collect()
    }
}

/// The icons' pictures under `dir`: a set's folder (with a `set.bni`) is
/// the set's, not icons.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("set.bni").is_file() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.file_name().is_some_and(crate::project::is_hidden) {
            continue;
        }
        if p.is_dir() {
            sources(&p, out);
        } else if is_source(&p) {
            out.push(p);
        }
    }
}

/// The icons as a layer of the game's files (`game::Lookup::open`): a
/// variant read is made, and kept.
#[derive(Debug)]
pub struct Store(pub Catalog);

impl storm_rs::archive::Store for Store {
    fn find(&self, name: &str) -> Option<storm_rs::archive::Source> {
        if !self.0.has(name) {
            return None;
        }
        self.0.make(name).ok().map(|(kept, _)| storm_rs::archive::Source::File(kept))
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        if !self.0.has(name) {
            return None;
        }
        self.0.make(name).ok().map(|(_, b)| b)
    }

    fn names(&self) -> Vec<String> {
        self.0.paths()
    }
}

/// A pixel, for the tests.
#[cfg(test)]
fn at(img: &RgbaImage, x: u32, y: u32) -> Rgba<u8> {
    *img.get_pixel(x, y)
}

#[cfg(test)]
#[path = "icons.test.rs"]
mod tests;
