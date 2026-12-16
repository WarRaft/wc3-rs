use super::*;

#[test]
fn a_folder_looked_at() {
    let dir = std::env::temp_dir().join(format!("wc3-game-folder-{}", std::process::id()));
    let (none, classic, reforged) = (dir.join("none"), dir.join("classic"), dir.join("reforged"));
    for d in [&none, &classic, &reforged.join("Data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let c = check(&none);
    assert!(c["game"] == false && c["error"].as_str().unwrap().contains("isn't a game's folder"), "{c}");
    // Archives alone: a game, its version not known; its files can be read.
    std::fs::write(classic.join("war3x.mpq"), b"").unwrap();
    let c = check(&classic);
    assert!(c["game"] == true && c["kind"] == "classic" && c["version"].is_null() && c["runs"].is_string(), "{c}");
    let dll = [&[0u8; 16][..], &[0xBD, 0x04, 0xEF, 0xFE, 0, 0, 1, 0], &(1u32 << 16 | 26).to_le_bytes(), &6401u32.to_le_bytes(), &[0; 8]].concat();
    std::fs::write(classic.join("Game.dll"), dll).unwrap();
    assert_eq!(check(&classic)["version"], "1.26.0.6401");
    std::fs::write(reforged.join(".build.info"), "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|Version!STRING:0\neu|0|aa|2.0.0.1\neu|1|bb|3.0.1.24371\n").unwrap();
    let c = check(&reforged);
    assert!(c["kind"] == "reforged" && c["version"] == "3.0.1.24371", "{c}");
    std::fs::remove_dir_all(&dir).unwrap();
}
