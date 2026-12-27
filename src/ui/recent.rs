//! The projects that were used last.

use std::path::Path;

use eframe::egui::{FontId, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

use crate::editor::Command;

use super::icons::Icon;
use super::theme::{Palette, RADIUS};
use super::widgets::{clipped_text, named};
use super::{Shared, menu, motion};

const IN_MENU: usize = 6;
const IN_DIALOG: usize = 4;
const CARD: f32 = 48.0;

fn name(path: &Path) -> String {
    let name = path.file_stem().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Rows at the end of a menu.
pub fn menu_rows(ui: &mut Ui, shared: &mut Shared<'_>) {
    if shared.recent.is_empty() {
        return;
    }
    let strings = shared.strings;
    ui.add_space(4.0);
    menu::caption(ui, strings.recent);
    for (index, path) in shared.recent.iter().take(IN_MENU).enumerate() {
        let response = menu::item(ui, Icon::File, &name(path));
        if response.clicked() {
            shared.commands.push(Command::OpenRecent(index));
        }
        response.on_hover_text(path.display().to_string());
    }
    menu::commands(ui, shared, &[Some(Command::ClearRecent)]);
}

/// Cards in two columns. Returns the command of the one that was clicked.
pub fn cards(ui: &mut Ui, recent: &[impl AsRef<Path>], palette: &Palette) -> Option<Command> {
    let mut command = None;
    let gap = ui.spacing().item_spacing.x;
    let columns = if ui.available_width() > 420.0 { 2 } else { 1 };
    let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
    ui.horizontal_wrapped(|ui| {
        for (index, path) in recent.iter().take(IN_DIALOG).enumerate() {
            let response = card(ui, path.as_ref(), width.floor(), palette);
            if response.clicked() {
                command = Some(Command::OpenRecent(index));
            }
        }
    });
    command
}

fn card(ui: &mut Ui, path: &Path, width: f32, palette: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, CARD), Sense::click());
    let hover = motion::hover(&response);
    let fill = palette.control.lerp_to_gamma(palette.hover, 0.7 * hover);
    ui.painter().rect_filled(rect, RADIUS + 2, fill);
    let icon = pos2(rect.left() + 23.0, rect.center().y);
    let icon = Rect::from_center_size(icon, Vec2::splat(18.0));
    Icon::File.paint(ui.painter(), icon, palette.accent);
    let line = |top: f32| {
        let corner = pos2(icon.right() + 12.0, rect.top() + top);
        Rect::from_min_max(corner, pos2(rect.right() - 10.0, corner.y + 17.0))
    };
    let title = name(path);
    named(&response, &title, true);
    clipped_text(
        ui,
        line(7.0),
        title,
        FontId::proportional(13.0),
        palette.text,
    );
    let folder = path.parent().unwrap_or(path).display().to_string();
    clipped_text(
        ui,
        line(24.0),
        folder,
        FontId::proportional(11.0),
        palette.muted,
    );
    response.on_hover_text(path.display().to_string())
}
