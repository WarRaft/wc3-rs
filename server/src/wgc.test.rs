use super::*;

/// The file written for a melee map with two computers and an observer
/// (the game ran it: 1.26a).
#[test]
fn writes_the_format() {
    let mut a = Player::new(0, Controller::Computer, Race::Human);
    a.team = 0;
    let b = Player::new(1, Controller::Computer, Race::Orc);
    let o = Player::new(2, Controller::Observer, Race::Human);
    let g = GameConfig { fog: true, victory: true, speed: 4, map: "Maps\\Melee\\(2)HillsOfGlory.w3m".into(), players: vec![a, b, o] };
    let w = g.write();
    let mut want = vec![1, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0];
    want.extend_from_slice(b"Maps\\Melee\\(2)HillsOfGlory.w3m\0");
    want.extend_from_slice(&[3, 0, 0, 0]);
    for p in [[0u32, 0, 1, 0, 100, 0, 1], [1, 1, 2, 1, 100, 0, 1], [2, 0, 1, 0, 100, 3, 1]] {
        for v in p {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.push(0);
    }
    assert_eq!(w, want);
    assert_eq!(GameConfig::read(&w).unwrap(), g);
}

#[test]
fn flags_and_scripts() {
    let mut c = Player::new(3, Controller::Computer, Race::Undead);
    c.script = "C:\\wc3\\my.ai".into();
    c.difficulty = Difficulty::Hard;
    let g = GameConfig { fog: false, victory: false, speed: 1, map: "m.w3x".into(), players: vec![c] };
    let w = g.write();
    assert_eq!(&w[4..8], &[3, 0, 0, 0]);
    assert_eq!(GameConfig::read(&w).unwrap(), g);
    // flags, difficulty, then the script with its 0 (13 bytes).
    let at = w.len() - 13 - 4 - 4;
    assert_eq!(u32::from_le_bytes(w[at..at + 4].try_into().unwrap()), 0xC);
}

#[test]
fn parses_players() {
    let p = parse_player(2, &["computer", "orc", "hard", "team:1", "color:5", "handicap:90"]).unwrap();
    assert_eq!((p.slot, p.controller, p.race, p.difficulty, p.team, p.color, p.handicap), (1, Controller::Computer, Race::Orc, Difficulty::Hard, 0, 4, 90));
    assert_eq!(parse_player(3, &["observer"]).unwrap().controller, Controller::Observer);
    assert!(parse_player(1, &["user"]).unwrap_err().contains("race"));
    assert!(parse_player(1, &["orc"]).unwrap_err().contains("user, computer"));
    assert!(parse_player(1, &["user", "orc", "script:\"a.ai\""]).is_err());
    assert!(parse_player(25, &["user", "orc"]).is_err());
    assert!(parse_player(1, &["computer", "orc", "handicap:40"]).is_err());
}

#[test]
fn reads_truncated_as_error() {
    assert!(GameConfig::read(&[1, 0, 0]).is_err());
    assert!(GameConfig::read(&[1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, b'm']).is_err());
}
