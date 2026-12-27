use super::*;
use crate::testdir::{self, TestDir};

/// Every frame `serve` writes for `input`.
fn answers(root: &Path, input: &[u8]) -> Vec<ServerMsg> {
    let mut out = Vec::new();
    serve(&mut &input[..], &mut out, root).unwrap();
    let mut r = &out[..];
    let mut msgs = Vec::new();
    while let Some((kind, body)) = protocol::read_frame(&mut r).unwrap() {
        msgs.push(ServerMsg::decode(kind, &body).unwrap().unwrap());
    }
    msgs
}

#[test]
fn hello_is_answered_with_the_map_each_time() {
    let dir = TestDir::new("serve");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut input = ClientMsg::Hello.encode();
    // A kind it doesn't know, skipped.
    input.extend_from_slice(&[1, 0, 0, 0, 99, 7]);
    input.extend(ClientMsg::Hello.encode());
    let msgs = answers(dir.path(), &input);
    // Each: the map, its ground, its water, its terrain.
    let kinds: Vec<&str> = msgs
        .iter()
        .map(|m| match m {
            ServerMsg::Map(m) if m.width == 3 => "map",
            ServerMsg::Ground(_) => "ground",
            ServerMsg::Water(_) => "water",
            ServerMsg::Cliffs(_) => "cliffs",
            ServerMsg::Objects(_) => "objects",
            ServerMsg::Overlays(_) => "overlays",
            ServerMsg::Palette(_) => "palette",
            ServerMsg::State(_) => "state",
            ServerMsg::Instances(_) => "instances",
            ServerMsg::ObjectPalette(_) => "objects palette",
            ServerMsg::Sounds(_) => "sounds",
            ServerMsg::Follow(_) => "follow",
            ServerMsg::Light(_) => "light",
            ServerMsg::Sky(..) => "sky",
            ServerMsg::Shades(_) => "shades",
            ServerMsg::Groups(_) => "groups",
            ServerMsg::History { .. } => "history",
            ServerMsg::Symmetry { .. } => "symmetry",
            ServerMsg::Brushes(_) => "brushes",
            ServerMsg::Terrain(t) if t.width == 3 => "terrain",
            _ => "?",
        })
        .collect();
    assert_eq!(kinds, [
        "map", "ground", "water", "cliffs", "terrain", "objects", "instances", "shades", "groups", "overlays", "palette", "objects palette", "sounds", "follow", "light", "sky", "state", "history", "symmetry", "brushes",
        "map", "ground", "water", "cliffs", "terrain", "objects", "instances", "shades", "groups", "overlays", "palette", "objects palette", "sounds", "follow", "light", "sky", "state", "history", "symmetry", "brushes",
    ]);
}

#[test]
fn a_map_that_cant_open_is_an_error_message() {
    let dir = TestDir::new("serve-error");
    let msgs = answers(dir.path(), &ClientMsg::Hello.encode());
    assert!(matches!(&msgs[..], [ServerMsg::Error { message }] if message.contains("wc3.bni")));
}

#[test]
fn a_pick_before_the_map_is_open_meets_nothing() {
    let dir = TestDir::new("serve-pick");
    let msgs = answers(dir.path(), &ClientMsg::Pick { origin: [0.0; 3], dir: [0.0, 0.0, -1.0], helpers: true, after: None, pose: Default::default(), kinds: 15 }.encode());
    assert_eq!(msgs, [ServerMsg::Picked(protocol::PickedMsg::default())]);
}

#[test]
fn each_step_named_in_the_history_by_what_was_done_and_gone_back_to_in_one_go() {
    let dir = TestDir::new("serve-history");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let brush = |tool| edit::Brush { tool, size: 2.0, strength: 1.0, texture: None, cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: edit::Shape::Circle, mask: Vec::new() };
    let down = ([1.0, 0.5, 1000.0], [0.0, 0.0, -1.0]);
    let mut input = ClientMsg::Hello.encode();
    for tool in [edit::Tool::Raise, edit::Tool::CliffUp] {
        input.extend(ClientMsg::Brush { start: true, origin: down.0, dir: down.1, brush: brush(tool) }.encode());
        input.extend(ClientMsg::StrokeEnd.encode());
    }
    input.extend(ClientMsg::HistoryGo { redo: false, steps: 2 }.encode());
    let histories: Vec<(Vec<String>, Vec<String>)> = answers(dir.path(), &input).into_iter().filter_map(|m| if let ServerMsg::History { undo, redo } = m { Some((undo, redo)) } else { None }).collect();
    // Empty at first; each stroke's step named by its tool, the next first.
    assert_eq!(histories.first().unwrap(), &(vec![], vec![]));
    assert!(histories.iter().any(|(u, _)| u == &["Cliff up", "Raise"]), "{histories:?}");
    // Both undone by one click: both redo's.
    assert_eq!(histories.last().unwrap(), &(vec![], vec!["Raise".to_string(), "Cliff up".to_string()]));
}

#[test]
fn a_run_of_strokes_laid_at_once_is_what_they_are_one_by_one_and_shown_once() {
    let dir = TestDir::new("serve-run");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let brush = |tool| edit::Brush { tool, size: 2.0, strength: 1.0, texture: None, cliff: 0, flags: 0, variation: 0, pull: true, again: false, shape: edit::Shape::Circle, mask: Vec::new() };
    let step = |start, tool, x| ClientMsg::Brush { start, origin: [x, 0.5, 1000.0], dir: [0.0, 0.0, -1.0], brush: brush(tool) }.encode();
    let strokes = [step(true, edit::Tool::Raise, 0.0), step(false, edit::Tool::Raise, 1.0), ClientMsg::StrokeEnd.encode(), step(true, edit::Tool::CliffUp, 1.0), ClientMsg::StrokeEnd.encode()];
    let run: Vec<(u8, Vec<u8>)> = strokes.iter().map(|f| protocol::read_frame(&mut &f[..]).unwrap().unwrap()).collect();
    // What the terrain is after them and after an undo; how often it's shown.
    let after = |at_once: bool| {
        let mut e = Editor { root: dir.path().to_path_buf(), session: None };
        e.frame(protocol::kind::HELLO, &[], &mut Vec::new()).unwrap();
        let mut out = Vec::new();
        if at_once { e.frames(&run, &mut out).unwrap() } else { run.iter().for_each(|(k, b)| e.frame(*k, b, &mut out).unwrap()) }
        let mut shown = 0;
        let mut rest = &out[..];
        while let Some((kind, _)) = protocol::read_frame(&mut rest).unwrap() {
            shown += (kind == protocol::kind::TERRAIN) as usize;
        }
        let mut points = vec![e.session.as_ref().unwrap().terrain.points.clone()];
        e.frame(protocol::kind::UNDO, &[], &mut Vec::new()).unwrap();
        points.push(e.session.as_ref().unwrap().terrain.points.clone());
        (points, shown)
    };
    let (one_by_one, at_once) = (after(false), after(true));
    assert_eq!(one_by_one.0, at_once.0);
    assert_ne!(at_once.0[0], at_once.0[1]);
    assert_eq!((one_by_one.1, at_once.1), (3, 1));
}
