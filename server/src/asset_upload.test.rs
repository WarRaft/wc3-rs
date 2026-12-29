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
    let p = plan(std::slice::from_ref(&file), &out, None).unwrap();
    assert_eq!(names(&p), ["skin.blp", "Box.mdl"]);
    assert_eq!(p["missing"], json!(["Textures\\Fire.blp", "gone.blp"]));
    // The game given, or the project's: the game's as well, each once, the model last.
    for project in [false, true] {
        if project {
            std::fs::write(dir.join("mine/wc3.bni"), format!("[project]\ngame=\"{}\"\n", game.display())).unwrap();
        }
        let p = plan(std::slice::from_ref(&file), &out, (!project).then_some(&game)).unwrap();
        assert_eq!(names(&p), ["skin.blp", "Fire.blp", "Box.mdl"]);
        assert_eq!(p["items"][2]["named"], json!({"skin.blp": 0, "Textures\\Fire.blp": 1}));
        assert_eq!((&p["missing"], &p["left"]), (&json!(["gone.blp"]), &json!([])));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_folder_and_portraits() {
    let dir = std::env::temp_dir().join(format!("wc3-asset-pack-{}", std::process::id()));
    let out = dir.join("out");
    for d in [&out, &dir.join("pack/icons")] {
        std::fs::create_dir_all(d).unwrap();
    }
    for (name, names) in [("A.mdl", "skin.blp"), ("a_Portrait.mdl", "skin.blp"), ("B.mdl", "gone.blp")] {
        std::fs::write(dir.join("pack").join(name), mdl(&[names])).unwrap();
    }
    for t in ["pack/skin.blp", "pack/icons/BTNA.blp", "pack/readme.txt"] {
        std::fs::write(dir.join(t), b"x").unwrap();
    }
    let names = |v: &Value, only: bool| v["items"].as_array().unwrap().iter().filter(|i| !only || i["asked"] == true).map(|i| i["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // A model alone: its portrait with it, what they name not asked for.
    let p = plan(&[dir.join("pack/A.mdl")], &out, None).unwrap();
    assert_eq!(names(&p, false), ["skin.blp", "A.mdl", "a_Portrait.mdl"]);
    assert_eq!(names(&p, true), ["A.mdl", "a_Portrait.mdl"]);
    // The folder: everything of it once.
    let p = plan(&[dir.join("pack")], &out, None).unwrap();
    let mut all = names(&p, true);
    all.sort();
    assert_eq!(all, ["A.mdl", "B.mdl", "BTNA.blp", "a_Portrait.mdl", "skin.blp"]);
    assert_eq!((names(&p, false).len(), &p["missing"]), (5, &json!(["gone.blp"])));
    // What file names don't say: apart from the assets; one at most.
    std::fs::write(dir.join("pack/icons/Settings.bni"), "[A]\nmodel=A.mdl\n").unwrap();
    let p = plan(&[dir.join("pack")], &out, None).unwrap();
    assert_eq!((names(&p, false).len(), &p["settings"]), (5, &json!(dir.join("pack/icons/Settings.bni"))));
    std::fs::write(dir.join("pack/settings.bni"), "").unwrap();
    assert!(plan(&[dir.join("pack")], &out, None).unwrap_err().contains("one settings.bni"));
    assert!(plan(&[dir.join("pack/readme.txt")], &out, None).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
