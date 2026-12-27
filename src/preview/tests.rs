use eframe::egui::{
    MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, TouchPhase, pos2,
};

use super::*;
use crate::model::fixtures::rectangles;
use crate::ops::{group, layout};

struct Window {
    ctx: Context,
    preview: Preview,
    document: Document,
    time: f64,
}

impl Window {
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 324.0))),
            time: Some(self.time),
            events,
            ..RawInput::default()
        };
        let strings = crate::i18n::Language::En.strings();
        let palette = crate::ui::theme::ThemeChoice::Dark.palette();
        let (preview, document) = (&mut self.preview, &self.document);
        let mut output = self.ctx.clone().run_ui(input, |ui| {
            preview.contents(ui, document, strings, &palette);
        });
        output.textures_delta.clear();
    }

    /// Where the item with id 2 is shown.
    fn y(&self) -> f32 {
        let screen = self.preview.player.screen(&self.document).unwrap();
        screen.nodes[0].children()[1].bounds.y
    }
}

#[test]
fn wheel_and_drag_scroll_an_area() {
    let mut document = rectangles(&[[10.0, 10.0], [10.0, 200.0], [10.0, 600.0]]);
    group::scroll_area(&mut document, &[2, 3, 4]).unwrap();
    layout::resolve(&mut document);
    let mut window = Window {
        ctx: Context::default(),
        preview: Preview::new(&document, None).unwrap(),
        document,
        time: 0.0,
    };
    let at = pos2(20.0, 150.0);
    window.frame(vec![Event::PointerMoved(at)]);
    window.frame(vec![Event::PointerMoved(at)]);
    let start = window.y();
    window.frame(vec![Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        source: MouseWheelSource::Unknown,
        delta: vec2(0.0, -60.0),
        phase: TouchPhase::Move,
        modifiers: Default::default(),
    }]);
    for _ in 0..8 {
        window.frame(vec![]);
    }
    let after_wheel = window.y();
    assert!((start - after_wheel - 60.0).abs() < 2.0, "{after_wheel}");

    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    window.frame(vec![button(at, true)]);
    let end = at - vec2(0.0, 40.0);
    window.frame(vec![Event::PointerMoved(end)]);
    window.frame(vec![button(end, false)]);
    window.frame(vec![]);
    assert!((after_wheel - window.y() - 40.0).abs() < 2.0);
}

/// Clicks, scrolls and waits at random in finished prototypes.
#[test]
fn random_use_never_breaks_a_prototype() {
    use crate::model::{Action, Link, NodeKind, Scroll, State};
    use crate::templates::Kit;

    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut roll = |sides: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % sides as u64) as usize
    };
    for kit in Kit::ALL {
        let mut document = Document::new("Test");
        let boards = kit.build(&mut document);
        document.artboards = boards.into_iter().map(std::sync::Arc::new).collect();
        let ids: Vec<Id> = document.artboards.iter().map(|board| board.id).collect();
        for id in &ids {
            let board = document.board_mut(*id).unwrap();
            board.viewport = Some(board.bounds.height / 2.0);
            let nodes: Vec<Id> = board.nodes.iter().map(|node| node.id).collect();
            for (index, node) in nodes.into_iter().enumerate() {
                let node = document.node_mut(node).unwrap();
                node.fixed = index % 3 == 0;
                if matches!(node.kind, NodeKind::Group { mask: true, .. }) {
                    node.scroll = Scroll::new(true, true);
                }
                let source = node.id;
                let target = ids[roll(ids.len())];
                let action = match roll(4) {
                    0 => Action::Navigate(target),
                    1 => Action::Overlay(target),
                    2 => Action::SetState(State::Pressed),
                    _ => Action::Back,
                };
                let trigger = match roll(4) {
                    0 => Trigger::Hover,
                    1 => Trigger::After(roll(3000) as u32),
                    _ => Trigger::Click,
                };
                let id = document.allocate_id();
                document.links.push(Link {
                    id,
                    source,
                    trigger,
                    action,
                    transition: Transition::ALL[roll(Transition::ALL.len())],
                    duration_ms: 250,
                });
            }
        }
        let mut window = Window {
            ctx: Context::default(),
            preview: Preview::new(&document, None).unwrap(),
            document,
            time: 0.0,
        };
        for _ in 0..250 {
            let at = pos2(roll(400) as f32, roll(324) as f32);
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            window.frame(vec![Event::PointerMoved(at)]);
            match roll(3) {
                0 => window.frame(vec![Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    source: MouseWheelSource::Unknown,
                    delta: vec2(0.0, roll(400) as f32 - 200.0),
                    phase: TouchPhase::Move,
                    modifiers: Default::default(),
                }]),
                _ => {
                    window.frame(vec![button(true)]);
                    window.frame(vec![button(false)]);
                }
            }
        }
    }
}
