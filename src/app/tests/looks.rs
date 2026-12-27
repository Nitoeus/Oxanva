//! Colors, styles and effects, used through the panels.

use eframe::egui::{Key, Modifiers, Popup, Pos2, pos2};

use super::Robot;
use crate::canvas::Tool;
use crate::model::{Color, Effect, EffectKind, Node};

const ASSETS_TAB: Pos2 = pos2(234.0, 70.0);
const FIRST_SWATCH: Pos2 = pos2(76.0, 141.0);

/// Two rectangles, of which the second is selected.
fn with_rectangles() -> Robot {
    let mut robot = Robot::with_board();
    for x in [20.0, 120.0] {
        robot.press(Modifiers::NONE, Key::R);
        robot.drag([x, 20.0], [x + 60.0, 80.0]);
    }
    robot
}

fn color(robot: &Robot, index: usize) -> Color {
    let node: &Node = &robot.app.editor.document().artboards[0].nodes[index];
    node.main_fill().unwrap().paint.main_color()
}

#[test]
fn palette_colors_are_shared() {
    let mut robot = with_rectangles();
    robot.click(ASSETS_TAB);
    // The first place is the button to add a color.
    robot.click(FIRST_SWATCH);
    let document = robot.app.editor.document();
    assert_eq!(document.colors.len(), 1);
    let first = document.artboards[0].nodes[0].id;
    robot.app.editor.select(vec![first]);
    robot.frame(vec![]);
    robot.click(FIRST_SWATCH);
    let red = Color::rgb(0xFF0000);
    robot.app.editor.edit(|d| d.colors[0].color = red);
    assert_eq!([color(&robot, 0), color(&robot, 1)], [red, red]);

    robot.right_click(FIRST_SWATCH);
    robot.frame(vec![]);
    assert!(
        Popup::is_any_open(&robot.ctx),
        "name and color of the style"
    );
}

#[test]
fn the_eyedropper_takes_a_color_from_the_canvas() {
    let mut robot = with_rectangles();
    let blue = Color::rgb(0x0000FF);
    let first = robot.app.editor.document().artboards[0].nodes[0].id;
    robot.app.editor.edit(|document| {
        let node = document.node_mut(first).unwrap();
        node.set_main_color(blue, None);
    });
    robot.press(Modifiers::NONE, Key::I);
    assert_eq!(robot.app.canvas.tool(), Tool::Eyedropper);
    let at = robot.screen([50.0, 50.0]);
    robot.click(at);
    assert_eq!(color(&robot, 1), blue);
    assert_eq!(robot.app.canvas.tool(), Tool::Select);
}

#[test]
fn panels_show_every_effect_and_tool() {
    let mut robot = with_rectangles();
    robot.app.editor.edit_nodes(|node| {
        node.effects = EffectKind::ALL.map(Effect::new).to_vec();
    });
    robot.frame(vec![]);
    robot.press(Modifiers::NONE, Key::S);
    robot.drag([220.0, 20.0], [280.0, 80.0]);
    robot.frame(vec![]);
    assert_eq!(robot.nodes(), 3);
}
