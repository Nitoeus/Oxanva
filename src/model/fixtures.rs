//! Documents shared by tests across the crate.

use std::sync::Arc;

use super::{
    Action, ArcShape, Artboard, BlendMode, Bounds, Color, Component, ComponentState, Contour,
    Document, Effect, EffectKind, Fill, Gradient, GroupLayout, Id, ImageAsset, ImageContent,
    ImageFit, Link, Node, NodeKind, Paint, PathData, PathPoint, State, Stroke, TextContent,
    Transition, Trigger,
};

pub fn rectangle(id: Id, x: f32, y: f32) -> Node {
    let kind = NodeKind::rectangle([0.0; 4]);
    let mut node = Node::new(
        id,
        &format!("Rectangle {id}"),
        Bounds::new(x, y, 20.0, 20.0),
        kind,
    );
    node.set_fill(Paint::Solid(Color::rgb(0xFF0000)));
    node
}

/// Artboard 1 with rectangles 2, 3, ... at the given positions.
pub fn rectangles(positions: &[[f32; 2]]) -> Document {
    let mut document = Document::new("test");
    let board = document.add_artboard("Board", Bounds::new(0.0, 0.0, 400.0, 300.0));
    for [x, y] in positions {
        let id = document.allocate_id();
        document.push(board, rectangle(id, *x, *y));
    }
    document
}

/// A 2x2 PNG: red, green, blue, white.
pub fn png() -> Vec<u8> {
    let pixels = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let image = image::RgbaImage::from_raw(2, 2, pixels).unwrap();
    let mut file = std::io::Cursor::new(Vec::new());
    image.write_to(&mut file, image::ImageFormat::Png).unwrap();
    file.into_inner()
}

/// One artboard using every node kind, effect, component and link type.
pub fn every_kind() -> Document {
    let mut document = Document::new("Oyun menüsü");
    let board = document.add_artboard("HUD", Bounds::new(-100.0, 0.0, 640.0, 480.0));
    let image = document.allocate_id();
    document.images.push(Arc::new(ImageAsset {
        id: image,
        name: "icon.png".to_owned(),
        width: 2,
        height: 2,
        data: png(),
    }));

    let component = document.allocate_id();
    let master = document.allocate_id();
    let mut master_board = Artboard::new(master, "Button", Bounds::new(0.0, 0.0, 80.0, 30.0));
    let label = document.allocate_id();
    master_board
        .nodes
        .push(Arc::new(rectangle(label, 5.0, 5.0)));
    document.components.push(Arc::new(Component {
        id: component,
        name: "Button".to_owned(),
        states: vec![ComponentState {
            state: State::Default,
            name: None,
            board: Arc::new(master_board),
        }],
    }));

    let curve = PathData {
        contours: vec![Contour {
            points: vec![
                PathPoint::corner([0.0, 0.0]),
                PathPoint {
                    position: [1.0, 1.0],
                    handle_in: [0.0, -0.5],
                    handle_out: [0.0, 0.0],
                },
            ],
            closed: true,
        }],
    };
    let child = Arc::new(rectangle(document.allocate_id(), 0.0, 0.0));
    let kinds = vec![
        NodeKind::Rectangle {
            corner_radii: [8.0, 8.0, 0.0, 0.0],
            smoothing: 0.6,
        },
        NodeKind::ELLIPSE,
        NodeKind::Polygon { sides: 6 },
        NodeKind::Star {
            points: 4,
            inner: 0.5,
        },
        NodeKind::Ellipse {
            arc: ArcShape {
                start: 30.0,
                sweep: 200.0,
                hole: 0.6,
            },
        },
        NodeKind::Line,
        NodeKind::Path { path: curve },
        NodeKind::Text(TextContent::new("Başla <&>", 24.0)),
        NodeKind::Image(ImageContent {
            image,
            crop: [0.0; 4],
            nine_slice: None,
        }),
        NodeKind::Group {
            children: vec![child],
            layout: GroupLayout::Repeat {
                columns: 2,
                rows: 2,
                gap: [4.0, 4.0],
                cell: [20.0, 20.0],
            },
            mask: false,
        },
        NodeKind::Instance {
            component,
            state: State::Default,
            overrides: Vec::new(),
        },
    ];
    for (index, kind) in kinds.into_iter().enumerate() {
        let id = document.allocate_id();
        let bounds = Bounds::new(20.0 + 60.0 * index as f32, 40.0, 48.0, 48.0);
        let mut node = Node::new(id, &format!("Node {id}"), bounds, kind);
        node.set_fill(Paint::Linear(Gradient::between(
            Color::rgb(0xED93B1),
            Color::rgb(0x4B1528),
        )));
        node.strokes = vec![Stroke::new(Color::BLACK, 2.0)];
        node.rotation = 15.0;
        document.push(board, node);
    }
    let first = document.children(board).unwrap()[0].id;
    let node = document.node_mut(first).unwrap();
    node.effects = EffectKind::ALL.map(Effect::new).into();
    let second = document.children(board).unwrap()[1].id;
    let node = document.node_mut(second).unwrap();
    node.blend = BlendMode::Multiply;
    let gradient = Gradient::between(Color::WHITE, Color::BLACK);
    let picture = Paint::Image {
        image,
        fit: ImageFit::Tile,
    };
    for paint in [
        Paint::Angular(gradient.clone()),
        Paint::Diamond(gradient),
        picture,
    ] {
        let mut fill = Fill::new(paint);
        fill.blend = BlendMode::Overlay;
        fill.opacity = 0.7;
        node.fills.push(fill);
    }

    let id = document.allocate_id();
    document.links.push(Link {
        id,
        source: first,
        trigger: Trigger::Key("Enter".to_owned()),
        action: Action::Navigate(board),
        transition: Transition::AutoAnimate,
        duration_ms: 300,
    });
    document.start = Some(board);
    document
}
