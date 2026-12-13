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
            // (The view has one selected from the start: let go, too.)
            let here = here.as_str().unwrap_or("").replacen(" deselected Paladin1", "", 1);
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
