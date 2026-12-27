//! Gaussian blur. Large blurs are approximated by three box blurs.

use tiny_skia::Pixmap;

/// Boxes are too coarse for blurs smaller than this.
const EXACT_BELOW: f32 = 2.0;

/// Blurs premultiplied pixels. Edges behave as if they continued forever.
pub fn blur(pixmap: &mut Pixmap, sigma: f32) {
    if sigma < 0.3 {
        return;
    }
    let (width, height) = (pixmap.width() as usize, pixmap.height() as usize);
    let mut scratch = vec![0; pixmap.data().len()];
    let data = pixmap.data_mut();
    if sigma < EXACT_BELOW {
        let weights = kernel(sigma);
        convolve_lines(data, &mut scratch, [width, height], [1, width], &weights);
        convolve_lines(&scratch, data, [height, width], [width, 1], &weights);
        return;
    }
    for radius in box_radii(sigma) {
        blur_lines(data, &mut scratch, [width, height], [1, width], radius);
        blur_lines(&scratch, data, [height, width], [width, 1], radius);
    }
}

/// Half of a Gaussian, from its center outward. The full curve adds up to 1.
fn kernel(sigma: f32) -> Vec<f32> {
    let reach = (sigma * 3.0).ceil() as usize;
    let mut weights: Vec<f32> = (0..=reach)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let total = weights[0] + 2.0 * weights[1..].iter().sum::<f32>();
    for weight in &mut weights {
        *weight /= total;
    }
    weights
}

/// Like `blur_lines`, with a weight for every distance.
fn convolve_lines(
    source: &[u8],
    target: &mut [u8],
    [length, lines]: [usize; 2],
    [step, line_step]: [usize; 2],
    weights: &[f32],
) {
    for line in 0..lines {
        let start = line * line_step;
        let at = |i: usize| (start + i.min(length - 1) * step) * 4;
        for i in 0..length {
            for channel in 0..4 {
                let value = |i: usize| f32::from(source[at(i) + channel]);
                let mut sum = value(i) * weights[0];
                for (distance, weight) in weights.iter().enumerate().skip(1) {
                    let pair = value(i + distance) + value(i.saturating_sub(distance));
                    sum += pair * weight;
                }
                target[at(i) + channel] = sum.round() as u8;
            }
        }
    }
}

/// Radii of three boxes whose combined deviation is close to `sigma`.
fn box_radii(sigma: f32) -> [usize; 3] {
    let ideal = (4.0 * sigma * sigma + 1.0).sqrt();
    let mut small = ideal.floor() as i32;
    if small % 2 == 0 {
        small -= 1;
    }
    let width = small as f32;
    let small_count =
        (12.0 * sigma * sigma - 3.0 * width * width - 12.0 * width - 9.0) / (-4.0 * width - 4.0);
    let small_count = small_count.round() as i32;
    [0, 1, 2].map(|i| {
        let size = if i < small_count { small } else { small + 2 };
        (size.max(1) / 2) as usize
    })
}

/// Blurs `lines` lines of `length` pixels. `steps` are the distances, in
/// pixels, between neighbors in a line and between lines.
fn blur_lines(
    source: &[u8],
    target: &mut [u8],
    [length, lines]: [usize; 2],
    [step, line_step]: [usize; 2],
    radius: usize,
) {
    let size = (2 * radius + 1) as u32;
    for line in 0..lines {
        let start = line * line_step;
        let at = |i: usize| (start + i.min(length - 1) * step) * 4;
        for channel in 0..4 {
            let value = |i: usize| u32::from(source[at(i) + channel]);
            let mut sum = value(0) * (radius as u32 + 1);
            for i in 1..=radius {
                sum += value(i);
            }
            for i in 0..length {
                target[at(i) + channel] = ((sum + size / 2) / size) as u8;
                sum += value(i + radius + 1);
                sum -= value(i.saturating_sub(radius));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{Color, PremultipliedColorU8};

    #[test]
    fn keeps_flat_areas_and_spreads_points() {
        let mut flat = Pixmap::new(20, 10).unwrap();
        flat.fill(Color::from_rgba8(10, 200, 30, 255));
        let before = flat.clone();
        blur(&mut flat, 4.0);
        assert_eq!(flat, before);

        let mut point = Pixmap::new(41, 41).unwrap();
        point.pixels_mut()[20 * 41 + 20] =
            PremultipliedColorU8::from_rgba(255, 255, 255, 255).unwrap();
        blur(&mut point, 1.0);
        let alpha = |x: u32, y: u32| point.pixel(x, y).unwrap().alpha();
        assert!(alpha(20, 20) > alpha(21, 20) && alpha(21, 20) > alpha(22, 20));
        assert_eq!(alpha(18, 20), alpha(22, 20));
        assert_eq!(alpha(20, 18), alpha(18, 20));
        assert_eq!(alpha(5, 5), 0);
    }

    #[test]
    fn box_sizes_match_the_deviation() {
        for sigma in [2.0, 3.0, 10.0, 50.0] {
            let variance: f32 = box_radii(sigma)
                .iter()
                .map(|r| {
                    let size = (2 * r + 1) as f32;
                    (size * size - 1.0) / 12.0
                })
                .sum();
            assert!((variance.sqrt() - sigma).abs() < 0.4, "{sigma}");
        }
    }

    #[test]
    fn survives_blurs_larger_than_the_picture() {
        let mut tiny = Pixmap::new(1, 3).unwrap();
        blur(&mut tiny, 50.0);
    }
}
