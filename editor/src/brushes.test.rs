use super::*;

#[test]
fn brushes_bni_read_back_as_written_in_their_order() {
    let brushes = vec![
        Brush { name: "Grass, wide".into(), fields: vec![("tool".into(), "texture".into()), ("texture".into(), "Lgrs".into()), ("size".into(), "8".into())] },
        Brush { name: "Footmen".into(), fields: vec![("tool".into(), "place".into()), ("kind".into(), "unit".into()), ("id".into(), "hfoo".into()), ("player".into(), "0".into())] },
    ];
    let text = write(&brushes);
    assert!(text.starts_with("[Grass, wide]\ntool=texture\ntexture=Lgrs\nsize=8\n\n[Footmen]\n"), "the sections alone: {text}");
    assert_eq!(read(&text), brushes);
    assert_eq!(brushes[1].get("id"), Some("hfoo"));
    assert_eq!(brushes[1].get("size"), None);
}

#[test]
fn a_name_twice_one_brush_a_key_again_its_last_value_odd_keys_left_out() {
    let b = read("[Hill]\ntool=raise\nsize=4\n[hill]\nsize=6\nbad key=1\n=2\n");
    assert_eq!(b, vec![Brush { name: "Hill".into(), fields: vec![("tool".into(), "raise".into()), ("size".into(), "6".into())] }]);
    assert_eq!(value(" a,b\n "), "ab");
    assert!(key_ok("cliff_up") && !key_ok("") && !key_ok("a b"));
}
