//! How the game's disabled icons differ from their buttons: luminance
//! ratio and saturation, inside the frame and on it.
use storm_rs::MpqArchive;
fn main() {
    let a = MpqArchive::open(std::env::args().nth(1).unwrap()).unwrap();
    for (on, off) in [("BTN", "DISBTN"), ("PAS", "DISPAS"), ("ATC", "DISATC")] {
    for n in ["Footman", "HolyBolt", "Avatar", "Bash", "Evasion", "CriticalStrike", "AttackGround", "Cleave", "SlowPoison", "Thorns"] {
        let (Ok(b), Ok(d)) = (a.read_file(&format!("ReplaceableTextures\\CommandButtons\\{on}{n}.blp")), a.read_file(&format!("ReplaceableTextures\\CommandButtonsDisabled\\{off}{n}.blp"))) else { continue };
        let (b, d) = (wc3_server::texture::decode(&b), wc3_server::texture::decode(&d));
        let (b, d) = (&b.mips[0].rgba, &d.mips[0].rgba);
        let lum = |p: &[u8]| 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
        let sat = |p: &[u8]| (*p[..3].iter().max().unwrap() as f64 - *p[..3].iter().min().unwrap() as f64);
        let mut s = [0.0f64; 7];
        for y in 0..64 { for x in 0..64 {
            let i = (y * 64 + x) * 4;
            let inner = (8..56).contains(&x) && (8..56).contains(&y);
            let k = if inner { 0 } else { 3 };
            s[k] += lum(&d[i..]) ; s[k + 1] += lum(&b[i..]); s[k + 2] += sat(&d[i..]); if inner { s[6] += sat(&b[i..]); }
        }}
        println!("{off}{n}: btn sat {:.1} inner lum ratio {:.2} dis sat {:.1} | edge ratio {:.2} sat {:.1}", s[6] / 2304.0, s[0] / s[1], s[2] / 2304.0, s[3] / s[4], s[5] / 1792.0);
    }}
}
