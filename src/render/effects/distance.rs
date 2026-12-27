//! Growing and shrinking of shapes, for the spread of shadows.

use tiny_skia::Pixmap;

const FAR: f32 = 1.0e12;

/// Grows the opaque part by `amount` pixels, or shrinks it when negative. Only
/// the alpha channel is meaningful afterwards.
pub fn grow(pixmap: &mut Pixmap, amount: f32) {
    let (width, height) = (pixmap.width() as usize, pixmap.height() as usize);
    let strongest = pixmap.pixels().iter().map(|p| p.alpha()).max();
    let strongest = f32::from(strongest.unwrap_or(0));
    if strongest == 0.0 {
        return;
    }
    // See-through shapes grow just like opaque ones.
    let share = |alpha: u8| f32::from(alpha) / strongest;
    let squared = |inside: bool| {
        let start = |alpha: u8| {
            let share = share(alpha);
            let distance = if inside { share - 0.5 } else { 0.5 - share };
            match distance {
                d if d >= 0.5 => FAR,
                d => d.max(0.0).powi(2),
            }
        };
        let mut distances: Vec<f32> = pixmap.pixels().iter().map(|p| start(p.alpha())).collect();
        spread_distances(&mut distances, width, height);
        distances
    };
    let (outside, inside) = (squared(false), squared(true));
    for (index, pixel) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let distance = outside[index].sqrt() - inside[index].sqrt();
        // The edge is between half a pixel and a whole one away from the
        // nearest pixel, depending on how soft it is.
        let cover = (amount - distance + 0.75).clamp(0.0, 1.0);
        *pixel = [(cover * strongest).round() as u8; 4];
    }
}

/// Turns starting values into squared distances to the closest pixel, by
/// Felzenszwalb and Huttenlocher.
fn spread_distances(values: &mut [f32], width: usize, height: usize) {
    let mut line = Envelope::new(width.max(height));
    for x in 0..width {
        line.run(values, x, width, height);
    }
    for y in 0..height {
        line.run(values, y * width, 1, width);
    }
}

/// Memory for one line, so it is only allocated once.
struct Envelope {
    line: Vec<f32>,
    /// Pixels whose parabolas form the lower envelope.
    centers: Vec<usize>,
    /// Where each of these parabolas starts to be the lowest.
    starts: Vec<f32>,
}

impl Envelope {
    fn new(length: usize) -> Self {
        Self {
            line: Vec::with_capacity(length),
            centers: Vec::with_capacity(length),
            starts: Vec::with_capacity(length),
        }
    }

    fn run(&mut self, values: &mut [f32], first: usize, step: usize, length: usize) {
        self.line.clear();
        self.line
            .extend((0..length).map(|index| values[first + index * step]));
        self.centers.clear();
        self.starts.clear();
        let height = |index: usize| self.line[index] + (index * index) as f32;
        for index in 0..length {
            let mut start = f32::MIN;
            while let Some(last) = self.centers.last().copied() {
                start = (height(index) - height(last)) / (2 * (index - last)) as f32;
                if self.starts.last().is_some_and(|known| start <= *known) {
                    self.centers.pop();
                    self.starts.pop();
                    start = f32::MIN;
                } else {
                    break;
                }
            }
            self.centers.push(index);
            self.starts.push(start);
        }
        let mut current = 0;
        for index in 0..length {
            while self
                .starts
                .get(current + 1)
                .is_some_and(|start| *start < index as f32)
            {
                current += 1;
            }
            let center = self.centers[current];
            let distance = index.abs_diff(center) as f32;
            values[first + index * step] = distance * distance + self.line[center];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{Color, Paint, Rect, Transform};

    fn grown(amount: f32) -> Pixmap {
        let mut pixmap = Pixmap::new(40, 40).unwrap();
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(0, 0, 0, 128));
        let rect = Rect::from_xywh(15.0, 15.0, 10.0, 10.0).unwrap();
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
        grow(&mut pixmap, amount);
        pixmap
    }

    #[test]
    fn shapes_grow_and_shrink_evenly() {
        let alpha = |pixmap: &Pixmap, x, y| pixmap.pixel(x, y).unwrap().alpha();
        let larger = grown(5.0);
        for (x, y) in [(11, 20), (28, 20), (20, 11), (20, 28), (20, 20)] {
            assert_eq!(alpha(&larger, x, y), 128, "{x} {y}");
        }
        assert_eq!(alpha(&larger, 8, 20), 0);
        assert_eq!(alpha(&larger, 10, 10), 0, "corners become round");
        let smaller = grown(-3.0);
        assert_eq!(alpha(&smaller, 20, 20), 128);
        assert_eq!(alpha(&smaller, 16, 20), 0);
        assert_eq!(alpha(&grown(-20.0), 20, 20), 0);
    }
}
