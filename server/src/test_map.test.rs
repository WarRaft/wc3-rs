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
    // Windows, not 1.26a: the game's own command line, the whole screen.
    let l = launch_with(&project, &game, true, false, &dir, None).unwrap();
    assert_eq!((l.program.as_str(), l.args.clone(), l.cwd.clone()), (exe.as_str(), vec!["-loadfile".to_string(), TEST_MAP.to_string()], game.clone()));
    // Elsewhere: wc3-run, and only for 1.26a (no Game.dll here: said).
    assert!(launch_with(&project, &game, false, true, &dir, None).unwrap_err().contains("Test Map runs Warcraft III 1.26a"));
    let src = format!("{src}[build]\nname=release\n[test]\nwindow=1\nbuild=release\ncommand=\"runner\",\"{{exe}}\",\"-loadfile\",\"{{map}}\"\n");
    let (project, issues) = crate::project::load(&dir, &src);
    assert!(issues.iter().all(|i| i.level != parser_rs::Level::Error), "{issues:?}");
    assert_eq!(project.test.build.as_deref(), Some("release"));
    let l = launch_with(&project, &game, false, true, &dir, None).unwrap();
    assert_eq!((l.program.as_str(), l.args), ("runner", vec![exe, "-loadfile".into(), TEST_MAP.into(), "-window".into()]));
    // A game folder of its own (a wrapper's): that one (`src` ends in its [test]).
    let wrapped = dir.join("wrapper/drive_c/Warcraft III");
    std::fs::create_dir_all(&wrapped).unwrap();
    std::fs::write(wrapped.join("War3.exe"), b"").unwrap();
    let (project, _) = crate::project::load(&dir, &format!("{src}game=wrapper/drive_c/Warcraft III\n"));
    assert_eq!(game_folder(&project), Some(wrapped));
    // A wrong setting said.
    let (_, issues) = crate::project::load(&dir, "[test]\nwindow=yes\nspeed=fast\n");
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
    let l = launch_with(&project, &game, false, true, &home, None).unwrap();
    assert_eq!((l.program, l.args), (mac.join("Warcraft III").to_string_lossy().into_owned(), vec!["-launch".to_string(), "-loadfile".into(), map.to_string_lossy().into_owned(), "-windowmode".into(), "windowed".into()]));
    assert_eq!(map_path(&game, &home, true), map);
    // On Windows: its .exe, the map in Documents.
    let l = launch_with(&project, &game, true, false, &home, None).unwrap();
    assert!(l.program.ends_with("Warcraft III.exe") && l.args[2].contains("Documents"), "{l:?}");
    // The game's folder is it.
    assert_eq!(game_folder(&project).is_some(), cfg!(any(target_os = "macos", windows)));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_game_configuration_loaded_instead() {
    let dir = std::env::temp_dir().join(format!("wc3-test-map-wgc-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("War3.exe"), b"").unwrap();
    let src = format!(
        "[project]\ngame={}\n[test]\nmap=\"Maps\\Melee\\(2)HillsOfGlory.w3m\"\nspeed=4\nfog=0\nplayer1=computer,human\nplayer2=computer,orc,hard\nplayer3=observer\nplayer3=user,orc\nplayer4=user\n",
        game.display()
    );
    let (project, issues) = crate::project::load(&dir, &src);
    // player3 twice (the first kept), player4 without its race.
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(project.test.configured());
    assert_eq!(project.test.players.len(), 3);
    assert_eq!(project.test.map.as_deref(), Some("Maps\\Melee\\(2)HillsOfGlory.w3m"));
    assert_eq!(loaded(&project), TEST_GAME);
    let l = launch_with(&project, &game, true, false, &dir, None).unwrap();
    assert_eq!(l.args, vec!["-loadfile".to_string(), TEST_GAME.into()]);
    let c = config(&project, project.test.map.as_deref().unwrap());
    assert_eq!((c.fog, c.victory, c.speed), (false, true, 4));
    assert_eq!(crate::wgc::GameConfig::read(&c.write()).unwrap(), c);
    // A map without a configuration: the map itself.
    let (project, _) = crate::project::load(&dir, &format!("[project]\ngame={}\n[test]\nmap=Maps\\x.w3m\n", game.display()));
    assert_eq!(loaded(&project), "Maps\\x.w3m");
    // Only the speed: Player 1 a user.
    let (project, _) = crate::project::load(&dir, "[test]\nspeed=2\n");
    assert_eq!(config(&project, TEST_MAP).players, vec![crate::wgc::Player::new(0, crate::wgc::Controller::User, crate::wgc::Race::Random)]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_classic_game_run_by_wc3_run() {
    let dir = std::env::temp_dir().join(format!("wc3-test-map-run-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("War3.exe"), b"").unwrap();
    // Game.dll's version: a VS_FIXEDFILEINFO, 1.26.0.6401.
    let version = |ms: u32, ls: u32| [&[0u8; 16][..], &[0xBD, 0x04, 0xEF, 0xFE, 0, 0, 1, 0], &ms.to_le_bytes(), &ls.to_le_bytes(), &[0; 8]].concat();
    std::fs::write(game.join("Game.dll"), version(1 << 16 | 26, 6401)).unwrap();
    assert_eq!(game_dll_version(&game), Some([1, 26, 0, 6401]));
    let home = dir.join("home");
    let run = || Some(vec!["wc3".to_string(), "run".into()]);
    let src = format!("[project]\ngame={}\n", game.display());
    let (project, _) = crate::project::load(&dir, &src);
    let exe = game.join("War3.exe").to_string_lossy().into_owned();
    // 1.26a: wc3-run (the one in `wc3`) runs War3.exe, in a window, on every system.
    for (windows, macos) in [(false, true), (false, false), (true, false)] {
        let l = launch_with(&project, &game, windows, macos, &home, run()).unwrap();
        assert_eq!((l.program.as_str(), l.args), ("wc3", vec!["run".into(), exe.clone(), "-loadfile".into(), TEST_MAP.into(), "-window".into()]));
    }
    // Its window's size and place: wc3-run's; another way of running it isn't
    // given them, and it's said.
    let (sized, _) = crate::project::load(&dir, &format!("{src}[test]\nwindow_size=800,600\nwindow_pos=-10,20\n"));
    assert_eq!(launch_with(&sized, &game, false, true, &home, run()).unwrap().args[4..], ["-windowsize", "800,600", "-windowpos", "-10,20", "-window"]);
    assert_eq!(not_taken(&sized, &game), None);
    let (other, _) = crate::project::load(&dir, &format!("{src}[test]\nwindow_size=800,600\ncommand=\"{{exe}}\"\n"));
    assert!(not_taken(&other, &game).unwrap().starts_with("window_size not used"));
    assert_eq!(launch_with(&other, &game, false, true, &home, run()).unwrap().args, ["-window"]);
    // With UjAPI: only when asked, its files beside the program's folder.
    let own = dir.join("extension/bin/wc3").to_string_lossy().into_owned();
    let with = |project: &Project| launch_with(project, &game, false, true, &home, Some(vec![own.clone(), "run".into()]));
    let (uj, issues) = crate::project::load(&dir, &format!("{src}[test]\nujapi=1\n"));
    assert!(issues.iter().all(|i| i.level != parser_rs::Level::Error), "{issues:?}");
    if std::env::var_os("WC3_UJAPI").is_none() {
        assert!(with(&uj).unwrap_err().contains("no UjAPI"));
        let dll = dir.join("extension/ujapi/UjAPI.dll");
        std::fs::create_dir_all(dll.parent().unwrap()).unwrap();
        std::fs::write(&dll, b"").unwrap();
        assert_eq!(with(&uj).unwrap().args, ["run", &exe, "-loadfile", TEST_MAP, "-mod", &dll.to_string_lossy(), "-window"]);
        // A build in AngelScript: its module too.
        let (script, _) = crate::project::load(&dir, &format!("{src}[build]\nscript=as\n[test]\nujapi=1\n"));
        assert!(with(&script).unwrap_err().contains("AngelScript.dll"));
        let module = dir.join("extension/ujapi/Modules/AngelScript.dll");
        std::fs::create_dir_all(module.parent().unwrap()).unwrap();
        std::fs::write(&module, b"").unwrap();
        assert_eq!(with(&script).unwrap().args, ["run", &exe, "-loadfile", TEST_MAP, "-mod", &dll.to_string_lossy(), "-mod", &module.to_string_lossy(), "-window"]);
    }
    assert!(!with(&project).unwrap().args.contains(&"-mod".to_string()));
    // With no War3.exe too.
    std::fs::remove_file(game.join("War3.exe")).unwrap();
    assert!(game_folder(&project).is_some());
    std::fs::write(game.join("War3.exe"), b"").unwrap();
    // A program without wc3-run in it: said.
    assert!(launch_with(&project, &game, false, true, &home, None).unwrap_err().contains("WC3_RUN"));
    // Another version: said, not run; Windows runs it itself.
    std::fs::write(game.join("Game.dll"), version(1 << 16 | 27, 52240)).unwrap();
    assert!(!wc3_run_knows(&game));
    assert_eq!(launch_with(&project, &game, true, false, &home, run()).unwrap().program, exe);
    let e = launch_with(&project, &game, false, true, &home, run()).unwrap_err();
    assert!(e.ends_with("Game.dll 1.27.0.52240; Test Map runs Warcraft III 1.26a (wc3-run)"), "{e}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A game that can't start says why (its output, the log's path); one that
/// goes on is left running, its output in the log.
#[cfg(unix)]
#[test]
fn a_game_that_cant_start_says_why() {
    let dir = std::env::temp_dir().join(format!("wc3-test-map-start-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("game.log");
    let sh = |script: &str| Launch { program: "/bin/sh".into(), args: vec!["-c".into(), script.into()], cwd: dir.clone() };
    let watch = std::time::Duration::from_secs(3);
    let e = start(&sh("echo starting; echo 'Cannot mount AppImage' >&2; exit 1"), &log, watch).unwrap_err();
    assert!(e[0].contains("ended at once") && e[0].contains("game.log"), "{e:?}");
    assert_eq!(&e[1..], ["starting", "Cannot mount AppImage"]);
    assert!(start(&sh("exit 0"), &log, watch).unwrap().contains("well"));
    let t = std::time::Instant::now();
    assert!(start(&sh("echo running; sleep 10"), &log, std::time::Duration::from_millis(300)).unwrap().contains("game.log"));
    assert!(t.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "running\n");
    std::fs::remove_dir_all(dir).unwrap();
}
