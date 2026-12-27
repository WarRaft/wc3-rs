use super::*;
use crate::protocol::ServerMsg;
use crate::session::Session;
use crate::testdir::{self, TestDir};

/// The game's own colours: a whole shadow alone (0x60) is (12, 12, 24) at half.
#[test]
fn shadows_have_the_fog_of_wars_colours() {
    let dir = TestDir::new("shades-levels");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/UI/MiscData.txt", b"[FogOfWar]\nFoggedTerrain=170,16,16,32\nBlackMaskedTerrain=255,0,0,0\nShadowImageColor=100,1,2,3\n");
    let mut s = Session::open(dir.path()).unwrap();
    let m = s.draw().into_iter().find_map(|m| if let ServerMsg::Shades(s) = m { Some(s) } else { None }).unwrap();
    assert_eq!(m.fog.len(), 256);
    assert_eq!([0, 0x30, 0x60, 0x80, 0xA0, 0xFF].map(|b| m.fog[b]), [[0, 0, 0, 0], [6, 6, 12, 64], [12, 12, 24, 128], [16, 16, 32, 170], [12, 12, 24, 191], [0, 0, 0, 255]]);
    assert_eq!(m.color, [1, 2, 3, 100]);
    let msg = ServerMsg::Shades(m);
    let frame = msg.encode();
    assert_eq!(ServerMsg::decode(frame[4], &frame[5..]).unwrap(), Some(msg));
}

/// Rows from the bottom; the anchor the last red pixel; cells over 0x80.
#[test]
fn a_stamp_is_the_pictures_alpha_put_by_its_red_pixel() {
    let clear = [0, 0, 0, 0];
    let rgba: Vec<u8> = [[0, 0, 0, 0x81], clear, [0, 0, 0, 0x80], clear, [255, 0, 0, 255], [0, 0, 0, 255]].concat();
    let s = Stamp::of(3, 2, &rgba);
    assert_eq!((s.anchor, &s.cells[..]), ([1, 0], &[false, true, true, true, false, false][..]));
}

/// Stamped at the cell of the thing's place, cut at the map's edge, counted
/// to 7.
#[test]
fn stamps_are_counted_on_their_cells() {
    let game = Game::default();
    let mut shades = Shades::default();
    shades.stamps.insert("a".into(), Some(Stamp { width: 2, height: 2, cells: vec![true, true, false, true], anchor: [1, 0] }));
    let mut cells = vec![0u8; 16];
    shades.stamp(&game, "A".into(), [33.0, 95.0], &mut cells, 4, 4);
    assert_eq!(cells, [0, 0, 0, 0, 0, 0, 0, 0, 16, 16, 0, 0, 0, 16, 0, 0]);
    let mut cells = vec![0u8; 16];
    for _ in 0..9 {
        shades.stamp(&game, "a".into(), [0.0, 0.0], &mut cells, 4, 0);
    }
    assert_eq!(cells[..8], [7, 0, 0, 0, 7, 0, 0, 0]);
}
