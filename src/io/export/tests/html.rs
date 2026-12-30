use super::*;
use crate::model::{
    Action, Anchor, Bounds, Constraints, GroupLayout, Id, LetterLook, Link, NamedColor, Node,
    TextContent, Transition, Trigger,
};
use crate::templates::Kit;

fn web(document: &Document) -> css::Css {
    css::export(
        document,
        "Menu",
        &Content::Board(1),
        Some(&css::Pages::new()),
    )
}

fn link(document: &mut Document, source: Id, board: Id) {
    let id = document.allocate_id();
    document.links.push(Link {
        id,
        source,
        trigger: Trigger::Click,
        action: Action::Navigate(board),
        transition: Transition::None,
        duration_ms: 0,
    });
}

/// Every tag is closed and every class has a rule.
fn check(css: &css::Css) {
    let mut open = Vec::new();
    for part in css.body.split('<').skip(1) {
        let tag = part.split('>').next().unwrap();
        if let Some(name) = tag.strip_prefix('/') {
            assert_eq!(open.pop(), Some(name));
            continue;
        }
        if tag.ends_with('/') {
            continue;
        }
        open.push(tag.split(' ').next().unwrap());
        if let Some((_, class)) = tag.split_once("class=\"") {
            let class = class.split('"').next().unwrap();
            assert!(css.text.contains(&format!(".{class} {{")), "{class}");
        }
    }
    assert!(open.is_empty(), "{open:?}");
}

#[test]
fn elements_match_the_rules() {
    let css = web(&rich_document());
    check(&css);
    assert!(css.body.contains(">Başla &lt;&amp;&gt;</div>"));
    let count = |part: &str| css.body.matches(part).count();
    assert_eq!(count("-cell\""), 4, "a grid of 2 by 2");
    assert_eq!(count("role=\"img\""), 1);
}

#[test]
fn parts_of_a_text_become_spans() {
    let mut content = TextContent::new("One\ntwo", 20.0);
    content.turkish = true;
    let look = LetterLook {
        font_weight: Some(700),
        underline: Some(true),
        ..LetterLook::default()
    };
    content.restyle(Some(4..7), &look);
    let mut document = fixtures::rectangles(&[]);
    let area = Bounds::new(0.0, 0.0, 100.0, 60.0);
    document.push(1, Node::new(9, "Title", area, NodeKind::Text(content)));
    let css = web(&document);
    check(&css);
    let expected = "lang=\"tr\">One\n<span class=\"menu__title-part\">two</span></div>";
    assert!(css.body.contains(expected), "{}", css.body);
    let rule = ".menu__title-part {\n  font-weight: 700;\n  text-decoration: underline;\n}";
    assert!(css.text.contains(rule), "{}", css.text);
}

#[test]
fn palette_colors_become_variables() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0], [30.0, 0.0]]);
    let color = Color::rgb(0x3366FF);
    for (id, name) in [(50, "Ana renk"), (51, "Unused")] {
        document.colors.push(NamedColor {
            id,
            name: name.to_owned(),
            color,
        });
    }
    for id in [2, 3] {
        let node = document.node_mut(id).unwrap();
        node.set_main_color(color, Some(50));
    }
    document.node_mut(3).unwrap().fills[0].opacity = 0.5;
    let css = web(&document).text;
    assert!(
        css.starts_with(":root {\n  --ana-renk: #3366FF;\n}\n"),
        "{css}"
    );
    assert_eq!(css.matches("background: var(--ana-renk)").count(), 1);
    assert!(css.contains("background: rgba(51, 102, 255, 0.502)"));
}

#[test]
fn a_mask_shape_is_not_drawn() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0], [5.0, 5.0]]);
    let id = group::group(&mut document, &[2, 3]).unwrap();
    if let NodeKind::Group { mask, layout, .. } = &mut document.node_mut(id).unwrap().kind {
        *mask = true;
        assert_eq!(*layout, GroupLayout::Free);
    }
    let body = web(&document).body;
    assert!(!body.contains("menu__rectangle-2"));
    assert!(body.contains("menu__rectangle-3"));
}

#[test]
fn clicks_open_exported_screens_only() {
    let folder = TestFolder::new("html-links");
    let mut document = fixtures::rectangles(&[[0.0, 0.0], [30.0, 0.0]]);
    let area = Bounds::new(500.0, 0.0, 100.0, 100.0);
    let shown = document.add_artboard("Ayarlar & ses", area);
    let missing = document.add_artboard("Other", area);
    link(&mut document, 2, shown);
    link(&mut document, 3, missing);
    let target = |board: Id| Target {
        name: document.board(board).unwrap().name.clone(),
        content: Content::Board(board),
    };
    let targets = [target(1), target(shown)];
    let report = run(&document, &targets, &settings(&folder, &[Format::Html]));
    assert_eq!((report.files, report.errors.len()), (4, 0));
    let page = fs::read_to_string(folder.0.join("Board.html")).unwrap();
    assert!(
        page.contains("href=\"Ayarlar%20%26%20ses.html\"></a>"),
        "{page}"
    );
    assert_eq!(page.matches("<a ").count(), 1);
    assert!(page.contains("href=\"Board.css\""));
}

#[test]
fn links_do_not_contain_links() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0], [30.0, 0.0]]);
    let id = group::group(&mut document, &[2, 3]).unwrap();
    link(&mut document, id, 1);
    link(&mut document, 2, 1);
    let pages = css::Pages::from([(1, "Menu.html".to_owned())]);
    let css = css::export(&document, "Menu", &Content::Board(1), Some(&pages));
    assert_eq!(css.body.matches("<a ").count(), 1);
    assert!(css.simplified);
    check(&css);
}

/// Rules alone would hide what has only an outline, such as many icons.
#[test]
fn outlines_become_drawings() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0], [30.0, 0.0], [60.0, 0.0]]);
    for id in [2, 3] {
        let node = document.node_mut(id).unwrap();
        node.kind = NodeKind::Polygon { sides: 3 };
        node.fills.clear();
        node.strokes = vec![Stroke {
            align: StrokeAlign::Inside,
            ..Stroke::new(Color::rgb(0x3366FF), 2.0)
        }];
        node.effects = vec![Effect::shadow(Color::BLACK, [1.0, 2.0], 3.0)];
    }
    document.node_mut(4).unwrap().kind = NodeKind::Polygon { sides: 3 };
    let css = web(&document);
    check(&css);
    assert!(!css.simplified);
    assert_eq!(css.body.matches("<svg ").count(), 2);
    assert_eq!(css.body.matches("stroke=\"#3366FF\"").count(), 2);
    assert_eq!(
        css.text.matches("clip-path").count(),
        1,
        "only the filled one"
    );
    let ids: Vec<&str> = css.body.split(" id=\"").skip(1).collect();
    let ids: Vec<&str> = ids.iter().map(|id| id.split('"').next().unwrap()).collect();
    let unique: std::collections::HashSet<&&str> = ids.iter().collect();
    assert_eq!((ids.len(), unique.len()), (4, 4), "{ids:?}");
    for part in css.body.split("url(#").skip(1) {
        assert!(ids.contains(&part.split(')').next().unwrap()));
    }

    let rules = css::export(&document, "Menu", &Content::Board(1), None);
    assert!(rules.simplified, "without a page there is no drawing");
}

fn anchor(document: &mut Document, id: Id, horizontal: Anchor, vertical: Anchor) {
    let constraints = Constraints {
        horizontal,
        vertical,
    };
    document.node_mut(id).unwrap().constraints = constraints;
}

#[test]
fn anchored_pages_follow_the_window() {
    // The board is 400 by 300, the rectangles are 20 wide.
    let mut document = fixtures::rectangles(&[[10.0, 10.0], [350.0, 10.0], [0.0, 0.0]]);
    let size = document.board(1).unwrap().bounds;
    document.node_mut(4).unwrap().bounds = Bounds::new(0.0, 0.0, size.width, size.height);
    let fixed = web(&document);
    assert!(
        fixed
            .text
            .contains(&format!("  width: {}px;\n  height", size.width))
    );
    assert!(fixed.text.contains("margin: 0 auto"));
    assert_eq!(fixed.viewport, Some(size.width), "nothing is anchored");

    anchor(&mut document, 3, Anchor::End, Anchor::End);
    let css = web(&document);
    check(&css);
    let right = size.width - 350.0;
    let needed = 30.0 + right;
    let root = css.text.split('}').next().unwrap();
    assert!(root.contains(&format!("min-width: {needed}px")), "{root}");
    assert!(root.contains(&format!("max({}px, 100vh)", size.height)));
    assert_eq!(css.viewport, None);
    let background = css.text.split(".menu__rectangle-4 {").nth(1).unwrap();
    let background = background.split('}').next().unwrap();
    assert!(background.contains("right: 0") && background.contains("bottom: 0"));

    assert!(root.contains("max-width: 500px"), "a little more on phones");

    let rules = css::export(&document, "Menu", &Content::Board(1), None).text;
    assert!(!rules.contains("min-width"), "rules alone keep the size");
}

#[test]
fn wide_pages_without_a_background_stay_together() {
    let mut document = fixtures::rectangles(&[[10.0, 10.0], [950.0, 10.0]]);
    document.board_mut(1).unwrap().bounds.width = 1000.0;
    anchor(&mut document, 3, Anchor::End, Anchor::Start);
    assert!(web(&document).text.contains("max-width: 1000px"));

    let sky = document.node_mut(2).unwrap();
    sky.bounds = Bounds::new(0.0, 0.0, 1000.0, 200.0);
    let css = web(&document);
    assert!(!css.text.contains("max-width"));
    // It becomes wider with the page, so only the other layer needs room.
    assert_eq!(css.viewport, None);
}

#[test]
fn a_selection_starts_at_the_corner() {
    let document = fixtures::rectangles(&[[100.0, 50.0]]);
    let content = Content::Nodes(vec![2]);
    let css = css::export(&document, "Item", &content, Some(&css::Pages::new()));
    check(&css);
    assert!(css.body.contains("matrix(1, 0, 0, 1, -100, -50)"));
    assert_eq!(css.viewport, Some(20.0));
}

/// Writes the kits as pages and pictures, to compare them in a browser:
/// `OXANVA_PAGES=<folder> cargo test writes_kits -- --ignored`
/// `OXANVA_PROJECT` can name a project file to write as well.
#[test]
#[ignore = "writes files for people to look at"]
fn writes_kits_to_compare() {
    let folder = std::env::var("OXANVA_PAGES").expect("OXANVA_PAGES names a folder");
    let kits = Kit::ALL.map(|kit| {
        let mut document = Document::new("Kit");
        let boards = kit.build(&mut document);
        document.artboards.extend(boards.into_iter().map(Arc::new));
        layout::resolve(&mut document);
        document.check_loaded().unwrap();
        (format!("{kit:?}"), document)
    });
    let shapes = ("Shapes".to_owned(), rich_document());
    let project = std::env::var_os("OXANVA_PROJECT").map(|file| {
        let document = crate::io::project::load(Path::new(&file)).unwrap();
        ("Project".to_owned(), document)
    });
    for (name, document) in kits.into_iter().chain([shapes]).chain(project) {
        let target = |board: &Arc<crate::model::Artboard>| Target {
            name: board.name.clone(),
            content: Content::Board(board.id),
        };
        let targets: Vec<Target> = document.artboards.iter().map(target).collect();
        let settings = Settings {
            folder: Path::new(&folder).join(name),
            formats: vec![Format::Png, Format::Html],
            scales: vec![1],
        };
        let report = run(&document, &targets, &settings);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
    }
}
