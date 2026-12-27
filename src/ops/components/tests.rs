use super::*;
use crate::model::{Anchor, Color, TextContent, fixtures::rectangles};
use crate::ops::layout;

#[test]
fn creating_leaves_an_instance_that_looks_the_same() {
    let mut document = rectangles(&[[10.0, 10.0], [50.0, 30.0]]);
    let before = document.canvas_bounds(3).unwrap();
    let id = create(&mut document, &[2, 3]).unwrap();
    layout::resolve(&mut document);
    assert_eq!(document.check_loaded(), Ok(()));
    let instance = document.node(id).unwrap();
    let nodes = expand(&document, instance);
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[1].bounds.x + instance.bounds.x, before.x);
}

#[test]
fn instances_apply_constraints_overrides_and_states() {
    let mut document = rectangles(&[[0.0, 0.0]]);
    let label = document.allocate_id();
    let bounds = Bounds::new(2.0, 2.0, 5.0, 5.0);
    let mut text = Node::new(
        label,
        "Label",
        bounds,
        NodeKind::Text(TextContent::new("Play", 4.0)),
    );
    text.set_fill(Paint::Solid(Color::BLACK));
    document.push(1, text);
    let id = create(&mut document, &[2, label]).unwrap();
    layout::resolve(&mut document);
    let component = document.components[0].id;

    let hover = add_state(&mut document, component, State::Hover).unwrap();
    assert!(add_state(&mut document, component, State::Hover).is_none());
    let first = document.children(hover).unwrap()[0].id;
    document.node_mut(first).unwrap().constraints.horizontal = Anchor::Stretch;

    let node = document.node_mut(id).unwrap();
    node.bounds.width += 100.0;
    node.kind = NodeKind::Instance {
        component,
        state: State::Hover,
        overrides: vec![Override {
            node: "Label".to_owned(),
            text: Some("Exit".to_owned()),
            fill: None,
        }],
    };
    let nodes = expand(&document, document.node(id).unwrap());
    assert_eq!(nodes[0].bounds.width, 120.0);
    assert!(matches!(&nodes[1].kind, NodeKind::Text(t) if t.text == "Exit"));
}

#[test]
fn refuses_loops() {
    let mut document = rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
    create(&mut document, &[2]).unwrap();
    create(&mut document, &[3]).unwrap();
    let [a, b] = [0, 1].map(|i| document.components[i].id);
    let board = |d: &Document, i: usize| d.components[i].states[0].board.id;
    let (board_a, board_b) = (board(&document, 0), board(&document, 1));
    assert!(add_instance(&mut document, a, board_a, [0.0; 2]).is_none());
    assert!(add_instance(&mut document, b, board_a, [0.0; 2]).is_some());
    assert!(add_instance(&mut document, a, board_b, [0.0; 2]).is_none());
    assert!(add_instance(&mut document, a, 1, [0.0; 2]).is_some());
}

#[test]
fn deleting_a_component_keeps_what_its_instances_show() {
    let mut document = rectangles(&[[10.0, 10.0]]);
    let id = create(&mut document, &[2]).unwrap();
    let component = document.components[0].id;
    delete(&mut document, component);
    layout::resolve(&mut document);
    assert!(document.components.is_empty());
    assert_eq!(document.node(id).unwrap().children().len(), 1);
    assert_eq!(document.check_loaded(), Ok(()));
}
