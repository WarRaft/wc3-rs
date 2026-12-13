use super::*;

const FDF: &str = "Frame \"FRAME\" \"Panel\" {\n    Width 0.2,\n    Height 0.1,\n    Frame \"TEXT\" \"Title\" {\n        SetPoint TOP, \"Panel\", TOP, 0.0, -0.01,\n        Text \"|cffff0000A|r\",\n    }\n}\n";

#[test]
fn a_file_alone_is_laid_out_in_the_middle() {
    let v = view(&Game::default(), Path::new("/nowhere/Panel.fdf"), FDF, "", "Human");
    assert_eq!(v["shown"], "Panel");
    assert_eq!(v["problems"], json!([]));
    let rect: Vec<f64> = v["nodes"][0]["rect"].as_array().unwrap().iter().map(|r| (r.as_f64().unwrap() * 1000.0).round()).collect();
    assert_eq!(rect, [300.0, 250.0, 500.0, 350.0]);
    let title = &v["nodes"][1];
    assert_eq!((title["draw"]["kind"].as_str(), title["points"][0]["own"].as_bool()), (Some("text"), Some(true)));
    // One character of no font known: half an em.
    assert!((title["size"][0].as_f64().unwrap() - f64::from(0.5 * 0.011 * EM)).abs() < 1e-6, "{title}");
}

#[test]
fn moved_in_the_text() {
    let c = place(FDF, &json!({"at": [4, 5], "points": [{"point": "TOP", "to": "Panel", "toPoint": "TOP", "x": 0.02, "y": -0.03}], "size": [null, 0.02]})).unwrap();
    assert_eq!(c[0], json!({"span": [5, 9, 5, 48], "text": "SetPoint TOP, \"Panel\", TOP, 0.02, -0.03,"}));
    assert_eq!(c[1]["text"], "\n        Height 0.02,");
    assert!(place(FDF, &json!({"at": [2, 1]})).unwrap_err().contains("line 2"));
}

#[test]
fn colours_out_of_a_text() {
    assert_eq!(plain("a|cff00ff00b|r|nc||d"), "ab\nc||d");
}

#[test]
fn models_as_the_fdf_names_them() {
    let fdf = r#"Frame "FRAME" "Screen" {
    Width 0.4,
    Height 0.4,
    Frame "FRAME" "Window" {
        Width 0.2,
        Height 0.2,
        LayerStyle "SETSVIEWPORT|NOSHADING",
        SetPoint CENTER, "Screen", CENTER, 0.0, 0.0,
        Frame "SPRITE" "In" {
            SetPoint CENTER, "Window", CENTER, 0.0, 0.0,
            BackgroundArt "A\B.mdl",
            SpriteCamera 0,
            SpriteScale 2.0 1.0 1.0,
            Alpha 51,
        }
    }
    Frame "STATUSBAR" "Bar" {
        SetPoint CENTER, "Screen", CENTER, 0.0, 0.0,
        StatusBarSprite "Bar.mdl",
        Values 20.0 60.0,
    }
    Frame "MODEL" "Still" {
        SetPoint CENTER, "Screen", CENTER, 0.0, 0.0,
        BackgroundArt "A.mdl",
    }
    Frame "SPRITE" "Code" {
        SetPoint CENTER, "Screen", CENTER, 0.0, 0.0,
    }
}
"#;
    let v = view(&Game::default(), Path::new("/nowhere/Panel.fdf"), fdf, "", "Human");
    let of = |name: &str| v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap()["draw"].clone();
    let d = of("In");
    assert_eq!((d["file"].as_str(), d["camera"].as_u64(), d["scale"].as_f64(), d["key"].as_str()), (Some("A\\B.mdl"), Some(0), Some(2.0), Some("In#0")));
    assert!((d["alpha"].as_f64().unwrap() - 0.2).abs() < 1e-6);
    assert_eq!(d["view"].as_array().unwrap().iter().map(|r| (r.as_f64().unwrap() * 1000.0).round()).collect::<Vec<_>>(), [300.0, 200.0, 500.0, 400.0]);
    assert_eq!((of("Bar")["part"].as_f64(), of("Bar")["still"].as_bool()), (Some(0.75), Some(false)));
    assert_eq!((of("Still")["still"].as_bool(), of("Still")["view"].is_null()), (Some(true), true));
    assert!(of("Code")["file"].is_null() && of("Code")["sprite"].is_null());
}

#[test]
fn a_bars_part() {
    assert_eq!((bar_part(&[]), bar_part(&[0.0, 10.0]), bar_part(&[60.0, 80.0]), bar_part(&[5.0, 5.0])), (0.5, 0.0, 0.0, 0.0));
}

/// Rectangles of the models' frames against the game's: `FDF_MODELS`
/// wc3-run's `tests/maps/fdf-models/map/UI/Models.fdf`, `FDF_MODELS_TREE`
/// the tree its `fdf-models.sh` writes.
#[test]
#[ignore]
fn models_frames_as_the_games() {
    let (file, tree) = (std::env::var("FDF_MODELS").unwrap(), std::env::var("FDF_MODELS_TREE").unwrap());
    let mut viewer = crate::viewer::Viewer::default();
    let game = viewer.game(Path::new(&file)).0;
    let v = view(game, Path::new(&file), &std::fs::read_to_string(&file).unwrap(), "", "Human");
    let tree: Value = serde_json::from_slice(&std::fs::read(tree).unwrap()).unwrap();
    let (mut same, mut off) = (0, Vec::new());
    for n in v["nodes"].as_array().unwrap() {
        let Some(g) = tree.as_array().unwrap().iter().find(|g| g["name"] == n["name"]) else { continue };
        let rect = |r: &Value| -> Vec<f64> { r.as_array().map(|r| r.iter().map(|v| v.as_f64().unwrap()).collect()).unwrap_or_default() };
        let (a, b) = (rect(&n["rect"]), rect(&g["rect"]));
        if a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 2e-4) { same += 1 } else { off.push(format!("{} {a:.4?} {b:.4?}", n["name"])) }
    }
    println!("{same} the same, off:\n{}", off.join("\n"));
    assert!(same > 20);
}
