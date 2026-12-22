use super::*;
use std::f32::consts::PI;

fn area(kind: Kind, cells: [i32; 4]) -> Area {
    Area { name: "A".into(), kind, on: true, cells }
}

#[test]
fn mirrors_of_each_kind_a_middle_line_left_out() {
    let v = [area(Kind::Vertical, [0, 0, 10, 10])];
    assert_eq!(images(&v, 2.0, 3.0), [((8.0, 3.0), (true, false))]);
    // On the middle line: no copy.
    assert!(images(&v, 5.0, 3.0).is_empty());
    let h = [area(Kind::Horizontal, [0, 0, 10, 10])];
    assert_eq!(images(&h, 2.0, 3.0), [((2.0, 7.0), (false, true))]);
    let q = [area(Kind::Quad, [0, 0, 10, 10])];
    let at: Vec<(f32, f32)> = images(&q, 2.0, 3.0).into_iter().map(|(p, _)| p).collect();
    assert_eq!(at, [(8.0, 3.0), (2.0, 7.0), (8.0, 7.0)]);
    // Outside: nothing.
    assert!(images(&q, 11.0, 3.0).is_empty());
}

#[test]
fn the_last_area_on_mirrors_a_point_in_several_off_ones_none() {
    let mut areas = vec![area(Kind::Vertical, [0, 0, 10, 10]), area(Kind::Horizontal, [0, 0, 4, 10])];
    assert_eq!(images(&areas, 2.0, 3.0), [((2.0, 7.0), (false, true))]);
    assert_eq!(overlaps(&areas), [(0, 1)]);
    areas[1].on = false;
    assert_eq!(images(&areas, 2.0, 3.0), [((8.0, 3.0), (true, false))]);
    assert!(overlaps(&areas).is_empty());
    areas[0].on = false;
    assert!(images(&areas, 2.0, 3.0).is_empty());
}

#[test]
fn facings_turned_over_as_places_are() {
    let close = |a: f32, b: f32| ((a - b).rem_euclid(2.0 * PI)).min((b - a).rem_euclid(2.0 * PI)) < 1e-4;
    // Facing right (0): left in a left-right mirror, still right top-bottom.
    assert!(close(facing(0.0, (true, false)), PI));
    assert!(close(facing(0.0, (false, true)), 0.0));
    // Facing up: down top-bottom, up left-right; across: turned a half.
    assert!(close(facing(PI / 2.0, (false, true)), 3.0 * PI / 2.0));
    assert!(close(facing(PI / 2.0, (true, false)), PI / 2.0));
    assert!(close(facing(0.3, (true, true)), 0.3 + PI));
}

#[test]
fn symmetry_bni_read_back_as_written() {
    let mut a = area(Kind::Quad, [2, 4, 34, 36]);
    a.name = "Middle".into();
    let b = Area { name: "Left side".into(), kind: Kind::Horizontal, on: false, cells: [0, 0, 8, 64] };
    let text = write(&[a.clone(), b.clone()]);
    assert!(text.starts_with("[Middle]\nkind=quad\nbox=2 4 34 36\non=1\n\n[Left side]"), "the sections alone: {text}");
    assert_eq!(read(&text), [a, b]);
    // Corners in any order; a box of nothing isn't an area.
    assert_eq!(read("[X]\nbox=10 10 0 0\n[Y]\nbox=3 3 3 9\n")[..], [Area { name: "X".into(), kind: Kind::Vertical, on: true, cells: [0, 0, 10, 10] }]);
}
