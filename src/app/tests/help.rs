//! The help menu and the card about new versions.

use super::*;
use crate::update::{Problem, State, Version};

/// New windows need a few frames to find their size.
fn shows(robot: &mut Robot, text: &str) -> bool {
    (0..4).any(|_| robot.control(text).is_some())
}

#[test]
fn help_opens_and_closes() {
    let mut robot = Robot::with_board();
    let strings = robot.app.strings();
    robot.press(Modifiers::NONE, Key::F1);
    let line = strings.command(Command::Duplicate);
    assert!(shows(&mut robot, line));
    // Tools must not change behind the dialog.
    robot.press(Modifiers::NONE, Key::R);
    assert_eq!(robot.app.canvas.tool(), Tool::Select);
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(robot.app.help.is_none());

    let ctx = robot.ctx.clone();
    robot.app.run_command(&ctx, Command::About);
    assert!(shows(&mut robot, strings.update_check));
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(robot.app.help.is_none());
}

#[test]
fn new_versions_can_wait() {
    let mut robot = Robot::with_board();
    let strings = robot.app.strings();
    let version = Version::parse("9.1.0").unwrap();
    assert!(robot.control(strings.later).is_none());
    robot.app.updater.set(State::Available(version));
    // Not installed here, so there is only the page.
    assert!(shows(&mut robot, strings.open_download_page));
    let later = robot.control(strings.later).unwrap();
    robot.click(later);
    assert_eq!(robot.app.updater.state(), State::Postponed(version));
    assert!(robot.control(strings.later).is_none());

    let failed = State::Failed(version, Problem::Checksum);
    robot.app.updater.set(failed);
    assert!(shows(&mut robot, strings.update_bad_file));
    let share = 0.5;
    robot.app.updater.set(State::Downloading { version, share });
    assert!(shows(&mut robot, "Oxanva 9.1.0: 50%"));
}
