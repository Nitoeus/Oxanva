//! Drives the whole window without opening one.

mod assistant;
mod fuzz;
mod help;
mod interface;
mod letters;
mod looks;
mod pictures;
mod recovery;
mod robot;
mod svg;

use eframe::egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, pos2, vec2,
};

use super::*;
use crate::canvas::Tool;
use crate::i18n::Language;
use crate::model::NodeKind;
use crate::templates::Kit;

use robot::{Robot, SIZE};

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1.5,
        "{actual} is not {expected}"
    );
}

#[test]
fn drawing_moving_and_undoing() {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::R);
    assert_eq!(robot.app.canvas.tool(), Tool::Rectangle);
    robot.drag([100.0, 100.0], [180.0, 150.0]);
    assert_eq!(robot.nodes(), 1);
    assert_eq!(robot.app.canvas.tool(), Tool::Select);
    let bounds = robot.selected_bounds();
    assert_close(bounds.x, 100.0);
    assert_close(bounds.width, 80.0);

    robot.app.settings.view.snapping = false;
    robot.drag([140.0, 125.0], [170.0, 135.0]);
    let moved = robot.selected_bounds();
    assert_close(moved.x, 130.0);
    assert_close(moved.y, 110.0);

    robot.press(Modifiers::NONE, Key::ArrowRight);
    assert_close(robot.selected_bounds().x, moved.x + 1.0);
    robot.press(Modifiers::COMMAND, Key::Z);
    robot.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(robot.selected_bounds(), bounds);
    robot.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(robot.nodes(), 0);
    robot.press(Modifiers::COMMAND, Key::Y);
    assert_eq!(robot.nodes(), 1);
}

#[test]
fn resizing_with_a_handle() {
    let mut robot = Robot::with_board();
    robot.app.settings.view.snapping = false;
    robot.press(Modifiers::NONE, Key::E);
    robot.drag([100.0, 100.0], [200.0, 160.0]);
    robot.drag([200.0, 160.0], [240.0, 200.0]);
    let bounds = robot.selected_bounds();
    assert_close(bounds.x, 100.0);
    assert_close(bounds.width, 140.0);
    assert_close(bounds.height, 100.0);
}

#[test]
fn clipboard_and_shortcuts() {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::R);
    robot.drag([20.0, 20.0], [60.0, 60.0]);
    robot.frame(vec![Event::Copy]);
    let copied = robot.app.copied_text.clone();
    robot.frame(vec![Event::Paste(copied)]);
    assert_eq!(robot.nodes(), 2, "the item comes back, not its name");
    robot.frame(vec![Event::Paste("Hello".to_owned())]);
    assert_eq!(robot.nodes(), 3);
    let node = robot.app.editor.single().unwrap();
    assert!(matches!(&node.kind, NodeKind::Text(content) if content.text == "Hello"));

    robot.press(Modifiers::COMMAND, Key::A);
    assert_eq!(robot.app.editor.selection().len(), 3);
    robot.press(Modifiers::COMMAND, Key::G);
    assert_eq!(robot.nodes(), 1);
    robot.press(Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    assert_eq!(robot.nodes(), 3);
    robot.press(Modifiers::NONE, Key::Delete);
    assert_eq!(robot.nodes(), 0);
}

#[test]
fn right_click_opens_a_menu_for_the_item_below() {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::R);
    robot.drag([20.0, 20.0], [60.0, 60.0]);
    robot.app.editor.deselect();
    let at = robot.screen([40.0, 40.0]);
    robot.right_click(at);
    assert!(robot.app.editor.single().is_some());
    assert!(eframe::egui::Popup::is_any_open(&robot.ctx));
}

/// A slow frame can contain the whole click.
#[test]
fn clicks_within_one_frame() {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::R);
    robot.drag([20.0, 20.0], [60.0, 60.0]);
    let at = robot.screen([40.0, 40.0]);
    for button in [PointerButton::Primary, PointerButton::Secondary] {
        robot.app.editor.deselect();
        let event = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        robot.frame(vec![
            Event::PointerMoved(at),
            event(true),
            event(false),
            Event::PointerGone,
        ]);
        assert!(robot.app.editor.single().is_some(), "{button:?}");
    }
    robot.frame(vec![]);
    assert!(eframe::egui::Popup::is_any_open(&robot.ctx));
}

#[test]
fn typing_text_on_the_canvas() {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::T);
    let at = robot.screen([50.0, 50.0]);
    robot.click(at);
    assert!(robot.app.canvas.is_typing());
    robot.frame(vec![]);
    // Letters are text now and not tool shortcuts.
    robot.frame(vec![Event::Text("rev".to_owned())]);
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(!robot.app.canvas.is_typing());
    let board = &robot.app.editor.document().artboards[0];
    let NodeKind::Text(content) = &board.nodes[0].kind else {
        panic!("expected text");
    };
    assert_eq!(content.text, "rev");
}

#[test]
fn drawing_a_path_with_the_pen() {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::P);
    for point in [[50.0, 50.0], [150.0, 50.0], [150.0, 150.0], [50.0, 50.0]] {
        let at = robot.screen(point);
        robot.click(at);
    }
    let node = robot.app.editor.single().expect("the path is finished");
    let NodeKind::Path { path } = &node.kind else {
        panic!("expected a path");
    };
    assert!(path.contours[0].closed);
    assert_eq!(path.contours[0].points.len(), 3);
}

#[test]
fn zooming_keeps_the_point_under_the_cursor() {
    let mut robot = Robot::with_board();
    let at = pos2(700.0, 300.0);
    robot.frame(vec![Event::PointerMoved(at)]);
    let before = robot.app.canvas.point_at(at).unwrap();
    let zoom = robot.app.canvas.view.zoom;
    robot.frame_with(
        Modifiers::COMMAND,
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            source: MouseWheelSource::Unknown,
            delta: vec2(0.0, 2.0),
            phase: eframe::egui::TouchPhase::Move,
            modifiers: Modifiers::COMMAND,
        }],
    );
    for _ in 0..5 {
        robot.frame_with(Modifiers::COMMAND, vec![]);
    }
    assert!(robot.app.canvas.view.zoom > zoom);
    let after = robot.app.canvas.point_at(at).unwrap();
    // The view is drawn at whole pixels.
    let moved = vec2(after[0] - before[0], after[1] - before[1]) * robot.app.canvas.view.zoom;
    assert!(moved.abs().max_elem() <= 1.5, "{moved:?}");
}

/// Text inside a group is typed in place too, without showing it twice.
#[test]
fn typing_text_inside_a_group() {
    let mut robot = Robot::with_board();
    robot
        .app
        .editor
        .add_text("Old", Bounds::new(50.0, 50.0, 0.0, 0.0));
    robot.press(Modifiers::NONE, Key::R);
    robot.drag([150.0, 50.0], [180.0, 80.0]);
    robot.press(Modifiers::COMMAND, Key::A);
    robot.press(Modifiers::COMMAND, Key::G);
    let group = robot.app.editor.single().unwrap();
    let text = group.children()[0].id;
    robot.app.editor.select(vec![text]);
    robot.press(Modifiers::NONE, Key::Enter);
    assert!(robot.app.canvas.is_typing());
    robot.frame(vec![]);
    robot.frame(vec![Event::Text("!".to_owned())]);
    robot.press(Modifiers::NONE, Key::Escape);
    let node = robot.app.editor.document().node(text).unwrap();
    assert!(node.visible, "only the picture leaves the text out");
    assert!(matches!(&node.kind, NodeKind::Text(content) if content.text.contains('!')));
}
