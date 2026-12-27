//! Boolean operations on polygons.
//!
//! All edges are cut where they cross. An edge piece belongs to the result's
//! outline when exactly one of its sides is inside the result.

use std::collections::{HashMap, HashSet};

pub type Point = [f64; 2];
pub type Polygon = Vec<Point>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Subtract,
    Intersect,
    Exclude,
}

/// Points are rounded to this grid so that equal corners compare equal.
const GRID: f64 = 1024.0;
/// How far from an edge its two sides are tested.
const SIDE: f64 = 0.004;

type GridPoint = [i64; 2];

fn to_grid(point: Point) -> GridPoint {
    point.map(|value| (value * GRID).round() as i64)
}

fn from_grid(point: GridPoint) -> Point {
    point.map(|value| value as f64 / GRID)
}

/// Combines two sets of polygons. Areas are found with the nonzero rule, and
/// holes in the result run opposite to their outline.
pub fn combine(a: &[Polygon], b: &[Polygon], op: BooleanOp) -> Vec<Polygon> {
    let (a, b) = (snapped(a), snapped(b));
    let edges = split(a.iter().chain(&b).flat_map(|p| edges_of(p)).collect());
    let is_inside = |point: Point| {
        let (in_a, in_b) = (winding(&a, point) != 0, winding(&b, point) != 0);
        match op {
            BooleanOp::Union => in_a || in_b,
            BooleanOp::Subtract => in_a && !in_b,
            BooleanOp::Intersect => in_a && in_b,
            BooleanOp::Exclude => in_a != in_b,
        }
    };

    let mut outline: HashMap<GridPoint, Vec<GridPoint>> = HashMap::new();
    for (from, to) in edges {
        let (p, q) = (from_grid(from), from_grid(to));
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        let normal = [
            -(q[1] - p[1]) / length * SIDE,
            (q[0] - p[0]) / length * SIDE,
        ];
        let middle = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        let left = is_inside([middle[0] + normal[0], middle[1] + normal[1]]);
        let right = is_inside([middle[0] - normal[0], middle[1] - normal[1]]);
        match (left, right) {
            (true, false) => outline.entry(from).or_default().push(to),
            (false, true) => outline.entry(to).or_default().push(from),
            _ => {}
        }
    }
    join(outline)
}

fn snapped(polygons: &[Polygon]) -> Vec<Vec<GridPoint>> {
    polygons
        .iter()
        .map(|polygon| {
            let mut points: Vec<GridPoint> = polygon.iter().copied().map(to_grid).collect();
            points.dedup();
            while points.len() > 1 && points.first() == points.last() {
                points.pop();
            }
            points
        })
        .filter(|points| points.len() > 2)
        .collect()
}

fn edges_of(points: &[GridPoint]) -> impl Iterator<Item = (GridPoint, GridPoint)> {
    let next = points.iter().cycle().skip(1);
    points.iter().copied().zip(next.copied())
}

/// Cuts edges at every crossing and drops duplicates.
fn split(edges: Vec<(GridPoint, GridPoint)>) -> HashSet<(GridPoint, GridPoint)> {
    let mut cuts: Vec<Vec<GridPoint>> = edges.iter().map(|(p, q)| vec![*p, *q]).collect();
    for i in 0..edges.len() {
        for j in i + 1..edges.len() {
            if !boxes_touch(edges[i], edges[j]) {
                continue;
            }
            for point in crossings(edges[i], edges[j]) {
                cuts[i].push(point);
                cuts[j].push(point);
            }
        }
    }
    let mut pieces = HashSet::new();
    for ((from, to), mut points) in edges.into_iter().zip(cuts) {
        let along = |p: &GridPoint| {
            (p[0] - from[0]) as f64 * (to[0] - from[0]) as f64
                + (p[1] - from[1]) as f64 * (to[1] - from[1]) as f64
        };
        points.sort_by(|a, b| along(a).total_cmp(&along(b)));
        points.dedup();
        for pair in points.windows(2) {
            pieces.insert((pair[0].min(pair[1]), pair[0].max(pair[1])));
        }
    }
    pieces
}

fn boxes_touch(a: (GridPoint, GridPoint), b: (GridPoint, GridPoint)) -> bool {
    (0..2).all(|i| {
        a.0[i].min(a.1[i]) <= b.0[i].max(b.1[i]) + 1 && b.0[i].min(b.1[i]) <= a.0[i].max(a.1[i]) + 1
    })
}

/// Shared points of two edges, including ends that touch the other edge.
fn crossings(a: (GridPoint, GridPoint), b: (GridPoint, GridPoint)) -> Vec<GridPoint> {
    let mut points: Vec<GridPoint> = [a.0, a.1]
        .into_iter()
        .filter(|p| lies_on(*p, b))
        .chain([b.0, b.1].into_iter().filter(|p| lies_on(*p, a)))
        .collect();
    if points.is_empty() {
        let (p, r) = (from_grid(a.0), difference(from_grid(a.1), from_grid(a.0)));
        let (q, s) = (from_grid(b.0), difference(from_grid(b.1), from_grid(b.0)));
        let denominator = cross(r, s);
        if denominator != 0.0 {
            let gap = difference(q, p);
            let t = cross(gap, s) / denominator;
            let u = cross(gap, r) / denominator;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                points.push(to_grid([p[0] + t * r[0], p[1] + t * r[1]]));
            }
        }
    }
    points
}

/// Whether a point is within one grid step of an edge.
fn lies_on(point: GridPoint, edge: (GridPoint, GridPoint)) -> bool {
    let (from, to) = edge;
    let direction = [(to[0] - from[0]) as f64, (to[1] - from[1]) as f64];
    let offset = [(point[0] - from[0]) as f64, (point[1] - from[1]) as f64];
    let length_squared = direction[0].powi(2) + direction[1].powi(2);
    let t = (offset[0] * direction[0] + offset[1] * direction[1]) / length_squared;
    let distance = cross(direction, offset).abs() / length_squared.sqrt();
    (0.0..=1.0).contains(&t) && distance <= 0.75
}

fn difference(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn winding(polygons: &[Vec<GridPoint>], point: Point) -> i32 {
    let mut winding = 0;
    for (from, to) in polygons.iter().flat_map(|p| edges_of(p)) {
        let (from, to) = (from_grid(from), from_grid(to));
        let side = cross(difference(to, from), difference(point, from));
        if from[1] <= point[1] && to[1] > point[1] && side > 0.0 {
            winding += 1;
        } else if from[1] > point[1] && to[1] <= point[1] && side < 0.0 {
            winding -= 1;
        }
    }
    winding
}

/// Links edge pieces into closed outlines.
fn join(mut outline: HashMap<GridPoint, Vec<GridPoint>>) -> Vec<Polygon> {
    let mut result = Vec::new();
    // Sorted so that the same input always gives the same output.
    let mut starts: Vec<GridPoint> = outline.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        while let Some(mut current) = outline.get_mut(&start).and_then(Vec::pop) {
            let mut points = vec![start];
            while current != start {
                points.push(current);
                let Some(next) = outline.get_mut(&current).and_then(Vec::pop) else {
                    break;
                };
                current = next;
            }
            let points = without_straight_points(&points);
            if current == start && points.len() > 2 {
                result.push(points.into_iter().map(from_grid).collect());
            }
        }
    }
    result
}

/// Removes points that sit on the line between their neighbors.
fn without_straight_points(points: &[GridPoint]) -> Vec<GridPoint> {
    let count = points.len();
    (0..count)
        .filter(|&i| {
            let previous = points[(i + count - 1) % count];
            let next = points[(i + 1) % count];
            previous == next || !lies_on(points[i], (previous, next))
        })
        .map(|i| points[i])
        .collect()
}

#[cfg(test)]
mod tests;
