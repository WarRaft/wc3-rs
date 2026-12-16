use super::*;

fn mdl(paths: &[&str]) -> String {
    let bitmaps: String = paths.iter().map(|p| format!("\tBitmap {{\n\t\tImage \"{p}\",\n\t}}\n")).collect();
    format!("Version {{\n\tFormatVersion 800,\n}}\nModel \"Box\" {{\n\tBlendTime 150,\n}}\nTextures {} {{\n{bitmaps}}}\n", paths.len())
}

#[test]
fn everything_a_model_names_the_games_too() {
    let dir = std::env::temp_dir().join(format!("wc3-asset-plan-{}", std::process::id()));
    let (game, out) = (dir.join("game"), dir.join("out"));
    for d in [&out, &game.join("Textures"), &dir.join("mine")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(game.join("Textures/Fire.blp"), b"fire").unwrap();
    std::fs::write(dir.join("mine/skin.blp"), b"skin").unwrap();
    let file = dir.join("mine/Box.mdl");
    std::fs::write(&file, mdl(&["skin.blp", "Textures\\Fire.blp", "skin.blp", "gone.blp"])).unwrap();
    let names = |v: &Value| v["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // In no project, no game: what's beside it.
    let p = plan(&file, &out, None).unwrap();
    assert_eq!(names(&p), ["skin.blp", "Box.mdl"]);
    assert_eq!(p["missing"], json!(["Textures\\Fire.blp", "gone.blp"]));
    // The game given, or the project's: the game's as well, each once, the model last.
    for project in [false, true] {
        if project {
            std::fs::write(dir.join("mine/wc3.bni"), format!("[project]\ngame=\"{}\"\n", game.display())).unwrap();
        }
        let p = plan(&file, &out, (!project).then_some(&game)).unwrap();
        assert_eq!(names(&p), ["skin.blp", "Fire.blp", "Box.mdl"]);
        assert_eq!(p["items"][2]["named"], json!({"skin.blp": 0, "Textures\\Fire.blp": 1}));
        assert_eq!((&p["missing"], &p["left"]), (&json!(["gone.blp"]), &json!([])));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
