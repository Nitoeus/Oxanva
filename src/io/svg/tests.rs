use super::*;
use crate::editor::Editor;
use crate::model::{
    Bounds, Color, Document, EffectKind, NodeKind, Paint, StrokeCap, TextAlign, encode_base64,
    fixtures,
};

/// Imports the elements into an artboard of 1000 x 1000. The drawing has a
/// size of 100 x 100.
fn import(elements: &str) -> (Node, bool) {
    let text = format!(r#"<svg viewBox="0 0 100 100">{elements}</svg>"#);
    let source = Source::parse(&text).unwrap();
    let drawing = source.draw("Drawing", 1.0).unwrap();
    let mut document = Document::new("Test");
    document.add_artboard("Board", Bounds::new(0.0, 0.0, 1000.0, 1000.0));
    let mut editor = Editor::new(document, None);
    let center = Some([50.0, 50.0]);
    let id = editor.add_drawing(drawing.node, drawing.pictures, source.size(), center);
    let node = editor.document().node(id.unwrap()).unwrap();
    (Node::clone(node), drawing.simplified)
}

fn exact(elements: &str) -> Node {
    let (node, simplified) = import(elements);
    assert!(!simplified, "{elements}");
    node
}

fn assert_bounds(node: &Node, expected: [f32; 4]) {
    let Bounds {
        x,
        y,
        width,
        height,
    } = node.bounds;
    let found = [x, y, width, height];
    let is_near = found
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 0.05);
    assert!(is_near, "{found:?} is not {expected:?}");
}

fn color(node: &Node) -> Color {
    node.main_fill().unwrap().paint.main_color()
}

#[test]
fn shapes_stay_shapes() {
    let node = exact(r#"<rect id="Card" x="10" y="20" width="30" height="40" rx="5"/>"#);
    assert_bounds(&node, [10.0, 20.0, 30.0, 40.0]);
    assert_eq!(node.kind, NodeKind::rectangle([5.0; 4]));
    assert_eq!(
        (color(&node), node.name.as_str()),
        (Color::BLACK, "Drawing")
    );

    let node = exact(r#"<circle cx="50" cy="50" r="10" transform="translate(5) scale(2 1)"/>"#);
    assert_bounds(&node, [85.0, 40.0, 40.0, 20.0]);
    assert_eq!(node.kind, NodeKind::ELLIPSE);

    let node = exact(r#"<rect width="20" height="10" transform="rotate(90)"/>"#);
    assert!((node.rotation.abs() - 90.0).abs() < 0.01);
    assert_bounds(&node, [-15.0, 5.0, 20.0, 10.0]);

    // Slanted boxes cannot be rectangles.
    let node = exact(r#"<rect width="10" height="10" transform="skewX(45)"/>"#);
    assert!(matches!(node.kind, NodeKind::Path { .. }));
    assert_bounds(&node, [0.0, 0.0, 20.0, 10.0]);

    let node = exact(r#"<line x1="0" y1="0" x2="30" y2="40" stroke="red"/>"#);
    assert_eq!(node.kind, NodeKind::Line);
    assert!((node.bounds.width - 50.0).abs() < 0.01);

    let node = exact(r#"<polygon points="10,10 30,10 30,50"/>"#);
    assert_bounds(&node, [10.0, 10.0, 20.0, 40.0]);
}

#[test]
fn styles_come_from_everywhere() {
    let node = exact(
        r##"<style>.a{fill:#00f} #b{stroke-width:3}</style>
        <g fill="red" stroke="lime" stroke-linecap="round" color="tan">
            <path d="M0 0h9v9z"/>
            <path class="a" id="b" d="M0 0h9v9z" stroke-dasharray="4"/>
            <path d="M0 0h9v9z" style="fill:currentColor;fill-opacity:50%;stroke:none"/>
            <path d="M0 0h9v9z" fill="none" stroke="none"/>
        </g>"##,
    );
    let children = node.children();
    assert_eq!(children.len(), 3, "invisible shapes are left out");
    let found: Vec<Color> = children.iter().map(|child| color(child)).collect();
    assert_eq!(found, [0xFF0000, 0x0000FF, 0xD2B48C].map(Color::rgb));
    let stroke = &children[1].strokes[0];
    assert_eq!((stroke.width, stroke.dash), (3.0, Some([4.0, 4.0])));
    assert_eq!(stroke.cap, StrokeCap::Round);
    assert_eq!(children[2].fills[0].opacity, 0.5);
    assert!(children[2].strokes.is_empty());
}

#[test]
fn groups_symbols_and_inner_drawings() {
    let node = exact(
        r##"<defs><circle id="dot" r="5"/>
            <symbol id="icon" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol></defs>
        <g opacity=".5"><g opacity=".5"><use href="#dot" x="20" y="20"/></g></g>
        <use xlink:href="#icon" x="40" width="20" height="20" fill="red"/>
        <svg x="70" y="70" width="10" height="20" viewBox="0 0 1 1"><rect width="1" height="1"/>
        </svg>
        <g display="none"><rect width="5" height="5"/></g>"##,
    );
    let children = node.children();
    assert_eq!(children.len(), 4);
    assert_eq!(
        (children[0].name.as_str(), children[0].opacity),
        ("dot", 0.25)
    );
    assert_eq!(color(&children[1]), Color::rgb(0xFF0000));
    assert_eq!(children[1].bounds.width, 20.0);
    assert_bounds(&children[2], [70.0, 75.0, 10.0, 10.0]);
    assert!(!children[3].visible);
}

#[test]
fn clip_paths_become_masks() {
    let clip = r##"<clipPath id="c"><circle cx="50" cy="50" r="20"/></clipPath>"##;
    let node = exact(&format!(
        r##"{clip}<g clip-path="url(#c)"><rect width="100" height="100"/><path d="M0 0H9V9"/></g>"##
    ));
    assert!(matches!(&node.kind, NodeKind::Group { mask: true, .. }));
    assert_eq!(node.children().len(), 3);
    assert_bounds(&node, [30.0, 30.0, 40.0, 40.0]);
    // Clipping to the page changes nothing.
    let node = exact(
        r##"<clipPath id="c"><path d="M0 0"/><rect width="100" height="100"/></clipPath>
        <filter id="f"><feDropShadow dx="9" dy="9" stdDeviation="2"/></filter>
        <g clip-path="url(#c)"><rect x="4" y="4" width="50" height="50" filter="url(#f)"/></g>"##,
    );
    assert_eq!(node.kind, NodeKind::rectangle([0.0; 4]));
    assert_eq!(node.effects.len(), 1);
}

#[test]
fn text_stands_on_its_line() {
    let node = exact(
        r##"<text x="50" y="40" font-size="20" font-family="Nothing, sans-serif"
        text-anchor="middle" font-weight="bold">  Hello
        world </text>"##,
    );
    let NodeKind::Text(content) = &node.kind else {
        panic!("{node:?}");
    };
    assert_eq!(
        (content.text.as_str(), content.font_size),
        ("Hello world", 20.0)
    );
    assert_eq!(
        (content.font_weight, content.align),
        (700, TextAlign::Center)
    );
    assert!((node.bounds.center()[0] - 50.0).abs() < 0.1);
    let baseline = crate::text::shape(content, 0.0).baseline;
    assert!(baseline > 10.0 && (node.bounds.y + baseline - 40.0).abs() < 0.1);

    let node = exact(
        r##"<text y="20" font-family="sans-serif">one <tspan fill="red">two</tspan>
        <tspan x="0" dy="1.2em">three</tspan></text>"##,
    );
    let children = node.children();
    assert_eq!(children.len(), 2);
    assert!((children[1].bounds.y - children[0].bounds.y - 19.2).abs() < 0.1);
}

#[test]
fn parts_of_a_line_become_one_text() {
    let text = |svg: &str| {
        let node = exact(svg);
        let NodeKind::Text(content) = node.kind else {
            panic!("{node:?}");
        };
        content
    };
    let content = text(
        r##"<text y="20" font-family="sans-serif">one <tspan fill="red">two
        <tspan font-weight="bold" font-size="24">three</tspan></tspan> four</text>"##,
    );
    assert_eq!(content.text, "one two three four");
    let looks: Vec<_> = content.spans.iter().map(|s| (s.start, s.end)).collect();
    assert_eq!(looks, [(4, 8), (8, 13)]);
    let three = content.letters_at(9);
    assert_eq!((three.font_size, three.font_weight), (24.0, 700));
    assert_eq!(three.color, Some(Color::rgb(0xFF0000)));
    assert_eq!(content.letters_at(14), content.letters(None));

    // Parts that a text cannot show stay on their own.
    for part in [
        r##"stroke="red""##,
        r##"dy="4""##,
        r##"fill="none" stroke="red""##,
    ] {
        let node = exact(&format!(
            r##"<text y="20" font-family="sans-serif">one <tspan {part}>two</tspan></text>"##
        ));
        assert_eq!(node.children().len(), 2, "{part}");
    }
}

#[test]
fn pictures_and_patterns_are_embedded_once() {
    let data = encode_base64(&fixtures::png());
    let (node, simplified) = import(&format!(
        r##"<defs><pattern id="p" width="1" height="1"><use href="#i"/></pattern>
        <image id="i" width="2" height="2" href="data:image/png;base64,{data}"/></defs>
        <rect width="50" height="50" fill="url(#p)"/>
        <image width="40" height="20" href="data:image/png;base64,{data}"/>"##
    ));
    assert!(!simplified);
    let [shape, picture] = node.children() else {
        panic!("{node:?}");
    };
    let Paint::Image { image, .. } = shape.fills[0].paint else {
        panic!("{shape:?}");
    };
    let NodeKind::Image(content) = &picture.kind else {
        panic!("{picture:?}");
    };
    assert_eq!(image, content.image);
    assert_eq!(
        picture.bounds.width, 20.0,
        "pictures keep their proportions"
    );
    assert!(import(r#"<rect width="9" height="9"/><image href="http://a/b.png"/>"#).1);
}

#[test]
fn shadows_and_blurs() {
    let node = exact(
        r##"<filter id="f"><feFlood flood-opacity="0" result="BackgroundImageFix"/>
        <feColorMatrix in="SourceAlpha" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0"/>
        <feOffset dy="4"/><feGaussianBlur stdDeviation="2"/>
        <feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.5 0"/>
        <feBlend in2="BackgroundImageFix"/><feBlend in="SourceGraphic"/></filter>
        <filter id="g"><feGaussianBlur stdDeviation="3"/></filter>
        <g filter="url(#g)"><rect width="9" height="9" filter="url(#f)"/></g>"##,
    );
    assert_eq!(node.effects[0].kind, EffectKind::LayerBlur);
    let shadow = &node.children()[0].effects[0];
    assert_eq!(shadow.kind, EffectKind::DropShadow);
    assert_eq!((shadow.offset, shadow.size), ([0.0, 4.0], 4.0));
    assert_eq!(shadow.color, Color::rgb(0xFF0000).with_alpha(128));
}

#[test]
fn hostile_and_broken_files() {
    let mut bomb = String::from(r##"<g id="a0"><rect width="1" height="1"/></g>"##);
    for i in 1..30 {
        let link = format!(r##"<use href="#a{}"/>"##, i - 1);
        bomb += &format!(r##"<g id="a{i}">{link}{link}</g>"##);
    }
    let source = Source::parse(&format!("<svg>{bomb}</svg>")).unwrap();
    assert!(source.draw("Bomb", 1.0).is_err());
    let circle = r##"<rect width="1" height="1"/><g id="a"><use href="#a"/></g>"##;
    assert!(import(circle).1);

    for text in ["<svg></svg>", "<svg><rect/></svg>"] {
        assert!(Source::parse(text).unwrap().draw("", 1.0).is_err());
    }
    assert!(Source::parse("<html></html>").is_err());
    for elements in [
        r#"<path d="M0 0L1e38 1e38 1e39 5"/>"#,
        r#"<rect width="1e30" height="1e30"/>"#,
        r#"<rect width="5" height="5" transform="scale(0)"/>"#,
        r#"<text transform="scale(0)">a</text>"#,
        r##"<linearGradient id="a" href="#a"/><rect width="5" height="5" fill="url(#a)"/>"##,
        r#"<circle r="5" stroke="red" stroke-width="nan" stroke-dasharray="-1 0"/>"#,
    ] {
        // Must not panic or place anything unusable.
        let source = Source::parse(&format!("<svg>{elements}</svg>")).unwrap();
        if let Ok(drawing) = source.draw("", 1.0) {
            drawing
                .node
                .walk(&mut |node| assert!(node.bounds.is_valid()));
        }
    }
}

#[test]
fn sizes_and_view_boxes() {
    let size = |attributes: &str| {
        let text = format!("<svg {attributes}/>");
        Source::parse(&text).unwrap().size()
    };
    assert_eq!(size(r#"width="24" height="12px""#), [24.0, 12.0]);
    assert_eq!(size(r#"viewBox="0 0 8 4" width="100%""#), [8.0, 4.0]);
    assert_eq!(size(r#"viewBox="0 0 8 4" height="8""#), [16.0, 8.0]);
    assert_eq!(size(""), [300.0, 150.0]);

    let text = r#"<svg width="40" height="20" viewBox="5 5 10 10"><path stroke="red"
        d="M5 5h10v10z"/></svg>"#;
    let node = Source::parse(text).unwrap().draw("Icon", 2.0).unwrap().node;
    // The square content sits in the middle.
    assert_bounds(&node, [20.0, 0.0, 40.0, 40.0]);
    assert_eq!(node.strokes[0].width, 4.0);

    assert!(is_svg(" <svg/>") && is_svg("<?xml?><svg/>"));
    assert!(!is_svg("svg") && !is_svg("<p><svg/></p>"));
}
