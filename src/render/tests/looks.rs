//! Effects, blending, paints and shapes.

use super::*;
use crate::model::{ArcShape, BlendMode, EffectKind, Fill, ImageFit};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

fn effect(kind: EffectKind, size: f32, spread: f32) -> Effect {
    Effect {
        color: Color::BLACK,
        offset: [0.0; 2],
        size,
        spread,
        ..Effect::new(kind)
    }
}

/// The red square with some effects.
fn with_effects(effects: Vec<Effect>) -> Pixmap {
    picture(&square(|node| node.effects = effects))
}

#[test]
fn inner_shadows_stay_inside() {
    let shadow = Effect {
        offset: [5.0, 0.0],
        ..effect(EffectKind::InnerShadow, 0.0, 0.0)
    };
    let shown = with_effects(vec![shadow]);
    assert_eq!(pixel(&shown, 102, 110), BLACK);
    assert_eq!(pixel(&shown, 107, 110), RED);
    assert_eq!(pixel(&shown, 118, 110), RED);
    assert_eq!(pixel(&shown, 98, 110), WHITE);
}

#[test]
fn glows_grow_by_their_spread() {
    let shown = with_effects(vec![effect(EffectKind::OuterGlow, 0.0, 6.0)]);
    assert_eq!(pixel(&shown, 110, 110), RED);
    for (x, y) in [(96, 110), (123, 110), (110, 96), (110, 123)] {
        assert_eq!(pixel(&shown, x, y), BLACK, "{x} {y}");
    }
    assert_eq!(pixel(&shown, 92, 110), WHITE);
    assert_eq!(pixel(&shown, 95, 95), WHITE, "corners become round");

    let shown = with_effects(vec![effect(EffectKind::InnerGlow, 0.0, 4.0)]);
    assert_eq!(pixel(&shown, 101, 110), BLACK);
    assert_eq!(pixel(&shown, 110, 110), RED);
    assert_eq!(pixel(&shown, 98, 110), WHITE);
}

#[test]
fn blurred_glows_fade_out() {
    let shown = with_effects(vec![effect(EffectKind::OuterGlow, 12.0, 0.0)]);
    let near = pixel(&shown, 122, 110)[0];
    let far = pixel(&shown, 130, 110)[0];
    assert!(near < far && near < 220, "{near} {far}");
}

#[test]
fn layer_blur_softens_the_item() {
    let shown = with_effects(vec![effect(EffectKind::LayerBlur, 3.0, 0.0)]);
    let [_, outside, ..] = pixel(&shown, 121, 110);
    let [_, inside, ..] = pixel(&shown, 118, 110);
    assert!(outside > inside && outside < 250 && inside > 20);
}

#[test]
fn grain_speckles_only_the_item() {
    let shown = with_effects(vec![effect(EffectKind::Grain, 1.0, 0.0)]);
    let reds: std::collections::BTreeSet<u8> =
        (100..120).map(|x| pixel(&shown, x, 110)[0]).collect();
    assert!(reds.len() > 8, "{reds:?}");
    assert_eq!(pixel(&shown, 125, 110), WHITE);
}

#[test]
fn hidden_layers_are_skipped() {
    let shown = picture(&square(|node| {
        let hidden = Effect {
            visible: false,
            ..effect(EffectKind::OuterGlow, 0.0, 6.0)
        };
        node.effects = vec![hidden];
        node.fills.push(Fill {
            visible: false,
            ..Fill::solid(Color::BLACK)
        });
    }));
    assert_eq!(pixel(&shown, 110, 110), RED);
    assert_eq!(pixel(&shown, 96, 110), WHITE);
}

#[test]
fn fills_lie_on_top_of_each_other() {
    let shown = picture(&square(|node| {
        node.fills.push(Fill {
            opacity: 0.5,
            ..Fill::solid(Color::rgb(0x0000FF))
        });
    }));
    let [r, _, b, a] = pixel(&shown, 110, 110);
    assert!((126..=129).contains(&r) && (126..=129).contains(&b) && a == 255);
}

#[test]
fn fills_and_items_blend() {
    let cyan = Color::rgb(0x00FFFF);
    let yellow = Color::rgb(0xFFFF00);
    let shown = picture(&square(|node| {
        node.fills = vec![
            Fill::solid(yellow),
            Fill {
                blend: BlendMode::Multiply,
                ..Fill::solid(cyan)
            },
        ];
    }));
    assert_eq!(pixel(&shown, 110, 110), GREEN);

    let mut document = fixtures::rectangles(&[[100.0, 100.0], [110.0, 100.0]]);
    let node = document.node_mut(2).unwrap();
    node.set_fill(Paint::Solid(yellow));
    let node = document.node_mut(3).unwrap();
    node.set_fill(Paint::Solid(cyan));
    node.blend = BlendMode::Multiply;
    let shown = picture(&document);
    assert_eq!(pixel(&shown, 115, 110), GREEN);
    assert_eq!(pixel(&shown, 125, 110), [0, 255, 255, 255]);
}

#[test]
fn angular_and_diamond_gradients() {
    let mut gradient = Gradient::between(Color::BLACK, Color::WHITE);
    gradient.angle = 0.0;
    let paint = Paint::Angular(gradient.clone());
    let shown = picture(&square(|node| node.set_fill(paint)));
    for (x, y, expected) in [(118, 110, 64), (110, 118, 128), (101, 110, 191)] {
        let [value, ..] = pixel(&shown, x, y);
        assert!(value.abs_diff(expected) < 8, "{x} {y}: {value}");
    }
    let paint = Paint::Diamond(gradient);
    let shown = picture(&square(|node| node.set_fill(paint)));
    assert!(pixel(&shown, 110, 110)[0] < 30);
    assert!(pixel(&shown, 101, 110)[0] > 200);
    assert_eq!(pixel(&shown, 102, 102), WHITE);
}

#[test]
fn pictures_and_gradients_paint_shapes_and_lines() {
    let mut document = square(|node| {
        node.set_fill(Paint::Image {
            image: 9,
            fit: ImageFit::Stretch,
        });
        let gradient = Gradient::between(Color::BLACK, Color::BLACK);
        node.strokes = vec![Stroke {
            fill: Fill::new(Paint::Angular(gradient)),
            align: StrokeAlign::Outside,
            ..Stroke::new(Color::WHITE, 4.0)
        }];
    });
    assert_eq!(pixel(&picture(&document), 98, 110), BLACK);
    document.images.push(Arc::new(ImageAsset {
        id: 9,
        name: "colors.png".to_owned(),
        width: 2,
        height: 2,
        data: fixtures::png(),
    }));
    let shown = picture(&document);
    assert_eq!(pixel(&shown, 101, 101), RED);
    assert_eq!(pixel(&shown, 118, 101), GREEN);
}

#[test]
fn rings_and_smooth_corners() {
    let ring = |arc: ArcShape| {
        picture(&square(|node| {
            node.bounds.width = 40.0;
            node.bounds.height = 40.0;
            node.kind = NodeKind::Ellipse { arc };
        }))
    };
    let shown = ring(ArcShape {
        hole: 0.5,
        ..ArcShape::FULL
    });
    assert_eq!(pixel(&shown, 120, 120), WHITE);
    assert_eq!(pixel(&shown, 104, 120), RED);
    let shown = ring(ArcShape {
        start: 0.0,
        sweep: 90.0,
        hole: 0.0,
    });
    let quarters = [(127, 113), (127, 127), (113, 127), (113, 113)];
    let filled = quarters.map(|(x, y)| pixel(&shown, x, y) == RED);
    assert_eq!(filled.iter().filter(|is_red| **is_red).count(), 1);

    let corner = |smoothing| {
        let shown = picture(&square(|node| {
            node.bounds.width = 100.0;
            node.bounds.height = 100.0;
            node.kind = NodeKind::Rectangle {
                corner_radii: [30.0; 4],
                smoothing,
            };
        }));
        // How much of the top edge is covered.
        (100..150)
            .filter(|x| pixel(&shown, *x, 100) != WHITE)
            .count()
    };
    assert!(corner(1.0) < corner(0.0), "the curve starts earlier");
}
