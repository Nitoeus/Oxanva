use super::*;
use crate::model::{Guide, fixtures::rectangles};

fn snapper(places: &[[f32; 2]], moving: Id, grid: Option<f32>) -> Snapper {
    let mut document = rectangles(places);
    document.board_mut(1).unwrap().guides.push(Guide {
        direction: Direction::Vertical,
        position: 333.0,
    });
    Snapper::new(&document, &document.artboards[0], &[moving], grid, true)
}

fn moved(snapper: &Snapper, x: f32, y: f32) -> [f32; 2] {
    let snapped = snapper.snap_box(Bounds::new(x, y, 20.0, 20.0), 4.0);
    [x + snapped.delta[0], y + snapped.delta[1]]
}

#[test]
fn edges_centers_and_guides_attract() {
    let snapper = snapper(&[[50.0, 50.0], [0.0, 0.0]], 3, None);
    assert_eq!(moved(&snapper, 52.0, 100.4), [50.0, 100.0]);
    assert_eq!(moved(&snapper, 71.0, 33.0), [70.0, 30.0]);
    assert_eq!(
        moved(&snapper, 188.0, 139.0),
        [190.0, 140.0],
        "board center"
    );
    assert_eq!(moved(&snapper, 331.0, 200.0), [333.0, 200.0], "guide");
    assert_eq!(moved(&snapper, 100.0, 200.0), [100.0, 200.0]);
}

#[test]
fn shows_lines_and_distances() {
    let snapper = snapper(&[[50.0, 50.0], [0.0, 0.0]], 3, None);
    let snapped = snapper.snap_box(Bounds::new(100.0, 51.0, 20.0, 20.0), 4.0);
    assert_eq!(snapped.delta, [0.0, -1.0]);
    assert!(snapped.hints.contains(&Hint::Align {
        axis: Axis::Vertical,
        at: 50.0,
        from: 50.0,
        to: 120.0,
    }));
    assert!(snapped.hints.contains(&Hint::Distance {
        axis: Axis::Horizontal,
        from: 70.0,
        to: 100.0,
        at: 60.0,
    }));
}

#[test]
fn finds_the_even_gap() {
    let snapper = snapper(&[[10.0, 50.0], [130.0, 50.0], [0.0, 0.0]], 4, None);
    // The free space is 30 to 130, so the middle is at 70.
    assert_eq!(moved(&snapper, 72.0, 50.0)[0], 70.0);
}

#[test]
fn falls_back_to_the_grid() {
    let snapper = snapper(&[[0.0, 0.0]], 2, Some(8.0));
    assert_eq!(moved(&snapper, 83.0, 53.0), [80.0, 56.0]);
    let point = snapper.snap_point([83.0, 53.0], [true, false], 1.0);
    assert_eq!(point.delta, [-3.0, 0.0]);
}
