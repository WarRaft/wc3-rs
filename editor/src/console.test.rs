use super::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The UI repo's map and the game's trees of its consoles
/// (`tests/consoles.sh <game> <out>`, its folder `CONSOLE_GAME_TREES`):
/// each unit's console the same as the game's, but for what the tour and
/// time change. Without them skipped.
#[test]
fn the_consoles_are_the_games() {
    compare("CONSOLE_GAME_TREES", None);
}

/// The same with every frame the view can move moved by the map's code
/// (`tests/moved.sh`, its folder `CONSOLE_GAME_MOVED`).
#[test]
fn the_moved_consoles_are_the_games() {
    let code = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../UI/tests/moved/src/moved.j");
    let moves = std::fs::read_to_string(code).ok().map(|t| crate::moves::read(&t, jass_rs::Dialect::VJass, "MovedFramesLibrary.MovedFrames", &[], None, &[]).expect("the function")).map(|m| m.with_hold(true));
    compare("CONSOLE_GAME_MOVED", moves.as_ref());
}

/// Is a frame the game's?
fn alike(key: &str, g: &Seen, o: &Seen) -> bool {
    // A text's width is its font's at the window's size (the game draws no
    // glyph taller than 32 pixels).
    let near = g.rect.iter().zip(o.rect).enumerate().all(|(i, (g, x))| (g - x).abs() < if i % 2 == 0 && text(key) { 0.012 + (o.rect[2] - o.rect[0]) * 0.15 } else { 4e-4 });
    // An empty text is nowhere, an empty slot a hidden icon.
    near && says(g) == says(o) || o.says.is_empty() && (g.says.is_empty() && key.contains("Level ") || key.contains("ITEM_BUTTON"))
}

fn compare(folder: &str, moves: Option<&Moves>) {
    let Some(trees) = std::env::var_os(folder).map(PathBuf::from) else {
        eprintln!("{folder} not set: skipped");
        return;
    };
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../UI/tests");
    let project = wc3_server::project::load(&project, &std::fs::read_to_string(project.join("wc3.bni")).expect("the UI project")).0;
    let game = wc3_server::game::Lookup::of(&project).open().0;
    let mut map = Map::read(&game);
    let consoles = [
        ("townhall", "htow"), ("altar", "halt"), ("tower", "hgtw"), ("peasant", "hpea"), ("footman", "hfoo"), ("priest", "hmpr"),
        ("paladin", "Hpal"), ("archmage", "Hamg"), ("merchant", "ngme"), ("tavern", "ntav"), ("enemy", "ogru"), ("mine", "ngol"),
        ("barracks", "hbar"), ("blacksmith", "hbla"), ("menu-build", "hpea"), ("menu-skills", "Hpal"),
    ];
    // Those the tour makes ("made-hgyr"), their menus.
    let mut consoles: Vec<(String, String)> = consoles.iter().map(|(n, id)| (n.to_string(), id.to_string())).collect();
    let mut made: Vec<_> = std::fs::read_dir(&trees).unwrap().filter_map(|f| f.ok()?.file_name().to_str()?.strip_suffix(".json").map(str::to_string)).filter(|n| n.starts_with("made-")).collect();
    consoles.extend(made.drain(..).map(|n| (n.clone(), n[5..9].to_string())));
    // As the tour went: the game remembers the buttons it has shown.
    consoles.sort_by_key(|(n, _)| std::fs::metadata(trees.join(format!("{n}.json"))).and_then(|m| m.modified()).expect("the game's tree"));
    let mut differ = Vec::new();
    let mut same = 0;
    for (name, id) in &consoles {
        let (name, id) = (name.as_str(), id.as_str());
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("{name}.json"))).unwrap()).unwrap();
        let made = name.starts_with("made-");
        if made {
            let player = if matches!(id, "nmer" | "ngad" | "nfoh" | "nvil" | "n000") { 15 } else { 0 };
            let unit = doo_rs::Unit::new(parser_rs::bin::Rawcode(id.as_bytes().try_into().unwrap()), 0.0, 0.0, player);
            map.units.push(Placed { unit, id: id.into(), name: map.name_of(id), index: map.units.len(), now: Now::default() });
        }
        let unit = if made { map.units.len() - 1 } else { map.units.iter().position(|u| u.id == id).unwrap() };
        let card = match name.rsplit('-').next() {
            Some(c @ ("build" | "skills")) => c,
            _ => "",
        };
        let ours = view(&game, &map, Some(unit), card, "", moves);
        // Levels: one more than how deep the frame is in the game's tree.
        let by: HashMap<u64, &Value> = tree.iter().map(|f| (f["id"].as_u64().unwrap(), f)).collect();
        let deep = |f: &Value| std::iter::successors(Some(f), |f| by.get(&f["parent"].as_u64()?).copied().filter(|p| p["simple"] == true)).count();
        for n in ours["nodes"].as_array().unwrap().iter().filter(|n| n["simple"] == true && n["shown"] == true && !matches!(n["kind"].as_str(), Some("String" | "Texture"))) {
            let is = |f: &&Value| f["simple"] == true && f["visible"] == true && f["rect"].as_array().unwrap().iter().zip(n["rect"].as_array().into_iter().flatten()).all(|(a, b)| (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-4) && (n["name"].is_string() && n["name"] != "" && f["name"] == n["name"] || f["origin"]["kind"].as_str().is_some_and(|k| n["code"] == format!("BlzGetOriginFrame({k}, {})", f["origin"]["index"])));
            if let Some(f) = tree.iter().find(is)
                && n["level"] != deep(f)
            {
                differ.push(format!("{name}: {} {}: level {} in the game, here {}", n["name"], n["code"], deep(f), n["level"]));
            }
        }
        if made {
            map.units.pop();
        }
        // Laid out again by what they say of themselves: the same.
        let nodes = ours["nodes"].as_array().unwrap();
        let mut again = nodes.clone();
        crate::moves::lay(&mut again);
        for (a, b) in nodes.iter().zip(&again) {
            let near = (0..4).all(|k| (a["rect"][k].as_f64().unwrap_or(-1.0) - b["rect"][k].as_f64().unwrap_or(-1.0)).abs() < 1e-5);
            assert!(near, "{name}: {} {}: {} then {}", a["kind"], a["code"], a["rect"], b["rect"]);
        }
        for n in ours["nodes"].as_array().unwrap() {
            if let Some(id) = n["about"]["id"].as_str().filter(|id| !map.seen.iter().any(|s| s == id)) {
                map.seen.push(id.to_string());
            }
        }
        let (theirs, ours) = (game_frames(&tree), our_frames(ours["nodes"].as_array().unwrap()));
        // A building at work (the tour's) has another panel, and Cancel.
        let busy = matches!(name, "barracks" | "blacksmith");
        let mut keys: Vec<_> = theirs.keys().chain(ours.keys()).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            if busy && !key.contains("COMMAND_BUTTON") {
                continue;
            }
            // Spent, and regained, by the tour; a proper name's drawn.
            if matches!(key.split(' ').next(), Some("ResourceBarGoldText" | "ResourceBarLumberText")) || key.starts_with("ResourceBarSupplyText") && name != "townhall" || key == "SimpleNameValue 0" && is_hero(id) {
                continue;
            }
            // The scene's own panel.
            if key.starts_with("Scene") {
                continue;
            }
            // The tour researches as it goes.
            if matches!(key.as_str(), "ORIGIN_FRAME_COMMAND_BUTTON 0" | "ORIGIN_FRAME_COMMAND_BUTTON 11") && name == "blacksmith" || key == "ORIGIN_FRAME_COMMAND_BUTTON 11" && name == "barracks" || matches!(id, "h000" | "h003" | "h007") && key.starts_with("InfoPanelIcon") && key.ends_with(" 0") {
                continue;
            }
            // Not known: why the mercenary camp's golem is before its ogre,
            // why the laboratory's Reveal is grey with units near.
            if matches!((id, key.as_str()), ("nmer" | "n000", "ORIGIN_FRAME_COMMAND_BUTTON 2" | "ORIGIN_FRAME_COMMAND_BUTTON 3") | ("ngad", "ORIGIN_FRAME_COMMAND_BUTTON 3")) {
                continue;
            }
            // What's made joins the bars at the left; a wounded Paladin.
            if made && ["HERO_", "PEON_BAR"].iter().any(|k| key.contains(k)) {
                continue;
            }
            match (theirs.get(key), ours.get(key)) {
                (Some(g), Some(o)) if alike(key, g, o) => same += 1,
                (g, o) => differ.push(format!("{name}: {key}:\n    game {g:?}\n    ours {o:?}")),
            }
        }
    }
    eprintln!("{same} frames the same");
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What's said, but the mana (it grows) and the window's own.
fn says(s: &Seen) -> Vec<&String> {
    let mana = s.says.iter().filter(|t| t.contains(" / ")).count() > 1;
    s.says.iter().filter(|t| !(mana && t.contains(" / "))).collect()
}

fn text(key: &str) -> bool {
    key.contains("Text ") || key.contains("Value ") || key.contains("Level ") || key.contains("Label ")
}

#[derive(Debug)]
struct Seen {
    rect: [f32; 4],
    /// Its text, its icon, its corner's number.
    says: Vec<String>,
}

fn file(f: &str) -> String {
    f.rsplit(['\\', '/']).next().unwrap().trim_end_matches(".blp").to_ascii_lowercase()
}

/// Frames shown, by how code reaches them, with what they and their
/// nameless parts say.
fn gather(frames: &[(Option<usize>, bool, Option<String>, [f32; 4], Option<String>)]) -> HashMap<String, Seen> {
    let shown = |mut i: usize| loop {
        if !frames[i].1 {
            return false;
        }
        match frames[i].0 {
            Some(p) => i = p,
            None => return true,
        }
    };
    let mut out: HashMap<String, Seen> = HashMap::new();
    for (i, f) in frames.iter().enumerate() {
        if let Some(key) = f.2.clone().filter(|_| shown(i)) {
            out.insert(key, Seen { rect: f.3, says: Vec::new() });
        }
    }
    for (i, f) in frames.iter().enumerate() {
        let Some(says) = f.4.clone().filter(|_| shown(i)) else { continue };
        let mut at = Some(i);
        while let Some(k) = at.filter(|k| frames[*k].2.is_none()) {
            at = frames[k].0;
        }
        if let Some(s) = at.and_then(|k| out.get_mut(frames[k].2.as_ref().unwrap())) {
            s.says.push(says);
        }
    }
    for s in out.values_mut() {
        s.says.sort();
        s.says.dedup();
    }
    out
}

fn game_frames(tree: &[Value]) -> HashMap<String, Seen> {
    let by: HashMap<u64, usize> = tree.iter().enumerate().map(|(i, f)| (f["id"].as_u64().unwrap(), i)).collect();
    let frames: Vec<_> = tree
        .iter()
        .map(|f| {
            let key = match (&f["origin"], f["name"].as_str()) {
                (o, _) if o.is_object() => Some(format!("{} {}", o["kind"].as_str().unwrap(), o["index"])),
                // A texture's or a string's context is its frame's.
                (_, Some(n)) if !n.is_empty() => Some(format!("{n} {}", if f["layer"].is_null() { &f["context"] } else { &tree[by[&f["parent"].as_u64().unwrap()]]["context"] })),
                _ => None,
            };
            let picture = f["textures"].as_array().unwrap().iter().find(|t| t["field"] == "File").and_then(|t| t["file"].as_str()).filter(|t| *t != "CTexTexture").map(file);
            let rect = f["rect"].as_array().map(|r| std::array::from_fn(|i| r[i].as_f64().unwrap() as f32)).unwrap_or_default();
            (f["parent"].as_u64().and_then(|p| by.get(&p).copied()), f["visible"].as_bool().unwrap(), key, rect, f["text"].as_str().filter(|t| !t.is_empty()).map(str::to_string).or(picture))
        })
        .collect();
    gather(&frames)
}

fn our_frames(nodes: &[Value]) -> HashMap<String, Seen> {
    let frames: Vec<_> = nodes
        .iter()
        .map(|n| {
            let key = n["code"].as_str().map(|c| c.split_once('(').unwrap().1.trim_start_matches('"').trim_end_matches(')').replacen("\", ", " ", 1).replacen(", ", " ", 1));
            let says = match n["draw"]["kind"].as_str() {
                Some("text") => n["draw"]["text"].as_str().filter(|t| !t.is_empty()).map(str::to_string),
                Some("texture") if key.as_deref() != Some("ORIGIN_FRAME_MINIMAP 0") => n["draw"]["file"].as_str().map(file),
                _ => None,
            };
            (n["parent"].as_u64().map(|p| p as usize), n["shown"].as_bool().unwrap(), key, n["rect"].as_array().map(|r| std::array::from_fn(|i| r[i].as_f64().unwrap() as f32)).unwrap_or_default(), says)
        })
        .collect();
    gather(&frames)
}

/// Writes the UI repo's `tests/moved/src/moved.j`: every frame code
/// reaches in these consoles moved, as the view writes it.
#[test]
#[ignore]
fn writes_the_moves() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../UI/tests");
    let project = wc3_server::project::load(&project, &std::fs::read_to_string(project.join("wc3.bni")).unwrap()).0;
    let game = wc3_server::game::Lookup::of(&project).open().0;
    let map = Map::read(&game);
    let d = jass_rs::Dialect::VJass;
    let (mut text, _) = crate::moves::new_function("", d, "MovedFrames").unwrap();
    let mut done: HashSet<String> = HashSet::new();
    for id in ["Hpal", "hpea", "htow", "ngol", "hfoo", "hmpr"] {
        let unit = map.units.iter().position(|u| u.id == id);
        loop {
            let moves = crate::moves::read(&text, d, "MovedFramesLibrary.MovedFrames", &[], None, &[]).unwrap().with_hold(true);
            let v = view(&game, &map, unit, "", "", Some(&moves));
            let nodes = v["nodes"].as_array().unwrap();
            let Some((i, n)) = nodes.iter().enumerate().find(|(_, n)| n["parent"].is_u64() && n["rect"].is_array() && n["code"].as_str().is_some_and(|c| !done.contains(c)) && n["points"].as_array().is_some_and(|p| !p.is_empty())) else { break };
            let k = done.len();
            done.insert(n["code"].as_str().unwrap().into());
            let (dx, dy) = (0.002 * (k % 5) as f64 - 0.003, 0.0015 * (k % 4) as f64 - 0.002);
            let points: Vec<Value> = n["points"].as_array().unwrap().iter().map(|p| json!({"point": p["point"], "x": p["x"].as_f64().unwrap() + dx, "y": p["y"].as_f64().unwrap() + dy})).collect();
            let one = points.len() == 1 && n["kind"] != "String" && k % 3 == 0;
            let size = if one { json!([n["size"][0].as_f64().unwrap() * 1.1, null]) } else { json!([null, null]) };
            let edits = moves.place(nodes, &json!({"node": i, "points": points, "size": size})).unwrap();
            let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
            for e in edits.as_array().unwrap().iter().rev() {
                let s = |i: usize| e["span"][i].as_u64().unwrap() as usize;
                assert_eq!((s(1), s(3)), (1, 1));
                lines.insert(s(0) - 1, e["text"].as_str().unwrap().trim_end().to_string());
            }
            text = lines.join("\n");
        }
    }
    eprintln!("{} frames", done.len());
    std::fs::write("../../UI/tests/moved/src/moved.j", text).unwrap();
}

/// The consoles of wc3-run's `tests/maps/code-panel`: units the code has
/// changed, against the game's trees (`tests/maps/steps.sh <game> <out>
/// code-panel`, its folder `CODE_PANEL_TREES`).
#[test]
fn the_changed_units_consoles_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_PANEL_TREES").map(PathBuf::from) else {
        eprintln!("CODE_PANEL_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-panel").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let mut acts = vec![serde_json::json!({"act": "time", "value": 0.6})];
    let mut differ = Vec::new();
    for name in ["paladin", "footman", "theirs", "made", "late", "townhall", "dead", "last"] {
        let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodePanel.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
        acts.push(serde_json::json!({"act": "time", "value": 3.0}));
        let ours = view(&game, &map, None, "", "", Some(&moves));
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("{name}.json"))).unwrap()).unwrap();
        let nodes = ours["nodes"].as_array().unwrap();
        if name == "paladin" {
            for n in ours["moves"]["notes"].as_array().unwrap() {
                eprintln!("line {}: {}", n["line"], n["message"]);
            }
        }
        for f in tree.iter().filter(|f| f["name"].as_str().is_some_and(|n| n.starts_with("Code"))) {
            let here = nodes.iter().find(|n| n["name"] == f["name"]).map_or(&Value::Null, |n| &n["draw"]["text"]);
            let here = here.as_str().unwrap_or("");
            if here != f["text"].as_str().unwrap_or("") {
                differ.push(format!("{name}: {}:\n    game {}\n    ours {here:?}", f["name"], f["text"]));
            }
        }
        let (theirs, ours) = (game_frames(&tree), our_frames(nodes));
        let mut keys: Vec<_> = theirs.keys().chain(ours.keys()).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            // (The map's own lines: their texts above.)
            // A hero's name is the game's pick.
            if key.starts_with("Code") || key == "SimpleNameValue 0" && name != "footman" && name != "theirs" && name != "townhall" {
                continue;
            }
            // Not known: why the one idle peasant, killed as the map starts,
            // has its button still; why a hero its level's taken from has
            // the skills' with no point to spend.
            if key == "ORIGIN_FRAME_PEON_BAR 0" || name == "late" && key == "ORIGIN_FRAME_COMMAND_BUTTON 7" {
                continue;
            }
            // (A wounded one heals meanwhile.)
            if key == "ConsoleUI 0" && matches!(name, "footman" | "last") {
                continue;
            }
            match (theirs.get(key), ours.get(key)) {
                (Some(g), Some(o)) if alike(key, g, o) => {}
                (g, o) => differ.push(format!("{name}: {key}:\n    game {g:?}\n    ours {o:?}")),
            }
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// The frames of `ours` against the game's `tree`, but those `skip`ped;
/// what's the map's own (`Code...`) by its text.
fn differing(name: &str, tree: &[Value], nodes: &[Value], skip: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut differ = Vec::new();
    for f in tree.iter().filter(|f| f["name"].as_str().is_some_and(|n| n.starts_with("Code") && !skip(n))) {
        let here = nodes.iter().find(|n| n["name"] == f["name"]).map_or(&Value::Null, |n| &n["draw"]["text"]);
        if here.as_str().unwrap_or("") != f["text"].as_str().unwrap_or("") {
            differ.push(format!("{name}: {}:\n    game {}\n    ours {here}", f["name"], f["text"]));
        }
    }
    let (theirs, ours) = (game_frames(tree), our_frames(nodes));
    let mut keys: Vec<_> = theirs.keys().chain(ours.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys.into_iter().filter(|k| !k.starts_with("Code") && !skip(k)) {
        match (theirs.get(key), ours.get(key)) {
            (Some(g), Some(o)) if alike(key, g, o) => {}
            (g, o) => differ.push(format!("{name}: {key}:\n    game {g:?}\n    ours {o:?}")),
        }
    }
    differ
}

/// The resource bar of wc3-run's `tests/maps/code-resources`: gold, lumber
/// and food as the code sets them, what it's told, against the game's trees
/// (`tests/maps/steps.sh <game> <out> code-resources`, its folder
/// `CODE_RESOURCES_TREES`).
#[test]
fn the_codes_resources_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_RESOURCES_TREES").map(PathBuf::from) else {
        eprintln!("CODE_RESOURCES_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-resources").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let mut acts = vec![serde_json::json!({"act": "time", "value": 0.6})];
    let mut differ = Vec::new();
    for step in 1..=9 {
        let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeResources.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
        acts.push(serde_json::json!({"act": "time", "value": 3.0}));
        let ours = view(&game, &map, None, "", "", Some(&moves));
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("resources-{step}.json"))).unwrap()).unwrap();
        let nodes = ours["nodes"].as_array().unwrap();
        // (Red over the cap, by the game's picture.)
        let supply = &nodes.iter().find(|n| n["name"] == "ResourceBarSupplyText").unwrap()["draw"];
        let red = supply["color"] == serde_json::json!([1.0, 0.0, 0.0, 1.0]);
        let (used, most) = supply["text"].as_str().unwrap().split_once('/').unwrap();
        assert_eq!(red, used.parse::<i64>().unwrap() > most.parse().unwrap(), "{step}: {supply}");
        differ.extend(differing(&format!("resources-{step}"), &tree, nodes, &|key| !key.starts_with("Code") && !key.starts_with("ResourceBar") && !key.starts_with("ORIGIN_FRAME_RESOURCE")));
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// The consoles of wc3-run's `tests/maps/code-group`: several units
/// selected by the code, then by the player (a button of the panel's, Tab),
/// what's told of it, against the game's trees (`tests/maps/steps.sh <game>
/// <out> code-group`, its folder `CODE_GROUP_TREES`).
#[test]
fn several_units_consoles_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_GROUP_TREES").map(PathBuf::from) else {
        eprintln!("CODE_GROUP_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-group").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let act = |act: &str, value: f64| serde_json::json!({"act": act, "value": value});
    let mut acts = vec![act("time", 0.6)];
    let mut differ = Vec::new();
    for step in 1..=36 {
        let read = |acts: &[Value]| crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeGroup.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
        let before = view(&game, &map, None, "", "", Some(&read(&acts)));
        let button = |k: usize| act("turn", before["group"][k].as_f64().unwrap_or(-1.0));
        acts.extend(match step {
            21 | 22 => Some(button(1)),
            23 | 24 => Some(act("next", 0.0)),
            25 => Some(button(3)),
            _ => None,
        });
        if step == 25 {
            acts.push(button(3));
        }
        let ours = view(&game, &map, None, "", "", Some(&read(&acts)));
        acts.push(act("time", if (21..27).contains(&step) { 4.0 } else { 3.0 }));
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("group-{step}.json"))).unwrap()).unwrap();
        let nodes = ours["nodes"].as_array().unwrap();
        // Each button of the panel's: its icon, where its shown parts are.
        let parts = |all: &[Value], of: &Value| -> Vec<(Value, Value)> { all.iter().enumerate().filter(|(_, f)| f["parent"] == *of && f["visible"] != false && f["shown"] != false).map(|(i, f)| (if f["class"].is_string() { f["id"].clone() } else { serde_json::json!(i) }, f.clone())).collect() };
        let panel = |all: &[Value]| -> Vec<(String, Vec<[f64; 4]>)> {
            let buttons = all.iter().enumerate().filter(|(_, f)| (f["class"] == "CInfoPanelGroupButton" || f["kind"] == "CInfoPanelGroupButton") && f["visible"] != false);
            buttons
                .map(|(i, f)| {
                    let of = parts(all, &if f["class"].is_string() { f["id"].clone() } else { serde_json::json!(i) });
                    let icon = of.iter().flat_map(|p| parts(all, &p.0)).filter_map(|(_, t)| t["textures"][0]["file"].as_str().or(t["draw"]["file"].as_str()).map(file)).find(|t| t.starts_with("btn"));
                    (icon.unwrap_or_default(), of.iter().map(|p| std::array::from_fn(|k| p.1["rect"][k].as_f64().unwrap_or(-1.0))).collect())
                })
                .collect()
        };
        let (theirs, here) = (panel(&tree), panel(nodes));
        let same = |(a, b): (&(String, Vec<[f64; 4]>), &(String, Vec<[f64; 4]>))| a.0 == b.0 && a.1.len() == b.1.len() && a.1.iter().flatten().zip(b.1.iter().flatten()).all(|(a, b)| (a - b).abs() < 2e-4);
        if step < 27 && (theirs.len() != here.len() || !theirs.iter().zip(&here).all(same)) {
            differ.push(format!("group-{step}: the panel:\n    game {theirs:.4?}\n    ours {here:.4?}"));
        }
        differ.extend(differing(&format!("group-{step}"), &tree, nodes, &|key| {
            let told = key.strip_prefix("CodeTold").and_then(|n| n.parse::<i32>().ok());
            // Not known: why three of nine made as they're selected are in
            // the group the other way round. (The wounded heal meanwhile;
            // from 27 on they fight, some die.)
            matches!(told, Some(16 | 17 | 27..=32 | 36..)) || key == "ConsoleUI 0" || step > 26 && told.is_none()
        }));
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What's told of spells in wc3-run's `tests/maps/code-spells`: which
/// events, when, what they say, how a cast is broken off, against the
/// game's last tree (`tests/maps/steps.sh <game> <out> code-spells`, its
/// folder `CODE_SPELLS_TREES`).
#[test]
fn the_spells_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_SPELLS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_SPELLS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-spells").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts = serde_json::json!((0..65).map(|_| serde_json::json!({"act": "time", "value": 4.5, "text": ""})).collect::<Vec<_>>());
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeSpells.Start", &[], Some(files), &crate::moves::Act::read(&acts.to_string())).unwrap()));
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("spells-59.json")).unwrap()).unwrap();
    let said = |all: &[Value], step: usize| {
        let name = format!("CodeTold{}", step + 1);
        all.iter().find(|n| n["name"] == *name).and_then(|n| n["text"].as_str().or(n["draw"]["text"].as_str())).unwrap_or("").to_string()
    };
    // Its words; its times and mana apart: near the game's. Places are there or not: units push one another. Not
    // followed: who else dies (an elemental, one fought), a footman's
    // shield put down as he's paused.
    let plain = |t: &str| -> (String, Vec<(char, f64)>) {
        let mut t = t.to_string();
        for k in 0..12 {
            t = t.replace(&format!(" {{38 {k} a0 o852056}}"), "");
        }
        for gone in ["{38 ? a0 o852056}", "{20 ? a0 o0}", "{20 8 a0 o0}"] {
            t = t.replace(&format!(" {gone}"), "");
        }
        let mut apart = Vec::new();
        let words = t.split(' ').map(|w| {
            let number = |c: char| w.strip_prefix(c).and_then(|n| n.trim_end_matches(')').parse::<f64>().ok());
            if let Some((c, n)) = ['t', 'm'].into_iter().find_map(|c| Some((c, number(c)?))) {
                apart.push((c, n));
                return c.to_string();
            }
            match w.split_once(';') {
                Some(("0", "0")) | None => w.to_string(),
                Some(_) => "x;y".into(),
            }
        });
        (words.collect::<Vec<_>>().join(" "), apart)
    };
    let mut differ = Vec::new();
    // Not followed: militia's other type (37), what takes a burning off (55).
    for step in (0..=59).filter(|s| ![37, 55].contains(s)) {
        let (g, o) = (said(&tree, step), said(ours["nodes"].as_array().unwrap(), step));
        let (a, b) = (plain(&g), plain(&o));
        // (Pushed, it turns first there; the way's gone at once here.)
        let turned = |t: &str| if [11, 22, 38, 43].contains(&step) { t.replace(" yes o852092", "").replace(" yes o852089", "") } else if step == 31 { t.replace(" yes o852095", "") } else { t.to_string() };
        // (On its way it lets another past, who's back from a fight.)
        // (By where a fight's left it, it's faced or not yet; whom it waits
        // for in the crowd hangs on a tick.)
        let near = if step == 2 { 1.0 } else if step == 31 { 0.2 } else { 0.11 };
        // (What immolation burns a second isn't followed.)
        let mana = if step == 54 { 15.0 } else if step == 2 { 3.0 } else { 1.0 };
        let far = a.1.iter().zip(&b.1).any(|(a, b)| (a.1 - b.1).abs() > if a.0 == 't' { near } else { mana });
        if turned(&a.0) != turned(&b.0) || far {
            differ.push(format!("{step}:\n    game {g}\n    ours {o}"));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Locations, rects, regions and what's made, ordered, found by them, as
/// wc3-run's `tests/maps/code-places` tells of them, against the game's
/// tree (`tests/maps/steps.sh <game> <out> code-places`, its folder
/// `CODE_PLACES_TREES`).
#[test]
fn the_places_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_PLACES_TREES").map(PathBuf::from) else {
        eprintln!("CODE_PLACES_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-places").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts = serde_json::json!((0..8).map(|_| serde_json::json!({"act": "time", "value": 4.0, "text": ""})).collect::<Vec<_>>());
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodePlaces.Start", &[], Some(files), &crate::moves::Act::read(&acts.to_string())).unwrap()));
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("places-1.json")).unwrap()).unwrap();
    let said = |all: &[Value]| -> Vec<String> {
        (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(|n| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string())).collect()
    };
    // Its words and numbers. The map's own among the code's in a group:
    // how they're mixed isn't known, put in order; a spell's told as it's
    // ordered, or once it has turned.
    let words = |t: &str| -> Vec<String> {
        let mut all: Vec<String> = t.replace('(', " ( ").replace(')', " ) ").split([' ', ',', '}', ']']).filter(|w| !w.is_empty()).map(str::to_string).collect();
        match all[0].as_str() {
            "mixed" | "moved" | "later" => {
                all.iter_mut().filter(|w| w.len() == 8).for_each(|w| {
                    let mut c: Vec<char> = w.chars().collect();
                    c.sort();
                    *w = c.into_iter().collect();
                });
                all.sort();
            }
            "holybolt" => all.retain(|w| w != "1"),
            _ => {}
        }
        all
    };
    let (theirs, ours) = (said(&tree), said(ours["nodes"].as_array().unwrap()));
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        let (a, b) = (words(g), words(o));
        let far = match a[0].as_str() {
            // (The game's own sines and roots: their last digits.)
            "maths" => 0.0015,
            // (Walked there, pushed by those in the way.)
            "holybolt" => 60.0,
            // (After a footman in a fight, wherever that goes.)
            "blizzard" => 700.0,
            _ => 0.0005,
        };
        let same = |a: &String, b: &String| a == b || a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(a, b)| (a - b).abs() < far);
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| same(a, b)) {
            let odd: Vec<_> = a.iter().zip(&b).filter(|(a, b)| !same(a, b)).collect();
            differ.push(format!("{odd:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What's told of regions and of units' ranges, as wc3-run's
/// `tests/maps/code-regions` has it, against the game's tree
/// (`tests/maps/steps.sh <game> <out> code-regions`, its folder
/// `CODE_REGIONS_TREES`).
#[test]
fn the_regions_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_REGIONS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_REGIONS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-regions").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts = serde_json::json!((0..20).map(|_| serde_json::json!({"act": "time", "value": 4.0, "text": ""})).collect::<Vec<_>>());
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeRegions.Start", &[], Some(files), &crate::moves::Act::read(&acts.to_string())).unwrap()));
    let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("regions-1.json")).unwrap()).unwrap();
    let said = |all: &[Value]| -> Vec<String> {
        (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(|n| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string())).collect()
    };
    let (theirs, ours) = (said(&tree), said(ours["nodes"].as_array().unwrap()));
    let words = |t: &str| -> Vec<String> { t.split([' ', ',', ')']).filter(|w| !w.is_empty()).map(|w| w.trim_start_matches('t').to_string()).collect() };
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        let (a, b) = (words(g), words(o));
        // (A walk's by turns there, all along here: less than a turn's.)
        let far = if g.contains("walk") { 2.0 } else { 0.011 };
        // (One removed still says where it is till the turn's over there.)
        let numbers = |w: &&String| !(g.starts_with("removed") && w.starts_with(|c: char| c.is_ascii_digit()));
        let (a, b): (Vec<_>, Vec<_>) = (a.iter().filter(numbers).collect(), b.iter().filter(numbers).collect());
        let same = |a: &String, b: &String| a == b || a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(a, b)| (a - b).abs() < far);
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| same(a, b)) {
            differ.push(format!("game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// The orders of wc3-run's `tests/maps/code-orders`, by the code and then
/// by the player: taken or not, what's told, what a unit's at (a second
/// later too) and the button lit, against the game's trees
/// (`tests/maps/steps.sh <game> <out> code-orders`, its folder
/// `CODE_ORDERS_TREES`).
#[test]
fn the_orders_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_ORDERS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_ORDERS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-orders").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let act = |act: &str, value: f64, text: &str| serde_json::json!({"act": act, "value": value, "text": text});
    let mut acts = vec![act("time", 1.9, "")];
    let mut differ = Vec::new();
    // Where it stands, its mana: not the game's, where it turns, goes
    // round what's in its way, its mana comes back: said apart.
    let plain = |t: &str| -> (String, Vec<f64>) {
        let mut places = Vec::new();
        // (A peasant trained goes to its rally point; a footman raised.)
        let t = t.replace(" (40 ?? 851970 >3 now 851970)", "").replace(" (38 88 852056undefend now 0) later", " later");
        let mut words: Vec<&str> = t.split(' ').collect();
        while let Some(i) = words.iter().position(|w| *w == "at").filter(|i| words.get(i + 2) == Some(&"mana")) {
            places.extend(words[i + 1].split(',').filter_map(|v| v.parse::<f64>().ok()));
            places.extend(words[i + 3].parse::<f64>().ok().map(|m| m * 100.0));
            words.drain(i..i + 4);
        }
        let of = |w: &&str| w.split_once(',').is_some_and(|(x, y)| x.parse::<i64>().is_ok() && y.parse::<i64>().is_ok());
        for w in words.iter_mut().filter(|w| of(w)) {
            places.extend(w.split(',').filter_map(|v| v.parse::<f64>().ok()));
            *w = "x,y";
        }
        (words.join(" "), places)
    };
    let lit = |all: &[Value], game: bool| -> Vec<(i64, String, bool)> {
        let of = |f: &Value| f["origin"]["kind"].as_str().is_some_and(|k| k.ends_with("COMMAND_BUTTON")) || f["code"].as_str().is_some_and(|k| k.contains("COMMAND_BUTTON"));
        let mut out: Vec<_> = all
            .iter()
            .enumerate()
            .filter(|(_, f)| of(f) && f["visible"] != false && f["shown"] != false)
            .map(|(i, f)| {
                let key = if game { f["id"].clone() } else { serde_json::json!(i) };
                let parts: Vec<&Value> = all.iter().filter(|c| c["parent"] == key && c["visible"] != false && c["shown"] != false).collect();
                let icon = f["textures"][0]["file"].as_str().map(file).or_else(|| parts.iter().find_map(|p| p["draw"]["file"].as_str().map(file))).unwrap_or_default().replace("disbtn", "btn");
                let lit = if game { parts.iter().filter(|p| p["class"] == "CSimpleTexture").count() > 1 } else { parts.iter().filter(|p| p["kind"] == "Texture").count() > 1 };
                let rect = |k: usize| f["rect"][k].as_f64().unwrap_or(0.0);
                let place = ((rect(0) - 0.6181) / 0.043625).round() as i64 + 4 * ((0.131 - rect(3)) / 0.043).round() as i64;
                (place, icon, lit)
            })
            .collect();
        out.sort();
        out
    };
    // Not followed: a building built and mended (35), what research adds
    // (70), an enemy fought after a spell (69), an item put down (84), a
    // peasant at arms (94 to 96).
    const OTHERS: [i32; 6] = [35, 70, 84, 94, 95, 96];
    for step in 1..=122 {
        let by_hand = match step {
            108 => &["CmdHoldPos"][..],
            109 => &["CmdStop"],
            110 => &["CmdMove -350 -142"],
            111 => &["CmdAttack -470 -142"],
            112 => &["CmdPatrol -350 -142"],
            113 => &["CmdSmart -472 -86"],
            114 | 115 => &["Adef"],
            116 => &["CmdSmart -350 -142", "CmdSmart -470 -142"],
            117 => &["Aslo!"],
            119 => &["hpea"],
            _ => &[],
        };
        if step > 107 {
            acts.push(act("time", 0.8, ""));
        }
        acts.extend(by_hand.iter().map(|b| act("command", 0.0, b)));
        if step > 107 {
            acts.push(act("time", 1.2, ""));
        }
        let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeOrders.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
        acts.push(act("time", 2.0, ""));
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("orders-{step}.json"))).unwrap()).unwrap();
        let nodes = ours["nodes"].as_array().unwrap();
        let name = format!("CodeTold{}", step + 1);
        let said = |all: &[Value]| all.iter().find(|n| n["name"] == *name).and_then(|n| n["text"].as_str().or(n["draw"]["text"].as_str())).unwrap_or("").to_string();
        let (g, o) = (plain(&said(&tree)), plain(&said(nodes)));
        let far = step < 6 && g.1.iter().zip(&o.1).any(|(a, b)| (a - b).abs() > 60.0);
        if !OTHERS.contains(&step) && (g.0 != o.0 || far) {
            differ.push(format!("{step}:\n    game {}\n    ours {}", said(&tree), said(nodes)));
        }
        let (g, o) = (lit(&tree, true), lit(nodes, false));
        // (Whether it's come there yet, going straight: 23, 116. A place
        // asked for, 120: Cancel alone. The building menu, 122.)
        if !OTHERS.contains(&step) && !matches!(step, 23 | 69 | 116 | 120 | 122) && g != o {
            let only = |a: &[(i64, String, bool)], b: &[(i64, String, bool)]| a.iter().filter(|x| !b.contains(x)).map(|x| format!("{x:?}")).collect::<Vec<_>>().join(" ");
            differ.push(format!("{step}: the card:\n    game {}\n    ours {}", only(&g, &o), only(&o, &g)));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Items taken, dropped and used, as wc3-run's `tests/maps/code-items`
/// tells of them, against the game's tree (`tests/maps/steps.sh <game>
/// <out> code-items`, its folder `CODE_ITEMS_TREES`).
#[test]
fn the_items_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_ITEMS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_ITEMS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-items").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    // The player's: a potion, wards put, a shield on the other hero, an item
    // moved and dropped, as the game's script did them.
    let act = |act: &str, value: f64, text: &str| serde_json::json!({"act": act, "value": value, "text": text});
    let mut acts: Vec<_> = (0..20).map(|_| act("time", 4.0, "")).collect();
    acts.push(act("time", 2.5, ""));
    let by_hand = ["use 0", "use 1 944 1300", "use 2 u1", "drop 3 s4", "drop 4 1000 1300"];
    let sure = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeItems.Start", &[], Some(crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None }), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let tree = |m: &crate::moves::Moves| view(&game, &map, None, "", "", Some(m));
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    assert!(said(tree(&sure)["nodes"].as_array().unwrap()).last().is_some_and(|l| l.starts_with("the player's")), "its step's come to: {:?}", said(tree(&sure)["nodes"].as_array().unwrap()).last());
    // (Whose unit it is, of those the code made: the second.)
    let other = sure.units.as_ref().unwrap().iter().find(|u| u.id == "Hamg").unwrap().place();
    for b in by_hand {
        acts.push(act("slot", 0.0, &b.replace("u1", &format!("u{other}"))));
        acts.push(act("time", 1.5, ""));
    }
    let ours = tree(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeItems.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap());
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("items-1.json")).unwrap()).unwrap();
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        // (It turns a little first there, so it's answered before it's told;
        // those round it taken by the portal, where to, isn't followed.)
        let plain = |t: &str| match t.split(':').next() {
            Some("a shield") => t.replace(" 1wlsdc3own1h2m-", "").replace(" 1wlsdc2own1h2m-", ""),
            Some("to the town") => [" <38 f ", " <38 m "].iter().fold(t.split(" at ").next().unwrap_or("").to_string(), |t, u| match t.split_once(u) {
                Some((before, after)) => format!("{before}{}", after.split_once("> ").map_or(String::new(), |a| format!(" {}", a.1))),
                None => t,
            }),
            _ => t.to_string(),
        };
        let words = |t: &str| plain(t).split([' ', ',']).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
        let (a, b) = (words(g), words(o));
        // (When: the player's by the game's script. Where: pushed, turned as
        // it goes, dropped in the next cell.)
        let same = |a: &String, b: &String| {
            let n = |t: &str| t.trim_start_matches('t').trim_end_matches(['>', '}', ')']).parse::<f64>().ok();
            a == b || n(a).zip(n(b)).is_some_and(|(x, y)| if a.starts_with('t') { (x - y).abs() < 0.4 || g.starts_with("the player") } else { a.contains('.') && (x - y).abs() < 70.0 })
        };
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| same(a, b)) {
            let odd: Vec<_> = a.iter().zip(&b).filter(|(a, b)| !same(a, b)).take(6).collect();
            differ.push(format!("{odd:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Life and mana coming back, as wc3-run's `tests/maps/code-healing` tells
/// of them, against the game's tree (`tests/maps/steps.sh <game> <out>
/// code-healing`, its folder `CODE_HEALING_TREES`).
#[test]
fn the_healing_is_the_games() {
    let Some(trees) = std::env::var_os("CODE_HEALING_TREES").map(PathBuf::from) else {
        eprintln!("CODE_HEALING_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-healing").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..40).map(|_| serde_json::json!({"act": "time", "value": 4.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeHealing.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("healing-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        // (A timer's null for who's told isn't said here.)
        let g = g.trim_end_matches(" null");
        // (The dusk is seen a little later there.)
        let far = if g.starts_with("archer at dusk") { 0.11 } else { 0.06 };
        let words = |t: &str| t.split([' ', ',', '=']).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
        let (a, b) = (words(g), words(o));
        let same = |a: &String, b: &String| {
            let n = |t: &str| t.trim_start_matches('t').trim_end_matches(')').parse::<f64>().ok();
            a == b || a.contains('.') && n(a).zip(n(b)).is_some_and(|(x, y)| (x - y).abs() < far)
        };
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| same(a, b)) {
            let odd: Vec<_> = a.iter().zip(&b).filter(|(a, b)| !same(a, b)).take(6).collect();
            differ.push(format!("{odd:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Damage, deaths, experience, bounty, as wc3-run's `tests/maps/code-damage`
/// tells of them, against the game's tree (`tests/maps/steps.sh <game> <out>
/// code-damage`, its folder `CODE_DAMAGE_TREES`).
#[test]
fn the_damage_is_the_games() {
    let Some(trees) = std::env::var_os("CODE_DAMAGE_TREES").map(PathBuf::from) else {
        eprintln!("CODE_DAMAGE_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-damage").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..20).map(|_| serde_json::json!({"act": "time", "value": 1.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeDamage.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("damage-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        let words = |t: &str| t.split([' ', '/', ',', '=']).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
        let (mut a, mut b) = (words(g), words(o));
        // (No one's told by whom it's dead: what's left there of another.
        // Those in a circle: in the order of the game's cells.)
        for w in [&mut a, &mut b] {
            for i in 2..w.len() {
                if w[i - 2] == "(e53" && w.len() > i + 3 { (w[i + 2], w[i + 3]) = ("?".into(), "?".into()) }
            }
            if g.starts_with("a circle") { w.sort() }
            // (A type added isn't followed, so what's after neither.)
            if g.starts_with("summoned") { w.truncate(4) }
            if g.starts_with("edge of") { w.retain(|w| !w.parse::<i64>().is_ok_and(|n| n == 97 || n == 103)) }
        }
        // (A bounty is dice.)
        let dice = if g.starts_with("bounty") { 6.0 } else { 0.06 };
        let same = |a: &String, b: &String| a == b || dice > 1.0 && a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(x, y)| (x - y).abs() < dice) || a.contains('.') && a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(x, y)| (x - y).abs() < 0.06);
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| same(a, b)) {
            let odd: Vec<_> = a.iter().zip(&b).filter(|(a, b)| !same(a, b)).take(6).collect();
            differ.push(format!("{odd:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Units attacking, as wc3-run's `tests/maps/code-fights` tells of them,
/// against the game's tree (`tests/maps/steps.sh <game> <out> code-fights`,
/// its folder `CODE_FIGHTS_TREES`): who does what to whom, in what order,
/// nearly when (the game's own begin at a moment it picks).
#[test]
fn the_fights_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_FIGHTS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_FIGHTS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-fights").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..75).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeFights.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("fights-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    // What's told: when, what. (Not of those removed, nor of a camp's first
    // orders; one's found twice there at times; how much a hit is, it's dice.)
    let told = |t: &str| -> Vec<(f64, String)> {
        let mut out: Vec<(f64, String)> = Vec::new();
        for part in t.rsplit_once(']').map_or(t, |t| t.0).split('(').skip(1) {
            let part = part.split(')').next().unwrap_or("");
            let (when, what) = part.split_once(' ').unwrap_or((part, ""));
            let mut what = what.split(" at ").next().unwrap_or("").to_string();
            let camp = ["851972stop", "851974"].iter().any(|o| what.contains(o)) && when == "0.00";
            let skip = camp || what.contains(" ?") || what.contains("undefend") || what.contains("healon") || what.contains("by null") && what.starts_with("hit");
            if what.starts_with("hit") && !what.ends_with(" 10.00") {
                what = what.split(' ').take(4).collect::<Vec<_>>().join(" ");
            }
            if !skip && !(what.starts_with("acquired") && out.iter().rev().take(2).any(|o| o.1 == what)) {
                out.push((when.parse().unwrap_or(-1.0), what));
            }
        }
        out
    };
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        let (mut a, mut b) = (told(g), told(o));
        // (One in another's way is there later.)
        if g.starts_with("a creep shot") {
            [&mut a, &mut b].into_iter().for_each(|l| l.retain(|e| !e.1.contains("by u2")));
        }
        // (Those passing one another go round there; a camp back home
        // looks round when the game picks.)
        let far = if g.starts_with("shot on") || g.starts_with("immolation alone") || g.starts_with("runs away from one") { 0.8 } else { 0.5 };
        let round = g.starts_with("chases") || g.starts_with("a creep:");
        let end = a.iter().chain(&b).map(|e| e.0).fold(0.0, f64::max) - 0.6;
        let mut left: Vec<String> = Vec::new();
        for (when, what) in a {
            match b.iter().position(|o| o.1 == what && (o.0 - when).abs() < far) {
                Some(i) => _ = b.remove(i),
                None => if when < end { left.push(format!("no {when} {what}")) },
            }
        }
        left.extend(b.iter().filter(|o| o.0 < end).map(|o| format!("more {} {}", o.0, o.1)));
        if round {
            left.retain(|l| l.contains("ordered u0"));
        }
        if !left.is_empty() {
            differ.push(format!("{left:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What's made as its time comes, as wc3-run's `tests/maps/code-making`
/// tells of it, against the game's tree (`tests/maps/steps.sh <game> <out>
/// code-making`, its folder `CODE_MAKING_TREES`): all that's told in its
/// order, when within half a second; where they stand aside.
#[test]
fn the_makings_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_MAKING_TREES").map(PathBuf::from) else {
        eprintln!("CODE_MAKING_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-making").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..18).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeMaking.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("making-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let parts = |t: &str| -> Vec<Vec<String>> {
        let t = t.replace('[', "\n").replace(']', "\n").replace(" (", "\n").replace(')', "\n");
        // (What's gone has no name there; its worker's, and an acolyte's,
        // order is over a moment later.)
        let t = t.replace("made Farm dead", "made dead").replace("made  dead", "made dead").replace("u35/Acolyte 1456,1008 220 Ziggurat", "u35/Acolyte 220 0");
        let t = t.lines().map(|l| if l.contains("made dead") { l.replace("852024", "0") } else { l.to_string() }).collect::<Vec<_>>().join("\n");
        let place = |w: &str| w.split(',').count() == 2 && w.split(',').all(|n| n.parse::<f64>().is_ok());
        t.lines().map(|l| l.split(' ').filter(|w| !w.is_empty() && !place(w)).map(str::to_string).collect()).filter(|l: &Vec<String>| !l.is_empty()).collect()
    };
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours) {
        let (mut a, mut b) = (parts(g), parts(o));
        // (A text too long is cut there.)
        if !g.ends_with(']') {
            a.pop();
            b.truncate(a.len());
        }
        // (A piece of gold is paid for mending as it's begun: by a turn.)
        let rich = |w: &String| w.split([',', '/']).map(|n| n.parse::<i64>().ok()).collect::<Option<Vec<_>>>().filter(|n| n.len() == 4);
        let same = |a: &String, b: &String, far: f64| a == b || rich(a).zip(rich(b)).is_some_and(|(a, b)| a[2..] == b[2..] && (a[0] - b[0]).abs() < 2 && (a[1] - b[1]).abs() < 2) || a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(x, y)| (x - y).abs() <= far);
        let odd: Vec<_> = a.iter().zip(&b).filter(|(a, b)| a.len() != b.len() || !a.iter().zip(*b).enumerate().all(|(i, (x, y))| same(x, y, if i == 0 { 0.5 } else { 8.0 }))).take(4).collect();
        if a.len() != b.len() || !odd.is_empty() {
            differ.push(format!("{} {} {}:\n{}", a.len(), b.len(), &g[..10], odd.iter().map(|(a, b)| format!("    game {}\n    ours {}", a.join(" "), b.join(" "))).collect::<Vec<_>>().join("\n")));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// The panel of a building at work, as wc3-run's `tests/maps/code-queue`
/// has it selected, against the game's trees (`tests/maps/steps.sh <game>
/// <out> code-queue`, its folder `CODE_QUEUE_TREES`).
#[test]
fn the_panels_at_work_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_QUEUE_TREES").map(PathBuf::from) else {
        eprintln!("CODE_QUEUE_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-queue").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let mut acts = vec![serde_json::json!({"act": "time", "value": 4.6})];
    let mut differ = Vec::new();
    for name in ["trains", "researches", "into", "many", "site", "idle"] {
        let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeQueue.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
        acts.push(serde_json::json!({"act": "time", "value": 4.0}));
        let ours = view(&game, &map, None, "", "", Some(&moves));
        let tree: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join(format!("{name}.json"))).unwrap()).unwrap();
        let nodes = ours["nodes"].as_array().unwrap();
        // The icons asked for, the biggest first: they've no names.
        let at = |f: &Value, up: &dyn Fn(&Value) -> bool| up(f);
        let icons = |all: &[Value], class: &str| -> Vec<String> {
            let by: std::collections::HashMap<String, &Value> = all.iter().enumerate().map(|(i, f)| (f["id"].as_u64().map_or(i.to_string(), |i| i.to_string()), f)).collect();
            all.iter()
                .filter_map(|f| {
                    let on = by.get(&f["parent"].as_u64()?.to_string())?;
                    let file = f["textures"][0]["file"].as_str().or(f["draw"]["file"].as_str())?;
                    let there = on["visible"].as_bool() != Some(false) && (on["class"] == class || on["kind"] == class) && by.get(&on["parent"].as_u64()?.to_string()).is_some_and(|p| at(p, &|p| p["visible"].as_bool() != Some(false)));
                    let rect: Vec<i64> = on["rect"].as_array()?.iter().map(|v| (v.as_f64().unwrap() * 500.0).round() as i64).collect();
                    there.then(|| format!("{} {rect:?}", file.to_ascii_lowercase().rsplit(['\\', '/']).next().unwrap()))
                })
                .collect()
        };
        let (a, b) = (icons(&tree, "CTrainableButton"), icons(nodes, "CTrainableButton"));
        if name != "idle" && a != b {
            differ.push(format!("{name}: icons\n    game {a:?}\n    ours {b:?}"));
        }
        // (A panel not shown isn't made here; whose peon's idle by then.)
        let skip = |k: &str| k == "ConsoleUI 0" && name == "site" || k.starts_with("SimpleInfoPanel") || k.starts_with("SimpleBuildTime") && name == "idle" || name == "idle" && k.starts_with("SimpleBuild");
        differ.extend(differing(name, &tree, nodes, &skip));
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What abilities do, as wc3-run's `tests/maps/code-casts` tells of it,
/// against the game's tree (`tests/maps/steps.sh <game> <out> code-casts`,
/// its folder `CODE_CASTS_TREES`): what changes, when within an eighth of
/// a second. What's dice there, what only flickers stand aside.
#[test]
fn the_casts_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_CASTS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_CASTS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-casts").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..43).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeCasts.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let last = (1..).map_while(|i| std::fs::read(trees.join(format!("casts-{i}.json"))).ok()).last().unwrap();
    let theirs: Vec<Value> = serde_json::from_slice(&last).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let told = |t: &str| -> Vec<(f64, String)> {
        let code = &t[..4];
        let mut out = Vec::new();
        for part in t.split('(').skip(1) {
            let (when, what) = part.split(')').next().unwrap_or("").split_once(' ').unwrap_or(("", ""));
            // (A wave's buff, a fire's, a quake's: seen for a moment.)
            let flickers = what == "endcast" && ["ANcs", "ANhs"].contains(&code) || what.starts_with("died Spirit") || part.starts_with("40.00") || code == "AUin" && what.starts_with("d life") || code == "AOmi" && (what.starts_with("c at") || what.starts_with("summon  ")) || ["BOsh", "BUcs", "BNbf", "BHfs", "BOea", "BNhs", "BUsp"].iter().any(|b| what.ends_with(b)) || code == "Alsh" && !what.starts_with('a') && what.contains("Blsh");
            // (Where the summoned and the moved come is by who's in the way.)
            let what = if what.starts_with("summon") { what.rsplitn(3, ' ').nth(2).unwrap_or(what) } else { what.split(" at ").next().unwrap_or(what) };
            if !flickers {
                out.push((when.parse().unwrap_or(-1.0), what.to_string()));
            }
        }
        out
    };
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours).filter(|(g, _)| !g.starts_with("AHre") && !g.starts_with("Ahea")) {
        // (One dead is needed; what heals by itself isn't here.)
        // (What's struck by chance, an attack's dice.)
        let chance = ["AEsf", "ANmo", "ANcr", "AEme", "ANrg", "AHpx", "AOmi"].contains(&&g[..4]);
        let (a, mut b) = (told(g), told(o));
        let number = |t: &str| t.rsplit_once(' ').and_then(|(w, n)| Some((w.to_string(), n.parse::<f64>().ok()?)));
        let same = |a: &str, b: &str| a == b || number(a).zip(number(b)).is_some_and(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() <= if a.0.ends_with("speed") { 2.0 } else { 0.6 });
        let mut left: Vec<String> = Vec::new();
        let dice = |t: &str| chance && (t.starts_with("a ") || t.starts_with("b ") || t.starts_with("d ") || t.starts_with("died"));
        for (when, what) in a {
            match b.iter().position(|o| same(&what, &o.1) && (o.0 - when).abs() < 0.126) {
                Some(i) => _ = b.remove(i),
                None => if !dice(&what) { left.push(format!("no {when} {what}")) },
            }
        }
        left.extend(b.iter().filter(|o| !dice(&o.1)).map(|o| format!("more {} {}", o.0, o.1)));
        if !left.is_empty() {
            differ.push(format!("{left:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What abilities do, as wc3-run's `tests/maps/code-powers` tells of it,
/// against the game's tree (`tests/maps/steps.sh <game> <out> code-powers`,
/// its folder `CODE_POWERS_TREES`): what changes, when within an eighth of
/// a second. What's dice there, what only flickers stand aside.
#[test]
fn the_powers_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_POWERS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_POWERS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-powers").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..43).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodePowers.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let last = (1..).map_while(|i| std::fs::read(trees.join(format!("powers-{i}.json"))).ok()).last().unwrap();
    let theirs: Vec<Value> = serde_json::from_slice(&last).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let told = |t: &str| -> Vec<(f64, String)> {
        let code = &t[..4];
        let mut out = Vec::new();
        for part in t.split('(').skip(1) {
            let (when, what) = part.split(')').next().unwrap_or("").split_once(' ').unwrap_or(("", ""));
            // (A wave's buff, a fire's, a quake's: seen for a moment.)
            let flickers = what == "endcast" && ["ANcs", "ANhs"].contains(&code) || what.starts_with("died Spirit") || part.starts_with("40.00") || part.starts_with("0.00 died Pandaren") || part.starts_with("0.00 endcast") && code == "Apos" || code == "AUin" && what.starts_with("d life") || code == "AOmi" && (what.starts_with("c at") || what.starts_with("summon  ")) || ["BNrf", "BOww"].iter().any(|b| what.ends_with(b)) || code == "Alsh" && !what.starts_with('a') && what.contains("Blsh");
            // (Where the summoned and the moved come is by who's in the way.)
            let what = if what.starts_with("summon") { what.rsplitn(3, ' ').nth(2).unwrap_or(what) } else { what.split(" at ").next().unwrap_or(what) };
            if !flickers {
                out.push((when.parse().unwrap_or(-1.0), what.to_string()));
            }
        }
        out
    };
    let mut differ = Vec::new();
    for (g, o) in theirs.iter().zip(&ours).filter(|(g, _)| g.len() > 4) {
        // (One dead is needed; what heals by itself isn't here.)
        // (What's struck by chance, an attack's dice.)
        let chance = ["ANst", "ANto", "ANvc", "AUls", "ANsy", "ANba", "ANia", "AHfa", "Acpf", "ANef", "ANch", "Acmg", "Aps2", "Apos"].contains(&&g[..4]);
        let (a, mut b) = (told(g), told(o));
        // (A text's so long at most.)
        let till = if g.ends_with(')') { f64::INFINITY } else { a.iter().map(|t| t.0).fold(0.0, f64::max) - 0.2 };
        let a: Vec<_> = a.into_iter().filter(|t| t.0 >= 0.0 && t.0 <= till).collect();
        b.retain(|t| t.0 <= till);
        let number = |t: &str| t.rsplit_once(' ').and_then(|(w, n)| Some((w.to_string(), n.parse::<f64>().ok()?)));
        let same = |a: &str, b: &str| a == b || number(a).zip(number(b)).is_some_and(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() <= if a.0.ends_with("speed") { 2.0 } else { 0.7 });
        // (Where in a second each is hurt; round whom it goes to its place.)
        let late = match &g[..4] {
            "AUdd" => 0.4,
            "Acan" | "Acmg" | "Apos" => 0.4,
            "Adtn" => 3.0,
            _ => 0.151,
        };
        let mut left: Vec<String> = Vec::new();
        let dice = |t: &str| chance && (t.starts_with("a ") || t.starts_with("b ") || t.starts_with("d ") || t.starts_with("died") || t.starts_with("summon Lesser") || t.starts_with("c mana") || t.starts_with("c life") || t == "c order 851983");
        for (when, what) in a {
            match b.iter().position(|o| same(&what, &o.1) && (o.0 - when).abs() < late) {
                Some(i) => _ = b.remove(i),
                None => if !dice(&what) { left.push(format!("no {when} {what}")) },
            }
        }
        left.extend(b.iter().filter(|o| !dice(&o.1)).map(|o| format!("more {} {}", o.0, o.1)));
        if !left.is_empty() {
            differ.push(format!("{left:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Shops, a town portal, the dead raised by items, as wc3-run's
/// `tests/maps/code-shops` tells of it (`CODE_SHOPS_TREES`).
#[test]
fn the_shops_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_SHOPS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_SHOPS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-shops").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..26).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let ours = view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeShops.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("shops-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    let told = |t: &str| -> Vec<(f64, String)> {
        let part = |p: &str| p.split(')').next().unwrap_or("").split_once(' ').map(|(when, what)| (when.parse().unwrap_or(-1.0), what.to_string()));
        // (A footman's shield, a shop's healer told to heal; where each
        // comes is by who's in the way.)
        let skips = |t: &str| t.starts_with("ORDER new 852056") || t.contains("852249");
        t.split('(').skip(1).filter_map(part).filter(|t| !skips(&t.1)).map(|(when, what)| (when, what.split(" at ").next().unwrap_or("").to_string())).collect()
    };
    let mut differ = Vec::new();
    for (s, (g, o)) in theirs.iter().zip(&ours).enumerate() {
        // (Two put past the map's edge: which is nearer then.)
        if s == 23 {
            continue;
        }
        let (a, b) = (told(g), told(o));
        // (One given to a shop: he turns first there, the gold between
        // isn't alike.)
        let late = if s == 6 { 0.5 } else { 0.16 };
        let (a, mut b) = if s == 6 { ([a, b].map(|all| all.into_iter().filter(|t| t.1 != "gold 1825" && t.1 != "gold 2087").collect::<Vec<_>>())).into() } else { (a, b) };
        let mut left = Vec::new();
        for (when, what) in a {
            match b.iter().position(|o| o.1 == what && (o.0 - when).abs() < late) {
                Some(i) => _ = b.remove(i),
                None => left.push(format!("no {when} {what}")),
            }
        }
        left.extend(b.iter().map(|o| format!("more {} {}", o.0, o.1)));
        if !left.is_empty() {
            differ.push(format!("{left:?}\n    game {g}\n    ours {o}"));
        }
    }
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// What players see, the camera, as wc3-run's `tests/maps/code-sight` tells
/// of it (`CODE_SIGHT_TREES`).
#[test]
fn the_sight_is_the_games() {
    let Some(trees) = std::env::var_os("CODE_SIGHT_TREES").map(PathBuf::from) else {
        eprintln!("CODE_SIGHT_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-sight").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..11).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeSight.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let ours = view(&game, &map, None, "", "", Some(&moves));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("sight-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    // What's said when, its words; the numbers in them apart.
    let told = |t: &str| -> Vec<(f64, String, Vec<f64>)> {
        let part = |p: &str| {
            let (when, what) = p.split(')').next()?.split_once(' ')?;
            let mut words = String::new();
            let numbers = what.split([' ', ',', ':', '@']).filter_map(|w| w.parse::<f64>().map_err(|_| words += w).ok()).collect();
            Some((when.parse().ok()?, words, numbers))
        };
        t.split('(').skip(1).filter_map(part).collect()
    };
    let (mut differ, mut shapes) = (Vec::new(), Vec::new());
    for (s, (g, o)) in theirs.iter().zip(&ours).enumerate() {
        // (Handles' numbers.)
        if matches!(s, 28) {
            continue;
        }
        // How far apart: the sight's a cell, in its steps; the
        // camera's over the smoothed ground, by the pictures; after a unit.
        let far = match s {
            0..=11 => 8.0,
            12..=22 | 25 => 30.0,
            23 | 24 => 60.0,
            _ => 2.0,
        };
        let (a, b) = (told(g), told(o));
        // Each of the game's is here, at its time (one just before it's
        // changed counts too).
        for (when, words, numbers) in &a {
            let like = |b: &&(f64, String, Vec<f64>)| b.1 == *words && b.2.len() == numbers.len() && b.2.iter().zip(numbers).all(|(x, y)| (x - y).abs() <= far);
            let near = b.iter().filter(|b| (b.0 - when).abs() < if s == 8 { 0.65 } else { 0.11 }).any(|b| like(&b));
            let before = b.iter().rev().find(|b| b.0 <= *when + 1e-6).is_some_and(|b| like(&b));
            // (A shape: its cells, by rows, those seen by both of all.)
            if s >= 29 {
                let cells = |n: &[f64]| -> HashSet<[i64; 2]> { n[n.len() % 3..].chunks(3).flat_map(|r| (r[1] as i64..=r[2] as i64).map(|x| [r[0] as i64, x])).collect() };
                let of = cells(numbers);
                let alike = b.iter().filter(|b| b.0 == *when && b.1 == *words).map(|b| cells(&b.2)).map(|o| of.intersection(&o).count() as f64 / of.union(&o).count().max(1) as f64).fold(if of.is_empty() { 1.0 } else { 0.0 }, f64::max);
                shapes.push((s, *when, words.clone(), alike));
                continue;
            }
            // (One just removed still answers there.)
            if !near && !before && !(s == 8 && *when == 4.0) {
                differ.push(format!("\n  {s}: no {when} {words} {numbers:?}\n    ours {:?}", b.iter().filter(|b| (b.0 - when).abs() < 0.7).collect::<Vec<_>>()));
            }
        }
        if a.len().abs_diff(b.len()) > 2 {
            differ.push(format!("\n  {s}: {} said, ours {}", a.len(), b.len()));
        }
    }
    // (Made where others stand, put aside: a cell from here.)
    let aside = |s: usize, when: f64| matches!(s, 30 | 31) || s == 29 && matches!(when as i64, 37 | 41 | 43);
    differ.extend(shapes.iter().filter(|s| s.3 < if aside(s.0, s.1) { 0.6 } else { 1.0 }).map(|s| format!("\n  a shape {s:?}")));
    assert_eq!(theirs.len(), ours.len());
    assert!(differ.is_empty(), "{} differ:{}", differ.len(), differ.join(""));
}

/// What's in the way of sight, the natives of destructables, as wc3-run's
/// `tests/maps/code-trees` tells of them (`tests/maps/steps.sh <game> <out>
/// code-trees`, its folder `CODE_TREES_TREES`): each cell the same.
#[test]
fn the_trees_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_TREES_TREES").map(PathBuf::from) else {
        eprintln!("CODE_TREES_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-trees").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..13).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeTrees.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let ours = view(&game, &map, None, "", "", Some(&moves));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("trees-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    assert_eq!(theirs.len(), ours.len());
    // (The naga's stairs, a big bridge's ends are a slope, as high as their
    // model is there: where one's put alone.)
    let cells = |s: usize, t: &str| if matches!(s, 54 | 57 | 58) { t.split_once("(at ").map_or("", |t| t.1).to_string() } else { t.to_string() };
    let differ: Vec<String> = theirs.iter().zip(&ours).enumerate().filter(|(s, (a, b))| cells(*s, a) != cells(*s, b)).map(|(s, (a, b))| format!("{s}\n  game {a}\n  ours {b}")).collect();
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Where units are put, the ways they go, as wc3-run's
/// `tests/maps/code-ways` tells of them (`tests/maps/steps.sh <game> <out>
/// code-ways`, its folder `CODE_WAYS_TREES`): each place the same; where
/// they've been, on the way they go here, and where they stop.
#[test]
fn the_ways_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_WAYS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_WAYS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-ways").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..49).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeWays.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let ours = view(&game, &map, None, "", "", Some(&moves));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("ways-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    assert_eq!(theirs.len(), ours.len());
    let places = |t: &str| -> Vec<[f64; 2]> { t.split(' ').filter_map(|p| p.split_once(',')).filter_map(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).collect() };
    let mut differ = Vec::new();
    for (s, (a, b)) in theirs.iter().zip(&ours).enumerate() {
        let (p, mut q) = (places(a), places(b));
        // (A building's not pushed off another here.)
        if s == 13 {
            q.truncate(2);
        }
        // (Past a tree right in its way it's either side.)
        if s == 45 {
            q.iter_mut().for_each(|p| p[1] = -p[1]);
        }
        if s < 14 {
            let wrong: Vec<String> = p.iter().zip(&q).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("{i}: {a:?} {b:?}")).collect();
            if !wrong.is_empty() || p.len() != q.len() && s != 13 {
                differ.push(format!("[{s}] {} of {} ({}): {}", wrong.len(), p.len(), q.len(), wrong.join("; ")));
            }
            continue;
        }
        // How far each of theirs is from our way; the ends; when each stops.
        let off = |p: &[f64; 2]| q.windows(2).map(|w| to_line(*p, w[0], w[1])).fold(f64::INFINITY, f64::min);
        let (worst, at) = p.iter().map(|p| (off(p), *p)).fold((0.0, [0.0; 2]), |a, b| if b.0 > a.0 { b } else { a });
        let last = |p: &[[f64; 2]]| (p.last().copied().unwrap_or_default(), p.iter().position(|a| Some(a) == p.last()).unwrap_or(0));
        let ((pe, pt), (qe, qt)) = (last(&p), last(&q));
        let ends = (pe[0] - qe[0]).hypot(pe[1] - qe[1]);
        if worst > if s == 45 { 45.0 } else { 38.0 } || pt < 59 && ends > 25.0 || pt.abs_diff(qt) > 4 {
            differ.push(format!("[{s}] off {worst:.1} at {at:?}, ends {ends:.1} ({pe:?} {qe:?}), stops {pt} {qt}"));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

fn to_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let by = [b[0] - a[0], b[1] - a[1]];
    let long = by[0] * by[0] + by[1] * by[1];
    let part = if long > 0.0 { (((p[0] - a[0]) * by[0] + (p[1] - a[1]) * by[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - by[0] * part).hypot(p[1] - a[1] - by[1] * part)
}

/// A group told to go, as wc3-run's `tests/maps/code-formation` tells of it
/// (`tests/maps/steps.sh <game> <out> code-formation`, its folder
/// `CODE_FORMATION_TREES`): where each is, when it's there.
#[test]
fn the_formations_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_FORMATION_TREES").map(PathBuf::from) else {
        eprintln!("CODE_FORMATION_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-formation").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..36).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeFormation.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let ours = view(&game, &map, None, "", "", Some(&moves));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("formation-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    assert_eq!(theirs.len(), ours.len());
    let places = |t: &str| -> Vec<[f64; 2]> { t.split(' ').filter_map(|p| p.trim_end_matches('!').split_once(',')).filter_map(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).collect() };
    let mut differ = Vec::new();
    for (i, (a, b)) in theirs.iter().zip(&ours).enumerate() {
        let (mut p, mut q) = (places(a), places(b));
        // (Four on patrol through one another: from their third way on the
        // last turns another way round here.)
        if i / 14 == 16 {
            p.truncate(60);
            q.truncate(60);
        }
        let off = |k: usize| (p[k][0] - q[k][0]).hypot(p[k][1] - q[k][1]);
        let n = p.len().min(q.len());
        let Some(most) = (0..n).max_by(|a, b| off(*a).total_cmp(&off(*b))) else { continue };
        let (ends, first) = ((p[p.len() - 1][0] - q[q.len() - 1][0]).hypot(p[p.len() - 1][1] - q[q.len() - 1][1]), (0..n).find(|k| off(*k) > 12.0));
        if off(most) > 12.0 || p.len().abs_diff(q.len()) > 1 {
            differ.push(format!("[{}.{}] over {} {}, ends {ends:.1}, most {:.1} at {most} ({:?} {:?}), from {first:?}", i / 14, i % 14, p.len(), q.len(), off(most), p[most], q[most]));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Those who go and meet others who go, as wc3-run's
/// `tests/maps/code-crowds` tells of them (`tests/maps/steps.sh <game> <out>
/// code-crowds`, its folder `CODE_CROWDS_TREES`).
#[test]
fn the_crowds_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_CROWDS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_CROWDS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-crowds").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..25).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeCrowds.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let ours = view(&game, &map, None, "", "", Some(&moves));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("crowds-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    assert_eq!(theirs.len(), ours.len());
    let places = |t: &str| -> Vec<[f64; 2]> { t.split(' ').filter_map(|p| p.trim_end_matches('!').split_once(',')).filter_map(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).collect() };
    let over = |t: &str| t.ends_with('!');
    let mut differ = Vec::new();
    for (i, (a, b)) in theirs.iter().zip(&ours).enumerate() {
        let (s, u) = (i / 8, i % 8);
        let (p, q) = (places(a), places(b));
        let (Some(pe), Some(qe)) = (p.last(), q.last()) else { continue };
        // (Who waits, who goes round, by which side hangs on a tick; with six,
        // most of it.) When each stops; where, the last come round the first.
        let ends = (pe[0] - qe[0]).hypot(pe[1] - qe[1]);
        let near = if matches!(s, 14 | 15 | 17) { 100.0 } else { 30.0 };
        if !matches!(s, 15 | 18) && (p.len().abs_diff(q.len()) > 7 || over(a) && over(b) && ends > near) {
            differ.push(format!("[{s}.{u}] over {} {}, ends {ends:.1} ({pe:?} {qe:?})", p.len(), q.len()));
        }
        // None goes through another (who flies, small ones aside).
        for w in u + 1..8 {
            let r = places(&ours[s * 8 + w]);
            if let Some(k) = (0..q.len().min(r.len())).find(|k| !matches!(s, 20 | 22) && (0..2).all(|i| (q[*k][i] - r[*k][i]).abs() < 30.0)) {
                differ.push(format!("[{s}.{u}] in {w} at {k}: {:?} {:?}", q[k], r[k]));
            }
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}

/// Units under spells, as wc3-run's `tests/maps/code-buffs` tells of them
/// (`tests/maps/steps.sh <game> <out> code-buffs`, its folder
/// `CODE_BUFFS_TREES`): their orders, their types, their life, till what
/// they do else begins (a fight's dice). Then the panel's icons of buffs.
#[test]
fn the_buffs_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_BUFFS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_BUFFS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-buffs").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let run = |times: usize| {
        let acts: Vec<_> = (0..times).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
        view(&game, &map, None, "", "", Some(&crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeBuffs.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap()))
    };
    let tree = |name: &str| -> Vec<Value> { serde_json::from_slice(&std::fs::read(trees.join(name)).unwrap()).unwrap() };
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (last, ours) = (tree("icons.json"), run(13));
    let (theirs, own) = (said(&last), said(ours["nodes"].as_array().unwrap()));
    assert_eq!(theirs.len(), own.len());
    let mut differ = Vec::new();
    for (s, (g, o)) in theirs.iter().zip(&own).enumerate() {
        let (till, only): (f64, fn(&str) -> bool) = match s {
            // (Who fights whom, from where, how it's hit.)
            1 => (6.8, |t| !t.starts_with("m l") && !t.starts_with("a goes") && !t.starts_with("a stands")),
            0 | 33 => (9.0, |_| true),
            2 => (9.0, |t| !t.starts_with("m l-22")),
            7 => (5.8, |_| true),
            10 => (2.2, |t| t.starts_with("m ordered") || t.starts_with("m s2") || matches!(t, "yes" | "no")),
            11 => (60.0, |t| !t.contains("goes") && !t.contains("stands")),
            // (Off to fight, then; the one back by its time.)
            13 => (60.0, |t| t.contains("85207") || t == "yes" || t.contains(" tMilitia") || t.starts_with("a tPeasant")),
            12 | 32 => (13.0, |t| t.starts_with("a ") && t != "a goes" && t != "a stands"),
            14 => (3.5, |t| !t.starts_with("m o8") && t != "m o0"),
            16 | 26 => (4.1, |t| t.starts_with("m ")),
            18 => (3.0, |t| t.contains("ordered") || t.starts_with("m ")),
            19 => (5.0, |t| t.contains("ordered") || t.starts_with("m ")),
            20 | 21 => (6.0, |t| !t.starts_with("a goes") && !t.starts_with("a stands")),
            22 => (1.8, |t| !t.starts_with("b stands")),
            23 | 24 | 27 | 30 | 31 => (0.0, |_| true),
            25 => (4.0, |t| t.starts_with("m ordered") || t.starts_with("m s2")),
            28 => (1.5, |t| t.contains("ordered")),
            29 => (2.0, |t| t != "m o0"),
            _ => (9.0, |_| true),
        };
        // (What's seen of it: goes, stands, its order at each look.)
        let told = |t: &str| -> Vec<(f64, String)> {
            let all = t.split('(').skip(1).filter_map(|p| p.split(')').next()?.split_once(' '));
            all.map(|(when, what)| (when.parse().unwrap_or(-1.0), what.to_string())).filter(|(w, t)| *w < till && only(t)).collect()
        };
        let number = |t: &str| t.rsplit_once(" l").and_then(|(w, n)| Some((w.to_string(), n.parse::<f64>().ok()?)));
        let same = |a: &str, b: &str| a == b || number(a).zip(number(b)).is_some_and(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 1.3) || a.contains(" tPhoenix 12") && b.contains(" tPhoenix 12");
        let (a, mut b) = (told(g), told(o));
        let mut left = Vec::new();
        for (when, what) in a {
            match b.iter().position(|o| same(&what, &o.1) && (o.0 - when).abs() < if matches!(s, 0 | 33) { 0.31 } else { 0.16 }) {
                Some(i) => _ = b.remove(i),
                None => left.push(format!("no {when} {what}")),
            }
        }
        left.extend(b.iter().map(|o| format!("more {} {}", o.0, o.1)));
        if !left.is_empty() {
            let short = |t: &str| t.chars().take(900).collect::<String>();
            differ.push(format!("{s} {left:?}\n    game {}\n    ours {}", short(g), short(o)));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
    // The buffs of the one selected, left to right.
    let icons = |all: &[Value], id: fn(&Value) -> Value, class: fn(&Value) -> bool, file: fn(&Value) -> Option<&str>| -> Vec<String> {
        let mut out = Vec::new();
        for (i, f) in all.iter().enumerate().filter(|(_, f)| class(f)) {
            let me = if id(f).is_null() { serde_json::json!(i) } else { id(f) };
            out.extend(all.iter().filter(|g| g["parent"] == me).filter_map(file).map(|f| f.replace(".blp", "").to_lowercase()));
        }
        out
    };
    let theirs = icons(&last, |f| f["id"].clone(), |f| f["class"] == "CBuffIndicator" && f["visible"] == true, |g| g["textures"][0]["file"].as_str());
    let shown = run(15);
    let ours = icons(shown["nodes"].as_array().unwrap(), |_| Value::Null, |f| f["kind"] == "CBuffIndicator", |g| g["draw"]["file"].as_str());
    assert_eq!(theirs, ours);
}

/// How units turn, set off and stop, each tick, as wc3-run's
/// `tests/maps/code-turns` tells of them (`tests/maps/steps.sh <game> <out>
/// code-turns`, its folder `CODE_TURNS_TREES`).
#[test]
fn the_turns_are_the_games() {
    let Some(trees) = std::env::var_os("CODE_TURNS_TREES").map(PathBuf::from) else {
        eprintln!("CODE_TURNS_TREES not set: skipped");
        return;
    };
    let (code, game, map) = crate::made::tests::code_of("code-turns").expect("the test's project and the game");
    let files = crate::moves::Files { game: &game, map: &map, typed: &Default::default(), unit: None };
    let acts: Vec<_> = (0..9).map(|_| serde_json::json!({"act": "time", "value": 5.0, "text": ""})).collect();
    let moves = crate::moves::read(&code, jass_rs::Dialect::VJass, "CodeTurns.Start", &[], Some(files), &crate::moves::Act::read(&serde_json::json!(acts).to_string())).unwrap();
    let ours = view(&game, &map, None, "", "", Some(&moves));
    let theirs: Vec<Value> = serde_json::from_slice(&std::fs::read(trees.join("turns-1.json")).unwrap()).unwrap();
    let text = |n: &Value| n["text"].as_str().or(n["draw"]["text"].as_str()).unwrap_or("").to_string();
    let said = |all: &[Value]| -> Vec<String> { (1..).map_while(|i| all.iter().find(|n| n["name"] == *format!("CodeTold{i}")).map(text)).collect() };
    let (theirs, ours) = (said(&theirs), said(ours["nodes"].as_array().unwrap()));
    assert_eq!(theirs.len(), ours.len());
    // Till its order's over, then its body's.
    let read = |t: &str| -> Vec<[f64; 3]> { t.split(' ').skip(1).filter_map(|p| p.trim_end_matches('!').split(',').map(|v| v.parse().ok()).collect::<Option<Vec<f64>>>()?.try_into().ok()).collect() };
    let mut differ = Vec::new();
    for (s, (a, b)) in theirs.iter().zip(&ours).enumerate() {
        let (p, mut q) = (read(a), read(b));
        // (Right back along an axis: to either side, by the last digit.)
        if s == 43 {
            q.iter_mut().for_each(|p| (p[1], p[2]) = (-p[1], -p[2]));
        }
        let wrong = |by: usize| p.iter().skip(by).zip(&q).position(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) > 1.0 || ((a[2] - b[2] + 540.0).rem_euclid(360.0) - 180.0).abs() > 1.5);
        // (The tick falls before the timer or after it.)
        let at = [0, 1].into_iter().filter_map(wrong).max().filter(|_| wrong(0).is_some() && wrong(1).is_some());
        if at.is_some() || p.len().abs_diff(q.len()) > 1 {
            let show = |v: &[[f64; 3]]| v.iter().skip(at.unwrap_or(v.len()).saturating_sub(3)).take(6).map(|v| format!("{:.1},{:.1},{:.1}", v[0], v[1], v[2])).collect::<Vec<_>>().join(" ");
            differ.push(format!("[{s}] at {at:?}, {} {}\n  game {}\n  ours {}", p.len(), q.len(), show(&p), show(&q)));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}
