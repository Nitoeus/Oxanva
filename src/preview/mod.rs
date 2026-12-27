//! The live preview window.

mod animate;
mod gamepad;
mod overlay;
mod player;

use eframe::egui::{
    Align2, CentralPanel, Context, CursorIcon, Event, FontId, Frame, Key, Rect, Sense, Ui, Vec2,
    ViewportBuilder, ViewportId, vec2,
};

use crate::canvas::{Look, NodeCache, Projection};
use crate::i18n::Strings;
use crate::model::{Artboard, Document, Id, Transition, Trigger};
use crate::ui::theme::Palette;

use gamepad::Gamepad;
use player::{Change, Player};

pub struct Preview {
    player: Player,
    cache: NodeCache,
    gamepad: Gamepad,
    size: Vec2,
}

impl Preview {
    /// Returns `None` if there is no artboard to show.
    pub fn new(document: &Document, board: Option<Id>) -> Option<Self> {
        let player = Player::new(document, board)?;
        let bounds = player.screen(document)?.bounds;
        let size = vec2(bounds.width, bounds.height);
        // Fit comfortably on common screens.
        let scale = (1280.0 / size.x).min(760.0 / size.y).min(1.0);
        Some(Self {
            player,
            cache: NodeCache::default(),
            gamepad: Gamepad::default(),
            size: size * scale,
        })
    }

    pub fn viewport_id() -> ViewportId {
        ViewportId::from_hash_of("preview")
    }

    /// Shows the window. Returns `false` once it was closed.
    pub fn show(
        &mut self,
        ctx: &Context,
        document: &Document,
        strings: &Strings,
        palette: &Palette,
    ) -> bool {
        let builder = ViewportBuilder::default()
            .with_title(format!("Oxanva - {}", strings.preview))
            .with_inner_size(self.size + vec2(0.0, 24.0))
            .with_min_inner_size([240.0, 240.0]);
        ctx.show_viewport_immediate(Self::viewport_id(), builder, |ui, _| {
            let is_closed = ui.input(|i| i.viewport().close_requested());
            self.contents(ui, document, strings, palette) && !is_closed
        })
    }

    fn contents(
        &mut self,
        ui: &mut Ui,
        document: &Document,
        strings: &Strings,
        palette: &Palette,
    ) -> bool {
        if !self.player.keep_valid(document) {
            return false;
        }
        let now = ui.input(|i| i.time);
        if !self.handle_keys(ui, document, now) {
            return false;
        }
        CentralPanel::default()
            .frame(Frame::new().fill(palette.canvas))
            .show(ui, |ui| {
                self.screen(ui, document, now);
                let area = ui.max_rect();
                ui.painter().text(
                    area.center_bottom() - vec2(0.0, 12.0),
                    Align2::CENTER_CENTER,
                    strings.preview_hint,
                    FontId::proportional(11.0),
                    palette.muted,
                );
            });
        true
    }

    /// Returns `false` if a key closed the preview.
    fn handle_keys(&mut self, ui: &Ui, document: &Document, now: f64) -> bool {
        let keys: Vec<Key> = ui.input(|input| {
            let pressed = |event: &Event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => Some(*key),
                _ => None,
            };
            input.events.iter().filter_map(pressed).collect()
        });
        for key in keys {
            let trigger = Trigger::Key(key.name().to_owned());
            if self.player.press(document, &trigger, now) {
                continue;
            }
            match key {
                Key::Escape => return false,
                Key::R => {
                    if let Some(player) = Player::new(document, None) {
                        self.player = player;
                    }
                }
                _ => {}
            }
        }
        let uses_gamepad = document
            .links
            .iter()
            .any(|link| matches!(link.trigger, Trigger::Gamepad(_)));
        if uses_gamepad {
            for button in self.gamepad.pressed(now) {
                self.player.press(document, &Trigger::Gamepad(button), now);
            }
            // Controllers do not wake the window up, so look regularly.
            let interval = if self.gamepad.is_connected() {
                0.016
            } else {
                1.0
            };
            ui.ctx().request_repaint_after_secs(interval);
        }
        true
    }

    fn screen(&mut self, ui: &mut Ui, document: &Document, now: f64) {
        let area = ui.max_rect();
        let area = Rect::from_min_max(area.min, area.max - vec2(0.0, 24.0));
        let response = ui.interact(area, ui.scope_id().with("screen"), Sense::click_and_drag());
        let Some(board) = self.player.screen(document) else {
            return;
        };
        let projection = fitted(area, &board, ui.ctx().pixels_per_point());
        let point = response.hover_pos().map(|p| projection.to_canvas(p));
        let point = point.filter(|p| board.bounds.contains(*p));
        let local = point.map(|p| [p[0] - board.bounds.x, p[1] - board.bounds.y]);
        if let Some(seconds) = self.player.tick(document, now) {
            ui.ctx().request_repaint_after_secs(seconds as f32);
        }
        let is_down = response.is_pointer_button_down_on();
        self.player.point_at(document, local, is_down, now);
        if response.clicked() {
            self.player.click(document, now);
        }
        // Dragging scrolls as on a phone.
        let wheel = ui.input(|i| i.smooth_scroll_delta());
        let distance = (response.drag_delta() + wheel) / projection.zoom;
        if response.contains_pointer() && distance != Vec2::ZERO {
            self.player.scroll(document, [-distance.x, -distance.y]);
        }
        if self.player.is_clickable(document) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        // The click may have changed what is shown.
        let Some(board) = self.player.screen(document) else {
            return;
        };
        let projection = fitted(area, &board, projection.pixels_per_point);
        self.cache.begin_frame();
        let painter = ui.painter().with_clip_rect(projection.rect(board.bounds));
        let mut look = Look {
            moving: false,
            opacity: 1.0,
        };
        let Some((running, t)) = self.player.transition(now) else {
            self.cache
                .draw_board(&painter, &projection, document, &board, look);
            if self.cache.is_behind() {
                ui.ctx().request_repaint();
            }
            return;
        };
        ui.ctx().request_repaint();
        look.moving = true;
        let old = &running.from;
        let partly = match running.change {
            Change::Screen => None,
            Change::OverlayIn => Some(overlay::partly(&board, running.kind, t)),
            Change::OverlayOut => Some(overlay::partly(old, running.kind, 1.0 - t)),
        };
        if let Some(mixed) = partly {
            self.cache
                .draw_board(&painter, &projection, document, &mixed, look);
            return;
        }
        let old_projection = fitted(area, old, projection.pixels_per_point);
        let Some(direction) = overlay::direction(running.kind) else {
            let cache = &mut self.cache;
            if running.kind == Transition::AutoAnimate {
                let mixed = animate::between(document, old, &board, t);
                cache.draw_board(&painter, &projection, document, &mixed, look);
                return;
            }
            cache.draw_board(&painter, &old_projection, document, old, look);
            look.opacity = t;
            cache.draw_board(&painter, &projection, document, &board, look);
            return;
        };
        let direction = Vec2::from(direction);
        let size = projection.rect(board.bounds).size();
        let moved = |mut projection: Projection, share: f32| {
            projection.origin += direction * size * share;
            projection
        };
        let cache = &mut self.cache;
        let leaving = moved(old_projection, t);
        cache.draw_board(&painter, &leaving, document, old, look);
        let arriving = moved(projection, t - 1.0);
        cache.draw_board(&painter, &arriving, document, &board, look);
    }
}

/// Shows the whole artboard as large as possible, but not enlarged.
fn fitted(area: Rect, board: &Artboard, pixels_per_point: f32) -> Projection {
    let size = vec2(board.bounds.width, board.bounds.height);
    let zoom = (area.width() / size.x).min(area.height() / size.y);
    let zoom = zoom.clamp(0.01, 1.0);
    let corner = area.center() - size * zoom / 2.0;
    let origin = corner - vec2(board.bounds.x, board.bounds.y) * zoom;
    let round = |value: f32| (value * pixels_per_point).round() / pixels_per_point;
    Projection {
        area,
        origin: eframe::egui::pos2(round(origin.x), round(origin.y)),
        zoom,
        pixels_per_point,
    }
}

#[cfg(test)]
mod tests;
