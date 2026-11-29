//! Every `.tga` given (game .mpq files, maps, folders, a CASC storage)
//! decoded as the texture viewer does; the ones that fail are printed.
use std::path::Path;
use storm_rs::MpqArchive;
use wc3_server::texture::decode_file;

fn check(where_: &str, name: &str, bytes: &[u8], ok: &mut usize, bad: &mut Vec<String>) {
    let t = decode_file(name, bytes);
    let err = if !t.error.is_empty() { t.error } else { t.mips.iter().find(|m| !m.error.is_empty()).map(|m| m.error.clone()).unwrap_or_default() };
    if err.is_empty() {
        if let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Tga) {
            if img.into_rgba8().into_raw() != t.mips[0].rgba { bad.push(format!("{where_} :: {name}: differs from the image crate's")); return }
        }
        if let Ok(dir) = std::env::var("PNG") {
            let m = &t.mips[0];
            let file = Path::new(&dir).join(name.replace(['\\', '/'], "_")).with_extension("png");
            let _ = image::save_buffer(file, &m.rgba, m.width, m.height, image::ColorType::Rgba8);
        }
        *ok += 1
    } else { bad.push(format!("{where_} :: {name} ({} bytes, type {}, depth {}): {err}", bytes.len(), bytes.get(2).copied().unwrap_or(0), bytes.get(16).copied().unwrap_or(0))) }
}

fn main() {
    let dict = wc3_server::map::dictionary();
    let (mut ok, mut bad) = (0usize, Vec::new());
    for arg in std::env::args().skip(1) {
        let p = Path::new(&arg);
        if wc3_server::casc::is_storage(p) {
            let s = casc_rs::Storage::open(p).unwrap();
            let names: Vec<String> = s.names().filter(|n| n.to_ascii_lowercase().ends_with(".tga") && s.has(n)).map(String::from).collect();
            for n in names { match s.read(&n) { Ok(b) => check(&arg, &n, &b, &mut ok, &mut bad), Err(e) => bad.push(format!("{arg} :: {n}: read {e}")) } }
        } else if p.is_dir() {
            for e in walk(p) {
                let lower = e.to_string_lossy().to_ascii_lowercase();
                if lower.ends_with(".tga") { if let Ok(b) = std::fs::read(&e) { check("disk", &e.to_string_lossy(), &b, &mut ok, &mut bad) } }
                else if [".w3x", ".w3m", ".mpq"].iter().any(|x| lower.ends_with(x)) && e.is_file() { archive(&e, &dict, &mut ok, &mut bad) }
            }
        } else { archive(p, &dict, &mut ok, &mut bad) }
    }
    for b in &bad { println!("{b}") }
    println!("{ok} read, {} failed", bad.len());
}

fn archive(p: &Path, dict: &[String], ok: &mut usize, bad: &mut Vec<String>) {
    let Ok(a) = MpqArchive::open(p) else { return };
    for n in wc3_server::map::names_with(&a, dict) {
        if !n.to_ascii_lowercase().ends_with(".tga") { continue }
        match a.read_file(&n) { Ok(b) => check(&p.to_string_lossy(), &n, &b, ok, bad), Err(e) => bad.push(format!("{} :: {n}: read {e}", p.display())) }
    }
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && !p.to_string_lossy().to_ascii_lowercase().ends_with(".w3x") { out.extend(walk(&p)) } else { out.push(p) }
    }
    out
}
