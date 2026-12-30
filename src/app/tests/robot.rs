//! Uses the app like a person would.

use eframe::egui::{
    Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2,
};

use super::super::*;
use super::pictures::Screen;

pub const SIZE: eframe::egui::Vec2 = vec2(1360.0, 860.0);

pub struct Robot {
    pub ctx: Context,
    pub app: App,
    /// Seconds between two frames.
    pub pace: f64,
    time: f64,
    /// Names and places of the controls in the last frame.
    controls: Vec<(String, Pos2)>,
    /// Collects what is needed to draw the window, if wanted.
    pub screen: Option<Screen>,
}

impl Robot {
    pub fn new() -> Self {
        let ctx = Context::default();
        theme::install(&ctx);
        Self {
            ctx,
            app: App::with_settings(Settings::default()),
            pace: 0.3,
            time: 0.0,
            controls: Vec::new(),
            screen: None,
        }
    }

    /// Starts with one 400 by 300 artboard.
    pub fn with_board() -> Self {
        let mut robot = Self::new();
        robot.app.start_dialog = None;
        robot.app.editor.add_board("Board", [400.0, 300.0]);
        robot.app.zoom_to_fit();
        robot.frame(vec![]);
        robot.frame(vec![]);
        robot
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        self.frame_with(Modifiers::NONE, events);
    }

    pub fn frame_with(&mut self, modifiers: Modifiers, events: Vec<Event>) {
        let ctx = self.ctx.clone();
        for command in self.pass(modifiers, events) {
            let is_done = self.app.run_command(&ctx, command);
            assert!(is_done, "{command:?} needs a window");
        }
    }

    /// Shows one frame and returns what it asks for instead of doing it.
    pub fn commands(&mut self, events: Vec<Event>) -> Vec<Command> {
        self.pass(Modifiers::NONE, events)
    }

    fn pass(&mut self, modifiers: Modifiers, mut events: Vec<Event>) -> Vec<Command> {
        events.insert(0, Event::ModifiersChanged(modifiers));
        self.time += self.pace;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            ..RawInput::default()
        };
        let app = &mut self.app;
        let mut commands = Vec::new();
        let mut output = self.ctx.clone().run_ui(input, |ui| {
            commands.extend(app.contents(ui));
            app.finish_frame(ui.ctx());
        });
        if let Some(screen) = &mut self.screen {
            screen.update(&output.textures_delta, std::mem::take(&mut output.shapes));
        }
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            let nodes = update.nodes.iter().filter_map(|(_, node)| {
                let area = node.bounds()?;
                let center = [area.x0 + area.x1, area.y0 + area.y1].map(|sum| sum as f32 / 2.0);
                Some((
                    node.label().or(node.value())?.to_owned(),
                    Pos2::from(center),
                ))
            });
            self.controls = nodes.collect();
        }
        commands
    }

    /// Finds the middle of a control by its name.
    pub fn control(&mut self, name: &str) -> Option<Pos2> {
        self.ctx.enable_accesskit();
        self.frame(vec![]);
        let mut controls = self.controls.iter();
        controls.find(|(known, _)| known == name).map(|(_, at)| *at)
    }

    pub fn press(&mut self, modifiers: Modifiers, key: Key) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame_with(modifiers, vec![event(true)]);
        self.frame(vec![event(false)]);
    }

    pub fn screen(&self, [x, y]: [f32; 2]) -> Pos2 {
        // Find the screen position by inverting two known points.
        let origin = self.app.canvas.point_at(pos2(600.0, 400.0)).unwrap();
        let zoom = self.app.canvas.view.zoom;
        pos2(600.0, 400.0) + vec2(x - origin[0], y - origin[1]) * zoom
    }

    pub fn right_click(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
    }

    pub fn button(at: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        }
    }

    pub fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Self::button(at, true, Modifiers::NONE)]);
        self.frame(vec![Self::button(at, false, Modifiers::NONE)]);
    }

    /// Drags between two canvas points.
    pub fn drag(&mut self, from: [f32; 2], to: [f32; 2]) {
        let (from, to) = (self.screen(from), self.screen(to));
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![Self::button(from, true, Modifiers::NONE)]);
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.0);
            self.frame(vec![Event::PointerMoved(at)]);
        }
        self.frame(vec![Self::button(to, false, Modifiers::NONE)]);
    }

    pub fn nodes(&self) -> usize {
        self.app.editor.document().artboards[0].nodes.len()
    }

    pub fn selected_bounds(&self) -> Bounds {
        self.app
            .editor
            .single()
            .expect("one node is selected")
            .bounds
    }
}
