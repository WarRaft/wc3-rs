fn main() {
    let a: Vec<String> = std::env::args().collect();
    let b = std::fs::read(&a[1]).unwrap();
    let show = |name: &str, b: &[u8]| {
        let t = wc3_server::texture::decode(b);
        println!("{name}: {}x{} {} {} alpha {} mips {} err '{}'", t.width, t.height, t.version, t.encoding, t.alpha_bits, t.mips.len(), t.error);
        for (i, m) in t.mips.iter().enumerate() { if !m.error.is_empty() || m.rgba.is_empty() { println!("  mip {i} {}x{} empty={} err {}", m.width, m.height, m.rgba.is_empty(), m.error); } }
    };
    show("game", &b);
    for mips in [6u8, 0] {
        let out = wc3_server::texture::convert("x.blp", &b, wc3_server::texture::Target::Blp { quality: 85, mips }).unwrap();
        show(&format!("ours q85 mips={mips}"), &out);
        std::fs::write(format!("{}.{mips}.blp", a[1]), &out).unwrap();
    }
}
