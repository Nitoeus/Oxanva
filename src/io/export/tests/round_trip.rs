use super::*;

/// Reading our own files back must give the same picture.
#[test]
fn exported_svg_can_be_imported() {
    let mut document = fixtures::every_kind();
    let nodes = &mut document.board_mut(1).unwrap().nodes;
    // Kinds of paint and effects that SVG has no counterpart for.
    nodes.drain(..2);
    for (index, node) in nodes.iter_mut().enumerate() {
        let node = Arc::make_mut(node);
        node.rotation = index as f32 * 20.0;
        if index % 3 == 0 && node.has_strokes() {
            node.strokes = vec![Stroke {
                dash: Some([6.0, 3.0]),
                cap: StrokeCap::Round,
                ..Stroke::new(Color::rgb(0x3366FF), 3.0)
            }];
        }
    }
    layout::resolve(&mut document);
    let mut copy = Document::new("Copy");
    let board = &document.artboards[0];
    copy.add_artboard("HUD", board.bounds);
    let picture = |document: &Document| {
        let images = ImageCache::default();
        let scene = Scene {
            document,
            images: &images,
        };
        scene.board_picture(&document.artboards[0], 1.0).unwrap()
    };
    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let text = svg::export(scene, &Content::Board(1)).unwrap().text;
    let source = crate::io::svg::Source::parse(&text).unwrap();
    let drawing = source.draw("Copy", 1.0).unwrap();
    let mut editor = crate::editor::Editor::new(copy, None);
    editor.add_drawing(drawing.node, drawing.pictures, source.size(), None);

    let (before, after) = (picture(&document), picture(editor.document()));
    let pairs = before.data().iter().zip(after.data());
    let different = pairs.filter(|(a, b)| a.abs_diff(**b) > 24).count();
    let share = different as f32 / before.data().len() as f32;
    if let Some(folder) = std::env::var_os("OXANVA_TEST_PICTURES") {
        let folder = std::path::Path::new(&folder);
        before.save_png(folder.join("before.png")).unwrap();
        after.save_png(folder.join("after.png")).unwrap();
    }
    assert!(share < 0.001, "{share} of the picture is different");
}
