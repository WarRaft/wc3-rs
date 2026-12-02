use super::*;

fn replay() -> w3g_rs::Replay {
    let text = "[w3g]\nproduct=W3XP\nversion=26\nbuild=6059\nflags=0x0000\nlength=100\nunknown=0x00000110\ngame=\"Local Game\"\nprivate=\"\"\nplayers=12\ntype=0x00000009\nlanguage=0x00000000\nseed=0x00000001\nselect_mode=0x00\nstart_spots=2\n\n[settings]\nspeed=2\nvisibility=0x38\nteams=0x00\noptions=0x00\nunknown=0x00\nwidth=62\nheight=62\nchecksum=0x00000000\nmap=\"Maps\\Melee\\(2)Harrow.w3m\"\ncreator=\"Host\"\nhash=\n\n[player]\nid=1\nname=\"Host\"\nextra=00\n\n[game]\nturn=100\nchecksum=0x12345678\n";
    w3g_rs::text::from_text(text).replay.unwrap()
}

#[test]
fn text_and_back() {
    let name = "/x/Replay/LastReplay.w3g";
    let bytes = replay().to_bytes().unwrap();
    let text = String::from_utf8(convert(TO_TEXT, name, &bytes).unwrap()).unwrap();
    assert!(text.contains("\n[game]\nturn=100\nchecksum=0x12345678\n"));
    assert_eq!(w3g_rs::parse(&convert(TO_BYTES, name, text.as_bytes()).unwrap()).unwrap(), replay());
    let err = convert(TO_BYTES, name, text.replace("turn=100", "turn=x").as_bytes()).unwrap_err();
    assert!(err.starts_with("Can't save LastReplay.w3g: line "), "{err}");
    let doc = bni_rs::parse_text(&text.replace("checksum=0x12345678", "pause="));
    assert_eq!(diagnostics(Some(Path::new(name)), &doc)[0].message, "`pause` is a player's action: after `player`");
    assert!(diagnostics(Some(Path::new("a.ini")), &doc).is_empty());
}
