use super::Spread;

fn many(size: u32, square: bool) -> usize {
    Spread { size, square }.spots(64.0).len()
}

#[test]
fn as_many_as_world_editors_brush_puts() {
    assert_eq!([1, 2, 3, 5, 8].map(|n| many(n, true)), [1, 9, 25, 81, 225]);
    assert_eq!([1, 2].map(|n| many(n, false)), [1, 7]);
    let circles = [3, 5, 8].map(|n| many(n, false));
    assert!(circles[0] < 25 && circles[1] < 81 && circles[2] < 225, "{circles:?}");
}

#[test]
fn the_circles_rows_are_laid_as_bricks() {
    let mut spots = Spread { size: 2, square: false }.spots(100.0);
    assert_eq!(spots[0], (0.0, 0.0));
    spots.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    assert_eq!(spots, [(-50.0, -100.0), (50.0, -100.0), (-100.0, 0.0), (0.0, 0.0), (100.0, 0.0), (-50.0, 100.0), (50.0, 100.0)]);
}

#[test]
fn none_nearer_than_its_gap() {
    for square in [false, true] {
        let spots = Spread { size: 5, square }.spots(96.0);
        for (i, a) in spots.iter().enumerate() {
            assert!(spots[..i].iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) > 95.9));
        }
    }
}

#[test]
fn a_size_out_of_bounds_is_the_nearest() {
    assert_eq!(Spread::from_bytes(0, 7), Spread::default());
    assert_eq!(Spread::from_bytes(200, 1), Spread { size: 8, square: true });
    assert_eq!(Spread::from_bytes(5, 1).to_bytes(), [5, 1]);
}
