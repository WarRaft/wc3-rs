use super::*;

fn model(names: &[&str]) -> Model {
    let anims: String = names.iter().enumerate().map(|(i, n)| format!("\tAnim \"{n}\" {{\n\t\tInterval {{ {}, {} }},\n\t}}\n", i * 1000, i * 1000 + 500)).collect();
    let mdl = format!(
        "Version {{\n\tFormatVersion 800,\n}}\nModel \"M\" {{\n\tBlendTime 150,\n}}\nSequences {} {{\n{anims}}}\nGlobalSequences 1 {{\n\tDuration 1000,\n}}\nCamera \"C\" {{\n\tPosition {{ 10, 20, 30 }},\n\tFieldOfView 0.7,\n\tFarClip 1000,\n\tNearClip 8,\n\tTarget {{\n\t\tPosition {{ 1, 2, 3 }},\n\t}}\n}}\n",
        names.len()
    );
    mdx_rs::mdl::parse(mdl.as_bytes()).unwrap()
}

#[test]
fn the_portraits_animations() {
    let m = model(&["Stand", "Portrait - 1", "Portrait Talk", "Portrait - 2", "Portrait Alternate"]);
    assert_eq!(portrait_sequences(&m, &[]), [1, 3]);
    assert_eq!(portrait_sequences(&m, &["alternate".into()]), [4]);
    // Tokens no animation has are nothing.
    assert_eq!(portrait_sequences(&m, &["upgrade".into(), "first".into()]), [1, 3]);
    assert_eq!(portrait_sequences(&model(&["Death", "Stand - 1", "Stand Ready"]), &[]), [1]);
    assert_eq!(portrait_sequences(&model(&["Death"]), &[]), [0]);
}

#[test]
fn a_clock_at_its_hour_and_a_portraits_camera() {
    let (game, _) = Game::open(&[]);
    let m = model(&["Stand", "Portrait"]);
    let (said, objects) = sprite(&game, "m.mdx", &m, &Sprite::Portrait { props: vec![], variant: 0 }, &[], [0.0, 0.0, 1.0], 64);
    assert_eq!((said["camera"]["near"].as_f64(), said["camera"]["at"][0][0][1].as_f64(), said["variants"][0]["name"].as_str()), (Some(8.0), Some(20.0), Some("Portrait")));
    assert_eq!(objects.models[0].instances[10..13], [0.0, 0.0, 1.0]);
    // Noon: one frame, still.
    let (said, _) = sprite(&game, "m.mdx", &m, &Sprite::Clock { hour: 12.0 }, &[], [1.0; 3], 64);
    assert!(said["seconds"].as_f64().unwrap() < 0.1 && said["camera"].is_null());
}

#[test]
fn an_fdfs_models() {
    let (game, _) = Game::open(&[]);
    let m = model(&["Stand", "Portrait"]);
    let said = |n: Named| sprite(&game, "m.mdx", &m, &Sprite::Model(n), &[], [1.0; 3], 64).0;
    // Its first animation, no camera unless the frame says which.
    let s = said(Named::default());
    assert_eq!((s["variants"][0]["name"].as_str(), s["camera"].is_null(), s["once"].as_bool(), s["plays"].as_bool()), (Some("Stand"), true, Some(false), Some(true)));
    assert!(said(Named { camera: Some(5), ..Default::default() })["camera"].is_null());
    assert!(said(Named { camera: Some(0), ..Default::default() })["camera"].is_object());
    // A bar's: one frame.
    assert_eq!(said(Named { part: Some(0.5), ..Default::default() })["plays"], false);
    // Still, every animation's keys in it.
    let mut all = m.clone();
    all.chunks.retain(|c| !matches!(c, mdx_rs::Chunk::GlobalSequences(_)));
    assert!(matches!(last_keys(&mut all), Rate::At(1500)));
    assert_eq!((all.sequences().len(), all.sequences()[0].start, all.sequences()[0].end), (1, 0, 1500));
}
