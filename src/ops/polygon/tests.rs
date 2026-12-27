use super::*;

fn square(x: f64, y: f64, size: f64) -> Vec<Polygon> {
    vec![vec![
        [x, y],
        [x + size, y],
        [x + size, y + size],
        [x, y + size],
    ]]
}

fn circle(cx: f64, cy: f64, radius: f64) -> Vec<Polygon> {
    let point = |i: i32| {
        let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 96.0).sin_cos();
        [cx + radius * cos, cy + radius * sin]
    };
    vec![(0..96).map(point).collect()]
}

/// Area with holes subtracted.
fn area(polygons: &[Polygon]) -> f64 {
    let signed = |p: &Polygon| {
        let next = p.iter().cycle().skip(1);
        p.iter().zip(next).map(|(a, b)| cross(*a, *b)).sum::<f64>() / 2.0
    };
    polygons.iter().map(signed).sum::<f64>().abs()
}

fn all(a: &[Polygon], b: &[Polygon]) -> [f64; 4] {
    [
        BooleanOp::Union,
        BooleanOp::Subtract,
        BooleanOp::Intersect,
        BooleanOp::Exclude,
    ]
    .map(|op| (area(&combine(a, b, op)) * 100.0).round() / 100.0)
}

#[test]
fn overlapping_squares() {
    let (a, b) = (square(0.0, 0.0, 10.0), square(5.0, 5.0, 10.0));
    assert_eq!(all(&a, &b), [175.0, 75.0, 25.0, 150.0]);
    assert_eq!(combine(&a, &b, BooleanOp::Union)[0].len(), 8);
}

#[test]
fn hole_separate_and_identical_squares() {
    let big = square(0.0, 0.0, 10.0);
    assert_eq!(all(&big, &square(2.0, 2.0, 4.0)), [100.0, 84.0, 16.0, 84.0]);
    assert_eq!(
        all(&big, &square(20.0, 0.0, 10.0)),
        [200.0, 100.0, 0.0, 200.0]
    );
    assert_eq!(all(&big, &big), [100.0, 0.0, 100.0, 0.0]);
}

#[test]
fn squares_sharing_an_edge_merge_cleanly() {
    let merged = combine(
        &square(0.0, 0.0, 10.0),
        &square(10.0, 0.0, 10.0),
        BooleanOp::Union,
    );
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].len(), 4);
    // Partly shared edges, with the corners of one on the side of the other.
    let areas = all(&square(0.0, 0.0, 10.0), &square(10.0, 2.0, 4.0));
    assert_eq!(areas, [116.0, 100.0, 0.0, 116.0]);
}

#[test]
fn curved_shapes_add_up() {
    for shift in [0.0, 0.37, 3.3, 7.77, 13.001, 19.9] {
        let a = circle(0.0, 0.0, 10.0);
        let b = circle(shift, shift / 3.0, 10.0);
        let [union, subtract, intersect, exclude] = all(&a, &b);
        let total = area(&a);
        assert!((union + intersect - 2.0 * total).abs() < 0.1, "{shift}");
        assert!((subtract + intersect - total).abs() < 0.1, "{shift}");
        assert!((exclude - (union - intersect)).abs() < 0.1, "{shift}");
    }
}

#[test]
fn ignores_empty_input() {
    let a = square(0.0, 0.0, 10.0);
    assert_eq!(all(&a, &[]), [100.0, 100.0, 0.0, 100.0]);
    assert_eq!(all(&a, &[vec![[1.0, 1.0], [2.0, 2.0]]])[0], 100.0);
}
