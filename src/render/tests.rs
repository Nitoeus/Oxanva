mod looks;

use std::sync::Arc;

use tiny_skia::Pixmap;

use super::{ImageCache, Scene};
use crate::model::{
    Color, Document, Effect, Gradient, ImageAsset, ImageContent, Node, NodeKind, Paint, State,
    Stroke, StrokeAlign, fixtures,
};
use crate::ops::{components, group, layout};

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn picture(document: &Document) -> Pixmap {
    let images = ImageCache::default();
    let scene = Scene {
        document,
        images: &images,
    };
    scene.board_picture(&document.artboards[0], 1.0).unwrap()
}

fn pixel(picture: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let color = picture.pixel(x, y).unwrap().demultiply();
    [color.red(), color.green(), color.blue(), color.alpha()]
}

/// A document with one 20x20 red square at (100, 100).
fn square(change: impl FnOnce(&mut Node)) -> Document {
    let mut document = fixtures::rectangles(&[[100.0, 100.0]]);
    change(document.node_mut(2).unwrap());
    document
}

#[test]
fn fills_and_skips_hidden_nodes() {
    let shown = picture(&square(|_| {}));
    assert_eq!((shown.width(), shown.height()), (400, 300));
    assert_eq!(pixel(&shown, 110, 110), RED);
    assert_eq!(pixel(&shown, 99, 110), WHITE);
    assert_eq!(pixel(&shown, 120, 110), WHITE);
    let hidden = picture(&square(|node| node.visible = false));
    assert_eq!(pixel(&hidden, 110, 110), WHITE);
}

#[test]
fn opacity_mixes_with_the_background() {
    let half = picture(&square(|node| node.opacity = 0.5));
    let [r, g, b, a] = pixel(&half, 110, 110);
    assert_eq!((r, a), (255, 255));
    assert!((126..=129).contains(&g) && g == b);
}

#[test]
fn gradient_runs_along_its_angle() {
    let shown = picture(&square(|node| {
        let mut gradient = Gradient::between(Color::BLACK, Color::WHITE);
        gradient.angle = 90.0;
        node.set_fill(Paint::Linear(gradient));
    }));
    let left = pixel(&shown, 101, 110)[0];
    let right = pixel(&shown, 118, 110)[0];
    assert!(left < 40 && right > 215, "{left} {right}");
    assert_eq!(pixel(&shown, 110, 101), pixel(&shown, 110, 118));
}

#[test]
fn stroke_alignment_stays_on_its_side() {
    let green = Color::rgb(0x00FF00);
    let green_pixel = [0, 255, 0, 255];
    let cases = [
        (StrokeAlign::Inside, 100, 103, 99),
        (StrokeAlign::Outside, 99, 96, 100),
        (StrokeAlign::Center, 98, 101, 97),
    ];
    for (align, near, far, clear) in cases {
        let shown = picture(&square(|node| {
            node.strokes = vec![Stroke {
                align,
                ..Stroke::new(green, 4.0)
            }];
        }));
        assert_eq!(pixel(&shown, near, 110), green_pixel, "{align:?}");
        assert_eq!(pixel(&shown, far, 110), green_pixel, "{align:?}");
        assert_ne!(pixel(&shown, clear, 110), green_pixel, "{align:?}");
    }
}

#[test]
fn shadow_falls_beside_the_shape() {
    let shown = picture(&square(|node| {
        node.effects = vec![Effect::shadow(Color::BLACK, [30.0, 0.0], 0.0)];
    }));
    assert_eq!(pixel(&shown, 110, 110), RED);
    assert_eq!(pixel(&shown, 140, 110), [0, 0, 0, 255]);
    assert_eq!(pixel(&shown, 110, 125), WHITE);
}

#[test]
fn shadow_of_a_node_outside_the_artboard_is_visible() {
    let shown = picture(&square(|node| {
        node.bounds.x = -30.0;
        node.effects = vec![Effect::shadow(Color::BLACK, [40.0, 0.0], 0.0)];
    }));
    assert_eq!(pixel(&shown, 20, 110), [0, 0, 0, 255]);
}

#[test]
fn background_blur_softens_what_is_behind() {
    let mut document = fixtures::rectangles(&[[100.0, 100.0], [110.0, 100.0]]);
    let glass = document.node_mut(3).unwrap();
    glass.fills.clear();
    glass.effects = vec![Effect::background_blur(3.0)];
    let shown = picture(&document);
    let [_, edge, ..] = pixel(&shown, 120, 110);
    assert!((60..200).contains(&edge), "{edge}");
    assert_eq!(
        pixel(&shown, 105, 110),
        RED,
        "outside the glass is untouched"
    );
}

#[test]
fn masks_cut_out_the_other_children() {
    let mut document = fixtures::rectangles(&[[100.0, 100.0], [110.0, 110.0]]);
    let blue = Paint::Solid(Color::rgb(0x0000FF));
    document.node_mut(3).unwrap().set_fill(blue);
    let id = group::mask(&mut document, &[2, 3]).unwrap();
    layout::resolve(&mut document);
    let shown = picture(&document);
    assert_eq!(document.node(id).unwrap().size(), [20.0, 20.0]);
    assert_eq!(pixel(&shown, 115, 115), [0, 0, 255, 255]);
    assert_eq!(
        pixel(&shown, 105, 105),
        WHITE,
        "the mask itself is not drawn"
    );
    assert_eq!(pixel(&shown, 125, 125), WHITE);
}

#[test]
fn repeat_grids_and_instances_draw_their_content() {
    let mut document = square(|_| {});
    group::repeat(&mut document, &[2]).unwrap();
    layout::resolve(&mut document);
    let shown = picture(&document);
    for x in [110, 146, 182] {
        assert_eq!(pixel(&shown, x, 110), RED);
    }
    assert_eq!(pixel(&shown, 128, 110), WHITE);

    let mut document = square(|_| {});
    let instance = components::create(&mut document, &[2]).unwrap();
    let component = document.components[0].id;
    let hover = components::add_state(&mut document, component, State::Hover).unwrap();
    let id = document.children(hover).unwrap()[0].id;
    let black = Paint::Solid(Color::BLACK);
    document.node_mut(id).unwrap().set_fill(black);
    assert_eq!(pixel(&picture(&document), 110, 110), RED);
    if let NodeKind::Instance { state, .. } = &mut document.node_mut(instance).unwrap().kind {
        *state = State::Hover;
    }
    assert_eq!(pixel(&picture(&document), 110, 110), [0, 0, 0, 255]);
}

#[test]
fn images_crop_and_nine_slice() {
    let mut document = square(|node| {
        node.kind = NodeKind::Image(ImageContent {
            image: 9,
            crop: [0.0; 4],
            nine_slice: Some([1.0; 4]),
        });
        node.bounds.width = 40.0;
    });
    document.images.push(Arc::new(ImageAsset {
        id: 9,
        name: "colors.png".to_owned(),
        width: 2,
        height: 2,
        data: fixtures::png(),
    }));
    let shown = picture(&document);
    assert_eq!(pixel(&shown, 100, 100), RED);
    assert_eq!(pixel(&shown, 139, 100), [0, 255, 0, 255]);

    if let NodeKind::Image(content) = &mut document.node_mut(2).unwrap().kind {
        content.nine_slice = None;
        content.crop = [0.5, 0.5, 0.0, 0.0];
    }
    assert_eq!(pixel(&picture(&document), 135, 115), WHITE);
}

#[test]
fn selection_pictures_are_cropped_and_scaled() {
    let document = square(|node| node.rotation = 90.0);
    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let shown = scene.nodes_picture(&[2], 3.0).unwrap();
    assert_eq!((shown.width(), shown.height()), (60, 60));
    assert_eq!(pixel(&shown, 1, 1), RED);
    assert!(scene.nodes_picture(&[2], 10_000.0).is_none());
    assert!(scene.nodes_picture(&[], 1.0).is_none());
}

#[test]
fn draws_every_kind() {
    let mut document = fixtures::every_kind();
    layout::resolve(&mut document);
    let blank = {
        let mut empty = document.clone();
        empty.board_mut(1).unwrap().nodes.clear();
        picture(&empty)
    };
    for node in &document.artboards[0].nodes {
        let mut single = document.clone();
        single.board_mut(1).unwrap().nodes = vec![Arc::clone(node)];
        assert_ne!(picture(&single), blank, "{:?} drew nothing", node.kind);
    }
}
