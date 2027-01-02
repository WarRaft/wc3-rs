use super::*;

fn round_trip(msg: ServerMsg) {
    let frame = msg.encode();
    let (kind, body) = read_frame(&mut &frame[..]).unwrap().unwrap();
    assert_eq!(ServerMsg::decode(kind, &body).unwrap(), Some(msg));
}

#[test]
fn map_and_error_round_trip() {
    round_trip(ServerMsg::Map(MapInfo {
        project: "/p".into(),
        name: "Карта".into(),
        author: "a".into(),
        width: 65,
        height: 33,
        tileset: "L".into(),
        tileset_name: "Lordaeron Summer".into(),
        notes: vec!["one".into(), "two".into()],
    }));
    round_trip(ServerMsg::Error { message: "no".into() });
}

#[test]
fn the_frame_is_length_kind_body() {
    let frame = ServerMsg::Error { message: "ab".into() }.encode();
    assert_eq!(frame, [6, 0, 0, 0, 129, 2, 0, 0, 0, b'a', b'b']);
    assert_eq!(ClientMsg::Hello.encode(), [0, 0, 0, 0, 1]);
}

#[test]
fn unknown_kinds_are_skipped_and_short_bodies_are_errors() {
    assert_eq!(ClientMsg::decode(77, &[1, 2]).unwrap(), None);
    assert_eq!(ClientMsg::decode(1, &[]).unwrap(), Some(ClientMsg::Hello));
    assert!(ServerMsg::decode(129, &[9, 0, 0, 0, b'a']).is_err());
}

#[test]
fn edits_round_trip() {
    let brush = crate::edit::Brush { tool: crate::edit::Tool::Texture, size: 4.0, strength: 0.5, texture: parser_rs::bin::Rawcode::parse("Lgrs"), cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    for msg in [
        ClientMsg::Brush { start: true, origin: [1.0, 2.0, 3.0], dir: [0.0, 0.0, -1.0], brush },
        ClientMsg::StrokeEnd,
        ClientMsg::Undo,
        ClientMsg::Redo,
        ClientMsg::Save,
        ClientMsg::ThingAsk { things: vec![(1, 7), (0, 2)] },
        ClientMsg::InfoAsk,
        ClientMsg::SoundFiles,
        ClientMsg::MapFind { name: "gg_rct_Spawn".into() },
        ClientMsg::MapName { kind: "unit".into(), index: -1, origin: [1.0, 2.0, 3.0], dir: [0.0, 0.0, -1.0], pose: crate::placed::Pose { time: 1.5, still: true, right: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], forward: [0.0, 1.0, 0.0] } },
        ClientMsg::InfoSet { field: "player.0.name".into(), value: "Red".into() },
        ClientMsg::ThingSetText { things: vec![(1, 7)], field: "drops".into(), value: "ratc:50,ckng:50;sreg:100".into() },
        ClientMsg::ObjectList { kind: 4 },
        ClientMsg::ModelAsk { path: "Units\\Footman.mdl".into() },
        ClientMsg::ObjectAsk { kind: 0, id: "hfoo".into() },
        ClientMsg::ObjectSet { kind: 4, id: "A000".into(), field: "Hbz1".into(), level: 2, column: 1, value: "12".into() },
        ClientMsg::ObjectNew { kind: 0, base: "hfoo".into() },
        ClientMsg::ObjectDelete { kind: 0, id: "h000".into() },
        ClientMsg::SoundNew { file: "Sound\\Ambient\\Rain.wav".into() },
        ClientMsg::SoundSet { index: 1, field: "volume".into(), value: "".into() },
        ClientMsg::SoundDelete { index: 2 },
        ClientMsg::SoundPlay { file: "a.wav".into() },
        ClientMsg::ThingSet { things: vec![(0, 2)], field: "scale_x".into(), value: 1.5 },
        ClientMsg::Brush {
            start: false,
            origin: [2.0, 3.0, 4.0],
            dir: [0.0, 0.0, -1.0],
            brush: crate::edit::Brush {
                tool: crate::edit::Tool::PathingReplace,
                size: 0.75,
                strength: 0.0,
                texture: None,
                cliff: -1,
                flags: wpm_rs::NO_WALK,
                variation: -1,
                pull: true,
                again: true,
                shape: crate::edit::Shape::Diamond,
                mask: vec![1, 0, 0, 1],
            },
        },
        ClientMsg::PathingExport { path: "/a/pathing.png".into() },
        ClientMsg::PathingImport { path: "/a/pathing.png".into() },
    ] {
        let frame = msg.encode();
        let (kind, body) = read_frame(&mut &frame[..]).unwrap().unwrap();
        assert_eq!(ClientMsg::decode(kind, &body).unwrap(), Some(msg));
    }
    // What the page sends for that brush (`encode.brush`): 58 bytes.
    let page = ClientMsg::Brush {
        start: true,
        origin: [1.0, 2.0, 3.0],
        dir: [0.0, 0.0, -1.0],
        brush: crate::edit::Brush { tool: crate::edit::Tool::Texture, size: 4.0, strength: 0.5, texture: parser_rs::bin::Rawcode::parse("Lgrs"), cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() },
    };
    assert_eq!(page.encode().len(), 60, "a drawn shape's n (0: none) too");
    let mut rain = w3s_rs::Sound::new("gg_snd_Rain", "Sound\\Ambient\\Rain.wav");
    rain.volume = 100;
    round_trip(ServerMsg::Sounds(vec![rain, w3s_rs::Sound::new("gg_snd_B", "b.mp3")]));
    round_trip(ServerMsg::SoundData { file: "a.wav".into(), bytes: vec![1, 2, 3], error: String::new() });
    round_trip(ServerMsg::ModelShown { path: "a.mdl".into(), model: -1 });
    round_trip(ServerMsg::ObjectList(ObjectListMsg { kind: 0, objects: vec![("hfoo".into(), "Footman".into(), "human".into(), 1, "ReplaceableTextures\\CommandButtons\\BTNFootman.blp".into(), "human".into())] }));
    round_trip(ServerMsg::ObjectFields(ObjectFieldsMsg {
        kind: 4,
        id: "A000".into(),
        base: "AHbz".into(),
        name: "Blizzard".into(),
        levels: 3,
        fields: vec![FieldRow { field: "Hbz1".into(), name: "Number of Waves".into(), category: "data".into(), ty: "int".into(), level: 2, column: 1, value: "8".into(), default: "6".into(), changed: true, hint: String::new() }],
    }));
    round_trip(ServerMsg::ObjectEnums(vec![("attackType".into(), false, vec![("normal".into(), "Normal".into())]), ("targetList".into(), true, vec![])]));
    round_trip(ServerMsg::MapFound { name: "gg_rct_Spawn".into(), what: 2, file: 0, index: 3, at: [1.0, 2.0, 0.0], said: "Spawn".into() });
    round_trip(ServerMsg::MapName { kind: "unit".into(), name: "gg_unit_hfoo_0012".into(), said: "Footman".into() });
    round_trip(ServerMsg::SoundFiles(vec![("Sound\\Interface\\Click.wav".into(), true)]));
    round_trip(ServerMsg::Info(vec![("name".into(), "A Map".into())]));
    round_trip(ServerMsg::Thing(ThingMsg { file: 1, index: 7, fields: vec![("x".into(), 64.0), ("hp".into(), -1.0)], texts: vec![("items".into(), "ratc,,,,,".into())], frame: Some(ThingFrame { count: 1, low: [0.8; 3], high: [1.2; 3], on_grid: true, turns: false }) }));
    round_trip(ServerMsg::State(StateMsg { dirty: true, undo: true, redo: false, message: "Saved".into() }));
    round_trip(ServerMsg::Palette(PaletteMsg {
        grounds: vec![PaletteEntry { id: "Ldrt".into(), name: "Dirt".into(), icon: crate::textures::Icon { width: 1, height: 1, rgba: vec![1, 2, 3, 4] }, variations: vec![crate::textures::Icon { width: 1, height: 1, rgba: vec![5, 6, 7, 8] }] }],
        cliffs: vec![PaletteEntry { id: "CLdi".into(), name: "Dirt Cliff".into(), icon: Default::default(), variations: Vec::new() }],
    }));
}
