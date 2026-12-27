//! Letters with a look of their own.

use eframe::egui::{Event, Key, Modifiers};

use super::super::*;
use super::robot::Robot;
use crate::model::{Color, NodeKind, TextContent};

fn content(robot: &Robot) -> TextContent {
    let board = &robot.app.editor.document().artboards[0];
    let NodeKind::Text(content) = &board.nodes[0].kind else {
        panic!("expected text");
    };
    content.clone()
}

/// Types "Hello world" and selects "world" with the keyboard.
fn typed() -> Robot {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::T);
    let at = robot.screen([50.0, 50.0]);
    robot.click(at);
    robot.frame(vec![]);
    robot.frame(vec![Event::Text("Hello world".to_owned())]);
    for _ in 0..5 {
        robot.press(Modifiers::SHIFT, Key::ArrowLeft);
    }
    robot.frame(vec![]);
    assert_eq!(robot.app.editor.letters(), Some(6..11));
    robot
}

#[test]
fn keys_style_the_selected_letters() {
    let mut robot = typed();
    robot.press(Modifiers::COMMAND, Key::B);
    robot.press(Modifiers::COMMAND, Key::U);
    let styled = content(&robot);
    assert_eq!((styled.font_weight, styled.underline), (400, false));
    let world = styled.letters_at(8);
    assert_eq!((world.font_weight, world.underline), (700, true));
    assert_eq!(styled.letters_at(5).font_weight, 400);

    // Undo takes back the looks before it takes back letters.
    robot.press(Modifiers::COMMAND, Key::Z);
    assert!(!content(&robot).letters_at(8).underline);
    robot.press(Modifiers::COMMAND, Key::Z);
    assert!(content(&robot).spans.is_empty());
    assert_eq!(content(&robot).text, "Hello world");

    robot.press(Modifiers::COMMAND, Key::B);
    robot.press(Modifiers::NONE, Key::ArrowRight);
    robot.frame(vec![Event::Text("s!".to_owned())]);
    let longer = content(&robot);
    assert_eq!(longer.text, "Hello worlds!");
    assert_eq!((longer.spans[0].start, longer.spans[0].end), (6, 13));
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(!robot.app.canvas.is_typing());
    assert_eq!(robot.app.editor.letters(), None);
}

#[test]
fn the_panel_styles_the_selected_letters() {
    let mut robot = typed();
    let strings = robot.app.strings();
    let italic = robot.control(strings.italic).expect("a button for italic");
    assert!(robot.control(strings.selected_letters).is_some());
    robot.click(italic);
    robot.frame(vec![]);
    robot.frame(vec![]);
    let styled = content(&robot);
    assert!(!styled.italic && styled.letters_at(8).italic);
    // Typing goes on where it was.
    assert!(robot.app.canvas.is_typing());
    assert_eq!(robot.app.editor.letters(), Some(6..11));
    robot.frame(vec![Event::Text("you".to_owned())]);
    let changed = content(&robot);
    assert_eq!(changed.text, "Hello you");
    assert!(changed.letters_at(7).italic);

    // A click next to the text ends it.
    let at = robot.screen([350.0, 250.0]);
    robot.click(at);
    robot.frame(vec![]);
    assert!(!robot.app.canvas.is_typing());
    assert!(robot.control(strings.selected_letters).is_none());
    let id = robot.app.editor.document().artboards[0].nodes[0].id;
    robot.app.editor.select(vec![id]);
    let reset = robot.control(strings.reset_all_letters);
    robot.click(reset.expect("a way back"));
    assert!(content(&robot).spans.is_empty());
}

#[test]
fn the_canvas_gives_selected_letters_a_color() {
    let mut robot = typed();
    let red = Color::rgb(0xFF0000);
    let look = crate::model::LetterLook {
        color: Some(red),
        ..Default::default()
    };
    robot.app.editor.restyle_letters(&look);
    robot.frame(vec![]);
    assert_eq!(content(&robot).letters_at(8).color, Some(red));
    assert_eq!(content(&robot).letters_at(2).color, None);
    robot.press(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(robot.app.editor.letters(), None);
    robot.app.run_command(&robot.ctx.clone(), Command::ZoomIn);
    assert!(robot.app.canvas.is_typing());
    // A dialog needs the keyboard.
    robot.app.run_command(&robot.ctx.clone(), Command::Export);
    assert!(!robot.app.canvas.is_typing());
}

#[test]
fn the_mouse_selects_letters() {
    let mut robot = typed();
    robot.press(Modifiers::NONE, Key::Home);
    assert_eq!(robot.app.editor.letters(), None);
    let id = robot.app.editor.single().unwrap().id;
    let area = robot.app.editor.document().canvas_bounds(id).unwrap();
    let middle = area.center()[1];
    let word = [area.x + area.width * 0.2, middle];
    let at = robot.screen(word);
    robot.pace = 0.05;
    robot.click(at);
    robot.click(at);
    robot.frame(vec![]);
    assert!(robot.app.canvas.is_typing());
    assert_eq!(robot.app.editor.letters(), Some(0..5));
    robot.pace = 0.3;
    robot.drag(
        [area.x + area.width * 0.2, middle],
        [area.right() + 5.0, middle],
    );
    robot.frame(vec![]);
    let letters = robot.app.editor.letters().expect("a selection");
    assert!(letters.start > 0 && letters.end == 11, "{letters:?}");
    assert_eq!(content(&robot).text, "Hello world");
}
