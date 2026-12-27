//! Work that survives a crash, and the list of recent projects.

use std::time::{Duration, Instant};

use eframe::egui::{Key, Modifiers, pos2};

use super::Robot;
use crate::editor::Command;
use crate::io::{TestFolder, project};
use crate::model::fixtures;

fn wait_for_copy(robot: &mut Robot) {
    let ctx = robot.ctx.clone();
    let now = Instant::now();
    robot.app.keep_copy(&ctx, now);
    robot.app.keep_copy(&ctx, now + Duration::from_secs(11));
}

#[test]
fn work_survives_a_crash() {
    let folder = TestFolder::new("crash");
    let copies = folder.0.join("recovery");
    let mut robot = Robot::with_board();
    let ctx = robot.ctx.clone();
    robot.app.start_recovery(&ctx, copies.clone());
    assert!(robot.app.recovery.is_none());
    robot.press(Modifiers::NONE, Key::R);
    robot.drag([20.0, 20.0], [60.0, 60.0]);
    wait_for_copy(&mut robot);
    let lost = robot.app.editor.document().clone();
    drop(robot);

    let mut robot = Robot::new();
    let ctx = robot.ctx.clone();
    robot.app.start_recovery(&ctx, copies.clone());
    assert!(robot.app.recovery.is_some());
    robot.frame(vec![]);
    robot.frame(vec![]);
    // Closing the question keeps the work for the next start.
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(robot.app.recovery.is_none());
    drop(robot);

    let mut robot = Robot::new();
    let ctx = robot.ctx.clone();
    let leftover = crate::io::recovery::leftovers(&copies).unwrap().remove(0);
    robot.app.start_recovery(&ctx, copies.clone());
    robot.app.restore(&ctx, leftover);
    robot.frame(vec![]);
    assert_eq!(*robot.app.editor.document(), lost);
    assert!(robot.app.editor.is_dirty(), "it is not in any file yet");

    // Nothing stays behind once the work is saved.
    robot.app.editor.mark_saved(folder.0.join("a.rxd"));
    robot.app.drop_copy();
    drop(robot);
    assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 0);
}

#[test]
fn recent_projects_open_with_one_click() {
    let folder = TestFolder::new("recent");
    let path = folder.0.join("Çalışma.rxd");
    project::save(&fixtures::every_kind(), &path).unwrap();
    let mut robot = Robot::new();
    robot.app.settings.remember(&path);
    // The first card is at the top of the start dialog.
    robot.frame(vec![]);
    robot.frame(vec![]);
    let at = pos2(500.0, 260.0);
    robot.frame(vec![eframe::egui::Event::PointerMoved(at)]);
    robot.frame(vec![Robot::button(at, true, Modifiers::NONE)]);
    let commands = robot.commands(vec![Robot::button(at, false, Modifiers::NONE)]);
    assert_eq!(commands, [Command::OpenRecent(0)]);

    assert!(
        robot
            .app
            .run_command(&robot.ctx.clone(), Command::ClearRecent)
    );
    assert!(robot.app.settings.recent.is_empty());
}
