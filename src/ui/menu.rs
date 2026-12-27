//! Menus: what they contain and how their rows look.

mod entries;

pub use entries::{ARRANGE, EDIT, Entry, FILE, HELP, ITEM, VIEW, ZOOM};

use eframe::egui::{
    Align2, Color32, FontId, Rect, Response, Role, Sense, TextStyle, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};

use super::icons::Icon;
use super::theme::{Palette, RADIUS};
use super::{Shared, motion, shortcuts};

const ROW: f32 = 28.0;
const PADDING: f32 = 9.0;
const ICON: f32 = 16.0;

#[derive(Clone, Copy, Default)]
struct Row<'a> {
    icon: Option<Icon>,
    label: &'a str,
    shortcut: &'a str,
    is_disabled: bool,
    /// Whether a check mark is shown, for things that can be on or off.
    is_on: bool,
    /// Highlights the current one of several choices.
    is_selected: bool,
}

impl Row<'_> {
    fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let painter = ui.painter();
        let font = TextStyle::Button.resolve(ui.style());
        let name = painter.layout_no_wrap(self.label.to_owned(), font, Color32::PLACEHOLDER);
        let small = FontId::proportional(12.0);
        let keys = painter.layout_no_wrap(self.shortcut.to_owned(), small, Color32::PLACEHOLDER);

        let mut width = 2.0 * PADDING + name.size().x + ICON + PADDING;
        if self.icon.is_some() {
            width += ICON + PADDING;
        }
        if !self.shortcut.is_empty() {
            width += keys.size().x + PADDING;
        }
        if !ui.is_sizing_pass() {
            width = width.max(ui.available_width());
        }
        let sense = if self.is_disabled {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), sense);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let is_active = !self.is_disabled && (response.hovered() || response.has_focus());
        let id = response.id.with("active");
        let active = motion::toggle(ui.ctx(), id, is_active, motion::QUICK);
        let painter = ui.painter();
        if self.is_selected {
            painter.rect_filled(rect, RADIUS, palette.select);
        }
        painter.rect_filled(rect, RADIUS, palette.hover.gamma_multiply(active));

        let fade = if self.is_disabled { 0.4 } else { 1.0 };
        let is_marked = self.is_on || (self.is_selected && active < 0.5);
        let color = if is_marked {
            palette.on_select
        } else {
            palette.text.gamma_multiply(fade)
        };
        let weak = palette.muted.gamma_multiply(fade);
        let place = |x: f32| {
            Rect::from_center_size(
                pos2(x + ICON / 2.0, rect.center().y),
                Vec2::splat(ICON - 1.0),
            )
        };
        let mut x = rect.left() + PADDING;
        if let Some(icon) = self.icon {
            let color = if is_marked {
                color
            } else {
                weak.lerp_to_gamma(palette.text, active)
            };
            icon.paint(painter, place(x), color);
            x += ICON + PADDING;
        }
        let middle = |height: f32| rect.center().y - height / 2.0;
        painter.galley(pos2(x, middle(name.size().y)), name, color);
        let mut right = rect.right() - PADDING;
        if self.is_on || self.is_selected {
            right -= ICON;
            Icon::Check.paint(painter, place(right), palette.on_select);
            right -= PADDING;
        }
        let keys_at = pos2(right - keys.size().x, middle(keys.size().y));
        painter.galley(keys_at, keys, weak);
        response.widget_info(|| {
            let is_on = self.is_on || self.is_selected;
            WidgetInfo::selected(Role::Button, !self.is_disabled, is_on, self.label)
        });
        response
    }
}

/// Rows for commands, with their icons and shortcuts.
pub fn commands(ui: &mut Ui, shared: &mut Shared<'_>, entries: &[Entry]) {
    ui.set_min_width(236.0);
    ui.spacing_mut().item_spacing.y = 1.0;
    for entry in entries {
        let Some(command) = *entry else {
            divider(ui);
            continue;
        };
        let row = Row {
            icon: entries::icon(command),
            label: shared.strings.command(command),
            shortcut: &shortcuts::label(ui.ctx(), command),
            is_disabled: !shared.editor.is_available(command),
            is_on: shared.is_on(command),
            is_selected: false,
        };
        if row.show(ui).clicked() {
            shared.commands.push(command);
            ui.close();
        }
    }
}

/// A row that does something of its own.
pub fn item(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let row = Row {
        icon: Some(icon),
        label,
        ..Row::default()
    };
    let response = row.show(ui);
    if response.clicked() {
        ui.close();
    }
    response
}

/// One of several choices.
pub fn option(ui: &mut Ui, is_selected: bool, label: &str) -> Response {
    ui.spacing_mut().item_spacing.y = 1.0;
    let row = Row {
        label,
        is_selected,
        ..Row::default()
    };
    row.show(ui)
}

/// Like [`option`], and sets the value when the row is clicked.
pub fn option_value<T: PartialEq>(ui: &mut Ui, value: &mut T, option: T, label: &str) {
    if self::option(ui, *value == option, label).clicked() {
        *value = option;
    }
}

/// The name of a group of choices.
pub fn caption(ui: &mut Ui, label: &str) {
    let palette = Palette::of(ui.ctx());
    // The rows decide how wide the menu gets.
    let width = if ui.is_sizing_pass() {
        0.0
    } else {
        ui.available_width()
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
    let at = pos2(rect.left() + PADDING, rect.center().y);
    let font = TextStyle::Small.resolve(ui.style());
    ui.painter()
        .text(at, Align2::LEFT_CENTER, label, font, palette.muted);
}

fn divider(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let width = if ui.is_sizing_pass() {
        0.0
    } else {
        ui.available_width()
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width, 9.0), Sense::hover());
    let line = Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * PADDING, 1.0));
    let color = palette.border.gamma_multiply(0.7);
    ui.painter().rect_filled(line, 0.0, color);
}
