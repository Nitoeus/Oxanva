use super::*;
use crate::model::Action;
use crate::model::{Artboard, Bounds, Color, Node, NodeKind, Scroll};
use crate::model::{Link, fixtures::rectangles};
use crate::ops::components as ops;

/// Two screens; the square on the first one is a component with a hover
/// state.
fn prototype(action: impl Fn(Id) -> Action, trigger: Trigger) -> (Document, Id) {
    let mut document = rectangles(&[[10.0, 10.0]]);
    let other = document.add_artboard("B", Bounds::new(900.0, 0.0, 100.0, 100.0));
    ops::create(&mut document, &[2]).unwrap();
    let component = document.components[0].id;
    ops::add_state(&mut document, component, State::Hover).unwrap();
    let id = document.allocate_id();
    document.links.push(Link {
        id,
        source: 2,
        trigger,
        action: action(other),
        transition: Transition::Fade,
        duration_ms: 200,
    });
    (document, other)
}

fn state(player: &Player, document: &Document) -> State {
    match player.screen(document).unwrap().nodes[0].kind {
        NodeKind::Instance { state, .. } => state,
        _ => panic!("expected an instance"),
    }
}

#[test]
fn clicking_navigates_with_a_transition() {
    let (document, other) = prototype(Action::Navigate, Trigger::Click);
    let mut player = Player::new(&document, None).unwrap();
    player.point_at(&document, Some([200.0, 200.0]), false, 0.0);
    player.click(&document, 0.0);
    assert_eq!(player.board, 1, "nothing is there");
    player.point_at(&document, Some([15.0, 15.0]), false, 0.0);
    player.click(&document, 1.0);
    assert_eq!(player.board, other);
    let (running, t) = player.transition(1.1).unwrap();
    assert_eq!(running.from.id, 1);
    assert!((t - 0.5).abs() < 0.01);
    assert!(player.transition(1.3).is_none());
}

#[test]
fn hovering_and_pressing_change_the_state() {
    let (document, _) = prototype(Action::Navigate, Trigger::Click);
    let mut player = Player::new(&document, None).unwrap();
    assert_eq!(state(&player, &document), State::Default);
    player.point_at(&document, Some([15.0, 15.0]), false, 0.0);
    assert_eq!(state(&player, &document), State::Hover);
    // Without a pressed state the hover state stays.
    player.point_at(&document, Some([15.0, 15.0]), true, 0.0);
    assert_eq!(state(&player, &document), State::Hover);
    player.point_at(&document, None, false, 0.0);
    assert_eq!(state(&player, &document), State::Default);
}

#[test]
fn scroll_areas_move_their_content_within_limits() {
    let mut document = rectangles(&[[10.0, 10.0], [10.0, 50.0], [10.0, 90.0]]);
    let area = crate::ops::group::scroll_area(&mut document, &[2, 3, 4]).unwrap();
    // Only the first rectangle fits into the window.
    let window = document.children(area).unwrap()[0].id;
    document.node_mut(window).unwrap().bounds.height = 30.0;
    document.node_mut(area).unwrap().scroll = crate::model::Scroll::new(false, true);
    crate::ops::layout::resolve(&mut document);

    let mut player = Player::new(&document, None).unwrap();
    let top = |player: &Player| {
        let screen = player.screen(&document).unwrap();
        screen.nodes[0].children()[1].bounds.y
    };
    player.scroll(&document, [0.0, 10.0]);
    assert_eq!(top(&player), 0.0, "the pointer is somewhere else");
    player.point_at(&document, Some([15.0, 15.0]), false, 0.0);
    player.scroll(&document, [25.0, 10.0]);
    assert_eq!(top(&player), -10.0);
    player.scroll(&document, [0.0, 500.0]);
    assert_eq!(top(&player), -70.0, "the last one ends at the edge");
    player.point_at(&document, Some([15.0, 35.0]), false, 0.0);
    assert_eq!(player.hovered[0], 4, "links work where things are shown");
    player.scroll(&document, [0.0, -500.0]);
    assert_eq!(top(&player), 0.0);
}

#[test]
fn keys_set_states_and_back_returns() {
    let key = Trigger::Key("Enter".to_owned());
    let (mut document, other) = prototype(|_| Action::SetState(State::Hover), key.clone());
    let mut player = Player::new(&document, None).unwrap();
    assert!(!player.press(&document, &Trigger::Key("Tab".to_owned()), 0.0));
    assert!(player.press(&document, &key, 0.0));
    assert_eq!(state(&player, &document), State::Hover);

    document.links[0].action = Action::Navigate(other);
    let _ = player.transition(9.0);
    assert!(player.press(&document, &key, 9.0));
    assert_eq!(player.board, other);
    document.artboards.pop();
    assert!(player.keep_valid(&document));
    assert_eq!(player.board, 1);
    document.artboards.clear();
    assert!(!player.keep_valid(&document));
}

/// Two rectangles in an artboard of 400 by 1000, of which 300 are visible.
fn tall() -> Document {
    let mut document = rectangles(&[[0.0, 100.0], [0.0, 980.0]]);
    let board = document.board_mut(1).unwrap();
    board.bounds = Bounds::new(0.0, 0.0, 400.0, 1000.0);
    board.viewport = Some(300.0);
    document
}

#[test]
fn tall_artboards_scroll_below_fixed_items() {
    let mut document = tall();
    let bar = document.node_mut(3).unwrap();
    bar.fixed = true;
    bar.constraints.vertical = crate::model::Anchor::End;
    let mut player = Player::new(&document, None).unwrap();
    let tops = |player: &Player| {
        let screen = player.screen(&document).unwrap();
        assert_eq!(screen.bounds.height, 300.0);
        [screen.nodes[0].bounds.y, screen.nodes[1].bounds.y]
    };
    assert_eq!(tops(&player), [100.0, 280.0]);
    player.scroll(&document, [0.0, 50.0]);
    assert_eq!(tops(&player), [50.0, 280.0]);
    player.scroll(&document, [0.0, 5000.0]);
    assert_eq!(tops(&player), [-600.0, 280.0]);
}

#[test]
fn overlays_open_and_close() {
    let (document, other) = prototype(Action::Overlay, Trigger::Click);
    let mut player = Player::new(&document, None).unwrap();
    player.point_at(&document, Some([15.0, 15.0]), false, 0.0);
    player.click(&document, 0.0);
    assert_eq!((player.board, player.front()), (1, other));
    assert_eq!(player.transition(0.1).unwrap().0.change, Change::OverlayIn);
    assert!(player.transition(1.0).is_none());
    let screen = player.screen(&document).unwrap();
    let [.., shade, overlay] = screen.nodes.as_slice() else {
        panic!("expected an overlay");
    };
    assert_eq!(shade.size(), [screen.bounds.width, screen.bounds.height]);
    assert_eq!(overlay.bounds.center(), shade.bounds.center());

    // Clicks on the overlay do not reach what is below, those beside it close.
    let [x, y] = overlay.bounds.center();
    player.point_at(&document, Some([x, y]), false, 1.0);
    player.click(&document, 1.0);
    assert_eq!(player.front(), other);
    player.point_at(&document, Some([15.0, 15.0]), false, 1.0);
    player.click(&document, 1.0);
    assert_eq!(player.front(), 1);
    assert_eq!(player.transition(1.1).unwrap().0.change, Change::OverlayOut);
}

#[test]
fn timed_links_run_once() {
    let (document, other) = prototype(Action::Navigate, Trigger::After(1500));
    let mut player = Player::new(&document, None).unwrap();
    assert_eq!(player.tick(&document, 10.0), Some(1.5));
    assert_eq!(player.tick(&document, 11.0), Some(0.5));
    player.tick(&document, 11.5);
    assert_eq!(player.board, other);
    assert_eq!(player.tick(&document, 20.0), None);
}

#[test]
fn areas_scroll_inside_every_instance_alone() {
    let mut document = rectangles(&[[10.0, 10.0], [10.0, 50.0], [10.0, 90.0]]);
    let area = crate::ops::group::scroll_area(&mut document, &[2, 3, 4]).unwrap();
    let window = document.children(area).unwrap()[0].id;
    document.node_mut(window).unwrap().bounds.height = 30.0;
    document.node_mut(area).unwrap().scroll = Scroll::new(false, true);
    crate::ops::layout::resolve(&mut document);
    let instance = ops::create(&mut document, &[area]).unwrap();
    let component = document.components[0].id;
    ops::add_instance(&mut document, component, 1, [200.0, 200.0]).unwrap();

    fn drawn(node: &Node) -> Vec<f32> {
        let mut tops = Vec::new();
        node.walk(&mut |node| {
            if node.children().is_empty() && !node.fills.is_empty() {
                tops.push(node.bounds.y);
            }
        });
        tops
    }
    let mut player = Player::new(&document, None).unwrap();
    let all = |player: &Player| -> Vec<Vec<f32>> {
        let screen = player.screen(&document).unwrap();
        screen.nodes.iter().map(|node| drawn(node)).collect()
    };
    let before = all(&player);
    let at = document.node(instance).unwrap().bounds;
    player.point_at(&document, Some([at.x + 5.0, at.y + 5.0]), false, 0.0);
    assert!(player.hovered.contains(&instance), "links still work");
    player.scroll(&document, [0.0, 20.0]);
    let after = all(&player);
    assert_ne!(before[0], after[0]);
    assert_eq!(before[1], after[1]);
}

#[test]
fn half_an_overlay_is_half_way_there() {
    let mut with = Artboard::new(1, "", Bounds::new(0.0, 0.0, 100.0, 100.0));
    for id in [2, 3] {
        let bounds = Bounds::new(0.0, 0.0, 100.0, 100.0);
        let mut node = Node::new(id, "", bounds, NodeKind::rectangle([0.0; 4]));
        node.set_fill(crate::model::Paint::Solid(Color::BLACK));
        with.nodes.push(Arc::new(node));
    }
    use crate::preview::overlay::partly;
    let faded = partly(&with, Transition::Fade, 0.5);
    assert_eq!(faded.nodes[1].opacity, 0.5);
    let rising = partly(&with, Transition::SlideUp, 0.25);
    assert_eq!(rising.nodes[1].bounds.y, 75.0, "comes from below");
    assert_eq!(rising.nodes[0].opacity, 0.25);
}
