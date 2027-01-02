use super::Spread;
use crate::edit::Shape;

fn of(size: u32, shape: Shape) -> Spread {
    Spread { size, shape, mask: Vec::new(), variation: None }
}

fn many(size: u32, shape: Shape) -> usize {
    of(size, shape).spots(64.0).len()
}

#[test]
fn as_many_as_world_editors_brush_puts() {
    assert_eq!([1, 2, 3, 5, 8].map(|n| many(n, Shape::Square)), [1, 9, 25, 81, 225]);
    assert_eq!([1, 2].map(|n| many(n, Shape::Circle)), [1, 7]);
    let circles = [3, 5, 8].map(|n| many(n, Shape::Circle));
    assert!(circles[0] < 25 && circles[1] < 81 && circles[2] < 225, "{circles:?}");
}

#[test]
fn the_circles_rows_are_laid_as_bricks() {
    let mut spots = of(2, Shape::Circle).spots(100.0);
    assert_eq!(spots[0], (0.0, 0.0));
    spots.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    assert_eq!(spots, [(-50.0, -100.0), (50.0, -100.0), (-100.0, 0.0), (0.0, 0.0), (100.0, 0.0), (-50.0, 100.0), (50.0, 100.0)]);
}

#[test]
fn none_nearer_than_its_gap() {
    for shape in [Shape::Circle, Shape::Square, Shape::Diamond] {
        let spots = of(5, shape).spots(96.0);
        for (i, a) in spots.iter().enumerate() {
            assert!(spots[..i].iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) > 95.9));
        }
    }
}

#[test]
fn the_other_shapes_take_the_rows_places_they_reach() {
    assert_eq!([1, 2, 3].map(|n| many(n, Shape::Diamond)), [1, 5, 13]);
    // An L, north up, over 3 by 3: the south's row and the west's column.
    let l = Spread { size: 2, shape: Shape::Mask, mask: vec![1, 1, 1, 1, 0, 0, 1, 0, 0], variation: None };
    let mut spots = l.spots(10.0);
    spots.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(spots, [(-10.0, -10.0), (-10.0, 0.0), (-10.0, 10.0), (0.0, -10.0), (10.0, -10.0)]);
    // One is one, whatever is drawn; nothing drawn, nothing.
    assert_eq!(Spread { size: 1, ..l.clone() }.spots(10.0), [(0.0, 0.0)]);
    assert!(Spread { mask: vec![0; 9], ..l }.spots(10.0).is_empty());
}

#[test]
fn a_variation_asked_for_or_by_chance() {
    let any = Spread::default();
    assert_eq!([0.0, 0.5, 0.99, 1.0].map(|c| any.variation(5, || c)), [0, 2, 4, 0]);
    let third = Spread { variation: Some(3), ..any };
    assert_eq!([5, 2, 1].map(|n| third.variation(n, || 0.0)), [3, 1, 0], "its last, if it hasn't so many");
}
