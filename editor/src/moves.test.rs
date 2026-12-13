use super::*;

const CODE: &str = "library L initializer Place

    globals
        constant real LEFT = 0.1
    endglobals

    private function Other takes nothing returns nothing
        call BlzFrameSetVisible(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0), false)
    endfunction

    function Place takes nothing returns nothing
        local integer i = 0
        local framehandle bar = BlzGetFrameByName(\"Bar\", 0)
        call BlzFrameClearAllPoints(bar)
        call BlzFrameSetAbsPoint(bar, FRAMEPOINT_TOPLEFT, 0.2, 0.5)
        loop
            exitwhen i == 2
            call BlzFrameSetPoint(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, i), FRAMEPOINT_TOPLEFT, bar, FRAMEPOINT_TOPLEFT, LEFT * i, -0.02)
            call FrameHold(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, i), FRAME_HOLD_POINTS, true)
            set i = i + 1
        endloop
        if GetLocalPlayer() == Player(0) then
            call BlzFrameSetSize(bar, 1, 1)
        endif
        set bar = null
    endfunction

endlibrary
";

fn nodes() -> Vec<Value> {
    let node = |parent: Option<usize>, kind: &str, code: Value, points: Value, size: [f64; 2]| json!({"parent": parent, "name": null, "kind": kind, "shown": true, "rect": null, "size": size, "points": points, "code": code, "game": if kind == "CCommandButton" { json!(["points", "shown"]) } else { Value::Null }});
    let at = |to: usize, x: f64| json!([{"point": "TOPLEFT", "to": "", "node": to, "toPoint": "TOPLEFT", "x": x, "y": 0.0}]);
    let mut out = vec![
        node(None, "CGameUI", Value::Null, json!([]), [0.0; 2]),
        node(Some(0), "SIMPLEFRAME", json!("BlzGetFrameByName(\"Bar\", 0)"), at(0, 0.0), [0.3, 0.1]),
        node(Some(1), "CCommandButton", json!("BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0)"), at(1, 0.0), [0.04, 0.04]),
        node(Some(1), "CCommandButton", json!("BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 1)"), at(1, 0.05), [0.04, 0.04]),
        node(Some(0), "CMinimap", json!("BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0)"), at(0, 0.6), [0.1, 0.1]),
    ];
    lay(&mut out);
    out
}

pub(crate) fn edited(text: &str, edits: &Value) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    for e in edits.as_array().unwrap().iter().rev() {
        let s = |i: usize| e["span"][i].as_u64().unwrap() as usize;
        let after = lines[s(2) - 1][s(3) - 1..].to_string();
        let before = lines[s(0) - 1][..s(1) - 1].to_string();
        lines.splice(s(0) - 1..s(2), format!("{before}{}{after}", e["text"].as_str().unwrap()).split('\n').map(str::to_string));
    }
    lines.join("\n")
}

fn moved(text: &str, function: &str) -> (Moves, Vec<Value>) {
    let m = Moves { hold: true, ..read(text, Dialect::VJass, function, &[]).unwrap() };
    let mut n = nodes();
    m.apply(&mut n, None);
    (m, n)
}

fn left_top(n: &Value) -> [f64; 2] {
    [0, 3].map(|k| (n["rect"][k].as_f64().unwrap() * 1e4).round() / 1e4)
}

#[test]
fn a_function_is_run() {
    assert_eq!(list(CODE, Dialect::VJass).iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["L.Other", "L.Place"]);
    let (m, n) = moved(CODE, "L.Place");
    assert_eq!(left_top(&n[1]), [0.2, 0.5]);
    assert_eq!(left_top(&n[2]), [0.2, 0.48]);
    assert_eq!(left_top(&n[3]), [0.3, 0.48]);
    // The condition: said, not guessed.
    assert_eq!(m.notes.len(), 1, "{:?}", m.notes);
    assert!(m.notes[0].1.contains("condition"));
    assert_eq!(moved(CODE, "L.Other").1[4]["shown"], false);
}

#[test]
fn a_move_changes_the_call_that_says_it() {
    let (m, n) = moved(CODE, "L.Place");
    let text = edited(CODE, &m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.25, "y": 0.5}]})).unwrap());
    assert!(text.contains("FRAMEPOINT_TOPLEFT, 0.25, 0.5)"), "{text}");
    assert_eq!(text.len(), CODE.len() + 1);
    assert_eq!(left_top(&moved(&text, "L.Place").1[2]), [0.25, 0.48]);
}

#[test]
fn what_no_call_says_alone_is_put_at_the_end() {
    let (m, n) = moved(CODE, "L.Place");
    // A button a loop puts; a frame the function says nothing of.
    let text = edited(CODE, &m.place(&n, &json!({"node": 3, "points": [{"point": "TOPLEFT", "x": 0.2, "y": 0.0}], "size": [0.05, null]})).unwrap());
    let (m, n) = moved(&text, "L.Place");
    assert_eq!(left_top(&n[3]), [0.4, 0.5]);
    assert_eq!(n[3]["size"], json!([0.05, 0.04]));
    let text = edited(&text, &m.place(&n, &json!({"node": 4, "points": [{"point": "TOPLEFT", "x": 0.5, "y": -0.1}]})).unwrap());
    // (Its point's frame has no code: the screen's place.)
    assert!(text.contains("        call BlzFrameClearAllPoints(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0))\n        call BlzFrameSetAbsPoint(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0), FRAMEPOINT_TOPLEFT, 0.5, 0.5)\n    endfunction"), "{text}");
    // Moved again: those calls' numbers; hidden, shown; put back.
    let (m, n) = moved(&text, "L.Place");
    let lines = text.lines().count();
    let text = edited(&text, &m.place(&n, &json!({"node": 4, "points": [{"point": "TOPLEFT", "x": 0.45, "y": 0.5}]})).unwrap());
    assert_eq!(text.lines().count(), lines);
    let (m, n) = moved(&text, "L.Place");
    let text = edited(&text, &m.place(&n, &json!({"node": 4, "visible": false})).unwrap());
    let (m, n) = moved(&text, "L.Place");
    assert_eq!(n[4]["shown"], false);
    let text = edited(&text, &m.place(&n, &json!({"node": 4, "back": true})).unwrap());
    assert!(!text.contains("ORIGIN_FRAME_MINIMAP, 0), FRAMEPOINT") && text.lines().count() == lines - 2, "{text}");
    // A loop's aren't taken away.
    let (m, n) = moved(&text, "L.Place");
    assert!(m.place(&n, &json!({"node": 2, "back": true})).unwrap_err().contains("loop"));
}

#[test]
fn a_function_is_made() {
    let (text, line) = new_function("", Dialect::VJass, "Consoles").unwrap();
    assert!(text.split('\n').nth(line - 1).unwrap().contains("function Consoles takes"));
    assert!(text.contains("initializer Consoles"));
    let (m, n) = moved(&text, "ConsolesLibrary.Consoles");
    let text = edited(&text, &m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.1, "y": -0.2}]})).unwrap());
    assert_eq!(left_top(&moved(&text, "ConsolesLibrary.Consoles").1[1]), [0.1, 0.4], "{text}");
    assert!(new_function(&text, Dialect::VJass, "Consoles").is_err());
    assert!(new_function("", Dialect::VJass, "1x").is_err());
}

#[test]
fn what_the_game_sets_again_is_held() {
    let (text, _) = new_function("", Dialect::VJass, "F").unwrap();
    let f = "FLibrary.F";
    let (m, n) = moved(&text, f);
    let change = json!({"node": 2, "points": [{"point": "TOPLEFT", "x": 0.1, "y": 0.0}]});
    let held = edited(&text, &m.place(&n, &change).unwrap());
    assert!(held.contains("call FrameHold(BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0), FRAME_HOLD_POINTS, true)"), "{held}");
    assert_eq!(left_top(&moved(&held, f).1[2]), [0.1, 0.6]);
    // Not held: the game's place, and said so; moved again: held.
    let free = held.replace("call FrameHold", "// call FrameHold");
    let (m, n) = moved(&free, f);
    assert_eq!((left_top(&n[2]), &n[2]["undone"]), ([0.0, 0.6], &json!(true)));
    let again = edited(&free, &m.place(&n, &json!({"node": 2, "points": [{"point": "TOPLEFT", "x": 0.2, "y": 0.0}]})).unwrap());
    assert_eq!(left_top(&moved(&again, f).1[2]), [0.2, 0.6], "{again}");
    // Hidden: that held too.
    let (m, n) = moved(&again, f);
    assert!(edited(&again, &m.place(&n, &json!({"node": 2, "visible": false})).unwrap()).contains("FRAME_HOLD_VISIBLE, true"));
}

#[test]
fn the_functions_it_calls_are_followed() {
    let code = "library L
    globals
        framehandle array all
    endglobals
    private function At takes framehandle f, real x returns framehandle
        call BlzFrameClearAllPoints(f)
        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, 0.5)
        return f
    endfunction
    function Place takes nothing returns nothing
        set all[0] = At(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0), 0.1)
        set all[1] = At(BlzGetFrameByName(\"Bar\", 0), 0.2)
        call BlzFrameSetSize(all[1], 0.05, 0.05)
    endfunction
endlibrary
";
    let read = |code: &str| moved(code, "L.Place");
    let (m, n) = read(code);
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    assert_eq!([left_top(&n[4]), left_top(&n[1])], [[0.1, 0.5], [0.2, 0.5]]);
    assert_eq!(n[1]["size"], json!([0.05, 0.05]));
    // The number it's given is the one changed, where it's given.
    let text = edited(code, &m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.3, "y": 0.5}]})).unwrap());
    assert!(text.contains(", 0), 0.3)") && text.contains(", 0), 0.1)"), "{text}");
    // One both are put by isn't: a call of its own, at the end.
    let text = edited(code, &m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.2, "y": 0.4}]})).unwrap());
    assert!(text.contains(", x, 0.5)"), "{text}");
    assert_eq!([left_top(&read(&text).1[4]), left_top(&read(&text).1[1])], [[0.1, 0.5], [0.2, 0.4]]);
}

/// A function of another file: its library's own constants, a private one
/// of the name in another not; what's written there isn't changed, what's
/// given here is.
#[test]
fn the_other_files_functions_are_followed() {
    let lib = "library Help\nglobals\n    private constant real X = 0.2\n    private integer n = 0\nendglobals\nprivate function Where takes nothing returns real\n    return X\nendfunction\nfunction At takes framehandle f, real y returns nothing\n    call BlzFrameClearAllPoints(f)\n    call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, Where(), y)\n    set n = n + 1\n    call BlzFrameSetSize(f, n, 0.1)\nendfunction\nendlibrary\n";
    let other = "library Other\nglobals\n    private constant real X = 0.9\nendglobals\nprivate function Place takes framehandle f returns nothing\nendfunction\nendlibrary\n";
    let code = "function Go takes nothing returns nothing\n    local framehandle bar = BlzGetFrameByName(\"Bar\", 0)\n    call At(bar, 0.4)\n    call Place(bar)\nendfunction\n";
    let others = [Code::read("other.j", other, Dialect::VJass), Code::read("help.j", lib, Dialect::VJass)];
    let run = |code: &str| {
        let m = read(code, Dialect::VJass, "Go", &others.iter().collect::<Vec<_>>()).unwrap();
        let mut n = nodes();
        m.apply(&mut n, None);
        (m, n)
    };
    let (m, n) = run(code);
    let near = |v: &Value, want: f64| assert!((v.as_f64().unwrap() - want).abs() < 1e-6, "{v} {want}");
    near(&n[1]["rect"][0], 0.2);
    near(&n[1]["rect"][3], 0.4);
    // Its lines are the call's; what it doesn't know, said with its place.
    assert_eq!(n[1]["moved"], json!([3]));
    assert_eq!(m.notes, [(3, "its values aren't known without the game (help.j line 13)".to_string())]);
    // Up: the number given. Across: another file's, so calls here.
    let up = m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.2, "y": 0.5}]})).unwrap();
    assert!(edited(code, &up).contains("At(bar, 0.5)"), "{up}");
    let across = m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.3, "y": 0.4}]})).unwrap();
    let next = edited(code, &across);
assert!(next.contains("call At(bar, 0.4)") && next.contains("    call BlzFrameSetAbsPoint(BlzGetFrameByName(\"Bar\", 0), FRAMEPOINT_TOPLEFT, 0.3, 0.4)\nendfunction"), "{next}");
    near(&run(&next).1[1]["rect"][0], 0.3);
}
