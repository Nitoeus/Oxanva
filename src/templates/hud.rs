//! Game HUD: main menu, in-game screen and pause menu.

use crate::model::{
    Action, Anchor, Artboard, Document, GamepadButton, GroupLayout, Id, Node, State, Transition,
    Trigger,
};

use super::builder::{Builder, NodeExt, filling, glass, solid, stretched, vertical};

const SIZE: [f32; 2] = [1920.0, 1080.0];
const NIGHT: u32 = 0x0B0E14;
const PANEL: u32 = 0x141A24;
const TEXT: u32 = 0xF2F5FA;
const MUTED: u32 = 0x93A0B4;
const AMBER: u32 = 0xF5A524;
const RED: u32 = 0xE5484D;
const BLUE: u32 = 0x3E9BFF;

pub fn build(document: &mut Document) -> Vec<Artboard> {
    let b = &mut Builder { document };
    b.palette(&[
        ("Night", NIGHT),
        ("Panel", PANEL),
        ("Amber", AMBER),
        ("Health", RED),
        ("Shield", BLUE),
    ]);
    let button = menu_button(b);
    let (mut menu, play) = main_menu(b, button);
    let game = in_game(b);
    let (mut pause, resume, quit) = pause_menu(b, button);
    menu.safe_area = Some(5.0);
    pause.safe_area = Some(5.0);

    let slide = Transition::Fade;
    b.link(play, Trigger::Click, Action::Navigate(game.id), slide);
    let enter = Trigger::Key("Enter".to_owned());
    b.link(play, enter, Action::Navigate(game.id), slide);
    let start = Trigger::Gamepad(GamepadButton::A);
    b.link(play, start, Action::Navigate(game.id), slide);
    if let Some(minimap) = game.nodes.iter().find(|node| node.name == "Minimap") {
        let escape = Trigger::Key("Escape".to_owned());
        b.link(minimap.id, escape, Action::Navigate(pause.id), slide);
        let start = Trigger::Gamepad(GamepadButton::Start);
        b.link(minimap.id, start, Action::Navigate(pause.id), slide);
    }
    b.link(resume, Trigger::Click, Action::Navigate(game.id), slide);
    b.link(quit, Trigger::Click, Action::Navigate(menu.id), slide);
    b.document.start.get_or_insert(menu.id);
    vec![menu, game, pause]
}

fn menu_button(b: &mut Builder<'_>) -> Id {
    let size = [420.0, 72.0];
    let area = [0.0, 0.0, size[0], size[1]];
    let mut state = |fill, border: (u32, u8), text: u32| {
        let base = b.rect("Base", area, 10.0, fill);
        let base = filling(base.bordered(border.0, border.1, 2.0));
        let label = b.centered("Button", [0.0, 18.0, size[0], 36.0], 26.0, 600, text);
        vec![base, stretched(label.with(|n| n.name = "Label".to_owned()))]
    };
    let states = vec![
        (
            State::Default,
            state(glass(PANEL, 215), (0xFFFFFF, 36), TEXT),
        ),
        (State::Hover, state(solid(AMBER), (0xFFFFFF, 90), 0x231500)),
        (
            State::Pressed,
            state(solid(0xC97F0C), (0xFFFFFF, 40), 0x231500),
        ),
        (
            State::Disabled,
            state(glass(PANEL, 110), (0xFFFFFF, 14), 0x5B6677),
        ),
    ];
    b.component("Menu button", size, states)
}

fn backdrop(b: &mut Builder<'_>) -> Vec<Node> {
    let [w, h] = SIZE;
    let sky = filling(b.rect("Sky", [0.0, 0.0, w, h], 0.0, vertical(0x1B2A41, NIGHT)));
    let glow = b.ellipse(
        "Glow",
        [1130.0, 140.0, 520.0, 520.0],
        vertical(0xF5A524, 0x7A2E12),
    );
    let glow = glow.with(|n| n.opacity = 0.85);
    let hills = [
        ([-200.0, 700.0, 1300.0, 700.0], 0x16202F),
        ([700.0, 640.0, 1500.0, 900.0], 0x101824),
    ];
    let mut nodes = vec![sky, glow];
    for (area, color) in hills {
        nodes.push(b.ellipse("Hill", area, solid(color)));
    }
    nodes
}

fn main_menu(b: &mut Builder<'_>, button: Id) -> (Artboard, Id) {
    let mut nodes = backdrop(b);
    let title = b.text("EMBERFALL", [140.0, 210.0], 112.0, 800, TEXT);
    let line = b.text(
        "The last light still burns",
        [148.0, 350.0],
        30.0,
        400,
        AMBER,
    );
    nodes.extend([title, line]);
    let mut first = 0;
    for (index, name) in ["Play", "Continue", "Settings", "Quit"]
        .into_iter()
        .enumerate()
    {
        let y = 470.0 + index as f32 * 92.0;
        let item = b.instance(button, name, [140.0, y, 420.0, 72.0]);
        if index == 0 {
            first = item.id;
        }
        nodes.push(item);
    }
    let version = b.text("v1.0", [1730.0, 990.0], 22.0, 400, MUTED);
    nodes.push(version.anchored(Anchor::End, Anchor::End));
    let [w, h] = SIZE;
    let board = b.board("Main Menu", [0.0, 0.0, w, h], NIGHT, nodes);
    (board, first)
}

fn in_game(b: &mut Builder<'_>) -> Artboard {
    let mut nodes = backdrop(b);
    let health = bar(b, "Health", [116.0, 956.0, 420.0, 26.0], RED, 0.72);
    let shield = bar(b, "Shield", [116.0, 922.0, 420.0, 18.0], BLUE, 0.45);
    for node in [health, shield] {
        nodes.push(node.anchored(Anchor::Start, Anchor::End));
    }

    let map = b.ellipse("Map", [1604.0, 76.0, 220.0, 220.0], glass(PANEL, 200));
    let map = map.bordered(0xFFFFFF, 70, 3.0);
    let road = b.rect(
        "Road",
        [1700.0, 96.0, 26.0, 180.0],
        13.0,
        glass(0xFFFFFF, 40),
    );
    let road = road.with(|n| n.rotation = 28.0);
    let player = b.ellipse("Player", [1705.0, 177.0, 18.0, 18.0], solid(AMBER));
    let minimap = b.group("Minimap", vec![map, road, player]);
    nodes.push(minimap.anchored(Anchor::End, Anchor::Start));

    let card = b.rect("Card", [96.0, 76.0, 430.0, 118.0], 12.0, glass(PANEL, 190));
    let heading = b.text("Reach the watchtower", [124.0, 96.0], 26.0, 600, TEXT);
    let detail = b.text("240 m  ·  North ridge", [124.0, 138.0], 20.0, 400, MUTED);
    let card = card.frosted(10.0);
    let quest = b.group("Quest", vec![card, heading, detail]);
    nodes.push(quest.anchored(Anchor::Start, Anchor::Start));

    let slot = b.rect("Slot", [740.0, 924.0, 80.0, 80.0], 10.0, glass(PANEL, 210));
    let slot = slot.bordered(0xFFFFFF, 50, 2.0);
    let gem = b.rect(
        "Item",
        [762.0, 946.0, 36.0, 36.0],
        6.0,
        vertical(AMBER, 0xB4541A),
    );
    let gem = gem.with(|n| n.rotation = 45.0);
    let layout = GroupLayout::Repeat {
        columns: 5,
        rows: 1,
        gap: [10.0, 0.0],
        cell: [80.0, 80.0],
    };
    let hotbar = b.group_with("Hotbar", vec![slot, gem], layout, false);
    nodes.push(hotbar.anchored(Anchor::Center, Anchor::End));

    let ammo = b.text("24", [1640.0, 912.0], 76.0, 700, TEXT);
    let reserve = b.text("/ 120", [1744.0, 952.0], 30.0, 400, MUTED);
    let ammo = b.group("Ammo", vec![ammo, reserve]);
    nodes.push(ammo.anchored(Anchor::End, Anchor::End));

    let [w, h] = SIZE;
    let mut board = b.board("In Game", [w + 80.0, 0.0, w, h], NIGHT, nodes);
    board.safe_area = Some(5.0);
    board
}

/// A meter that is filled to `share`.
fn bar(b: &mut Builder<'_>, name: &str, area: [f32; 4], color: u32, share: f32) -> Node {
    let [x, y, w, h] = area;
    let track = b.rect("Track", area, h / 2.0, glass(PANEL, 220));
    let track = track.bordered(0xFFFFFF, 40, 2.0);
    let inner = [x + 4.0, y + 4.0, (w - 8.0) * share, h - 8.0];
    let value = b.rect("Value", inner, h / 2.0 - 4.0, solid(color));
    b.group(name, vec![track, value])
}

fn pause_menu(b: &mut Builder<'_>, button: Id) -> (Artboard, Id, Id) {
    let [w, h] = SIZE;
    let mut nodes = backdrop(b);
    let shade = b.rect("Shade", [0.0, 0.0, w, h], 0.0, glass(NIGHT, 120));
    nodes.push(filling(shade.frosted(14.0)));
    let panel = b.rect("Panel", [660.0, 230.0, 600.0, 600.0], 20.0, solid(PANEL));
    let panel = panel.bordered(0xFFFFFF, 30, 2.0).shadowed(140, 20.0, 60.0);
    nodes.push(panel.anchored(Anchor::Center, Anchor::Center));
    let title = b.centered("Paused", [660.0, 282.0, 600.0, 74.0], 52.0, 700, TEXT);
    nodes.push(title.anchored(Anchor::Center, Anchor::Center));
    let mut ids = Vec::new();
    for (index, name) in ["Resume", "Settings", "Quit to menu"]
        .into_iter()
        .enumerate()
    {
        let y = 420.0 + index as f32 * 100.0;
        let item = b.instance(button, name, [750.0, y, 420.0, 72.0]);
        ids.push(item.id);
        nodes.push(item.anchored(Anchor::Center, Anchor::Center));
    }
    let board = b.board("Pause", [2.0 * (w + 80.0), 0.0, w, h], NIGHT, nodes);
    (board, ids[0], ids[2])
}
