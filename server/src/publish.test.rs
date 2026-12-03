use super::*;

#[test]
fn plain_takes_colour_codes_off() {
    assert_eq!(plain("|cff99ccffПоследние Стражи|r"), "Последние Стражи");
    assert_eq!(plain("|CFFFF0000Red|R and|nmore"), "Red and more");
    assert_eq!(plain("a | b |c no"), "a | b |c no");
}

#[test]
fn header_name_is_the_lobbys() {
    let mut b = b"HM3W\0\0\0\0My |cffffcc00Map|r\0\x01\0\0\0".to_vec();
    b.resize(512, 0);
    assert_eq!(header_name(&b), "My Map");
    assert_eq!(header_name(b"MPQ\x1a"), "");
}
