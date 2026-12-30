#[path = "tests/html.rs"]
mod html_pages;
#[path = "tests/letters.rs"]
mod letters;
#[path = "tests/round_trip.rs"]
mod round_trip;

use std::fs;

use super::*;
use crate::io::TestFolder;
use crate::model::{
    Anchor, BlendMode, Color, Effect, EffectKind, Fill, Gradient, NodeKind, Paint, Stroke,
    StrokeAlign, StrokeCap, StrokeJoin, fixtures,
};
use crate::ops::{group, layout};

fn settings(folder: &TestFolder, formats: &[Format]) -> Settings {
    Settings {
        folder: folder.0.clone(),
        formats: formats.to_vec(),
        scales: vec![1, 2, 3],
    }
}

fn board_target(document: &Document) -> Target {
    let board = &document.artboards[0];
    Target {
        name: board.name.clone(),
        content: Content::Board(board.id),
    }
}

/// Every kind of node with every effect that exporters treat specially.
fn rich_document() -> Document {
    let mut document = fixtures::every_kind();
    let nodes = &mut document.board_mut(1).unwrap().nodes;
    for (index, node) in nodes.iter_mut().enumerate() {
        let node = Arc::make_mut(node);
        node.strokes = vec![Stroke {
            align: StrokeAlign::ALL[index % 3],
            dash: (index % 2 == 0).then_some([4.0, 2.0]),
            cap: StrokeCap::ALL[index % 3],
            join: StrokeJoin::ALL[index % 3],
            ..Stroke::new(Color::rgb(0x3366FF), 2.0)
        }];
        node.rotation = index as f32 * 5.0;
        if index % 4 == 0 {
            let color = Color::BLACK.with_alpha(128);
            node.effects.push(Effect::shadow(color, [3.0, 4.0], 6.0));
        }
    }
    layout::resolve(&mut document);
    document
}

#[test]
fn writes_every_format_without_errors() {
    let folder = TestFolder::new("export");
    let document = rich_document();
    let targets = [board_target(&document), board_target(&document)];
    let report = run(&document, &targets, &settings(&folder, &Format::ALL));
    assert!(report.errors.is_empty(), "{:?}", report.errors);

    let name = &document.artboards[0].name;
    for suffix in [
        ".png", "@2x.png", "@3x.png", ".svg", ".html", ".css", ".json", "-2.png", "-2.svg",
    ] {
        assert!(
            folder.0.join(format!("{name}{suffix}")).exists(),
            "{suffix}"
        );
    }
    let small = image::open(folder.0.join(format!("{name}.png"))).unwrap();
    let large = image::open(folder.0.join(format!("{name}@3x.png"))).unwrap();
    assert_eq!(large.width(), small.width() * 3);

    let used = used_images(&document, &targets[0].content);
    assert_eq!(used.len(), 1);
    assert!(folder.0.join(image_file(&used[0])).exists());
    // Two artboards with three PNGs, SVG, HTML, CSS and JSON, one PDF, one image.
    assert_eq!(report.files, 2 * 7 + 1 + 1);
}

#[test]
fn svg_is_well_formed() {
    let document = rich_document();
    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let svg = svg::export(scene, &Content::Board(1)).unwrap().text;
    // Every reference has a target and every tag is closed.
    for part in svg.split("url(#").skip(1) {
        let id = part.split(')').next().unwrap();
        assert!(svg.contains(&format!("id=\"{id}\"")), "{id}");
    }
    let mut open = Vec::new();
    for tag in svg.split('<').skip(1) {
        let name: String = tag.chars().take_while(|c| !" />\n".contains(*c)).collect();
        let text = tag.split('>').next().unwrap();
        if let Some(name) = tag.strip_prefix('/') {
            assert_eq!(open.pop().as_deref(), name.split('>').next());
        } else if !text.ends_with('/') {
            open.push(name);
        }
    }
    assert!(open.is_empty(), "{open:?}");
    assert!(!svg.contains("NaN") && !svg.contains("inf"));
}

#[test]
fn pdf_offsets_point_at_their_objects() {
    let document = rich_document();
    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let pdf = pdf::export(scene, &[Content::Board(1), Content::Board(1)]).unwrap();
    let find = |needle: &[u8]| {
        pdf.windows(needle.len())
            .rposition(|window| window == needle)
            .unwrap()
    };
    let start = find(b"startxref\n") + 10;
    let table: usize = std::str::from_utf8(&pdf[start..])
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let text = std::str::from_utf8(&pdf[table..]).unwrap();
    let entries: Vec<&str> = text
        .lines()
        .skip(3)
        .take_while(|l| l.ends_with("n "))
        .collect();
    assert!(entries.len() > 8);
    for (index, entry) in entries.iter().enumerate() {
        let offset: usize = entry[..10].parse().unwrap();
        let header = format!("{} 0 obj\n", index + 1);
        assert!(pdf[offset..].starts_with(header.as_bytes()));
    }
}

#[test]
fn css_follows_constraints() {
    let mut document = fixtures::rectangles(&[[350.0, 10.0], [190.0, 100.0]]);
    let node = document.node_mut(2).unwrap();
    node.name = "Başla".to_owned();
    node.constraints.horizontal = Anchor::End;
    node.kind = NodeKind::rectangle([4.0; 4]);
    document.node_mut(3).unwrap().constraints.horizontal = Anchor::Center;
    let css = css::export(&document, "Menu", &Content::Board(1), None);
    assert!(!css.simplified);
    let css = css.text;
    assert!(css.contains(".menu__basla {\n  position: absolute;\n  right: 30px;"));
    assert!(css.contains("left: calc(50% - 10px)"));
    assert!(css.contains("border-radius: 4px"));
}

#[test]
fn css_has_layers_and_effects() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0]]);
    let gradient = Gradient::between(Color::BLACK, Color::WHITE);
    let node = document.node_mut(2).unwrap();
    node.fills = vec![
        Fill::solid(Color::WHITE),
        Fill {
            blend: BlendMode::Multiply,
            ..Fill::new(Paint::Angular(gradient.clone()))
        },
        Fill::new(Paint::Diamond(gradient)),
    ];
    let mut inner = Effect::new(EffectKind::InnerShadow);
    (inner.color, inner.spread) = (Color::BLACK, 2.0);
    node.effects = vec![Effect::shadow(Color::BLACK, [1.0, 2.0], 3.0), inner];
    let export = |document: &Document| css::export(document, "Menu", &Content::Board(1), None);
    let css = export(&document);
    assert!(!css.simplified);
    assert!(
        css.text
            .contains("conic-gradient(from 180deg, #000000 0deg, #FFFFFF 360deg), #FFFFFF;")
    );
    assert!(
        css.text
            .contains("normal, normal, normal, normal, multiply, normal;")
    );
    assert!(
        css.text
            .contains("box-shadow: inset 0 3px 8px 2px #000000, 1px 2px 3px #000000;")
    );

    let node = document.node_mut(2).unwrap();
    node.effects = vec![Effect::new(EffectKind::Grain)];
    assert!(export(&document).simplified, "CSS has no grain");
}

#[test]
fn svg_follows_blends_and_effects() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0]]);
    let node = document.node_mut(2).unwrap();
    node.blend = BlendMode::Screen;
    let gradient = Gradient::between(Color::BLACK, Color::WHITE);
    node.strokes = vec![Stroke {
        fill: Fill::new(Paint::Linear(gradient)),
        cap: StrokeCap::Round,
        ..Stroke::new(Color::BLACK, 2.0)
    }];
    node.effects = vec![
        Effect::new(EffectKind::InnerShadow),
        Effect::new(EffectKind::LayerBlur),
    ];
    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let svg = svg::export(scene, &Content::Board(1)).unwrap();
    assert!(!svg.simplified);
    for part in [
        "mix-blend-mode:screen",
        "stroke=\"url(#paint",
        "stroke-linecap=\"round\"",
        "operator=\"out\"",
        "in=\"on0\" stdDeviation=\"4\"",
    ] {
        assert!(svg.text.contains(part), "{part}");
    }
}

#[test]
fn game_json_has_anchors_and_children() {
    let mut document = fixtures::rectangles(&[[10.0, 20.0], [60.0, 20.0]]);
    let id = group::group(&mut document, &[2, 3]).unwrap();
    let node = document.node_mut(id).unwrap();
    node.constraints.horizontal = Anchor::End;
    let value = game_json::export(&document, "Menu", &Content::Board(1));
    let element = &value["elements"][0];
    assert_eq!(element["anchor"]["min"], serde_json::json!([1.0, 0.0]));
    assert_eq!(
        element["anchor"]["offset_min"],
        serde_json::json!([-390.0, 20.0])
    );
    assert_eq!(element["children"].as_array().unwrap().len(), 2);
    assert_eq!(element["children"][1]["rect"]["x"], 50.0);
}

#[test]
fn reports_files_that_cannot_be_written() {
    let folder = TestFolder::new("blocked");
    let blocker = folder.0.join("file");
    fs::write(&blocker, "x").unwrap();
    let document = fixtures::every_kind();
    let mut settings = settings(&folder, &[Format::Svg]);
    settings.folder = blocker;
    let report = run(&document, &[board_target(&document)], &settings);
    assert_eq!((report.files, report.errors.len()), (0, 1));
}

#[test]
fn background_job_reports_back() {
    let folder = TestFolder::new("job");
    let document = Arc::new(fixtures::rectangles(&[[0.0, 0.0]]));
    let target = Target {
        name: "Item".to_owned(),
        content: Content::Nodes(vec![2]),
    };
    let (sender, receiver) = channel();
    let job = ExportJob::start(
        document,
        vec![target],
        settings(&folder, &[Format::Png]),
        move || sender.send(()).unwrap(),
    )
    .unwrap();
    receiver.recv().unwrap();
    let Progress::Finished(report) = job.poll() else {
        panic!("the job should be done");
    };
    assert_eq!((report.files, report.errors.len()), (3, 0));
}
