//! Mobile app: habit list, details and an added state.

use crate::model::{
    Action, Anchor, Artboard, Direction, Document, GroupLayout, Id, Node, State, TextAlign,
    Transition, Trigger,
};

use super::builder::{Builder, NodeExt, filling, solid, stretched, vertical};

const SIZE: [f32; 2] = [390.0, 844.0];
const PAPER: u32 = 0xF6F7F9;
const INK: u32 = 0x18212F;
const MUTED: u32 = 0x6B7687;
const VIOLET: u32 = 0x5B4BDB;
const LINE: u32 = 0xE6E9EE;

pub fn build(document: &mut Document) -> Vec<Artboard> {
    let b = &mut Builder { document };
    b.palette(&[
        ("Background", PAPER),
        ("Ink", INK),
        ("Muted", MUTED),
        ("Violet", VIOLET),
    ]);
    let button = button(b);
    let (home, first_row) = home(b);
    let (detail, back) = detail(b, button);
    let animate = Transition::AutoAnimate;
    b.link(
        first_row,
        Trigger::Click,
        Action::Navigate(detail.id),
        animate,
    );
    b.link(back, Trigger::Click, Action::Back, animate);
    b.document.start.get_or_insert(home.id);
    vec![home, detail]
}

fn button(b: &mut Builder<'_>) -> Id {
    let size = [342.0, 54.0];
    let mut state = |fill: u32, text: u32| {
        let base = b.rect("Base", [0.0, 0.0, size[0], size[1]], 14.0, solid(fill));
        let label = b.centered("Button", [0.0, 15.0, size[0], 24.0], 17.0, 600, text);
        let label = label.with(|n| n.name = "Label".to_owned());
        vec![filling(base), stretched(label)]
    };
    let states = vec![
        (State::Default, state(VIOLET, 0xFFFFFF)),
        (State::Hover, state(0x6B5CE6, 0xFFFFFF)),
        (State::Pressed, state(0x4437B0, 0xFFFFFF)),
        (State::Disabled, state(0xD9DCE3, 0x99A1AF)),
    ];
    b.component("Wide button", size, states)
}

fn status_bar(b: &mut Builder<'_>) -> Vec<Node> {
    let time = b.text("9:41", [32.0, 16.0], 16.0, 600, INK);
    let battery = b.rect("Battery", [334.0, 20.0, 26.0, 13.0], 4.0, solid(INK));
    vec![time, battery.anchored(Anchor::End, Anchor::Start)]
}

fn row(b: &mut Builder<'_>, y: f32, name: &str, detail: &str, color: u32) -> Node {
    let card = b.rect("Card", [24.0, y, 342.0, 76.0], 16.0, solid(0xFFFFFF));
    let card = card.bordered(LINE, 255, 1.0);
    let dot = b.ellipse("Dot", [40.0, y + 18.0, 40.0, 40.0], solid(color));
    let title = b.text(name, [96.0, y + 14.0], 17.0, 600, INK);
    let detail = b.text(detail, [96.0, y + 40.0], 14.0, 400, MUTED);
    b.group(name, vec![card, dot, title, detail])
}

fn home(b: &mut Builder<'_>) -> (Artboard, Id) {
    let [w, h] = SIZE;
    let mut nodes = status_bar(b);
    let hello = b.text("Good morning", [24.0, 64.0], 16.0, 400, MUTED);
    let title = b.text("Today", [24.0, 86.0], 34.0, 700, INK);
    nodes.extend([hello, title]);

    let hero = b.rect(
        "Hero",
        [24.0, 150.0, 342.0, 150.0],
        22.0,
        vertical(0x7466F0, VIOLET),
    );
    let hero = hero.shadowed(60, 10.0, 26.0);
    let share = b.text("3 of 5 done", [48.0, 178.0], 24.0, 700, 0xFFFFFF);
    let streak = b.text("12 day streak", [48.0, 214.0], 15.0, 400, 0xDDD9FF);
    let track = b.rect("Track", [48.0, 256.0, 294.0, 10.0], 5.0, solid(0x8D82F2));
    let value = b.rect("Value", [48.0, 256.0, 176.0, 10.0], 5.0, solid(0xFFFFFF));
    nodes.extend([hero, share, streak, track, value]);

    let rows = vec![
        row(b, 328.0, "Drink water", "6 of 8 glasses", 0x4DA3E8),
        row(b, 416.0, "Read", "20 minutes", 0xE8A33D),
        row(b, 504.0, "Stretch", "Before bed", 0x4DB58A),
        row(b, 592.0, "Walk", "4,200 steps", 0xE0647B),
    ];
    let first = rows[0].id;
    let layout = GroupLayout::Stack {
        direction: Direction::Vertical,
        gap: 12.0,
        padding: 0.0,
        align: TextAlign::Left,
    };
    nodes.push(b.group_with("Habits", rows, layout, false));

    let bar = b.rect("Tab bar", [0.0, 764.0, w, 80.0], 0.0, solid(0xFFFFFF));
    nodes.push(bar.anchored(Anchor::Stretch, Anchor::End));
    for (index, color) in [VIOLET, 0xC5CBD5, 0xC5CBD5].into_iter().enumerate() {
        let x = 62.0 + index as f32 * 121.0;
        let icon = b.rect("Tab", [x, 784.0, 24.0, 24.0], 8.0, solid(color));
        nodes.push(icon.anchored(Anchor::Center, Anchor::End));
    }
    (b.board("Home", [0.0, 0.0, w, h], PAPER, nodes), first)
}

fn detail(b: &mut Builder<'_>, button: Id) -> (Artboard, Id) {
    let [w, h] = SIZE;
    let mut nodes = status_bar(b);
    let back = b.text("‹  Today", [24.0, 64.0], 18.0, 600, VIOLET);
    let id = back.id;
    // The same names as on the first screen let these layers move over.
    let card = b.rect("Card", [24.0, 110.0, 342.0, 380.0], 24.0, solid(0xFFFFFF));
    let card = card.bordered(LINE, 255, 1.0);
    let dot = b.ellipse("Dot", [135.0, 150.0, 120.0, 120.0], solid(0x4DA3E8));
    let title = b.centered("Drink water", [24.0, 296.0, 342.0, 42.0], 28.0, 700, INK);
    let detail = b.centered(
        "6 of 8 glasses",
        [24.0, 340.0, 342.0, 28.0],
        17.0,
        400,
        MUTED,
    );
    let habit = b.group("Drink water", vec![card, dot, title, detail]);
    nodes.extend([back, habit]);

    for index in 0..8 {
        let x = 56.0 + index as f32 * 36.0;
        let color = if index < 6 { 0x4DA3E8 } else { LINE };
        nodes.push(b.rect("Glass", [x, 410.0, 26.0, 40.0], 7.0, solid(color)));
    }
    let add = b.instance(button, "Add a glass", [24.0, 700.0, 342.0, 54.0]);
    nodes.push(add.anchored(Anchor::Stretch, Anchor::End));
    let board = b.board("Details", [w + 80.0, 0.0, w, h], PAPER, nodes);
    (board, id)
}
