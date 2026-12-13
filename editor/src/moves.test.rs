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
    let m = Moves { hold: true, ..read(text, Dialect::VJass, function, &[], None, &[]).unwrap() };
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
    let lib = "library Help\nglobals\n    private constant real X = 0.2\n    private integer n = 0\nendglobals\nprivate function Where takes nothing returns real\n    return X\nendfunction\nfunction At takes framehandle f, real y returns nothing\n    call BlzFrameClearAllPoints(f)\n    call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, Where(), y)\n    set n = n + GetRandomInt(1, 2)\n    call BlzFrameSetSize(f, n, 0.1)\nendfunction\nendlibrary\n";
    let other = "library Other\nglobals\n    private constant real X = 0.9\nendglobals\nprivate function Place takes framehandle f returns nothing\nendfunction\nendlibrary\n";
    let code = "function Go takes nothing returns nothing\n    local framehandle bar = BlzGetFrameByName(\"Bar\", 0)\n    call At(bar, 0.4)\n    call Place(bar)\nendfunction\n";
    let others = [Code::read("other.j", other, Dialect::VJass), Code::read("help.j", lib, Dialect::VJass)];
    let run = |code: &str| {
        let m = read(code, Dialect::VJass, "Go", &others.iter().collect::<Vec<_>>(), None, &[]).unwrap();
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

const STRUCTS: &str = "library L initializer Start
    private interface Shown
        method show takes nothing returns nothing
        method x takes nothing returns real defaults 0.3
    endinterface

    private module Counted
        static integer count = 0
        private static method onInit takes nothing returns nothing
            set count = 10
        endmethod
        method counted takes nothing returns integer
            set count = count + 1
            return count
        endmethod
    endmodule

    struct Pane
        framehandle frame
        real across = 0.1
        private thistype next
        static thistype array all[4]
        static Pane first
        private real array at[3]

        static method create takes framehandle f, real y returns thistype
            local thistype this = thistype.allocate()
            set .frame = f
            set at[1] = y
            call BlzFrameClearAllPoints(frame)
            return this
        endmethod
        stub method put takes nothing returns nothing
            call BlzFrameSetAbsPoint(.frame, FRAMEPOINT_TOPLEFT, across, this.at[1])
        endmethod
        method place takes nothing returns thistype
            call this.put()
            return this
        endmethod
        method operator wide= takes real w returns nothing
            call BlzFrameSetSize(frame, w, 0.1)
        endmethod
        method operator left takes nothing returns real
            return .across
        endmethod
        method onDestroy takes nothing returns nothing
            call BlzFrameSetVisible(.frame, false)
        endmethod
    endstruct

    struct Low extends Pane
        implement Counted
        static method create takes framehandle f returns thistype
            local thistype this = thistype.allocate(f, 0.2)
            set across = across + 0.05
            return this
        endmethod
        method put takes nothing returns nothing
            call super.put()
            call BlzFrameSetAlpha(.frame, .counted())
        endmethod
    endstruct

    struct Maker extends array
        static framehandle bar
        static Pane pane
        private static method onInit takes nothing returns nothing
            set bar = BlzGetFrameByName(\"Bar\", 0)
            set pane = Pane.create(bar, 0.5)
            call pane.place()
            set pane.wide = pane.left * 3
            set Pane.all[2] = Low.create(BlzGetOriginFrame(ORIGIN_FRAME_MINIMAP, 0))
            call Pane.all[2].place()
            if thistype.onInit.exists and not Pane.missing.exists then
                call BlzFrameSetScale(bar, 2)
            endif
        endmethod
        static method gone takes nothing returns nothing
            local Pane p = Pane.create(BlzGetFrameByName(\"Bar\", 0), 0.5)
            call p.destroy()
        endmethod
        method of takes Pane given returns nothing
            call given.place()
            call BlzFrameSetVisible(bar, false)
        endmethod
    endstruct

    function Start takes nothing returns nothing
    endfunction
endlibrary
";

#[test]
fn structs_are_followed() {
    let listed: Vec<String> = list(STRUCTS, Dialect::VJass).into_iter().map(|f| f.0).collect();
    // Those that call them too: where what they're given is said.
    assert_eq!(listed, ["L.Pane.create", "L.Pane.put", "L.Pane.place", "L.Pane.onDestroy", "L.Low.create", "L.Low.put", "L.Maker.onInit", "L.Maker.gone", "L.Maker.of"]);
    let (m, n) = moved(STRUCTS, "L.Maker.onInit");
    // Another `onInit` sets it, not run by this.
    assert_eq!(m.notes, [(13, "count as it's declared: other code sets it too".to_string())]);
    let near = |a: [f64; 2], b: [f64; 2]| assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6, "{a:?} {b:?}");
    near(left_top(&n[1]), [0.1, 0.5]);
    // A child's constructor, its method in its parent's place, `super`'s.
    near(left_top(&n[4]), [0.15, 0.2]);
    let op = |m: &Moves, name: &str| m.ops.iter().filter(|o| o.name == name).map(|o| format!("{:?}", o.what)).collect::<Vec<_>>();
    assert_eq!(op(&m, "BlzFrameSetSize").len(), 1);
    // A module's method and static field, `exists`.
    assert!(op(&m, "BlzFrameSetAlpha").len() == 1 && op(&m, "BlzFrameSetScale").len() == 1, "{:?}", m.ops);
    let (_, n) = moved(STRUCTS, "L.Maker.gone");
    assert_eq!(n[1]["shown"], false);
    // What it's given isn't known, said; what it knows is run.
    let (m, _) = moved(STRUCTS, "L.Maker.of");
    assert!(m.notes.iter().any(|n| n.1.contains("known")), "{:?}", m.notes);
}

#[test]
fn a_structs_frames_are_moved_in_its_text() {
    let place = |text: &str, f: &str, node: usize, x: f64, y: f64| {
        let (m, n) = moved(text, f);
        let text = edited(text, &m.place(&n, &json!({"node": node, "points": [{"point": "TOPLEFT", "x": x, "y": y}]})).unwrap());
        let at = left_top(&moved(&text, f).1[node]);
        assert!((at[0] - x).abs() < 1e-6, "{at:?} {text}");
        text
    };
    // What's not a number of one call's: calls at its end.
    let text = place(STRUCTS, "L.Maker.onInit", 1, 0.25, 0.5);
    assert!(text.contains("            endif\n            call BlzFrameClearAllPoints(BlzGetFrameByName(\"Bar\", 0))\n            call BlzFrameSetAbsPoint(BlzGetFrameByName(\"Bar\", 0), FRAMEPOINT_TOPLEFT, 0.25, 0.5)\n        endmethod"), "{text}");
    // A method of an instance.
    let code = "struct S\n    framehandle f\n    method make takes nothing returns nothing\n        set .f = BlzGetFrameByName(\"Bar\", 0)\n        call BlzFrameClearAllPoints(.f)\n        call BlzFrameSetAbsPoint(.f, FRAMEPOINT_TOPLEFT, 0.2, 0.5)\n        call BlzFrameClearAllPoints(.f)\n        call BlzFrameSetAbsPoint(.f, FRAMEPOINT_TOPLEFT, 0.05 * 2, 0.5)\n    endmethod\nendstruct\n";
    let text = place(code, "S.make", 1, 0.3, 0.5);
    assert!(text.contains("FRAMEPOINT_TOPLEFT, 0.3, 0.5)\n    endmethod"), "{text}");
    // A number a struct's method is given.
    let code = "struct S\n    static method at takes framehandle f, real x returns nothing\n        call BlzFrameClearAllPoints(f)\n        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, 0.5)\n    endmethod\nendstruct\nfunction Go takes nothing returns nothing\n    call S.at(BlzGetFrameByName(\"Bar\", 0), 0.2)\nendfunction\n";
    assert!(place(code, "Go", 1, 0.3, 0.5).contains("\"Bar\", 0), 0.3)"));
    // Another file's struct.
    let lib = [Code::read("s.j", "library T\nstruct S\n    framehandle f\n    static method create takes real x returns thistype\n        local thistype this = allocate()\n        set f = BlzGetFrameByName(\"Bar\", 0)\n        call BlzFrameClearAllPoints(f)\n        call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, 0.5)\n        return this\n    endmethod\nendstruct\nendlibrary\n", Dialect::VJass)];
    let code = "function Go takes nothing returns nothing\n    local S s = S.create(0.05 * 4)\nendfunction\n";
    let m = read(code, Dialect::VJass, "Go", &lib.iter().collect::<Vec<_>>(), None, &[]).unwrap();
    let mut n = nodes();
    m.apply(&mut n, None);
    let next = edited(code, &m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.3, "y": 0.5}]})).unwrap());
    assert!(next.contains("    call BlzFrameSetAbsPoint(BlzGetFrameByName(\"Bar\", 0), FRAMEPOINT_TOPLEFT, 0.3, 0.5)\nendfunction"), "{next}");
}

/// What a frame's asked: as the code has set it, as one made is at first;
/// the game's own and a definition's not known.
#[test]
fn frames_say_what_the_code_set() {
    let say = |body: &str, asked: &str| {
        let code = format!("function Place takes nothing returns nothing
    local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
    local framehandle f = BlzCreateFrameByType(\"SLIDER\", \"A\", ui, \"\", 0)
    local framehandle g = BlzCreateFrameByType(\"TEXT\", \"B\", f, \"\", 0)
    local framehandle h = BlzCreateFrame(\"C\", ui, 0, 0)
    {body}
    call BlzFrameSetText(g, {asked})
endfunction
");
        let m = read(&code, Dialect::VJass, "Place", &[], None, &[]).unwrap();
        let said = m.ops.iter().rev().find_map(|o| if let What::Set(Set::Text(t)) = &o.what { Some(t.clone()) } else { None });
        said.filter(|_| m.notes.is_empty())
    };
    for (body, asked, is) in [
        ("", "BlzFrameGetName(BlzFrameGetParent(g))", Some("A")),
        ("call BlzFrameSetParent(g, h)", "BlzFrameGetName(BlzFrameGetParent(g))", Some("C")),
        ("", "BlzFrameGetName(BlzGetFrameByName(\"Bar\", 0))", Some("Bar")),
        ("call BlzFrameSetSize(BlzGetFrameByName(\"A\", 0), 2, 3)", "R2S(BlzFrameGetHeight(f))", Some("3.000")),
        ("", "R2S(BlzFrameGetWidth(f))", Some("0.000")),
        ("", "R2S(BlzFrameGetWidth(h))", None),
        ("", "R2S(BlzFrameGetWidth(ui))", None),
        ("call BlzFrameSetMinMaxValue(f, 0, 5)\n    call BlzFrameSetValue(f, 9)", "R2S(BlzFrameGetValue(f))", Some("5.000")),
        ("call BlzFrameSetValue(f, 9)", "R2S(BlzFrameGetValue(f))", Some("1.000")),
        ("", "I2S(BlzFrameGetChildrenCount(f)) + BlzFrameGetName(BlzFrameGetChild(f, 0)) + BlzFrameGetName(BlzFrameGetChild(f, 1))", Some("2B")),
        ("call BlzFrameSetParent(g, h)", "I2S(BlzFrameGetChildrenCount(f))", Some("1")),
        ("", "I2S(BlzFrameGetChildrenCount(h))", None),
        ("", "BlzFrameGetText(null) + BlzFrameGetName(BlzFrameGetParent(g))", Some("A")),
        ("call BlzFrameSetAlpha(f, 100)", "I2S(BlzFrameGetAlpha(g))", Some("100")),
        ("call BlzFrameSetText(g, \"x\")\n    call BlzFrameAddText(g, \"y\")", "BlzFrameGetText(g)", Some("x\ny")),
        ("", "BlzFrameGetText(h)", None),
        ("call BlzDestroyFrame(f)", "I2S(BlzFrameGetAlpha(f))", None),
    ] {
        assert_eq!(say(body, asked).as_deref(), is, "{body} {asked}");
    }
    let shown = |body: &str| say(&format!("{body}\n    if BlzFrameIsVisible(f) then\n    call BlzFrameSetText(g, \"shown\")\n    endif"), "BlzFrameGetText(g)");
    assert_eq!(shown("").as_deref(), Some("shown"));
    assert_eq!(shown("call BlzFrameSetTooltip(g, f)").as_deref(), Some(""));
}

/// Clicked: its triggers run after the function, as the text has them;
/// a frame known by its name, whatever's made before it.
#[test]
fn triggers_run_as_frames_are_clicked() {
    let code = "library L initializer Init
globals
    private framehandle box = null
    private integer n = 0
endglobals
private function Click takes nothing returns nothing
    set n = n + 1
    call BlzFrameClearAllPoints(box)
    call BlzFrameSetAbsPoint(box, FRAMEPOINT_TOPLEFT, 0.1, 0.5)
    call BlzFrameSetAbsPoint(BlzGetTriggerFrame(), FRAMEPOINT_TOPLEFT, 0.1 * n, 0.5)
endfunction
private function Init takes nothing returns nothing
    local trigger t = CreateTrigger()
    local framehandle ui = BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0)
    local framehandle f = BlzCreateFrameByType(\"BUTTON\", \"Go\", ui, \"\", 0)
    set box = BlzGetFrameByName(\"Bar\", 0)
    call TriggerAddAction(t, function Click)
    call BlzTriggerRegisterFrameEvent(t, f, FRAMEEVENT_CONTROL_CLICK)
endfunction
endlibrary
";
    let acts = Act::read(r##"[{"frame": "Go#1", "act": "click"}, {"frame": "Go#1", "act": "click"}, {"frame": "Gone#1", "act": "click"}]"##);
    let run = |code: &str| read(code, Dialect::VJass, "L.Init", &[], None, &acts).unwrap();
    let last = |m: &Moves| m.ops.iter().rev().find_map(|o| if let What::Point(_, None, [x, _]) = o.what { Some((o.frame.clone(), x)) } else { None }).unwrap();
    let m = run(code);
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    assert_eq!(last(&m), ("#1".to_string(), 0.2));
    assert_eq!(m.played.iter().map(|p| p["why"].as_str().unwrap_or("")).collect::<Vec<_>>(), ["", "", "it isn't there"]);
    assert_eq!(m.waits.iter().map(|w| (w.0.as_str(), w.1, w.2)).collect::<Vec<_>>(), [("#1", 1, 18)]);
    let before = code.replace("    local framehandle f", "    local framehandle other = BlzCreateFrameByType(\"BUTTON\", \"Before\", ui, \"\", 0)\n    local framehandle f");
    assert_eq!(last(&run(&before)).0, "#2");
    // A number in the trigger's function, its line run by each click: one
    // place. What it counts isn't a number: not said after it's done.
    let mut n = nodes();
    m.apply(&mut n, None);
    let change = |x: f64| json!({"node": 1, "points": [{"point": "TOPLEFT", "x": x, "y": 0.5}]});
    assert!(edited(code, &m.place(&n, &change(0.3)).unwrap()).contains("(box, FRAMEPOINT_TOPLEFT, 0.3, 0.5)"));
    let m = run(&code.replace("TOPLEFT, 0.1, 0.5)", "TOPLEFT, 0.05 * 2, 0.5)"));
    let mut n = nodes();
    m.apply(&mut n, None);
    assert_eq!(m.place(&n, &change(0.3)).unwrap_err(), "line 9 says it, run by Go's click: change it there, or say its function in \"Frames by\"");
}

/// What a hashtable keeps where the code run doesn't say it all: not
/// known, or said.
#[test]
fn hashtables_keep_what_the_code_run_saves() {
    let say = |body: &str, asked: &str| {
        let code = format!(
            "globals
    hashtable t = InitHashtable()
endglobals
function Other takes nothing returns nothing
    call SaveInteger(t, 9, 9, 1)
endfunction
function Init takes nothing returns nothing
    local framehandle f = BlzCreateFrameByType(\"TEXT\", \"A\", BlzGetOriginFrame(ORIGIN_FRAME_GAME_UI, 0), \"\", 0)
    call SaveInteger(t, 1, 1, 5)
    call SaveInteger(t, 2, 1, 6)
    {body}
    call BlzFrameSetText(f, {asked})
endfunction
"
        );
        let m = read(&code, Dialect::VJass, "Init", &[], None, &[]).unwrap();
        let text = m.ops.iter().rev().find_map(|o| if let What::Set(Set::Text(t)) = &o.what { Some(t.clone()) } else { None });
        (text, m.notes.into_iter().map(|n| n.1).collect::<Vec<_>>())
    };
    let one = "I2S(LoadInteger(t, 1, 1))";
    let two = "I2S(LoadInteger(t, 2, 1))";
    let is = |body: &str, asked: &str, text: Option<&str>| assert_eq!(say(body, asked).0.as_deref(), text, "{body} {asked}");
    is("", one, Some("5"));
    // Saved somewhere: anywhere, or under a key.
    is("call SaveInteger(t, GetRandomInt(0, 9), 1, 7)", one, None);
    is("call SaveInteger(t, 1, GetRandomInt(0, 9), 7)", one, None);
    is("call SaveInteger(t, 1, GetRandomInt(0, 9), 7)", two, Some("6"));
    is("call SaveInteger(t, GetRandomInt(0, 9), 1, 7)\n    call SaveInteger(t, 1, 1, 8)", one, Some("8"));
    // Not run, for what isn't known.
    is("if GetRandomInt(0, 9) == 1 then\n    call RemoveSavedInteger(t, 1, 1)\n    endif", one, None);
    is("if GetRandomInt(0, 9) == 1 then\n    call FlushChildHashtable(t, 1)\n    endif", two, Some("6"));
    // A handle the game has: its number isn't known, nor what it is.
    is("call SaveInteger(t, GetHandleId(GetTriggerUnit()), 1, 7)", one, None);
    // What other code may save is said; a number that isn't the game's.
    assert_eq!(say("", "I2S(LoadInteger(t, 9, 9))"), (Some("0".into()), vec!["nothing is in t there by what's run here: other code saves in it too".to_string()]));
    assert_eq!(say("", "I2S(GetHandleId(f))").1, ["a handle's number: the game's is another"]);
}

/// The function shown stops at its wait, goes on as the time does: what
/// it calls after is its own, its literals changed as any.
#[test]
fn the_function_shown_waits() {
    let code = "function Three takes real x returns real
    call TriggerSleepAction(0.3)
    return x * 3
endfunction
function Show takes nothing returns nothing
    local framehandle f = BlzGetFrameByName(\"Bar\", 0)
    local real x = 0.1
    call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, 0.5)
    call PolledWait(1)
    call BlzFrameClearAllPoints(f)
    call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, 0.2, 0.5)
    set x = x + Three(x) + x
    call BlzFrameClearAllPoints(f)
    call BlzFrameSetAbsPoint(f, FRAMEPOINT_TOPLEFT, x, 0.5)
    loop
        exitwhen x > 0.69
        set x = x + 0.1
        call TriggerSleepAction(0.1)
        call BlzFrameSetText(f, R2S(x))
    endloop
    call BlzFrameSetText(f, \"end\")
endfunction
";
    let run = |time: f64| read(code, Dialect::VJass, "Show", &[], None, &Act::read(&json!([{"frame": "", "act": "time", "value": time}]).to_string())).unwrap();
    let at = |m: &Moves| m.ops.iter().rev().find_map(|o| if let What::Point(_, None, [x, _]) = o.what { Some(x) } else { None }).unwrap();
    let text = |m: &Moves| m.ops.iter().rev().find_map(|o| if let What::Set(Set::Text(t)) = &o.what { Some(t.clone()) } else { None });
    let m = run(0.0);
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    assert_eq!((at(&m), m.ops.len()), (0.1, 1));
    assert!(m.timers.len() == 1 && m.timers[0]["wait"] == true && m.timers[0]["line"] == 9 && m.timers[0]["functions"][0]["name"] == "Show", "{:?}", m.timers);
    let m = run(1.25);
    assert_eq!((at(&m), m.timers[0]["line"].as_u64()), (0.2, Some(2)));
    assert_eq!(m.ops.last().unwrap().by, None);
    let mut n = nodes();
    m.apply(&mut n, None);
    let changed = edited(code, &m.place(&n, &json!({"node": 1, "points": [{"point": "TOPLEFT", "x": 0.3, "y": 0.5}]})).unwrap());
    assert!(changed.contains("(f, FRAMEPOINT_TOPLEFT, 0.3, 0.5)") && changed.contains("TOPLEFT, x, 0.5)"), "{changed}");
    let m = run(1.9);
    assert!((at(&m) - 0.5).abs() < 1e-9, "{}", at(&m));
    let m = run(5.0);
    assert_eq!((text(&m).as_deref(), m.timers.len()), (Some("end"), 0));
    assert_eq!(m.ops.iter().filter(|o| matches!(&o.what, What::Set(Set::Text(_)))).count(), 3);
}

/// An event of what isn't known without the game: made to come, its
/// condition taken as true.
#[test]
fn any_event_is_made_to_come() {
    let code = "globals
    constant playerunitevent EVENT_PLAYER_UNIT_SELECTED = ConvertPlayerUnitEvent(24)
endglobals

function Is takes nothing returns boolean
    return GetUnitTypeId(GetTriggerUnit()) == 'hfoo'
endfunction

function Show takes nothing returns nothing
    call BlzFrameSetVisible(BlzGetFrameByName(\"Bar\", 0), GetTriggerPlayer() == Player(0) and GetTriggerEventId() == EVENT_PLAYER_UNIT_SELECTED)
endfunction

function Place takes nothing returns nothing
    local trigger t = CreateTrigger()
    call BlzFrameSetVisible(BlzGetFrameByName(\"Bar\", 0), false)
    call TriggerRegisterPlayerUnitEvent(t, Player(0), EVENT_PLAYER_UNIT_SELECTED, null)
    call TriggerAddCondition(t, Condition(function Is))
    call TriggerAddAction(t, function Show)
endfunction
";
    let read = |acts: &[Value]| read(code, Dialect::VJass, "Place", &[], None, &Act::read(&json!(acts).to_string())).unwrap();
    let m = read(&[]);
    assert_eq!((m.events.len(), &m.events[0]["name"]), (1, &json!("EVENT_PLAYER_UNIT_SELECTED")));
    assert!(m.ops.last().unwrap().what == What::Visible(false));
    let m = read(&[m.events[0]["act"].clone()]);
    assert!(m.ops.last().unwrap().what == What::Visible(true));
    assert!(m.notes.iter().any(|n| n.1.contains("taken as true")), "{:?}", m.notes);
}

/// A region made in globals crashes 1.26a as it's given a rect; made in a
/// function it doesn't.
#[test]
fn a_region_made_in_globals_is_said() {
    let code = |globals: &str, place: &str| format!("globals\n    region r = {globals}\nendglobals\n\nfunction Place takes nothing returns nothing\n{place}    call RegionAddRect(r, Rect(0, 0, 64, 64))\n    call BlzFrameSetVisible(BlzGetFrameByName(\"Bar\", 0), IsPointInRegion(r, 1, 1))\nendfunction\n");
    let said = |code: String| {
        let m = read(&code, Dialect::VJass, "Place", &[], None, &[]).unwrap();
        assert!(m.ops.last().unwrap().what == What::Visible(true));
        m.notes.iter().any(|n| n.1.contains("crashes"))
    };
    assert!(said(code("CreateRegion()", "")));
    assert!(!said(code("null", "    set r = CreateRegion()\n")));
}
