//! Desktop web: landing page and sign-in page.

use crate::model::{
    Action, Anchor, Artboard, Document, Id, LayoutGrid, Node, State, Transition, Trigger,
};

use super::builder::{Builder, NodeExt, filling, solid, stretched, vertical};

const SIZE: [f32; 2] = [1440.0, 900.0];
const PAPER: u32 = 0xFBFAF8;
const INK: u32 = 0x1D2433;
const MUTED: u32 = 0x667085;
const GREEN: u32 = 0x1F7A5C;
const LINE: u32 = 0xE4E2DC;

pub fn build(document: &mut Document) -> Vec<Artboard> {
    let b = &mut Builder { document };
    b.palette(&[
        ("Paper", PAPER),
        ("Ink", INK),
        ("Muted", MUTED),
        ("Green", GREEN),
        ("Line", LINE),
    ]);
    let button = button(b);
    let (landing, start) = landing(b, button);
    let (sign_in, back) = sign_in(b, button);
    let animate = Transition::AutoAnimate;
    b.link(start, Trigger::Click, Action::Navigate(sign_in.id), animate);
    b.link(back, Trigger::Click, Action::Back, animate);
    b.document.start.get_or_insert(landing.id);
    vec![landing, sign_in]
}

fn button(b: &mut Builder<'_>) -> Id {
    let size = [180.0, 52.0];
    let mut state = |fill: u32, text: u32| {
        let base = b.rect("Base", [0.0, 0.0, size[0], size[1]], 8.0, solid(fill));
        let label = b.centered("Button", [0.0, 14.0, size[0], 24.0], 17.0, 600, text);
        let label = label.with(|n| n.name = "Label".to_owned());
        vec![filling(base), stretched(label)]
    };
    let states = vec![
        (State::Default, state(GREEN, 0xFFFFFF)),
        (State::Hover, state(0x28946F, 0xFFFFFF)),
        (State::Pressed, state(0x175E46, 0xFFFFFF)),
        (State::Disabled, state(0xD5D8DC, 0x98A2B3)),
    ];
    b.component("Button", size, states)
}

fn header(b: &mut Builder<'_>) -> Vec<Node> {
    let mark = b.rect("Mark", [120.0, 34.0, 28.0, 28.0], 8.0, solid(GREEN));
    let name = b.text("Fernway", [160.0, 32.0], 24.0, 700, INK);
    let mut nodes = vec![mark, name];
    for (index, item) in ["Product", "Pricing", "Docs"].into_iter().enumerate() {
        let x = 1040.0 + index as f32 * 100.0;
        let link = b.text(item, [x, 37.0], 16.0, 500, MUTED);
        nodes.push(link.anchored(Anchor::End, Anchor::Start));
    }
    nodes
}

fn landing(b: &mut Builder<'_>, button: Id) -> (Artboard, Id) {
    let [w, h] = SIZE;
    let mut nodes = header(b);
    let title = b.text(
        "Plan your week\nin ten minutes",
        [120.0, 200.0],
        68.0,
        700,
        INK,
    );
    let detail = b.paragraph(
        "Fernway turns scattered notes into a clear schedule your whole team can follow.",
        [120.0, 396.0, 480.0, 90.0],
        20.0,
        MUTED,
    );
    let start = b.instance(button, "Get started", [120.0, 510.0, 180.0, 52.0]);
    let id = start.id;
    let more = b.text("See how it works", [330.0, 524.0], 17.0, 600, GREEN);
    nodes.extend([title, detail, start, more]);

    let card = b.rect(
        "Preview",
        [760.0, 160.0, 560.0, 420.0],
        16.0,
        solid(0xFFFFFF),
    );
    nodes.push(card.bordered(LINE, 255, 1.0).shadowed(28, 18.0, 48.0));
    let week = b.text("This week", [796.0, 190.0], 22.0, 700, INK);
    nodes.push(week);
    let rows = [
        ("Design review", 0.8, 0x1F7A5C),
        ("Customer calls", 0.55, 0xE0A33B),
        ("Release notes", 0.35, 0x4C6FBF),
        ("Team lunch", 0.2, 0xC65D7B),
    ];
    for (index, (name, share, color)) in rows.into_iter().enumerate() {
        let y = 250.0 + index as f32 * 76.0;
        let label = b.text(name, [796.0, y], 17.0, 500, INK);
        let track = b.rect(
            "Track",
            [796.0, y + 32.0, 488.0, 10.0],
            5.0,
            solid(0xF0EEE9),
        );
        let value = [796.0, y + 32.0, 488.0 * share, 10.0];
        let value = b.rect("Value", value, 5.0, solid(color));
        let row = b.group(name, vec![label, track, value]);
        nodes.push(row);
    }

    let features = [
        ("Shared calendar", "Everyone sees the same plan."),
        ("Quiet hours", "Protect time for deep work."),
        ("Weekly digest", "A short summary every Friday."),
    ];
    for (index, (name, detail)) in features.into_iter().enumerate() {
        let x = 120.0 + index as f32 * 412.0;
        let card = b.rect("Card", [x, 680.0, 376.0, 130.0], 12.0, solid(0xFFFFFF));
        let card = card.bordered(LINE, 255, 1.0);
        let name_text = b.text(name, [x + 24.0, 704.0], 20.0, 600, INK);
        let detail = b.text(detail, [x + 24.0, 744.0], 16.0, 400, MUTED);
        nodes.push(b.group(name, vec![card, name_text, detail]));
    }
    let mut board = b.board("Landing", [0.0, 0.0, w, h], PAPER, nodes);
    board.layout_grid = Some(LayoutGrid {
        columns: 12,
        gutter: 24.0,
        margin: 120.0,
    });
    (board, id)
}

fn sign_in(b: &mut Builder<'_>, button: Id) -> (Artboard, Id) {
    let [w, h] = SIZE;
    let art = b.rect(
        "Art",
        [0.0, 0.0, 640.0, h],
        0.0,
        vertical(0x1F7A5C, 0x123F31),
    );
    let quote = b.text(
        "Less planning,\nmore doing.",
        [120.0, 360.0],
        52.0,
        700,
        0xFFFFFF,
    );
    let mark = b.rect("Mark", [800.0, 180.0, 40.0, 40.0], 12.0, solid(GREEN));
    let title = b.text("Welcome back", [800.0, 244.0], 40.0, 700, INK);
    let mut nodes = vec![art, quote, mark, title];
    for (index, name) in ["Email", "Password"].into_iter().enumerate() {
        let y = 340.0 + index as f32 * 104.0;
        nodes.push(b.text(name, [800.0, y], 16.0, 500, INK));
        let field = b.rect(name, [800.0, y + 30.0, 420.0, 52.0], 8.0, solid(0xFFFFFF));
        nodes.push(field.bordered(0xD0D5DD, 255, 1.0));
    }
    nodes.push(b.instance(button, "Sign in", [800.0, 570.0, 420.0, 52.0]));
    let back = b.text("Back to the site", [800.0, 652.0], 16.0, 500, GREEN);
    let id = back.id;
    nodes.push(back);
    let board = b.board("Sign In", [w + 80.0, 0.0, w, h], PAPER, nodes);
    (board, id)
}
