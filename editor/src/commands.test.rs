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
    assert_eq!(h["undo"], json!(["doodads and destructables", "doodads and destructables"]), "{h}");
    assert_eq!(ok(&mut s, json!({"do": "undo"}))[0], json!(["doodads and destructables"]));
    assert_eq!(count(&s), 1);
    ok(&mut s, json!({"do": "undo"}));
    assert_eq!(count(&s), 0);
    // Both again at once, then nothing to redo.
    assert_eq!(ok(&mut s, json!({"do": "redo", "steps": 5}))[0].as_array().unwrap().len(), 2);
    assert_eq!(count(&s), 2);
    let (answers, _) = run(&mut s, &json!({"do": "redo"}));
    assert_eq!(answers[0]["error"], "nothing to redo");
}
