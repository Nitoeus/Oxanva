//! Small building blocks shared by the panels.

use std::collections::BTreeSet;

use eframe::egui::{
    Align2, Atom, Color32, Context, DragValue, FontId, Frame, Id, Margin, Rect, Response, RichText,
    Role, Sense, Ui, Vec2, WidgetInfo, vec2,
};

use super::icons::Icon;
use super::theme::{PANEL_RADIUS, Palette, RADIUS};
use super::{fonts, motion};

pub const ICON_BUTTON: f32 = 28.0;
/// Height of fields and drop-downs in the panels.
pub const FIELD: f32 = 28.0;

pub fn icon_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    tooltip: &str,
    selected: bool,
    enabled: bool,
) -> Response {
    icon_button_sized(ui, palette, icon, tooltip, selected, enabled, ICON_BUTTON)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    tooltip: &str,
    selected: bool,
    enabled: bool,
    size: f32,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let hover = if enabled {
        motion::hover(&response)
    } else {
        0.0
    };
    let id = response.id.with("selected");
    let select = motion::toggle(ui.ctx(), id, selected, motion::NORMAL);
    let painter = ui.painter();
    let hover_fill = palette.hover.gamma_multiply(hover * (1.0 - select));
    painter.rect_filled(rect, RADIUS, hover_fill);
    painter.rect_filled(rect, RADIUS, palette.select.gamma_multiply(select));
    paint_button_icon(ui, palette, icon, rect, [hover, select], enabled);
    named(&response, tooltip, enabled);
    response.on_hover_text(tooltip)
}

/// The icon of a button, given how much it is hovered and selected.
pub fn paint_button_icon(
    ui: &Ui,
    palette: &Palette,
    icon: Icon,
    rect: Rect,
    [hover, select]: [f32; 2],
    enabled: bool,
) {
    let color = if enabled {
        let resting = palette.muted.lerp_to_gamma(palette.text, 0.6 + 0.4 * hover);
        resting.lerp_to_gamma(palette.on_select, select)
    } else {
        palette.muted.gamma_multiply(0.45)
    };
    let size = Vec2::splat(16.0_f32.min(rect.width() - 4.0));
    let place = Rect::from_center_size(rect.center(), size);
    icon.paint(ui.painter(), place, color);
}

/// Tells screen readers what a painted button is.
pub fn named(response: &Response, name: &str, enabled: bool) {
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
}

/// The surface of a panel, which floats on the desk.
pub fn panel_frame(palette: &Palette) -> Frame {
    Frame::new().fill(palette.panel).corner_radius(PANEL_RADIUS)
}

/// The surface of things on a panel that belong together.
pub fn card_frame(palette: &Palette) -> Frame {
    Frame::new().fill(palette.card).corner_radius(RADIUS + 1)
}

/// The same on a dialog, which has another color than a panel.
pub fn inset_frame(palette: &Palette) -> Frame {
    card_frame(palette)
        .fill(palette.inset)
        .corner_radius(RADIUS + 2)
}

/// The frame of a dialog.
pub fn dialog_frame(ctx: &Context) -> Frame {
    let visuals = &ctx.global_style().visuals;
    Frame::new()
        .fill(visuals.window_fill)
        .shadow(visuals.window_shadow)
        .corner_radius(visuals.window_corner_radius)
        .inner_margin(24)
}

/// The title of a dialog with a button to close it. Returns whether that was
/// clicked.
pub fn dialog_title(ui: &mut Ui, title: &str, close: &str) -> bool {
    let palette = Palette::of(ui.ctx());
    let size = vec2(ui.available_width(), ICON_BUTTON);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let font = FontId::new(17.0, fonts::strong());
    let painter = ui.painter();
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        title,
        font,
        palette.text,
    );
    let corner = Rect::from_min_max(rect.right_top() - vec2(ICON_BUTTON, 0.0), rect.max);
    let builder = eframe::egui::UiBuilder::new().max_rect(corner);
    let button = ui.scope_builder(builder, |ui| {
        icon_button(ui, &palette, Icon::Close, close, false, true)
    });
    button.inner.clicked()
}

/// The sections that are folded away, shared by all panels.
fn folded<T>(ctx: &Context, use_it: impl FnOnce(&mut BTreeSet<String>) -> T) -> T {
    ctx.data_mut(|data| use_it(data.get_temp_mut_or_default(Id::unique("folded"))))
}

/// Folds the sections away that the settings name.
pub fn use_folded(ctx: &Context, saved: &BTreeSet<String>) {
    folded(ctx, |folded| {
        if folded != saved {
            folded.clone_from(saved);
        }
    });
}

/// Brings the settings up to date with what the user folded.
pub fn read_folded(ctx: &Context, saved: &mut BTreeSet<String>) {
    folded(ctx, |folded| {
        if saved != folded {
            saved.clone_from(folded);
        }
    });
}

/// A titled block in a side panel that folds away when its title is clicked.
/// `key` names it in the settings.
pub fn section(ui: &mut Ui, key: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    let palette = Palette::of(ui.ctx());
    // The same section stays folded for every item.
    let id = Id::unique(("section", key));
    let mut is_open = !folded(ui.ctx(), |folded| folded.contains(key));
    // Fields need the room in a narrow panel.
    let (outer, inner) = if ui.available_width() < 230.0 {
        (4, 7)
    } else {
        (8, 10)
    };
    card_frame(&palette)
        .outer_margin(Margin::symmetric(outer, 1))
        .inner_margin(Margin::symmetric(inner, 7))
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_width(width);
            let (rect, response) = ui.allocate_exact_size(vec2(width, 24.0), Sense::click());
            if response.clicked() {
                is_open = !is_open;
                folded(ui.ctx(), |folded| {
                    if is_open {
                        folded.remove(key);
                    } else {
                        folded.insert(key.to_owned());
                    }
                });
            }
            let hover = motion::hover(&response);
            let turn = motion::toggle(ui.ctx(), id, is_open, motion::NORMAL);
            let chevron =
                Rect::from_center_size(rect.right_center() - vec2(8.0, 0.0), Vec2::splat(14.0));
            let color = palette.muted.gamma_multiply(0.55 + 0.45 * hover);
            let angle = turn * std::f32::consts::FRAC_PI_2;
            Icon::ChevronRight.paint_turned(ui.painter(), chevron, color, angle);
            let font = FontId::new(12.0, fonts::strong());
            let color = palette
                .muted
                .lerp_to_gamma(palette.text, 0.35 + 0.65 * hover);
            let painter = ui.painter();
            painter.text(rect.left_center(), Align2::LEFT_CENTER, title, font, color);
            named(&response, title, true);
            motion::unfold(ui, key, is_open, add);
        });
}

/// What an empty panel shows instead of its content.
pub fn empty(ui: &mut Ui, icon: Icon, text: &str) {
    let palette = Palette::of(ui.ctx());
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 26.0, palette.control);
        icon.paint(ui.painter(), rect.shrink(16.0), palette.muted);
        ui.add_space(4.0);
        ui.set_max_width((ui.available_width() - 32.0).min(260.0));
        ui.weak(text);
    });
}

/// Width of one of `count` fields that share a row.
pub fn share(ui: &Ui, count: usize) -> f32 {
    let gaps = ui.spacing().item_spacing.x * (count as f32 - 1.0);
    ((ui.available_width() - gaps) / count as f32).floor()
}

/// A number that can be typed or changed by dragging. Shows whole numbers
/// without decimals.
pub struct Number<'a> {
    pub label: &'a str,
    pub suffix: &'a str,
    pub range: std::ops::RangeInclusive<f32>,
    pub speed: f32,
    pub decimals: usize,
}

impl<'a> Number<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            suffix: "",
            range: -100_000.0..=100_000.0,
            speed: 1.0,
            decimals: 2,
        }
    }

    pub fn range(mut self, range: std::ops::RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// For counts, which have no fractions.
    pub fn whole(mut self) -> Self {
        self.speed = 0.1;
        self.decimals = 0;
        self
    }

    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    pub fn show(self, ui: &mut Ui, width: f32, value: &mut f32) -> Response {
        let mut field = DragValue::new(value)
            .suffix(self.suffix)
            .range(self.range)
            .speed(self.speed)
            .max_decimals(self.decimals);
        if !self.label.is_empty() {
            // The name stays on the left and the value goes to the right.
            field = field.prefix((RichText::new(self.label).weak(), Atom::grow()));
        }
        ui.add_sized(vec2(width, FIELD), field)
    }
}

/// Text on one line, cut off where it would leave `rect`.
pub fn clipped_text(ui: &Ui, rect: Rect, text: String, font: FontId, color: Color32) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.text(rect.left_center(), Align2::LEFT_CENTER, text, font, color);
}
