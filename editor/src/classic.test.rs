use super::*;

/// An uncompressed 32-bit TGA of `w` by `h`, one colour.
fn tga(w: u16, h: u16, bgra: [u8; 4]) -> Vec<u8> {
    let mut out = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend([32, 8]);
    for _ in 0..w as usize * h as usize {
        out.extend(bgra);
    }
    out
}

#[test]
fn a_reforged_models_textures_as_blp() {
    let dir = std::env::temp_dir().join(format!("wc3-classic-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Units")).unwrap();
    std::fs::write(dir.join("Units").join("Body_Diffuse.tga"), tga(8, 8, [0, 0, 255, 255])).unwrap();
    std::fs::write(dir.join("Units").join("Body_Normal.tga"), tga(8, 8, [255, 128, 128, 255])).unwrap();
    let (game, _) = Game::open(std::slice::from_ref(&dir));
    // A 1000 model: two textures, a layer of the first; the second nothing's.
    let mdl = "Version {\n\tFormatVersion 1000,\n}\nModel \"Body\" {\n\tBlendTime 150,\n}\nTextures 2 {\n\tBitmap {\n\t\tImage \"Units\\\\Body_Normal.dds\",\n\t}\n\tBitmap {\n\t\tImage \"Units\\\\Body_Diffuse.dds\",\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tShader \"\",\n\t\tLayer {\n\t\t\tFilterMode None,\n\t\t\tstatic TextureID 1,\n\t\t}\n\t}\n}\n";
    let m = mdx_rs::mdl::parse(mdl.as_bytes()).unwrap();
    let c = export(&m, &game, "war3mapImported\\").unwrap();
    assert_eq!(c.textures.len(), 1, "{:?}", c.notes);
    assert_eq!(c.textures[0].0, "war3mapImported\\Body_Diffuse.blp");
    assert_eq!(&c.textures[0].1[..4], b"BLP1");
    let back = mdx_rs::parse(&c.model).unwrap();
    assert_eq!((back.version(), back.textures().len(), back.textures()[0].path.text(), back.materials()[0].layers[0].texture_id), (800, 1, "war3mapImported\\Body_Diffuse.blp".to_string(), 0));
    assert!(c.notes.iter().any(|n| n.contains("1 texture(s) nothing uses")), "{:?}", c.notes);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Reforged's Footman as classic with its textures, into CLASSIC_OUT.
#[test]
#[ignore]
fn reforged_footman_as_classic() {
    let Some(out) = std::env::var_os("CLASSIC_OUT") else { return };
    let out = std::path::PathBuf::from(out);
    let lookup = wc3_server::game::Lookup { game: vec!["/Volumes/TrascendSSD/Warcraft III".into()], hd: true, ..Default::default() };
    let (hd, _) = lookup.open();
    let (_, bytes) = crate::placed::read_model(&hd, "Units\\Human\\Footman\\Footman.mdx").unwrap();
    let c = export(&mdx_rs::parse_file(&bytes).unwrap(), &hd, "").unwrap();
    std::fs::write(out.join("FootmanClassic.mdx"), &c.model).unwrap();
    for (p, b) in &c.textures {
        std::fs::write(out.join(p), b).unwrap();
    }
    eprintln!("{} textures: {:?}; {:?}", c.textures.len(), c.textures.iter().map(|t| (&t.0, t.1.len())).collect::<Vec<_>>(), c.notes);
}

#[test]
fn hd_team_colour_made_a_layer_under() {
    let dir = std::env::temp_dir().join(format!("wc3-classic-tc-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Units")).unwrap();
    std::fs::write(dir.join("Units").join("Body_Diffuse.tga"), tga(4, 4, [0, 0, 255, 255])).unwrap();
    // Its ORM: team colour (alpha 255) over the top half.
    let mut orm = tga(4, 4, [0, 255, 255, 0]);
    for p in 0..8 {
        orm[18 + (8 + p) * 4 + 3] = 255;
    }
    std::fs::write(dir.join("Units").join("Body_ORM.tga"), orm).unwrap();
    let (game, _) = Game::open(std::slice::from_ref(&dir));
    let mdl = "Version {\n\tFormatVersion 1100,\n}\nModel \"Body\" {\n\tBlendTime 150,\n}\nTextures 2 {\n\tBitmap {\n\t\tImage \"Units\\\\Body_Diffuse.dds\",\n\t}\n\tBitmap {\n\t\tImage \"Units\\\\Body_ORM.dds\",\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode None,\n\t\t\tShader \"Shader_HD_DefaultUnit\",\n\t\t\tstatic TextureID 0 <= 0,\n\t\t\tstatic TextureID 1 <= 2,\n\t\t}\n\t}\n}\n";
    let m = mdx_rs::mdl::parse(mdl.as_bytes()).unwrap();
    let c = export(&m, &game, "").unwrap();
    let back = mdx_rs::parse(&c.model).unwrap();
    let layers = &back.materials()[0].layers;
    // Team colour under, the diffuse with its alpha blended over it.
    assert_eq!(layers.len(), 2, "{:?}", c.notes);
    assert_eq!(back.textures()[layers[0].texture_id as usize].replaceable_id, 1);
    assert_eq!((layers[1].filter_mode, back.textures()[layers[1].texture_id as usize].path.text()), (2, "Body_Diffuse_TC.blp".to_string()));
    assert_eq!(c.textures.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["Body_Diffuse_TC.blp"], "{:?}", c.notes);
    // Its pixels: opaque at the bottom, see-through at the top (TGA rows bottom up).
    let (blp, mips) = blp::Blp::parse(&c.textures[0].1).unwrap();
    let img = blp.decode(&mips[0], &c.textures[0].1).unwrap();
    assert!(img.get_pixel(0, 0)[3] < 30 && img.get_pixel(0, 3)[3] > 220, "{:?} {:?}", img.get_pixel(0, 0), img.get_pixel(0, 3));
    std::fs::remove_dir_all(&dir).unwrap();
}

