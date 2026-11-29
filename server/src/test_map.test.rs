use super::*;

#[test]
fn the_games_command_line_or_the_projects_command_filled_in() {
    let dir = std::env::temp_dir().join(format!("wc3-test-map-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::create_dir_all(dir.join("extracted")).unwrap();
    std::fs::write(game.join("war3.EXE"), b"").unwrap();
    let src = format!("[project]\ngame={}\ngame={}\n", dir.join("extracted").display(), game.display());
    let (project, issues) = crate::project::load(&dir, &src);
    assert!(issues.iter().all(|i| i.level != parser_rs::Level::Error), "{issues:?}");
    // The last folder with War3.exe, in any case.
    assert_eq!(game_folder(&project), Some(game.clone()));
    let exe = game.join("war3.EXE").to_string_lossy().into_owned();
    // Windows: the game's own command line, the whole screen.
    let l = launch(&project, &game, true).unwrap();
    assert_eq!((l.program.as_str(), l.args.clone(), l.cwd.clone()), (exe.as_str(), vec!["-loadfile".to_string(), TEST_MAP.to_string()], game.clone()));
    // Elsewhere: Wine found by itself (here `WC3_WINE`, a stand-in), else said.
    let none = dir.join("home-without-wine");
    if find_wine(&none, true).is_none() {
        assert!(launch_with(&project, &game, false, true, &none).unwrap_err().contains("install Wine"));
    }
    let wine = dir.join("wine");
    std::fs::write(&wine, b"").unwrap();
    unsafe { std::env::set_var("WC3_WINE", &wine) };
    let l = launch_with(&project, &game, false, true, &none).unwrap();
    unsafe { std::env::remove_var("WC3_WINE") };
    assert_eq!((l.program.as_str(), l.args.clone(), l.cwd.clone()), (wine.to_string_lossy().as_ref(), vec![exe.clone(), "-loadfile".into(), TEST_MAP.into(), "-window".into()], game.clone()));
    assert_eq!(l.env, [("WINEDEBUG".to_string(), "-all".to_string()), ("WINEMSYNC".into(), "1".into())]);
    let src = format!("{src}[test]\nwindow=1\nbuild=release\ncommand=\"wine\",\"{{exe}}\",\"-loadfile\",\"{{map}}\"\n");
    let (project, issues) = crate::project::load(&dir, &src);
    assert!(issues.iter().all(|i| i.level != parser_rs::Level::Error), "{issues:?}");
    assert_eq!(project.test.build.as_deref(), Some("release"));
    let l = launch(&project, &game, false).unwrap();
    assert_eq!((l.program.as_str(), l.args), ("wine", vec![exe, "-loadfile".into(), TEST_MAP.into(), "-window".into()]));
    // A game folder of its own (a wrapper's): that one.
    let wrapped = dir.join("wrapper/drive_c/Warcraft III");
    std::fs::create_dir_all(&wrapped).unwrap();
    std::fs::write(wrapped.join("War3.exe"), b"").unwrap();
    let (project, _) = crate::project::load(&dir, &format!("{src}[test]\ngame=wrapper/drive_c/Warcraft III\n"));
    assert_eq!(game_folder(&project), Some(wrapped));
    // A wrong setting said.
    let (_, issues) = crate::project::load(&dir, "[test]\nwindow=yes\nspeed=2\n");
    assert_eq!(issues.len(), 2, "{issues:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn reforged_run_by_itself() {
    let dir = std::env::temp_dir().join(format!("wc3-test-map-reforged-{}", std::process::id()));
    let game = dir.join("Warcraft III");
    let mac = game.join("_retail_/x86_64/Warcraft III.app/Contents/MacOS");
    std::fs::create_dir_all(&mac).unwrap();
    std::fs::write(mac.join("Warcraft III"), b"").unwrap();
    std::fs::write(game.join("_retail_/x86_64/Warcraft III.exe"), b"").unwrap();
    let home = dir.join("home");
    let (project, _) = crate::project::load(&dir, &format!("[project]\ngame={}\n[test]\nwindow=1\n", game.display()));
    let map = home.join("Library/Application Support/Blizzard/Warcraft III/Maps/Test/WorldEditTestMap.w3x");
    let l = launch_with(&project, &game, false, true, &home).unwrap();
    assert_eq!((l.program, l.args), (mac.join("Warcraft III").to_string_lossy().into_owned(), vec!["-launch".to_string(), "-loadfile".into(), map.to_string_lossy().into_owned(), "-windowmode".into(), "windowed".into()]));
    assert_eq!(map_path(&game, &home, true), map);
    // On Windows: its .exe, the map in Documents.
    let l = launch_with(&project, &game, true, false, &home).unwrap();
    assert!(l.program.ends_with("Warcraft III.exe") && l.args[2].contains("Documents"), "{l:?}");
    // The game's folder is it.
    assert_eq!(game_folder(&project).is_some(), cfg!(any(target_os = "macos", windows)));
    std::fs::remove_dir_all(&dir).ok();
}
