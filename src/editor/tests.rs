use super::insert::set_path;
use super::*;
use crate::model::{
    Axis, Bounds, Contour, GroupLayout, NodeKind, PathData, PathPoint, fixtures, geometry_map,
};
use crate::ops::arrange::Side;

fn editor() -> Editor {
    Editor::new(
        fixtures::rectangles(&[[0.0, 0.0], [100.0, 0.0], [200.0, 0.0]]),
        None,
    )
}

#[test]
fn saving_and_undo_decide_what_is_unsaved() {
    let mut editor = editor();
    assert!(!editor.is_dirty());
    editor.select(vec![2]);
    editor.run(Command::Nudge([1.0, 0.0]));
    assert!(editor.is_dirty());
    editor.run(Command::Undo);
    assert!(!editor.is_dirty());
    editor.run(Command::Redo);
    editor.mark_saved(PathBuf::from("a.rxd"));
    assert!(!editor.is_dirty());
}

#[test]
fn nudges_join_into_one_step_until_the_selection_changes() {
    let mut editor = editor();
    editor.select(vec![2]);
    editor.run(Command::Nudge([1.0, 0.0]));
    editor.run(Command::Nudge([1.0, 0.0]));
    editor.select(vec![2]);
    editor.run(Command::Nudge([1.0, 0.0]));
    let x = |editor: &Editor| editor.document().node(2).unwrap().bounds.x;
    assert_eq!(x(&editor), 3.0);
    editor.run(Command::Undo);
    assert_eq!(x(&editor), 2.0);
    editor.run(Command::Undo);
    assert_eq!(x(&editor), 0.0);
}

#[test]
fn undo_drops_vanished_items_from_the_selection() {
    let mut editor = editor();
    let bounds = Bounds::new(0.0, 0.0, 10.0, 10.0);
    let id = editor.add_node("New", bounds, NodeKind::ELLIPSE).unwrap();
    assert_eq!(editor.selection(), [id]);
    editor.run(Command::Undo);
    assert!(editor.selection().is_empty());
}

#[test]
fn copy_and_paste_places_copies_side_by_side() {
    let mut editor = editor();
    assert!(!editor.is_available(Command::Paste));
    editor.select(vec![2]);
    editor.run(Command::Copy);
    editor.run(Command::Paste);
    let first = editor.single().unwrap().bounds.x;
    editor.run(Command::Paste);
    let second = editor.single().unwrap().bounds.x;
    assert_eq!((first, second), (16.0, 32.0));
    assert_eq!(editor.document().children(1).unwrap().len(), 5);
}

#[test]
fn locked_nodes_do_not_move_or_disappear() {
    let mut editor = editor();
    editor.select(vec![2, 3]);
    editor.run(Command::ToggleLocked);
    editor.select(vec![2, 4]);
    editor.run(Command::Nudge([5.0, 0.0]));
    editor.run(Command::Align(Axis::Vertical, Side::End));
    editor.run(Command::Delete);
    assert_eq!(editor.document().node(2).unwrap().bounds.x, 0.0);
    assert!(editor.document().node(4).is_none());
}

#[test]
fn delete_removes_the_artboard_only_without_selected_nodes() {
    let mut editor = editor();
    editor.select(vec![2]);
    editor.run(Command::Delete);
    assert_eq!(editor.document().artboards.len(), 1);
    assert_eq!(editor.document().children(1).unwrap().len(), 2);
    editor.run(Command::Delete);
    assert!(editor.document().artboards.is_empty());
    assert!(!editor.is_available(Command::Delete));
    editor.run(Command::Paste);
}

#[test]
fn a_node_and_its_group_are_never_selected_together() {
    let mut editor = editor();
    editor.select(vec![2, 3]);
    editor.run(Command::Group);
    let group = editor.selection()[0];
    editor.select(vec![2]);
    editor.toggle(group);
    assert_eq!(editor.selection(), [group]);
    editor.toggle(3);
    assert_eq!(editor.selection(), [3]);
}

#[test]
fn a_group_turns_into_a_stack_without_nesting() {
    let mut editor = editor();
    editor.select(vec![2, 3]);
    editor.run(Command::Group);
    editor.run(Command::Stack);
    let stack = editor.single().unwrap();
    assert_eq!(stack.children().len(), 2);
    assert!(matches!(
        stack.kind,
        NodeKind::Group {
            layout: GroupLayout::Stack { .. },
            ..
        }
    ));
    let parent = editor.document().container_of(stack.id);
    assert_eq!(parent, Some(1), "the emptied group is gone");
}

#[test]
fn selecting_inside_a_component_opens_its_page() {
    let mut editor = editor();
    editor.select(vec![2]);
    editor.run(Command::CreateComponent);
    let component = editor.document().components[0].clone();
    let master = component.states[0].board.nodes[0].id;
    editor.select(vec![master]);
    assert_eq!(editor.component(), Some(component.id));
    assert_eq!(editor.boards().len(), 1);
    // The component must not be pasted into itself.
    editor.select(vec![2]);
    editor.run(Command::Copy);
    editor.open_component(Some(component.id));
    let before = Arc::clone(editor.document());
    editor.run(Command::Paste);
    assert_eq!(before.components, editor.document().components);
    editor.open_component(None);
    assert_eq!(editor.board_id(), Some(1));
}

#[test]
fn editing_a_rotated_path_keeps_the_other_points_in_place() {
    let points = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0]];
    let path = PathData {
        contours: vec![Contour {
            points: points.map(PathPoint::corner).to_vec(),
            closed: true,
        }],
    };
    let bounds = Bounds::new(10.0, 10.0, 100.0, 50.0);
    let mut node = Node::new(1, "Path", bounds, NodeKind::ELLIPSE);
    node.rotation = 30.0;
    set_path(&mut node, &path);
    let before = geometry_map(node.transform(), [100.0, 50.0]);

    let mut moved = path.clone();
    moved.contours[0].points[0].position = [-40.0, -20.0];
    set_path(&mut node, &moved);
    let after = geometry_map(node.transform(), [140.0, 70.0]);
    assert!((before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01);
}

#[test]
fn the_same_picture_is_stored_once() {
    let mut editor = editor();
    editor.add_image("a.png", fixtures::png(), [2, 2], None);
    editor.add_image("b.png", fixtures::png(), [2, 2], Some([5.0, 5.0]));
    assert_eq!(editor.document().images.len(), 1);
    assert_eq!(editor.document().children(1).unwrap().len(), 5);
}
