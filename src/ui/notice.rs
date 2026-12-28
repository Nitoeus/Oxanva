//! A short message at the bottom of the window.

use eframe::egui::{Align2, Area, Context, Frame, Id, Label, Sense, Vec2, vec2};

use super::icons::Icon;
use super::motion;
use super::theme::Palette;

/// How long messages stay visible, in seconds.
const TIME: f64 = 5.0;

pub struct Notice {
    text: String,
    is_error: bool,
    since: f64,
}

impl Notice {
    pub fn new(ctx: &Context, text: String, is_error: bool) -> Self {
        let since = ctx.input(|i| i.time);
        ctx.request_repaint();
        Self {
            text,
            is_error,
            since,
        }
    }

    /// Returns `false` once its time is over.
    pub fn show(&self, ctx: &Context, palette: &Palette) -> bool {
        let end = self.since + TIME;
        let now = ctx.input(|i| i.time);
        if now >= end {
            return false;
        }
        let fade = f64::from(motion::NORMAL);
        let mut shown = motion::progress(ctx, self.since, motion::SLOW);
        if now >= end - fade {
            shown = 1.0 - motion::progress(ctx, end - fade, motion::NORMAL);
        }
        let until_change = if now < end - fade { end - fade } else { end } - now;
        ctx.request_repaint_after_secs(until_change as f32);

        let (icon, color) = if self.is_error {
            (Icon::Warning, palette.error)
        } else {
            (Icon::Check, palette.accent)
        };
        Area::new(Id::unique("notice"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -28.0 - 14.0 * shown))
            .interactable(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(shown);
                Frame::new()
                    .fill(palette.raised)
                    .stroke(ui.visuals().window_stroke)
                    .shadow(ui.visuals().popup_shadow)
                    .corner_radius(11)
                    .inner_margin(vec2(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_max_width(480.0);
                        ui.horizontal(|ui| {
                            let size = Vec2::splat(18.0);
                            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                            icon.paint(ui.painter(), rect, color);
                            ui.add(Label::new(&self.text).wrap());
                        });
                    });
            });
        true
    }
}
