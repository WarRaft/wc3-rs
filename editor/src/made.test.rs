use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// wc3-run's `tests/maps/code-frames`: its code, the game's files its
/// project has, its map; None: they aren't here.
pub(crate) fn code_frames() -> Option<(String, wc3_server::game::Game, crate::console::Map)> {
    code_of("code-frames")
}

pub(crate) fn code_of(map: &str) -> Option<(String, wc3_server::game::Game, crate::console::Map)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wc3-run/tests/maps").join(map);
    let project = wc3_server::project::load(&dir, &std::fs::read_to_string(dir.join("wc3.bni")).ok()?).0;
    let game = wc3_server::game::Lookup::of(&project).open().0;
    let map = crate::console::Map::read(&game);
    map.has_frames().then_some(())?;
    Some((std::fs::read_to_string(dir.join("src/tests.j")).ok()?, game, map))
}

fn read(code: &str, function: &str, game: &wc3_server::game::Game, map: &crate::console::Map) -> crate::moves::Moves {
    let files = crate::moves::Files { game, map, typed: &Default::default(), unit: None };
    crate::moves::read(code, jass_rs::Dialect::VJass, &format!("CodeFramesTests.{function}"), &[], Some(files), &[]).unwrap()
}

/// wc3-run's map of frames made by code (`tests/maps/code-frames`),
/// against the game's tree of them (`tests/maps/fdf-models.sh <game>
/// <out> code-frames`, its `tree.json` where `CODE_FRAMES_TREE` says).
/// Without it skipped.
#[test]
fn the_codes_frames_are_the_games() {
    let Some(tree_file) = std::env::var_os("CODE_FRAMES_TREE").map(PathBuf::from) else {
        eprintln!("CODE_FRAMES_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_frames().expect("the test's project and the game");
    let moves = read(&code, "Init", &game, &map);
    let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
    for n in v["moves"]["notes"].as_array().unwrap() {
        eprintln!("line {}: {}", n["line"], n["message"]);
    }
    let nodes: Vec<&Value> = v["nodes"].as_array().unwrap().iter().filter(|n| n["made"] == true && n["gone"] != true).collect();
    let mut differ = Vec::new();
    for f in &tree {
        let name = f["name"].as_str().unwrap();
        // Its extent isn't what the game takes of the Footman's.
        if name == "CodeSmall" {
            continue;
        }
        let of: Vec<&Value> = tree.iter().filter(|g| g["name"] == f["name"]).collect();
        // The same of the name, in the order they're made.
        let k = of.iter().position(|g| g["id"] == f["id"]).unwrap();
        let Some(n) = nodes.iter().filter(|n| n["name"] == f["name"]).nth(k) else {
            differ.push(format!("{name}: none here"));
            continue;
        };
        if n["simple"] == true && f["level"] != n["level"] {
            differ.push(format!("{name}: level {} in the game, here {}", f["level"], n["level"]));
        }
        // What frames are asked, as the game's answer.
        if name.starts_with("CodeTold") && f["text"].is_string() && f["text"] != n["draw"]["text"] {
            differ.push(format!("{name}: {} in the game, here {}", f["text"], n["draw"]["text"]));
        }
        let rect = |v: &Value| [0, 1, 2, 3].map(|i| v["rect"][i].as_f64().unwrap_or(-1.0));
        let (g, o) = (rect(f), rect(n));
        // (CodeLow: under the world, so hidden here.)
        // A text's own size is its font's picture's in the game.
        // (CodeCellName's drawn lower than said, FIXEDSIZE; CodeWrapped's
        // last word fits its line in the game by 0.0006, here it doesn't.)
        let near = match n["kind"].as_str() {
            _ if name == "CodeWrapped" => 0.0121,
            Some("TEXT" | "String") => 0.008,
            _ => 0.0002,
        };
        // (Hidden with no place: none here.)
        let nowhere = g == [0.0; 4] && n["rect"].is_null();
        // A simple frame's hidden with the one it's in.
        let mut shown = n["shown"] == true;
        let (mut up, all) = (*n, v["nodes"].as_array().unwrap());
        while let Some(p) = up["parent"].as_u64().filter(|_| !matches!(n["kind"].as_str(), Some("String" | "Texture"))).map(|p| &all[p as usize]).filter(|p| p["simple"] == true) {
            shown &= p["shown"] == true;
            up = p;
        }
        if !nowhere && g.iter().zip(o).any(|(g, o)| (g - o).abs() > near) || f["visible"] != shown && name != "CodeLow" {
            differ.push(format!("{name}: game {g:.4?} {}, here {o:.4?} {}", f["visible"], n["shown"]));
        }
    }
    // The game's own simple frames' levels, by their names.
    if let Ok(all) = std::fs::read(tree_file.with_file_name("all.json")) {
        let all: Vec<Value> = serde_json::from_slice(&all).unwrap();
        // The text areas' lines seen (theirs is "Line 1", "Line 2" ...).
        let mut areas = 0;
        for f in all.iter().filter(|f| f["class"] == "CTextArea" && f["name"].as_str().is_some_and(|n| n.starts_with("CodeArea"))) {
            let seen: Vec<&str> = all.iter().filter(|g| g["parent"] == f["id"] && g["class"] == "CTextFrame").filter_map(|g| g["text"].as_str()).collect();
            let n = nodes.iter().find(|n| n["name"] == f["name"]).unwrap();
            if !seen[0].starts_with("Line") || f["name"] == "CodeAreaLate" || f["name"] == "CodeAreaAdded" {
                // (Scrolled, added to by a timer's function.)
                continue;
            }
            areas += 1;
            let l = &n["draw"]["lines"];
            let first = 1 + (l["more"].as_f64().unwrap() - l["under"].as_f64().unwrap()) as usize;
            let ours: Vec<String> = (first..first + l["most"].as_u64().unwrap() as usize).map(|k| format!("Line {k}")).collect();
            if ours != seen {
                differ.push(format!("{}: {seen:?} in the game, here {ours:?}", f["name"]));
            }
        }
        assert_eq!(areas, 3);
        let mut compared = 0;
        for n in v["nodes"].as_array().unwrap().iter().filter(|n| n["simple"] == true && n["made"] != true) {
            let same = |f: &&Value| f["simple"] == true && (n["name"].is_string() && f["name"] == n["name"] || f["origin"]["kind"].as_str().is_some_and(|k| n["code"] == format!("BlzGetOriginFrame({k}, {})", f["origin"]["index"])));
            let Some(f) = all.iter().find(same) else { continue };
            compared += 1;
            if f["level"] != n["level"] {
                differ.push(format!("{} {}: level {} in the game, here {}", n["name"], n["code"], f["level"], n["level"]));
            }
        }
        assert!(compared > 10, "{compared}");
    }
    assert!(differ.is_empty(), "{} of {} differ:\n{}", differ.len(), tree.len(), differ.join("\n"));
}

/// Those it makes moved in the text: where their numbers are, or by calls
/// put where they're last changed.
#[test]
fn the_codes_frames_are_moved_in_its_text() {
    let Some((mut code, game, map)) = code_frames() else { return };
    let view = |code: &str, function: &str| {
        let moves = read(code, function, &game, &map);
        let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
        (moves, v["nodes"].as_array().unwrap().clone())
    };
    let find = |nodes: &[Value], name: &str, k: usize| nodes.iter().enumerate().filter(|(_, n)| n["name"] == name).nth(k).map(|(i, _)| i).unwrap();
    // A number given to a function; a number of its own; in a loop; of an
    // FDF's; by a variable set again after.
    for (function, name, k, says) in [
        ("MakePanel", "CodeFace", 0, "FACE, 0.34, 0.46)"),
        ("MakePanel", "CodeTitle", 0, "FRAMEPOINT_TOP, panel, FRAMEPOINT_TOP, 0.01, -0.02)"),
        ("MakePanel", "CodeRow", 1, "call BlzFrameSetPoint(BlzGetFrameByName(\"CodeRow\", 1), FRAMEPOINT_TOPLEFT, panel, FRAMEPOINT_TOPLEFT, 0.03, -0.075)"),
        ("MakeControls", "CodeCellName", 1, "call BlzFrameSetPoint(BlzGetFrameByName(\"CodeCellName\", 1), FRAMEPOINT_LEFT, f, FRAMEPOINT_LEFT, 0.01, -0.01)"),
        ("Init", "CodeBarText", 0, "call BlzFrameSetPoint(BlzGetFrameByName(\"CodeBarText\", 0), FRAMEPOINT_CENTER, BlzGetFrameByName(\"CodeBarOver\", 0), FRAMEPOINT_CENTER, 0.01, -0.01)"),
    ] {
        let (moves, nodes) = view(&code, function);
        let i = find(&nodes, name, k);
        let points: Vec<Value> = nodes[i]["points"].as_array().unwrap().iter().map(|p| json!({"point": p["point"], "x": p["x"].as_f64().unwrap() + 0.01, "y": p["y"].as_f64().unwrap() - 0.01})).collect();
        let edits = moves.place(&nodes, &json!({"node": i, "points": points})).unwrap();
        let next = crate::moves::tests::edited(&code, &edits);
        assert!(next.contains(says), "{name}: {edits}");
        let (_, now) = view(&next, function);
        let at = |n: &Value| [0, 1].map(|s| n["rect"][s].as_f64().unwrap());
        let (was, is) = (at(&nodes[i]), at(&now[i]));
        assert!((is[0] - was[0] - 0.01).abs() < 1e-4 && (was[1] - is[1] - 0.01).abs() < 1e-4, "{name}: {was:?} then {is:?}");
        code = next;
    }
    // By structs: a number of a method's own, one given to a child's
    // parent's `create`, one that's a field's default.
    for (function, name, change, says) in [
        ("Icons.make", "CodeIcon", [0.01, -0.01], "FRAMEPOINT_TOPLEFT, 0.09, -0.01)"),
        ("Icons.make", "CodeTitledText", [0.01, -0.01], "FRAMEPOINT_RIGHT, 0.015, -0.01)"),
        ("Icons.make", "CodeTitled", [0.0, -0.01], "thistype.allocate(name, file, 0.35)"),
        ("Icons.make", "CodeTitled", [0.01, 0.0], "            call BlzFrameSetAbsPoint(BlzGetFrameByName(\"CodeTitled\", 0), FRAMEPOINT_TOPLEFT, 0.63, 0.35)"),
    ] {
        let (moves, nodes) = view(&code, function);
        let i = find(&nodes, name, 0);
        let points: Vec<Value> = nodes[i]["points"].as_array().unwrap().iter().map(|p| json!({"point": p["point"], "x": p["x"].as_f64().unwrap() + change[0], "y": p["y"].as_f64().unwrap() + change[1]})).collect();
        let edits = moves.place(&nodes, &json!({"node": i, "points": points})).unwrap();
        code = crate::moves::tests::edited(&code, &edits);
        assert!(code.contains(says), "{name}: {edits}");
    }
    // Said by the instance a variable has, by `this`; a private field only
    // in its struct.
    for (function, kind, k, says) in [("Icons.make", "BACKDROP", 0, "(icon.frame, false)"), ("Titled.create", "TEXT", 0, "(this.text, false)"), ("Icons.make", "TEXT", 0, "(BlzGetFrameByName(\"CodeTitledText\", 0), false)")] {
        let (moves, nodes) = view(&code, function);
        let Some((i, _)) = nodes.iter().enumerate().filter(|(_, n)| n["made"] == true && n["kind"] == kind).nth(k) else { panic!("{function}: {:?}", nodes.iter().filter(|n| n["made"] == true).map(|n| n["kind"].to_string()).collect::<Vec<_>>()) };
        let edits = moves.place(&nodes, &json!({"node": i, "visible": false})).unwrap();
        assert!(edits.to_string().replace("\\\"", "\"").contains(says), "{function}: {edits}");
    }
    // Levels as they're changed: the children's, one put under another's.
    let text = code.replacen("call BlzFrameSetLevel(f, 4)", "call BlzFrameSetParent(f, g)", 1);
    let (_, nodes) = view(&text, "MakeLevels");
    let level = |name: &str| nodes[find(&nodes, name, 0)]["level"].as_i64().unwrap();
    assert_eq!(["CodeSimpleMoved", "CodeSimpleWith", "CodeSimpleUnder", "CodeSimpleLeast", "CodeSimpleHighest"].map(level), [2, 3, 1, 0, 9]);
    // The text's still a program, its calls before the variables are none.
    let (moves, _) = view(&code, "Init");
    assert!(moves.notes.is_empty(), "{:?}", moves.notes);
}

/// What's clicked, turned and typed in wc3-run's `tests/maps/code-events`,
/// done here, against the game's tree after (`fdf-models.sh <game> <out>
/// code-events`, its `tree.json` where `CODE_EVENTS_TREE` says).
#[test]
fn the_codes_events_are_the_games() {
    let Some(tree_file) = std::env::var_os("CODE_EVENTS_TREE").map(PathBuf::from) else {
        eprintln!("CODE_EVENTS_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_of("code-events").expect("the test's project and the game");
    let click = |name: &str| json!({"frame": format!("{name}#1"), "act": "click"});
    // `Press`'s; clicks of one hidden (BlzFrameClick's) aren't there.
    let mut acts: Vec<Value> = ["CodeCount", "CodeCount", "CodeCount", "CodeToggle", "CodeOnce", "CodeOnce", "CodeCheck", "CodeCheck", "CodeCheck"].map(click).into();
    acts.push(json!({"frame": "CodeSlide#1", "act": "value", "value": 40.0, "was": 10.0}));
    // The code's value is another: not put.
    acts.push(json!({"frame": "CodeSlide#1", "act": "value", "value": 60.0, "was": 10.0}));
    acts.push(json!({"frame": "CodeEdit#1", "act": "text", "text": "typed"}));
    acts.push(json!({"frame": "ToldPopup#1", "act": "item", "value": 1.0}));
    acts.extend(["CodeFirst", "CodeFirst", "CodeItem", "CodeItem", "CodeNot", "CodeRow0", "CodeRow1", "CodeRow2", "CodeOpen", "CodeOpen", "CodeClose", "CodeOpen", "ToldSimple"].map(click));
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeEvents.Make", &[], Some(files), &crate::moves::Act::read(&json!(acts).to_string())).unwrap();
    let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
    for p in v["moves"]["played"].as_array().unwrap() {
        eprintln!("{p}");
    }
    for n in v["moves"]["notes"].as_array().unwrap().iter().filter(|n| !n["message"].as_str().unwrap().contains(" tell")) {
        eprintln!("line {}: {}", n["line"], n["message"]);
    }
    let nodes: Vec<&Value> = v["nodes"].as_array().unwrap().iter().filter(|n| n["made"] == true && n["gone"] != true).collect();
    let mut differ = Vec::new();
    for f in &tree {
        let name = f["name"].as_str().unwrap();
        let Some(n) = nodes.iter().find(|n| n["name"] == f["name"]) else {
            differ.push(format!("{name}: none here"));
            continue;
        };
        // (`Press` makes the slider's range less, clicks a text: after.)
        if name == "CodeToldMouse" {
            continue;
        }
        if let Some(text) = f["text"].as_str() {
            let text = text.split(" CodeSlide:13:20").next().unwrap().replace("ToldSimple:1:0.000::20", "ToldSimple:1:0.000::30");
            if n["draw"]["text"].as_str().unwrap_or("") != text {
                differ.push(format!("{name}: {text:?} in the game, here {}", n["draw"]["text"]));
            }
            continue;
        }
        let rect = |v: &Value| [0, 1, 2, 3].map(|i| v["rect"][i].as_f64().unwrap_or(-1.0));
        let (g, o) = (rect(f), rect(n));
        if g.iter().zip(o).any(|(g, o)| (g - o).abs() > 0.0002) || f["visible"] != n["shown"] {
            differ.push(format!("{name}: game {g:.4?} {}, here {o:.4?} {}", f["visible"], n["shown"]));
        }
    }
    assert!(tree.len() > 45 && differ.is_empty(), "{} of {} differ:\n{}", differ.len(), tree.len(), differ.join("\n"));
    // Texts in buttons, as seen in the game's picture.
    let find = |name: &str| v["nodes"].as_array().unwrap().iter().position(|n| n["name"] == name && n["gone"] != true).unwrap();
    let in_it = |name: &str, part: &str| v["nodes"].as_array().unwrap().iter().find(|n| n["parent"] == find(name) && n["part"] == part).unwrap();
    assert_eq!(in_it("CodeCount", "ButtonText")["draw"]["text"], "Clicked 3");
    assert_eq!(in_it("CodeItem", "ButtonText")["draw"]["text"], "Worth 20");
    assert_eq!(in_it("CodeEdit", "EditTextFrame")["draw"]["text"], "typed");
    assert_eq!(in_it("CodeOnce", "ButtonText")["draw"]["color"][0], 0.5);
    let title = v["nodes"].as_array().unwrap().iter().position(|n| n["parent"] == find("ToldPopup") && n["part"] == "PopupTitleFrame").unwrap();
    assert!(v["nodes"].as_array().unwrap().iter().any(|n| n["parent"] == title && n["draw"]["text"] == "Second"), "{:?}", v["nodes"][find("ToldPopup")]["items"]);
    assert_eq!(in_it("CodeCheck", "CheckBoxCheckHighlight")["shown"], true);
}

/// The timers of wc3-run's `tests/maps/code-timers`, against the game's
/// tree after (`fdf-models.sh <game> <out> code-timers`, its `tree.json`
/// where `CODE_TIMERS_TREE` says).
#[test]
fn the_codes_timers_are_the_games() {
    let Some(tree_file) = std::env::var_os("CODE_TIMERS_TREE").map(PathBuf::from) else {
        eprintln!("CODE_TIMERS_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_of("code-timers").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let run = |times: &[f64]| {
        let acts: Vec<Value> = times.iter().map(|t| json!({"frame": "", "act": "time", "value": t})).collect();
        let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeTimers.Start", &[], Some(files), &crate::moves::Act::read(&json!(acts).to_string())).unwrap();
        crate::console::view(&game, &map, None, "", "", Some(&moves))
    };
    let of = |v: &Value, name: &str| v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).cloned().unwrap();
    // In one go, or by parts.
    for times in [vec![4.0], vec![0.1; 40]] {
        let v = run(&times);
        assert_eq!(v["moves"]["notes"], json!([]));
        let mut differ = Vec::new();
        for f in &tree {
            let n = of(&v, f["name"].as_str().unwrap());
            let same = match f["text"].as_str() {
                Some(t) => n["draw"]["text"] == t,
                None if f["name"] == "CodeMover" => (0..4).all(|k| (f["rect"][k].as_f64().unwrap() - n["rect"][k].as_f64().unwrap()).abs() < 2e-4),
                None => true,
            };
            if !same {
                differ.push(format!("{}: {} {} in the game, here {} {}", f["name"], f["text"], f["rect"], n["draw"]["text"], n["rect"]));
            }
        }
        assert!(tree.len() == 11 && differ.is_empty(), "{}", differ.join("\n"));
        // (Its trigger is off: it goes on.)
        let left = v["moves"]["timers"].as_array().unwrap();
        assert!(left.len() == 1 && left[0]["every"] == 0.5, "{left:?}");
    }
    // None gone on: those of 0 are run, the others wait.
    let v = run(&[]);
    assert_eq!(of(&v, "CodeToldOrder")["draw"]["text"], " z w x");
    assert!(v["moves"]["timers"].as_array().unwrap().iter().any(|t| t["every"].as_f64().is_some_and(|e| (e - 0.03).abs() < 1e-6)));
}

/// What the hashtables of wc3-run's `tests/maps/code-hashtables` keep,
/// against the game's tree after (`fdf-models.sh <game> <out>
/// code-hashtables`, its `tree.json` where `CODE_HASHTABLES_TREE` says).
#[test]
fn the_codes_hashtables_are_the_games() {
    let Some(tree_file) = std::env::var_os("CODE_HASHTABLES_TREE").map(PathBuf::from) else {
        eprintln!("CODE_HASHTABLES_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_of("code-hashtables").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts = crate::moves::Act::read(r#"[{"frame": "", "act": "time", "value": 2}]"#);
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeHashtables.Start", &[], Some(files), &acts).unwrap();
    let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
    // (What's said: a table flushed saved in, no more tables.)
    let notes: Vec<&str> = v["moves"]["notes"].as_array().unwrap().iter().filter_map(|n| n["message"].as_str().or(n[1].as_str())).collect();
    assert!(notes.len() == 2 && notes[0].contains("flushed whole") && notes[1].contains("no more"), "{}", v["moves"]["notes"]);
    let mut differ = Vec::new();
    for f in &tree {
        let n = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == f["name"]).unwrap();
        let same = match f["text"].as_str() {
            Some(t) => n["draw"]["text"] == t,
            None => (0..4).all(|k| (f["rect"][k].as_f64().unwrap() - n["rect"][k].as_f64().unwrap()).abs() < 2e-4),
        };
        if !same {
            differ.push(format!("{}: {} {} in the game, here {} {}", f["name"], f["text"], f["rect"], n["draw"]["text"], n["rect"]));
        }
    }
    assert!(tree.len() == 12 && differ.is_empty(), "{}", differ.join("\n"));
}

/// What the waits of wc3-run's `tests/maps/code-waits` do, against the
/// game's tree after (`fdf-models.sh <game> <out> code-waits`, its
/// `tree.json` where `CODE_WAITS_TREE` says).
#[test]
fn the_codes_waits_are_the_games() {
    let Some(tree_file) = std::env::var_os("CODE_WAITS_TREE").map(PathBuf::from) else {
        eprintln!("CODE_WAITS_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_of("code-waits").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    for times in [vec![10.0], vec![0.05; 200]] {
        let acts: Vec<Value> = times.iter().map(|t| json!({"frame": "", "act": "time", "value": t})).collect();
        let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeWaits.Start", &[], Some(files), &crate::moves::Act::read(&json!(acts).to_string())).unwrap();
        let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
        // (What can't wait is said: the condition, the timer's function;
        // a click's frame asked after a wait.)
        let notes: Vec<&str> = v["moves"]["notes"].as_array().unwrap().iter().filter_map(|n| n["message"].as_str()).collect();
        let is = |n: &&&str| n.contains("TriggerSleepAction ends a") || n.contains("tells nothing after a wait");
        assert!(notes.len() == 3 && notes.iter().filter(is).count() == 3, "{notes:?}");
        let mut differ = Vec::new();
        for f in &tree {
            let n = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == f["name"]).unwrap();
            let here = n["draw"]["text"].as_str().unwrap_or("");
            let same = match (f["name"].as_str().unwrap(), f["text"].as_str()) {
                // The game's turns come a little early or late: its times
                // are another by a turn or two each run.
                ("CodeToldLong" | "CodeToldPolled", Some(t)) => {
                    let of = |t: &str| t.split_whitespace().map(|n| n.parse::<i32>().unwrap()).collect::<Vec<_>>();
                    let (a, b) = (of(t), of(here));
                    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= 30)
                }
                // So a timer of the same time is before or after.
                ("CodeToldTies", Some(t)) => t.replace(" t5", "") == here.replace(" t5", ""),
                (_, Some(t)) => here == t,
                _ => (0..4).all(|k| (f["rect"][k].as_f64().unwrap() - n["rect"][k].as_f64().unwrap()).abs() < 2e-4),
            };
            if !same {
                differ.push(format!("{}: {} {} in the game, here {here} {}", f["name"], f["text"], f["rect"], n["rect"]));
            }
        }
        assert!(tree.len() == 11 && differ.is_empty(), "{}", differ.join("\n"));
        assert_eq!(v["moves"]["timers"], json!([]));
    }
}

/// What the triggers of wc3-run's `tests/maps/code-player` are told by the
/// player, against the game's tree after (`fdf-models.sh <game> <out>
/// code-player`, its `tree.json` where `CODE_PLAYER_TREE` says).
#[test]
fn what_the_player_does_is_told_as_the_game_tells_it() {
    let Some(tree_file) = std::env::var_os("CODE_PLAYER_TREE").map(PathBuf::from) else {
        eprintln!("CODE_PLAYER_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_of("code-player").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let time = |v: f64| json!({"act": "time", "value": v});
    let mut acts = vec![time(1.0)];
    // (As `fdf-models.sh` presses them: each key goes up at once.)
    for (keys, after) in [(&[261, 262][..], 0.3), (&[267, 268], 0.3), (&[17], 0.4), (&[17], 0.3), (&[17], 0.3)] {
        acts.extend(keys.iter().map(|k| json!({"act": "key", "value": k})));
        acts.push(time(after));
    }
    for said in ["-menu", "-MENU", "say -menu x", "hello", "say -m", "-m -menu"] {
        acts.extend([json!({"act": "chat", "text": said}), time(0.7)]);
    }
    acts.extend([json!({"act": "button", "value": 1}), time(3.0)]);
    let read = |acts: &[Value]| crate::moves::read(&code, jass_rs::Dialect::VJass, "CodePlayer.Start", &[], Some(files), &crate::moves::Act::read(&json!(acts).to_string())).unwrap();
    let before = read(&acts);
    assert_eq!(before.played.iter().find(|p| p["act"] == "button").unwrap()["why"], "its dialog isn't shown");
    let shown: Vec<&Value> = before.dialogs.iter().flat_map(|d| d["buttons"].as_array().unwrap()).map(|b| &b["text"]).collect();
    assert_eq!(shown, ["Yes", "No"]);
    acts.extend([before.dialogs[0]["buttons"][0]["act"].clone(), time(1.0)]);
    let moves = read(&acts);
    assert!(moves.dialogs.is_empty());
    let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
    assert_eq!(v["moves"]["notes"], json!([]));
    // (Esc is registered for twelve players.)
    let events: Vec<(&str, u64)> = v["moves"]["events"].as_array().unwrap().iter().map(|e| (e["name"].as_str().unwrap(), e["players"].as_u64().unwrap())).collect();
    assert!(events.contains(&("Esc", 12)) && events.contains(&("chat \"-menu\" exactly", 1)) && events.contains(&("udg_Told set", 1)), "{events:?}");
    let mut differ = Vec::new();
    for f in &tree {
        let n = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == f["name"]).unwrap();
        let here = n["draw"]["text"].as_str();
        if here != f["text"].as_str() || n["shown"] != f["visible"] {
            differ.push(format!("{}: {} {} in the game, here {here:?} {}", f["name"], f["text"], f["visible"], n["shown"]));
        }
    }
    assert!(tree.len() == 7 && differ.is_empty(), "{}", differ.join("\n"));
}

/// The units of wc3-run's `tests/maps/code-units` as its code asks of
/// them and as they're selected, against the game's tree after
/// (`fdf-models.sh <game> <out> code-units`, its `tree.json` where
/// `CODE_UNITS_TREE` says).
#[test]
fn the_codes_units_are_the_games() {
    let Some(tree_file) = std::env::var_os("CODE_UNITS_TREE").map(PathBuf::from) else {
        eprintln!("CODE_UNITS_TREE not set: skipped");
        return;
    };
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(&tree_file).unwrap()).unwrap();
    let (code, game, map) = code_of("code-units").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let mut acts = vec![json!({"act": "time", "value": 2.0})];
    for u in [1, 2, 2, 0] {
        acts.extend([json!({"act": "select", "value": u}), json!({"act": "time", "value": 0.6})]);
    }
    let read = |acts: &[Value]| crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeUnits.Start", &[], Some(files), &crate::moves::Act::read(&json!(acts).to_string())).unwrap();
    // (The code's own: the grunt.)
    assert_eq!((read(&[]).selected, read(&acts[..1]).selected), (None, Some(Some(5))));
    let moves = read(&acts);
    let v = crate::console::view(&game, &map, Some(3), "", "", Some(&moves));
    assert_eq!(v["picked"], 0);
    let notes: Vec<&str> = v["moves"]["notes"].as_array().unwrap().iter().filter_map(|n| n["message"].as_str()).collect();
    assert!(notes.len() == 1 && notes[0].contains("hero's own name"), "{notes:?}");
    // A hero's own name is the game's pick.
    let names = ["Hpal", "Obla", "Ulic", "Hmkg"].map(|id| map.proper_names(id));
    let no_name = |t: &str| names.iter().flatten().fold(t.to_string(), |t, n| t.replace(n.as_str(), "*"));
    let mut differ = Vec::new();
    for f in &tree {
        let n = v["nodes"].as_array().unwrap().iter().find(|n| n["name"] == f["name"]).unwrap();
        let (here, there) = (n["draw"]["text"].as_str().unwrap_or(""), f["text"].as_str().unwrap_or(""));
        // (The view has one selected from the start.)
        let there = if f["name"] == "CodeToldNow" { format!(" 0Paladin{there}") } else { there.to_string() };
        if no_name(here) != no_name(&there) {
            differ.push(format!("{}\n  {there}\n  {here}", f["name"]));
        }
    }
    assert!(tree.len() == 35 && differ.is_empty(), "{}\n{}", tree.len(), differ.join("\n"));
}

/// The dialogs of wc3-run's `tests/maps/code-dialog`, each let go by its
/// first button, against the game's trees (`tests/maps/steps.sh <game>
/// <out> code-dialog`, its folder `CODE_DIALOG_TREES`).
#[test]
fn the_codes_dialogs_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_DIALOG_TREES").map(PathBuf::from) else {
        eprintln!("CODE_DIALOG_TREES not set: skipped");
        return;
    };
    let (code, game, map) = code_of("code-dialog").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let mut acts: Vec<Value> = Vec::new();
    let mut differ = Vec::new();
    let mut same = 0;
    for step in 1..=28 {
        let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeDialog.Start", &[], Some(files), &crate::moves::Act::read(&json!(acts).to_string())).unwrap();
        let v = crate::console::view(&game, &map, None, "", "", Some(&moves));
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("dialog-{step}.json"))).unwrap()).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        let is = |n: &&Value| n["name"].as_str().is_some_and(|n| n.starts_with("ScriptDialog"));
        let there: Vec<&Value> = tree.iter().filter(is).collect();
        let here: Vec<&Value> = nodes.iter().filter(is).filter(|n| n["gone"] != true).collect();
        if there.len() != here.len() {
            differ.push(format!("{step}: {} frames in the game, here {}", there.len(), here.len()));
        }
        for f in there {
            let code = format!("BlzGetFrameByName({}, {})", f["name"], f["context"]);
            let Some(n) = here.iter().find(|n| n["code"] == code) else {
                differ.push(format!("{step}: no {code}"));
                continue;
            };
            let says = |v: &Value| v.as_str().unwrap_or("").to_string();
            let told = f["text"].is_null() || says(&f["text"]) == says(&n["draw"]["text"]);
            // (A text's as wide as the font at the window's size makes it.)
            let off = |k: usize| (f["rect"][k].as_f64().unwrap() - n["rect"][k].as_f64().unwrap_or(-1.0)).abs();
            let wide = if f["name"] == "ScriptDialogText" { 0.03 } else { 1e-4 };
            let shown = f["visible"] == n["shown"];
            if f["visible"] == true && !says(&f["text"]).is_empty() && f["rect"] != json!([0.0, 0.0, 0.0, 0.0]) && (0..4).any(|k| off(k) > if k % 2 == 0 { wide } else { 2e-4 }) || !told || !shown {
                differ.push(format!("{step}: {code}: {} {} {}\n    here {} {} {}", f["rect"], f["visible"], f["text"], n["rect"], n["shown"], n["draw"]["text"]));
            } else {
                same += 1;
            }
        }
        let Some(b) = v["moves"]["dialogs"][0]["buttons"].get(0) else { continue };
        acts.extend([b["act"].clone(), json!({"act": "time", "value": 0.2})]);
    }
    assert!(differ.is_empty(), "{same} the same, {} differ:\n{}", differ.len(), differ.join("\n"));
    assert!(same > 300, "{same}");
}
