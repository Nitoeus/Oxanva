//! Holes in paths that are filled by the even-odd rule.

use tiny_skia::Transform;

use crate::model::{Contour, PathData};
use crate::ops::flatten::{contains, flatten};
use crate::render::shapes::bezier;

/// Turns outlines around so that the nonzero rule, which the app uses, leaves
/// the same holes as the even-odd rule.
pub fn for_even_odd(contours: &mut [Contour]) {
    const MANY: usize = 400;
    if contours.len() > MANY {
        return;
    }
    let polygons: Vec<_> = contours
        .iter()
        .map(|contour| {
            let contours = vec![contour.clone()];
            let path = bezier(&PathData { contours });
            path.map(|path| flatten(&path, Transform::identity()))
                .unwrap_or_default()
        })
        .collect();
    for (index, contour) in contours.iter_mut().enumerate() {
        let Some([first, second, ..]) = polygons[index].first().map(Vec::as_slice) else {
            continue;
        };
        // Corners may touch other outlines, the middle of an edge rarely does.
        let point = [0, 1].map(|axis| (first[axis] + second[axis]) / 2.0);
        let others = polygons.iter().enumerate().filter(|(i, _)| *i != index);
        let depth = others.filter(|(_, other)| contains(other, point)).count();
        let edges = polygons[index].iter().flat_map(|polygon| {
            let next = polygon.iter().cycle().skip(1);
            polygon.iter().zip(next)
        });
        let area: f64 = edges.map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        if (area > 0.0) != (depth % 2 == 0) {
            contour.points.reverse();
            for point in &mut contour.points {
                std::mem::swap(&mut point.handle_in, &mut point.handle_out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::svg::path::parse;

    #[test]
    fn holes_run_the_other_way() {
        let mut contours = parse("M0 0H9V9H0ZM3 3H6V6H3Z");
        for_even_odd(&mut contours);
        let path = bezier(&PathData { contours }).unwrap();
        let polygons = flatten(&path, Transform::identity());
        assert!(contains(&polygons, [1.0, 1.0]));
        assert!(!contains(&polygons, [4.5, 4.5]));
    }
}
