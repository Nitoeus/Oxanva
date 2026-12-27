use super::*;

#[test]
fn a_new_point_does_not_change_the_curve() {
    let mut contour = Contour {
        points: vec![
            PathPoint {
                handle_out: [0.0, 40.0],
                ..PathPoint::corner([0.0, 0.0])
            },
            PathPoint {
                handle_in: [0.0, 40.0],
                ..PathPoint::corner([100.0, 0.0])
            },
        ],
        closed: false,
    };
    let path = |contour: &Contour| PathData {
        contours: vec![contour.clone()],
    };
    let before = path(&contour).bounds().unwrap();
    assert!(insert_point(&mut contour, [50.0, 90.0], 5.0).is_none());
    assert_eq!(insert_point(&mut contour, [50.0, 31.0], 5.0), Some(1));
    assert_eq!(contour.points.len(), 3);
    let after = path(&contour).bounds().unwrap();
    assert!((before.height - after.height).abs() < 0.1);
    assert!((contour.points[1].position[1] - 30.0).abs() < 0.1);
}

#[test]
fn corners_become_smooth_and_back() {
    let points = [[0.0, 0.0], [50.0, 50.0], [100.0, 0.0]].map(PathPoint::corner);
    let mut contour = Contour {
        points: points.to_vec(),
        closed: false,
    };
    toggle_smooth(&mut contour, 1);
    assert_eq!(contour.points[1].handle_out, [25.0, 0.0]);
    toggle_smooth(&mut contour, 1);
    assert_eq!(contour.points, points);
}
