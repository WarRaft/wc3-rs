use super::*;

#[test]
fn the_model_a_script_gives() {
    let none = |_: &str| None;
    let preset = |n: &str| (n == "SkyModelSky04").then(|| "S.mdl".to_string());
    assert_eq!(find(br#"  call SetSkyModel( "war3mapImported\\Sky.mdx" )"#, &none).as_deref(), Some("war3mapImported\\Sky.mdx"));
    assert_eq!(find(b"// SetSkyModel(\"a.mdl\")\nSetSkyModel(\"b.mdl\")", &none).as_deref(), Some("b.mdl"));
    assert_eq!(find(b"call SetSkyModel(null)\ncall SetSkyModel(s)\n\"x.mdl\"", &none), None);
    // A trigger's: its preset, its kind and lengths before it.
    assert_eq!(find(b"\x00\x00SetSkyModel\x00\x01\x00\x00\x00SkyModelSky04\x00", &preset).as_deref(), Some("S.mdl"));
}

#[test]
#[ignore = "needs WC3_SKY, LordaeronSummerSky.mdx of the game"]
fn its_light_is_the_games_at_midnight() {
    let m = mdx_rs::parse_file(&std::fs::read(std::env::var("WC3_SKY").unwrap()).unwrap()).unwrap();
    // The game's draw of it (wc3-run's dump, some seconds after midnight): direction, diffuse, ambient.
    let game = [0.68, 0.41, -0.62, 0.32, 0.54, 0.81, 0.19, 0.32, 0.49];
    let ours = &crate::light::bake(&m)[..9];
    assert!(ours.iter().zip(game).all(|(a, b)| (a - b).abs() < 0.035), "{ours:?}");
}

#[test]
fn looked_for_in_the_code_then_in_the_map() {
    let dir = crate::testdir::TestDir::new("sky");
    dir.write("wc3.bni", b"[map]\nroot=map\n[code]\nsources=src\n");
    dir.write("map/war3map.j", b"call SetSkyModel(\"b.mdl\")");
    let named = || {
        let src = std::fs::read_to_string(dir.path().join("wc3.bni")).unwrap();
        let (project, _) = wc3_server::project::load(dir.path(), &src);
        let (game, _) = wc3_server::game::Lookup::of(&project).open();
        super::named(&project, &game)
    };
    assert_eq!(named().as_deref(), Some("b.mdl"));
    dir.write("src/deep/a.j", br#"    SetSkyModel("war3mapImported\\skyLight.mdx")"#);
    assert_eq!(named().as_deref(), Some("war3mapImported\\skyLight.mdx"));
}
