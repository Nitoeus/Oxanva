use super::*;
use crate::model::{Bounds, LetterLook, Node, TextContent};

/// Every format shows letters with a color of their own.
#[test]
fn letters_keep_their_color_everywhere() {
    let red = Color::rgb(0xFF0000);
    let mut content = TextContent::new("HH HH", 60.0);
    let look = LetterLook {
        color: Some(red),
        underline: Some(true),
        ..LetterLook::default()
    };
    content.restyle(Some(3..5), &look);
    let mut document = Document::new("Letters");
    let area = Bounds::new(0.0, 0.0, 300.0, 100.0);
    let board = document.add_artboard("Board", area);
    let id = document.allocate_id();
    let mut node = Node::new(id, "Text", area, NodeKind::Text(content));
    node.set_fill(Paint::Solid(Color::rgb(0x0000FF)));
    document
        .board_mut(board)
        .unwrap()
        .nodes
        .push(Arc::new(node));
    layout::resolve(&mut document);

    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let picture = scene.board_picture(&document.artboards[0], 1.0).unwrap();
    let columns = |wanted: [u8; 3]| {
        let width = picture.width();
        let pixels = picture.pixels().iter().enumerate();
        let found = pixels.filter(move |(_, p)| [p.red(), p.green(), p.blue()] == wanted);
        found.map(move |(at, _)| at as u32 % width)
    };
    let last_blue = columns([0, 0, 255]).max().expect("blue letters");
    let first_red = columns([255, 0, 0]).min().expect("red letters");
    assert!(last_blue < first_red);

    let board = Content::Board(board);
    let text = svg::export(scene, &board).unwrap().text;
    assert_eq!(text.matches("fill=\"#FF0000\"").count(), 1);
    assert_eq!(text.matches("fill=\"#0000FF\"").count(), 1);
    let css = css::export(&document, "Board", &board, None);
    assert!(css.simplified, "the person is told about the missing color");
    let page = css::export(&document, "Board", &board, Some(&css::Pages::new()));
    assert!(!page.simplified, "the page has a span for it");
    let json = game_json::export(&document, "Board", &board);
    let parts = &json["elements"][0]["parts"];
    assert_eq!(parts[0]["text"], "HH ");
    assert_eq!(parts[1]["color"], red.hex());
    let folder = TestFolder::new("letters");
    let targets = [board_target(&document)];
    let report = run(&document, &targets, &settings(&folder, &[Format::Pdf]));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}
