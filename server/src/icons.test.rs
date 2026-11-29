use super::*;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wc3-server-icons-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png(img: &RgbaImage) -> Vec<u8> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out).write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8).unwrap();
    out
}

fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(w, h, Rgba(c))
}

fn variant<'a>(set: &'a Set, name: &str) -> &'a Variant {
    set.variants.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no {name} in {}", set.name))
}

#[test]
fn the_built_in_sets_read_whole() {
    let sets = builtin();
    let names: Vec<&str> = sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["classic", "reforged"]);
    for s in &sets {
        assert_eq!(s.issues, [], "{}", s.name);
    }
    let classic = &sets[0];
    assert_eq!(classic.variants.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["BTN", "DISBTN", "PASBTN", "DISPASBTN", "ATC", "DISATC"]);
    assert_eq!(variant_path(classic, variant(classic, "DISPASBTN"), "Fire", &BTreeMap::new()), "ReplaceableTextures\\CommandButtonsDisabled\\DISPASBTNFire.blp");
    assert_eq!(sets[1].variants.len(), 4);
}

#[test]
fn classic_buttons_framed_and_the_disabled_ones_as_the_games() {
    let classic = &builtin()[0];
    // Wider than tall: its middle square taken.
    let mut source = solid(100, 80, [200, 40, 40, 255]);
    for y in 0..80 {
        for x in 0..10 {
            source.put_pixel(x, y, Rgba([0, 255, 0, 255]));
        }
    }
    let none = BTreeMap::new();
    let btn = render(classic, variant(classic, "BTN"), &source, "X", &none).unwrap();
    assert_eq!(btn.dimensions(), (64, 64));
    assert_eq!(at(&btn, 0, 0), Rgba([0, 0, 0, 255]), "the frame's corner");
    let middle = at(&btn, 32, 32);
    assert!(middle[0] > 180 && middle[1] < 60, "the picture inside, the green cut off: {middle:?}");
    let dis = render(classic, variant(classic, "DISBTN"), &source, "X", &none).unwrap();
    let d = at(&dis, 32, 32);
    let lum = |p: Rgba<u8>| luma([p[0] as f32, p[1] as f32, p[2] as f32]);
    let sat = |p: Rgba<u8>| (p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2])) as f32;
    // The game's: about half as bright, a quarter of the colour.
    let ratio = lum(d) / lum(middle);
    assert!((0.4..0.65).contains(&ratio), "brightness {ratio}");
    let colour = sat(d) / sat(middle);
    assert!((0.15..0.35).contains(&colour), "colour {colour}");
    // Every variant makes, and writes as its path says.
    for v in &classic.variants {
        let img = render(classic, v, &source, "X", &none).unwrap();
        let blp = encode(&img, &variant_path(classic, v, "X", &none), 90).unwrap();
        assert!(blp.starts_with(b"BLP1"), "{}", v.name);
    }
}

#[test]
fn a_projects_set_extends_one_with_parameters_steps_and_frames_of_its_own() {
    let icons = dir("sets");
    let set = icons.join("sets").join("rare");
    std::fs::create_dir_all(set.join("frames")).unwrap();
    // Its own BTN.png in classic's place: a white frame, clear inside.
    let mut frame = solid(64, 64, [255, 255, 255, 255]);
    for y in 4..60 {
        for x in 4..60 {
            frame.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
    }
    std::fs::write(set.join("BTN.png"), png(&frame)).unwrap();
    std::fs::write(set.join("frames").join("gold.png"), png(&solid(8, 8, [255, 200, 0, 255]))).unwrap();
    std::fs::write(
        set.join("set.bni"),
        "[set]\nname=rare\ntitle=Rare\nextends=classic\n\n[params]\ngrade=gold,gold,silver\nglow=\n\n\
         [GLOW]\npath=ReplaceableTextures\\CommandButtons\\GLOW%grade%%name%.tga\nfit=16\nkey=#000000,10\noverlay=frames/%grade%.png,0,0\n\n\
         [ATC]\noff=1\n",
    )
    .unwrap();
    let sets = sets(&icons);
    let rare = sets.iter().find(|s| s.name == "rare").unwrap();
    assert_eq!(rare.issues, []);
    assert_eq!(rare.params.iter().map(|p| (p.name.as_str(), p.default.as_str(), p.values.len())).collect::<Vec<_>>(), [("grade", "gold", 3), ("glow", "", 0)]);
    assert!(!rare.variants.iter().any(|v| v.name == "ATC"), "left out");
    assert!(rare.variants.iter().any(|v| v.name == "DISATC"), "the rest kept");
    assert_eq!(rare.variants.last().map(|v| v.name.as_str()), Some("GLOW"), "a new one after the rest");
    // classic's BTN with rare's frame: white at the edge.
    let source = solid(32, 32, [0, 0, 255, 255]);
    let none = BTreeMap::new();
    let btn = render(rare, variant(rare, "BTN"), &source, "Fire", &none).unwrap();
    assert_eq!(at(&btn, 1, 1), Rgba([255, 255, 255, 255]));
    assert_eq!(at(&btn, 32, 32)[2], 255);
    // DISBTN still classic's own frame.
    let dis = render(rare, variant(rare, "DISBTN"), &source, "Fire", &none).unwrap();
    assert_eq!(at(&dis, 0, 0), Rgba([0, 0, 0, 255]));
    // The parameter in the path and a step's file; black keyed out.
    let icon = parse_icon("[icon]\nset=rare\ngrade=silver\n");
    assert_eq!(icon.set.as_deref(), Some("rare"));
    let glow = variant(rare, "GLOW");
    assert_eq!(variant_path(rare, glow, "Fire", &icon.params), "ReplaceableTextures\\CommandButtons\\GLOWsilverFire.tga");
    let err = render(rare, glow, &source, "Fire", &icon.params).unwrap_err();
    assert!(err.contains("no frames/silver.png"), "{err}");
    let mut black = solid(16, 16, [0, 0, 0, 255]);
    black.put_pixel(15, 15, Rgba([90, 90, 90, 255]));
    let g = render(rare, glow, &black, "Fire", &none).unwrap();
    assert_eq!(at(&g, 0, 0), Rgba([255, 200, 0, 255]), "the gold drawn at 0,0");
    assert_eq!(at(&g, 12, 12)[3], 0, "black keyed out");
    assert_eq!(at(&g, 15, 15)[3], 255);
    let _ = std::fs::remove_dir_all(&icons);
}

#[test]
fn every_step_runs_or_says_why_not() {
    let set = parse_set(
        "[A]\npath=a.png\nfit=8,4\ncrop=1,1,4,2\nresize=8\ndesaturate\nbrightness=2\ncontrast=1.5\nopacity=0.5\ntint=#ff0000\n\n[B]\npath=b.png\nwobble=1\nfit=x\n\n[C]\nfit=1\n",
        Origin::Builtin("none".into()),
        &|_| None,
    );
    assert_eq!(set.issues.iter().map(|(_, m)| m.as_str()).collect::<Vec<_>>(), ["unknown step 'wobble' (fit, resize, crop, key, mask, overlay, underlay, desaturate, brightness, contrast, opacity, tint)", "[C] has no path="]);
    let source = solid(20, 10, [100, 100, 100, 255]);
    let a = render(&set, variant(&set, "A"), &source, "n", &BTreeMap::new()).unwrap();
    assert_eq!(a.dimensions(), (8, 8));
    assert_eq!(at(&a, 4, 4)[3], 128);
    let p = at(&a, 4, 4);
    assert!(p[0] > p[1] && p[1] == p[2], "tinted red: {p:?}");
    let e = render(&set, variant(&set, "B"), &source, "n", &BTreeMap::new()).unwrap_err();
    assert_eq!(e, "[B] fit= (line 15): the width isn't a number: x");
    for (step, why) in [("crop=0,0,99,1", "isn't inside"), ("mask=", "needs a file"), ("overlay=x.png", "no x.png in the set"), ("key=red", "isn't a colour"), ("fit=0", "1 to 4096"), ("mask=x.png,wrong", "no x.png")] {
        let set = parse_set(&format!("[V]\npath=v.png\n{step}\n"), Origin::Builtin("none".into()), &|_| None);
        let e = render(&set, &set.variants[0], &source, "n", &BTreeMap::new()).unwrap_err();
        assert!(e.contains(why), "{step}: {e}");
    }
    assert!(encode(&source, "a.webp", 90).is_err());
}

#[test]
fn a_preview_shows_every_set_and_variant_with_the_icons_settings() {
    let project = dir("preview");
    std::fs::write(project.join("wc3.bni"), "[icons]\nset=reforged\n").unwrap();
    let rare = project.join("icons").join("sets").join("rare");
    std::fs::create_dir_all(&rare).unwrap();
    std::fs::write(rare.join("set.bni"), "[set]\nname=rare\nextends=classic\n[params]\ngrade=gold,gold,silver\n").unwrap();
    let picture = project.join("icons").join("Fireball.png");
    let bytes = png(&solid(40, 40, [255, 120, 0, 255]));
    let p = preview(&picture, &bytes, "");
    assert_eq!((p["name"].as_str(), p["set"].as_str(), p["inSource"].as_bool()), (Some("Fireball"), Some("reforged"), Some(true)));
    let names: Vec<&str> = p["sets"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["classic", "reforged", "rare"]);
    let classic = &p["sets"][0];
    assert_eq!(classic["variants"].as_array().unwrap().len(), 6);
    assert_eq!(classic["variants"][0]["path"], "ReplaceableTextures\\CommandButtons\\BTNFireball.blp");
    assert!(classic["variants"][0]["png"].as_str().unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(p["sets"][1]["variants"][0]["width"], 256);
    // The icon's .bni, as edited: its set and parameters.
    let p = preview(&picture, &bytes, "[icon]\nset=rare\ngrade=silver\n");
    assert_eq!(p["set"], "rare");
    assert_eq!(p["sets"][2]["params"][0]["value"], "silver");
    assert!(p["sets"][2]["own"].as_bool().unwrap());
    // Outside the icons' folder; not a picture.
    assert_eq!(preview(&project.join("Other.png"), &bytes, "")["inSource"], false);
    assert!(preview(&picture, b"no", "")["error"].is_string());
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_catalog_finds_the_icons_named_makes_them_once_and_is_a_layer() {
    let project = dir("catalog");
    std::fs::write(project.join("wc3.bni"), "[map]\nroot=map\n").unwrap();
    std::fs::create_dir_all(project.join("icons/heroes")).unwrap();
    std::fs::create_dir_all(project.join("map")).unwrap();
    std::fs::write(project.join("icons/heroes/Arthas.png"), png(&solid(70, 70, [200, 200, 0, 255]))).unwrap();
    std::fs::write(project.join("icons/Arthas.bni"), "").unwrap();
    std::fs::write(project.join("icons/Cleave.png"), png(&solid(10, 10, [0, 200, 0, 255]))).unwrap();
    std::fs::write(project.join("icons/Cleave.bni"), "[icon]\nset=reforged\n").unwrap();
    let (p, _) = crate::project::load(&project, &std::fs::read_to_string(project.join("wc3.bni")).unwrap());
    let c = Catalog::new(&project, &p.icons);
    assert_eq!(c.paths().len(), 6 + 4);
    assert!(c.has("replaceabletextures/commandbuttons/btnarthas.BLP"));
    assert!(c.has("_hd.w3mod\\ReplaceableTextures\\CommandButtons\\BTNCleave.blp"));
    // Named in object data (NUL ended), a .txt, JASS; the disabled ones with them.
    let named = c.named([
        b"\0ReplaceableTextures\\PassiveButtons\\PASBTNArthas.blp\0".as_slice(),
        b"Art=ReplaceableTextures/CommandButtons/BTNArthas.tga,x".as_slice(),
        b"\"ReplaceableTextures\\\\CommandButtons\\\\BTNArthasX.blp\"".as_slice(),
    ]);
    assert_eq!(named, ["ReplaceableTextures\\CommandButtonsDisabled\\DISBTNArthas.blp", "ReplaceableTextures\\CommandButtonsDisabled\\DISPASBTNArthas.blp", "ReplaceableTextures\\CommandButtons\\BTNArthas.blp", "ReplaceableTextures\\PassiveButtons\\PASBTNArthas.blp"]);
    let (kept, first) = c.make("ReplaceableTextures\\CommandButtons\\BTNArthas.blp").unwrap();
    assert!(kept.starts_with(project.join(".wc3/icons")) && first.starts_with(b"BLP1"));
    std::fs::write(&kept, b"kept").unwrap();
    assert_eq!(c.make("ReplaceableTextures\\CommandButtons\\BTNArthas.blp").unwrap().1, b"kept", "made once");
    // Its source changed: made again.
    std::fs::write(project.join("icons/heroes/Arthas.png"), png(&solid(70, 70, [0, 0, 0, 255]))).unwrap();
    assert!(c.make("ReplaceableTextures\\CommandButtons\\BTNArthas.blp").unwrap().1.starts_with(b"BLP1"));
    // The project's lookup has them over the game, under the roots.
    let (game, _) = crate::game::Lookup::of(&p).open();
    let (bytes, _) = game.read("ReplaceableTextures\\CommandButtons\\BTNArthas.blp").unwrap();
    assert!(bytes.starts_with(b"BLP1"));
    assert!(game.read("ReplaceableTextures\\CommandButtons\\BTNNobody.blp").is_none());
    let _ = std::fs::remove_dir_all(&project);
}
