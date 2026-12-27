//! SVG files as people bring them in.

use eframe::egui::Event;

use super::Robot;
use crate::editor::Command;
use crate::io::TestFolder;
use crate::model::NodeKind;

const ICON: &str = r#"<svg viewBox="0 0 24 24"><g><circle cx="12" cy="12" r="10" fill="red"/>
    <path d="M4 4h9" stroke="blue"/></g></svg>"#;

#[test]
fn pasted_svg_becomes_shapes() {
    let mut robot = Robot::with_board();
    robot.frame(vec![Event::Paste(ICON.to_owned())]);
    assert_eq!(robot.nodes(), 1);
    let node = &robot.app.editor.document().artboards[0].nodes[0];
    assert_eq!(node.children().len(), 2);
    assert_eq!(robot.app.editor.selection(), [node.id]);
    // One step brings it, one step takes it away.
    robot.app.run_command(&robot.ctx.clone(), Command::Undo);
    assert_eq!(robot.nodes(), 0);

    robot.frame(vec![Event::Paste("<svg><rect".to_owned())]);
    let node = &robot.app.editor.document().artboards[0].nodes[0];
    assert!(matches!(node.kind, NodeKind::Text(_)));
}

#[test]
fn files_are_placed_where_they_are_dropped() {
    let folder = TestFolder::new("svg");
    let path = folder.0.join("Star icon.SVG");
    std::fs::write(&path, ICON).unwrap();
    let mut robot = Robot::with_board();
    let ctx = robot.ctx.clone();
    robot.app.place_file(&ctx, &path, Some([50.0, 60.0]));
    let node = &robot.app.editor.document().artboards[0].nodes[0];
    assert_eq!(node.name, "Star icon");
    assert_eq!(node.bounds.center(), [50.0, 60.0]);

    std::fs::write(&path, "not a drawing").unwrap();
    robot.app.place_file(&ctx, &path, None);
    assert_eq!(robot.nodes(), 1);
}
