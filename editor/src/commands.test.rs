use super::*;
use crate::testdir::{self, TestDir};

fn session(name: &str) -> (TestDir, Session) {
    let dir = TestDir::new(name);
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let s = Session::open(dir.path()).unwrap();
    (dir, s)
}

/// The answers of `commands`, each its `ok` (or panics with its `error`).
fn ok(s: &mut Session, commands: Value) -> Vec<Value> {
    let (answers, _) = run(s, &commands);
    answers.as_array().unwrap().iter().map(|a| a.get("ok").cloned().unwrap_or_else(|| panic!("{a}"))).collect()
}

#[test]
fn things_placed_found_moved_stamped_grouped_and_deleted_by_commands_in_the_games_coordinates() {
    let (dir, mut s) = session("commands");
    // The test terrain: 3 by 2 corners from (-128, -64): x -128 to 128, y -64 to 64.
    let info = &ok(&mut s, json!({"do": "info"}))[0];
    assert_eq!((info["cells"].clone(), info["bounds"]["x1"].clone()), (json!([2, 1]), json!(128.0)));
    let made = ok(&mut s, json!([
        {"do": "place", "kind": "doodad", "id": "LTrc", "x": -64, "y": 0, "facing": 90, "meet": "ignored"},
        {"do": "place", "kind": "unit", "id": "hfoo", "x": 64, "y": 0, "player": 3},
    ]));
    assert_eq!(made, [json!("d0"), json!("u0")]);
    let all = &ok(&mut s, json!({"do": "things"}))[0];
    assert_eq!(all["count"], 2, "{all}");
    let rock = &all["things"].as_array().unwrap().iter().find(|t| t["ref"] == "d0").unwrap().clone();
    assert_eq!((rock["kind"].clone(), rock["x"].clone(), rock["facing"].clone()), (json!("doodad"), json!(-64.0), json!(90.0)));
    // In a box, of a kind.
    assert_eq!(ok(&mut s, json!({"do": "things", "x0": 0, "kind": "unit"}))[0]["things"][0]["player"], 3);
    // Moved together, turned a half around their middle: they change places.
    ok(&mut s, json!({"do": "move", "things": ["d0", "u0"], "turn": 180}));
    let at = |s: &Session| (s.placed.doodads.as_ref().unwrap().doodads[0].placement.x, s.placed.units.as_ref().unwrap().units[0].placement.x);
    let (d, u) = at(&s);
    assert!((d - 64.0).abs() < 1.0 && (u + 64.0).abs() < 1.0, "{d} {u}");
    ok(&mut s, json!({"do": "undo"}));
    assert_eq!(at(&s), (-64.0, 64.0));
    // A refusal said: a ref that isn't there, a tool that isn't.
    let (answers, _) = run(&mut s, &json!([{"do": "delete", "things": ["d9"]}, {"do": "brush", "tool": "dig", "x": 0, "y": 0}, {"do": "fly"}]));
    assert_eq!(answers[0]["error"], "no d9 on the map");
    assert!(answers[1]["error"].as_str().unwrap().starts_with("no tool dig"));
    assert!(answers[2]["error"].as_str().unwrap().starts_with("no command fly"));
    // Stamped turned a quarter: two new ones, by number.
    let stamped = &ok(&mut s, json!({"do": "stamp", "things": ["d0", "u0"], "x": 0, "y": 0, "turn": 90, "meet": "ignored"}))[0];
    assert_eq!(stamped, &json!(["d1", "u1"]));
    // A group of them, listed by it; deleted, the group says so.
    ok(&mut s, json!({"do": "group", "op": "new", "name": "Pair", "things": ["d1", "u1"]}));
    assert_eq!(ok(&mut s, json!({"do": "things", "group": "pair"}))[0]["count"], 2);
    ok(&mut s, json!({"do": "delete", "things": ["d1"]}));
    assert_eq!(ok(&mut s, json!({"do": "info"}))[0]["groups"][0], json!({"name": "Pair", "things": 1, "deleted": 1}));
    // The terrain raised by a brush stroke of two points; saved.
    let before = s.terrain.points.iter().map(|c| c.height as f32).sum::<f32>();
    ok(&mut s, json!({"do": "brush", "tool": "raise", "points": [[-64, 0], [64, 0]], "size": 4}));
    assert!(s.terrain.points.iter().map(|c| c.height as f32).sum::<f32>() > before);
    ok(&mut s, json!({"do": "save"}));
    assert!(!s.state(String::new()).dirty);
    assert!(dir.path().join("map/war3map.doo").exists());
    // A picture: its file, as big as said.
    let p = &ok(&mut s, json!({"do": "picture", "scale": 4}))[0];
    assert_eq!((p["width"].clone(), p["height"].clone()), (json!(12), json!(8)));
    let path = p["path"].as_str().unwrap();
    assert!(std::fs::read(path).unwrap().starts_with(b"\x89PNG"));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_place_and_a_stamp_by_commands_undone_one_undo_each() {
    let (_dir, mut s) = session("commands-undo");
    let count = |s: &Session| s.placed.doodads.as_ref().map_or(0, |d| d.doodads.len());
    // Placed facing a way: one undo still.
    let r = ok(&mut s, json!({"do": "place", "kind": "doodad", "id": "LTrc", "x": -64, "y": 0, "facing": 30, "scale": 2, "meet": "ignored"}))[0].clone();
    ok(&mut s, json!({"do": "stamp", "things": [r], "x": 64, "y": 0, "turn": 90, "meet": "ignored"}));
    assert_eq!(count(&s), 2);
    // The history: two steps, the next first.
    let h = &ok(&mut s, json!({"do": "history"}))[0];
    assert_eq!(h["undo"], json!(["By command: stamp a thing", "By command: place LTrc"]), "{h}");
    assert_eq!(ok(&mut s, json!({"do": "undo"}))[0], json!(["By command: stamp a thing"]));
    assert_eq!(count(&s), 1);
    ok(&mut s, json!({"do": "undo"}));
    assert_eq!(count(&s), 0);
    // Both again at once, then nothing to redo.
    assert_eq!(ok(&mut s, json!({"do": "redo", "steps": 5}))[0].as_array().unwrap().len(), 2);
    assert_eq!(count(&s), 2);
    let (answers, _) = run(&mut s, &json!({"do": "redo"}));
    assert_eq!(answers[0]["error"], "nothing to redo");
}

/// A 9 by 9 corners map from (0, 0): x and y 0 to 1024.
fn square(name: &str) -> (TestDir, Session) {
    let dir = TestDir::new(name);
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let point = w3e_rs::Point { height: 0x2000, water: 0x1F00, flags: 0, variation: 0, layer: 2 };
    let t = w3e_rs::Terrain { version: 11, tileset: b'L', custom_tilesets: 0, ground: vec![parser_rs::bin::Rawcode(*b"Ldrt")], cliffs: vec![parser_rs::bin::Rawcode(*b"CLdi")], width: 9, height: 9, offset_x: 0.0, offset_y: 0.0, points: vec![point; 81] };
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let s = Session::open(dir.path()).unwrap();
    (dir, s)
}

#[test]
fn what_is_done_in_a_symmetry_area_done_again_in_its_mirrors_one_undo_and_kept_beside_wc3_bni() {
    let (dir, mut s) = square("symmetry");
    s.draw();
    // Four quarters over the whole map: the middle lines at 512.
    let areas = ok(&mut s, json!({"do": "symmetry", "op": "new", "name": "Middle", "kind": "quad", "x0": 0, "y0": 0, "x1": 1024, "y1": 1000}))[0].clone();
    assert_eq!(areas[0]["y1"], 1024.0, "on the grid: {areas}");
    assert!(std::fs::read_to_string(dir.path().join("symmetry.bni")).unwrap().contains("[Middle]\nkind=quad\nbox=0 0 8 8\non=1"));
    let at = |s: &Session| -> Vec<(i32, i32, i32)> {
        let mut v: Vec<_> = s.placed.doodads.as_ref().map(|d| d.doodads.iter().map(|d| (d.placement.x.round() as i32, d.placement.y.round() as i32, d.placement.angle.to_degrees().round() as i32)).collect()).unwrap_or_default();
        v.sort();
        v
    };
    // A rock placed facing 30°: its three mirrors, facing as mirrored.
    ok(&mut s, json!({"do": "place", "kind": "doodad", "id": "LTrc", "x": 128, "y": 256, "facing": 30, "meet": "ignored"}));
    assert_eq!(at(&s), [(128, 256, 30), (128, 768, 330), (896, 256, 150), (896, 768, 210)]);
    // One undo takes all four back.
    ok(&mut s, json!({"do": "undo"}));
    assert!(at(&s).is_empty());
    ok(&mut s, json!({"do": "redo"}));
    // Redone as it was made, its facings too (a step of two edits of one file).
    assert_eq!(at(&s), [(128, 256, 30), (128, 768, 330), (896, 256, 150), (896, 768, 210)]);
    ok(&mut s, json!({"do": "undo"}));
    assert!(at(&s).is_empty());
    ok(&mut s, json!({"do": "redo"}));
    // Deleted with its twins.
    let first = s.placed.doodads.as_ref().unwrap().doodads.iter().position(|d| d.placement.x < 200.0 && d.placement.y < 300.0).unwrap();
    let r = format!("d{}", s.placed.doodads.as_ref().unwrap().doodads[first].number);
    ok(&mut s, json!({"do": "delete", "things": [r]}));
    assert!(at(&s).is_empty());
    // On a middle line: no copy of it there.
    s.symmetry_edit(1, 0, "Middle", 0, true, [0, 0, 8, 8]);
    ok(&mut s, json!({"do": "place", "kind": "doodad", "id": "LTrc", "x": 512, "y": 256, "facing": 0, "meet": "ignored"}));
    assert_eq!(at(&s).len(), 1);
    // A brush raised at one side: the other side raised as much.
    let h = |s: &Session, x: usize, y: usize| s.terrain.points[y * 9 + x].height;
    ok(&mut s, json!({"do": "brush", "tool": "raise", "x": 128, "y": 512, "size": 1}));
    assert!(h(&s, 1, 4) > 0x2000);
    assert_eq!(h(&s, 1, 4), h(&s, 7, 4));
    // Off: nothing mirrored.
    ok(&mut s, json!({"do": "symmetry", "op": "set", "area": "Middle", "on": false}));
    ok(&mut s, json!({"do": "place", "kind": "doodad", "id": "LTrc", "x": 128, "y": 128, "meet": "ignored"}));
    assert_eq!(at(&s).len(), 2);
    // Deleted: the file goes with the last one.
    let said = s.symmetry_edit(2, 0, "", 0, false, [0; 4]);
    assert!(matches!(&said[0], ServerMsg::Symmetry { areas, .. } if areas.is_empty()));
    assert!(!dir.path().join("symmetry.bni").exists());
}

#[test]
fn a_brush_saved_beside_wc3_bni_laid_by_its_name_its_settings_given_over_them() {
    let (dir, mut s) = session("brushes");
    let list = ok(&mut s, json!({"do": "brushes", "op": "save", "name": "Hill", "settings": {"tool": "raise", "size": 2, "strength": 1}}))[0].clone();
    assert_eq!(list, json!([{"name": "Hill", "settings": {"tool": "raise", "size": 2.0, "strength": 1.0}}]));
    assert_eq!(std::fs::read_to_string(dir.path().join("brushes.bni")).unwrap(), "[Hill]\ntool=raise\nsize=2\nstrength=1\n", "tool first");
    // Laid by its name; a setting given over its.
    let sum = |s: &Session| s.terrain.points.iter().map(|c| c.height as f32).sum::<f32>();
    let before = sum(&s);
    ok(&mut s, json!({"do": "brush", "saved": "hill", "x": 0, "y": 0}));
    assert!(sum(&s) > before, "raised by its settings");
    let (answers, _) = run(&mut s, &json!({"do": "brush", "saved": "nope", "x": 0, "y": 0}));
    assert!(answers[0]["error"].as_str().unwrap().contains("no brush saved nope"));
    // A placing one isn't a terrain brush; saved again by its name: set.
    ok(&mut s, json!({"do": "brushes", "op": "save", "name": "Rocks", "settings": {"tool": "place", "kind": "doodad", "id": "LTrc"}}));
    let (answers, _) = run(&mut s, &json!({"do": "brush", "saved": "Rocks", "x": 0, "y": 0}));
    assert!(answers[0]["error"].as_str().unwrap().contains("`place` with its kind (doodad) and id (LTrc)"), "{answers}");
    let list = ok(&mut s, json!({"do": "brushes", "op": "save", "name": "HILL", "settings": {"tool": "lower"}}))[0].clone();
    assert_eq!((list[0]["name"].clone(), list[0]["settings"]["tool"].clone(), list.as_array().unwrap().len()), (json!("HILL"), json!("lower"), 2));
    ok(&mut s, json!({"do": "brushes", "op": "delete", "brush": 0}));
    assert_eq!(std::fs::read_to_string(dir.path().join("brushes.bni")).unwrap(), "[Rocks]\ntool=place\nid=LTrc\nkind=doodad\n");
    // Read again on opening.
    let s = Session::open(dir.path()).unwrap();
    assert_eq!(s.brushes[0].get("id"), Some("LTrc"));
}

/// A stroke led through its points: a step each quarter of the brush, no
/// gap between; a refusal says why, not that it's off the map; the cliffs
/// in the picture.
#[test]
fn a_stroke_led_through_its_points_a_refusal_with_its_reason_and_cliffs_in_the_picture() {
    let steps = along(&[(0.0, 0.0), (512.0, 0.0), (512.0, 0.0)], 4.0);
    assert_eq!(steps, [(0.0, 0.0), (128.0, 0.0), (256.0, 0.0), (384.0, 0.0), (512.0, 0.0), (512.0, 0.0)]);
    assert!(steps.iter().all(|p| p.0.is_finite()));
    let state = |m: &str| ServerMsg::State(crate::protocol::StateMsg { message: m.into(), ..Default::default() });
    assert_eq!(refused(&[state("Can't stand here"), state("")]).as_deref(), Some("Can't stand here"));
    let (_dir, mut s) = session("commands-cliffs");
    let (answers, _) = run(&mut s, &json!({"do": "place", "kind": "doodad", "id": "LTrc", "x": 5000, "y": 0}));
    assert!(answers[0]["error"].as_str().unwrap().ends_with("outside the map"), "{answers}");
    let mut p = crate::picture::Picture { width: s.terrain.width * 2, height: s.terrain.height * 2, rgba: vec![200; (s.terrain.width * s.terrain.height * 16) as usize], notes: Vec::new() };
    for c in &mut s.terrain.points {
        c.set_layer_height(2);
    }
    crate::picture::cliffs(&s.terrain, &mut p, 2);
    assert!(p.rgba.iter().all(|v| *v == 200), "flat");
    s.terrain.points[0].set_layer_height(3);
    crate::picture::cliffs(&s.terrain, &mut p, 2);
    let dark = p.rgba.chunks(4).enumerate().filter(|(_, c)| c[0] < 120).map(|(i, _)| (i as u32 % p.width, i as u32 / p.width)).collect::<Vec<_>>();
    let bottom = p.height - 2;
    assert_eq!(dark, [(0, bottom), (1, bottom), (0, bottom + 1), (1, bottom + 1)]);
}

#[test]
fn doodads_placed_by_a_brush_by_command() {
    let (dir, mut s) = session("commands-spread");
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "pathTex"], &["LTlt", "Doodads\\Tree", "1", "One.tga"]]));
    dir.write("map/One.tga", &testdir::tga(1, 1, |_, _| [255; 4]));
    let brush = |more: Value| {
        let mut c = json!({"do": "place", "kind": "destructable", "id": "LTlt", "x": 0, "y": 0, "meet": "ignored"});
        c.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        c
    };
    let made = &ok(&mut s, brush(json!({"size": 2, "shape": "square", "facing": 90, "scale": 2})))[0];
    let made = made.as_array().unwrap().len();
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert!(made > 1 && made == d.len(), "{made}");
    assert!(d.iter().all(|x| x.placement.scale == [2.0; 3]));
    let error = |s: &mut Session, c: Value| run(s, &c).0[0]["error"].as_str().unwrap().to_string();
    assert!(error(&mut s, brush(json!({"size": 9}))).starts_with("no brush size 9"));
    assert!(error(&mut s, brush(json!({"size": 2, "shape": "star"}))).starts_with("no shape star"));
    assert!(error(&mut s, brush(json!({"size": 2, "shape": "mask"}))).contains("missing"));
    assert!(error(&mut s, brush(json!({"size": 2, "shape": "mask", "mask": "..."}))).contains("no cell on"));
    let drawn = ok(&mut s, brush(json!({"size": 2, "shape": "mask", "mask": "#../.#./..."})))[0].as_array().unwrap().len();
    assert_eq!(drawn, 2);
    assert!(error(&mut s, json!({"do": "place", "kind": "unit", "id": "hfoo", "x": 0, "y": 0, "size": 2})).contains("alone"));
}
