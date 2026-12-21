use super::*;

/// A BLP1 palette texture: 2×1, no alpha, red then blue, one mip.
fn palette_blp() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"BLP1");
    for v in [1u32, 0, 2, 1, 4, 0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    let mut table = [0u32; 32];
    table[0] = 156 + 1024;
    table[16] = 2;
    table.iter().for_each(|v| b.extend_from_slice(&v.to_le_bytes()));
    let mut palette = vec![0u8; 1024];
    palette[..4].copy_from_slice(&[0, 0, 255, 0]);
    palette[4..8].copy_from_slice(&[255, 0, 0, 0]);
    b.extend_from_slice(&palette);
    b.extend_from_slice(&[0, 1]);
    b
}

#[test]
fn a_blp_decodes_with_its_header_and_mips() {
    let t = decode(&palette_blp());
    assert_eq!(t.error, "");
    assert_eq!((t.version.as_str(), t.encoding.as_str(), t.alpha_bits, t.width, t.height), ("BLP1", "Palette", 0, 2, 1));
    assert_eq!(t.mips.len(), 1);
    assert_eq!(t.mips[0].rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
}

#[test]
fn a_missing_mip_says_so_and_the_rest_still_show() {
    let mut b = palette_blp();
    // Claim a second mip that runs past the end of the file.
    b[28 + 4..28 + 8].copy_from_slice(&1180u32.to_le_bytes());
    b[28 + 64 + 4..28 + 64 + 8].copy_from_slice(&100u32.to_le_bytes());
    let t = decode(&b);
    assert_eq!(t.mips.len(), 2);
    assert!(!t.mips[0].rgba.is_empty());
    assert!(t.mips[1].rgba.is_empty() && !t.mips[1].error.is_empty());
}

#[test]
fn garbage_is_an_error_not_a_panic() {
    let t = decode(b"not a texture");
    assert!(!t.error.is_empty());
    assert!(t.mips.is_empty());
    for len in 0..palette_blp().len() {
        decode(&palette_blp()[..len]);
    }
}

#[test]
fn a_pathing_map_draws_with_its_cells_flags() {
    let map = wpm_rs::Pathing { version: 0, width: 2, height: 2, cells: vec![0x40, 0x48, 0xCA, 0x46] };
    let t = decode(&map.to_bytes().unwrap());
    assert_eq!(t.error, "");
    assert_eq!((t.version.as_str(), t.encoding.as_str(), t.width, t.height), ("MP3W 0", "Pathing", 2, 2));
    // North up: the file's second row first.
    assert_eq!(t.cells, [0xCA, 0x46, 0x40, 0x48]);
    assert_eq!(&t.mips[0].rgba[..8], &[255, 0, 255, 255, 255, 255, 0, 255]);
    assert_eq!(t.flags.len(), 8);
    assert_eq!(t.flags[1], (0x02, "no walking".to_string()));
    assert!(decode(b"MP3W\x01\0\0\0").error.contains("unknown wpm version"));
}

#[test]
fn a_tga_decodes_bottom_up_or_top_down() {
    // 2x1, 24-bit true-color, bottom-up (the default): blue, green, red
    // bytes per pixel.
    let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 24, 0];
    tga.extend([0, 0, 255, 0, 255, 0]);
    assert!(looks_like_tga(&tga));
    let t = decode(&tga);
    assert_eq!(t.error, "");
    assert_eq!((t.version.as_str(), t.encoding.as_str(), t.width, t.height, t.alpha_bits), ("TGA", "True-color 24-bit", 2, 1, 0));
    assert_eq!(t.mips[0].rgba, [255, 0, 0, 255, 0, 255, 0, 255]);
    assert!(!looks_like_tga(b"BLP1 not a tga at all"));
    assert!(decode(&tga[..20]).error.starts_with("Can't read this TGA"));
}

#[test]
fn a_palette_tga_saying_alpha_bits_reads_its_palette_opaque() {
    // Maps' previews: 2x1 color-mapped, a 24-bit palette of 2 entries
    // (red, blue), 8-bit indices, the descriptor saying 8 alpha bits.
    let mut tga = vec![0, 1, 1, 0, 0, 2, 0, 24, 0, 0, 0, 0, 2, 0, 1, 0, 8, 8];
    tga.extend([0, 0, 255, 255, 0, 0]);
    tga.extend([1, 0]);
    let t = decode(&tga);
    assert_eq!(t.error, "");
    assert_eq!((t.encoding.as_str(), t.alpha_bits), ("Color-mapped 8-bit", 8));
    assert_eq!(t.mips[0].rgba, [0, 0, 255, 255, 255, 0, 0, 255]);
    // A color past the palette is black.
    let mut past = tga.clone();
    past[24] = 7;
    assert_eq!(decode(&past).mips[0].rgba, [0, 0, 0, 255, 255, 0, 0, 255]);
}

#[test]
fn a_tga_run_goes_on_past_the_end_of_a_row() {
    // 2x2, 32-bit RLE, top-down: one run of 3 reds, then a raw blue.
    let mut tga = vec![0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, 32, 0x28];
    tga.extend([0x82, 0, 0, 255, 128]);
    tga.extend([0x00, 255, 0, 0, 255]);
    let t = decode(&tga);
    assert_eq!(t.error, "");
    assert_eq!(t.mips[0].rgba, [255, 0, 0, 128, 255, 0, 0, 128, 255, 0, 0, 128, 0, 0, 255, 255]);
    assert!(decode(&tga[..tga.len() - 2]).error.contains("cut short"));
}

/// Every `.tga` under the folder `WC3_TGA` names decodes.
#[test]
#[ignore]
fn real_tgas() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("tga")) {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new(&std::env::var("WC3_TGA").unwrap()), &mut files);
    let bad: Vec<String> = files
        .iter()
        .filter_map(|f| {
            let bytes = std::fs::read(f).unwrap();
            let t = decode(&bytes);
            (!t.error.is_empty() || t.version != "TGA").then(|| format!("{}: {}", f.display(), t.error))
        })
        .collect();
    println!("{} files", files.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_shadow_map_takes_its_terrains_size() {
    let tmp = crate::project::tests::TempDir::new("shadows");
    let t = w3e_rs::Terrain {
        version: 11, tileset: b'L', custom_tilesets: 0, ground: vec![], cliffs: vec![],
        width: 2, height: 2, offset_x: 0.0, offset_y: 0.0,
        points: vec![w3e_rs::Point::default(); 4],
    };
    std::fs::write(tmp.0.join("war3map.w3e"), t.to_bytes().unwrap()).unwrap();
    let mut cells = vec![0u8; 16];
    cells[12] = 255; // the top row's first cell
    let name = tmp.0.join("war3map.shd").to_string_lossy().into_owned();
    let s = decode_file(&name, &cells);
    assert_eq!(s.error, "");
    assert_eq!((s.width, s.height, s.encoding.as_str()), (4, 4, "Shadows"));
    // North up: the shadowed cell is the picture's first.
    assert_eq!(s.cells[0], 1);
    assert_eq!(&s.mips[0].rgba[..4], &[40, 40, 40, 255]);
    assert!(decode_file(&name, &[0; 15]).error.contains("15 bytes for a 4x4 grid"));
    assert!(decode_file("/nowhere/war3map.shd", &cells).error.contains("can't be read"));
}

#[test]
fn base64_and_icons() {
    assert_eq!((base64(b""), base64(b"f"), base64(b"fo"), base64(b"foo"), base64(b"foob")), (
        "".to_string(), "Zg==".to_string(), "Zm8=".to_string(), "Zm9v".to_string(), "Zm9vYg==".to_string()
    ));
    assert_eq!(png_data_url(b"not a picture"), None);
}

#[test]
fn any_picture_decodes_and_converts_to_the_games_formats_and_back() {
    // A PNG of 2x2: red, half-clear green; blue, white.
    let rgba = [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 255, 255];
    let png = convert("x.tga", &convert("x.png", &tga_of(&rgba), Target::Png).unwrap(), Target::Png).unwrap();
    let t = decode(&png);
    assert_eq!((t.error.as_str(), t.version.as_str(), t.width, t.height, t.alpha_bits), ("", "PNG", 2, 2, 8));
    assert_eq!(t.mips[0].rgba, rgba);
    // TGA written, read by our reader: the same pixels.
    let tga = convert("x.png", &png, Target::Tga).unwrap();
    assert_eq!(decode(&tga).mips[0].rgba, rgba);
    // BLP: JPEG, so close; every mip, the size as it is or no bigger than asked.
    let blp = convert("x.png", &png, Target::of("BLP", 100, 0).unwrap()).unwrap();
    let b = decode(&blp);
    assert_eq!((b.version.as_str(), b.width, b.height, b.alpha_bits), ("BLP1", 2, 2, 8));
    assert_eq!(b.mips.iter().filter(|m| !m.rgba.is_empty()).count(), 2);
    assert!(b.mips[0].rgba.iter().zip(rgba).all(|(a, b)| a.abs_diff(b) < 24));
    let one = decode(&convert("x.png", &png, Target::Blp { quality: 90, side: 1 }).unwrap());
    assert_eq!((one.width, one.height), (1, 1));
    // JPEG has no alpha.
    let jpg = decode(&convert("x.blp", &blp, Target::Jpeg { quality: 90 }).unwrap());
    assert_eq!((jpg.version.as_str(), jpg.alpha_bits), ("JPEG", 0));
    assert!(Target::of("webp", 1, 0).is_none());
    assert!(convert("x", b"nothing", Target::Png).is_err());
}

/// A 2x2 TGA, top row first, of `rgba`.
fn tga_of(rgba: &[u8]) -> Vec<u8> {
    let mut t = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, 32, 0x28];
    t.extend(rgba.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
    t
}

/// A BLP's size: powers of two, no bigger than asked, never bigger than it
/// was but for that; every mip in it (the game draws one without some black).
#[test]
fn a_blp_is_no_bigger_than_what_its_for() {
    assert_eq!(blp_size(2048, 1024, GAME_SIDE), (512, 256));
    assert_eq!(blp_size(512, 256, GAME_SIDE), (512, 256));
    assert_eq!(blp_size(300, 200, 0), (512, 256));
    assert_eq!(blp_size(64, 64, 256), (64, 64));
    assert_eq!(blp_size(1024, 2, 64), (64, 1));
    let picture = image::RgbaImage::from_pixel(1024, 256, image::Rgba([10, 200, 30, 255]));
    let png = {
        let mut out = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let b = decode(&convert("x.png", &png, Target::Blp { quality: 85, side: 128 }).unwrap());
    assert_eq!((b.width, b.height, b.alpha_bits), (128, 32, 0));
    assert_eq!(b.mips.len(), 8);
    assert!(b.mips.iter().all(|m| m.error.is_empty() && !m.rgba.is_empty()));
}
