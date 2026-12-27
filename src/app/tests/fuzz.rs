//! Uses the app at random to find crashes and broken projects.

use eframe::egui::{Event, Key, Modifiers, pos2, vec2};

use super::super::{Arc, Command, Document};
use super::robot::{Robot, SIZE};
use crate::io::TestFolder;
use crate::io::export::{Content, ExportJob, Format, Progress, Settings, Target};
use crate::io::svg::Source;
use crate::model::{Artboard, Axis};
use crate::ops::arrange::{Order, Side};
use crate::ops::polygon::BooleanOp;
use crate::templates::Kit;

/// Small and repeatable (xorshift).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }

    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.roll(list.len())]
    }
}

const COMMANDS: [Command; 38] = [
    Command::Undo,
    Command::Undo,
    Command::Redo,
    Command::Cut,
    Command::Copy,
    Command::Paste,
    Command::Paste,
    Command::PasteStyle,
    Command::Duplicate,
    Command::Delete,
    Command::SelectAll,
    Command::SelectAll,
    Command::Deselect,
    Command::Find,
    Command::Group,
    Command::Group,
    Command::Ungroup,
    Command::Mask,
    Command::Stack,
    Command::RepeatGrid,
    Command::ScrollArea,
    Command::CreateComponent,
    Command::CreateComponent,
    Command::Detach,
    Command::Boolean(BooleanOp::Union),
    Command::Boolean(BooleanOp::Subtract),
    Command::Order(Order::ToFront),
    Command::Order(Order::Backward),
    Command::Align(Axis::Vertical, Side::Center),
    Command::Distribute(Axis::Horizontal),
    Command::Nudge([10.0, 0.0]),
    Command::ToggleVisible,
    Command::ToggleLocked,
    Command::ZoomFit,
    Command::ZoomSelection,
    Command::ToggleGrid,
    Command::NewArtboard,
    Command::ToggleRulers,
];

const KEYS: [Key; 16] = [
    Key::R,
    Key::E,
    Key::T,
    Key::P,
    Key::L,
    Key::V,
    Key::S,
    Key::A,
    Key::I,
    Key::Enter,
    Key::Escape,
    Key::Escape,
    Key::Delete,
    Key::ArrowLeft,
    Key::Tab,
    Key::Backspace,
];

fn step(robot: &mut Robot, dice: &mut Dice) {
    let point = |dice: &mut Dice| {
        let size = SIZE - vec2(4.0, 4.0);
        pos2(
            dice.roll(size.x as usize) as f32,
            dice.roll(size.y as usize) as f32,
        )
    };
    let middle =
        |dice: &mut Dice| pos2(330.0 + dice.roll(700) as f32, 90.0 + dice.roll(680) as f32);
    let modifiers = dice.pick(&[
        Modifiers::NONE,
        Modifiers::NONE,
        Modifiers::SHIFT,
        Modifiers::ALT,
    ]);
    match dice.roll(12) {
        0..=2 => {
            let command = dice.pick(&COMMANDS);
            let ctx = robot.ctx.clone();
            robot.app.run_command(&ctx, command);
            robot.frame(vec![]);
        }
        3 | 4 => robot.press(modifiers, dice.pick(&KEYS)),
        5 => {
            let text = dice.pick(&["a", "ğ", "İ", "😀", "\n", "two words"]);
            robot.frame(vec![Event::Text(text.to_owned())]);
        }
        6..=8 => {
            let (from, to) = (middle(dice), middle(dice));
            robot.frame(vec![Event::PointerMoved(from)]);
            robot.frame_with(modifiers, vec![Robot::button(from, true, modifiers)]);
            for share in [0.3, 0.7, 1.0] {
                let at = from + (to - from) * share;
                robot.frame_with(modifiers, vec![Event::PointerMoved(at)]);
            }
            robot.frame_with(modifiers, vec![Robot::button(to, false, modifiers)]);
        }
        9 => robot.right_click(middle(dice)),
        10 => {
            let at = middle(dice);
            robot.click(at);
            robot.click(at);
        }
        _ => {
            let at = point(dice);
            // Buttons for files would need a window.
            robot.frame(vec![Event::PointerMoved(at)]);
            for event in [true, false] {
                let click = vec![Robot::button(at, event, Modifiers::NONE)];
                for command in robot.commands(click) {
                    let ctx = robot.ctx.clone();
                    robot.app.run_command(&ctx, command);
                }
            }
        }
    }
}

/// A project must survive saving and loading, whatever happened to it.
fn check(robot: &Robot, seed: u64, round: usize) {
    let document = robot.app.editor.document();
    let data = serde_json::to_string(&**document).expect("can be saved");
    let mut loaded: Document = serde_json::from_str(&data)
        .unwrap_or_else(|error| panic!("seed {seed}, round {round}: {error}"));
    if let Err(problem) = loaded.check_loaded() {
        panic!("seed {seed}, round {round}: {problem}");
    }
}

fn play(seed: u64, rounds: usize) {
    let mut robot = Robot::with_board();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    if seed % 2 == 0 {
        let kit = Kit::ALL[(seed / 2) as usize % Kit::ALL.len()];
        robot.app.editor.edit(|document| {
            let boards = kit.build(document);
            document.artboards.extend(boards.into_iter().map(Arc::new));
        });
        robot.app.zoom_to_fit();
    }
    for round in 0..rounds {
        step(&mut robot, &mut dice);
        if round % 10 == 9 {
            check(&robot, seed, round);
        }
    }
    if !robot.app.editor.document().artboards.is_empty() {
        export(&robot, seed);
    }
    // Going all the way back must work as well.
    let ctx = robot.ctx.clone();
    while robot.app.editor.can_undo() {
        robot.app.run_command(&ctx, Command::Undo);
        robot.app.editor.stop_merging();
    }
    check(&robot, seed, rounds);
}

/// Whatever was drawn can be exported, and the SVG files can be read again.
fn export(robot: &Robot, seed: u64) {
    let document = robot.app.editor.document();
    let target = |board: &Arc<Artboard>| Target {
        name: board.name.clone(),
        content: Content::Board(board.id),
    };
    let folder = TestFolder::new(&format!("fuzz-{seed}"));
    let settings = Settings {
        folder: folder.0.clone(),
        formats: Format::ALL.to_vec(),
        scales: vec![1],
    };
    let targets = document.artboards.iter().map(target).collect();
    let job = ExportJob::start(Arc::clone(document), targets, settings, || {}).unwrap();
    let report = loop {
        match job.poll() {
            Progress::Finished(report) => break report,
            Progress::Running => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    };
    assert!(report.errors.is_empty(), "seed {seed}: {:?}", report.errors);
    for entry in std::fs::read_dir(&folder.0).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "svg") {
            let text = std::fs::read_to_string(&path).unwrap();
            let result = Source::parse(&text).and_then(|source| source.draw("Test", 1.0));
            assert!(result.is_ok(), "seed {seed}: {:?}", result.err());
        }
    }
}

#[test]
fn random_use_does_not_break_anything() {
    // More with OXANVA_FUZZ=<first seed>..<last seed>
    let range = std::env::var("OXANVA_FUZZ").ok().and_then(|text| {
        let (first, last) = text.split_once("..")?;
        Some(first.parse().ok()?..last.parse().ok()?)
    });
    for seed in range.unwrap_or(1..5) {
        play(seed, 150);
    }
}
