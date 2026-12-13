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
