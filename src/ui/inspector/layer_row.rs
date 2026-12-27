//! What fills, strokes and effects have in common: a list of layers that can
//! be hidden, raised and removed.

use eframe::egui::Ui;

use crate::ui::Shared;
use crate::ui::icons::Icon;
use crate::ui::widgets::icon_button_sized;

const BUTTON: f32 = 24.0;
const GAP: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowAction {
    ShowOrHide,
    Raise,
    Remove,
}

impl RowAction {
    /// Applies the action to one entry of a list that runs bottom to top.
    pub fn apply<T>(self, list: &mut Vec<T>, index: usize, visible: impl Fn(&mut T) -> &mut bool) {
        if index >= list.len() {
            return;
        }
        match self {
            Self::ShowOrHide => {
                let visible = visible(&mut list[index]);
                *visible = !*visible;
            }
            Self::Raise if index + 1 < list.len() => list.swap(index, index + 1),
            Self::Raise => {}
            Self::Remove => {
                list.remove(index);
            }
        }
    }
}

/// Shows `main`, which gets the width it may use, followed by the buttons.
pub fn layer_row(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    is_visible: bool,
    can_raise: bool,
    main: impl FnOnce(&mut Ui, &mut Shared<'_>, f32),
) -> Option<RowAction> {
    let strings = shared.strings;
    let mut action = None;
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let width = ui.available_width() - 3.0 * BUTTON - 2.0 * GAP - gap;
        main(ui, shared, width);
        ui.spacing_mut().item_spacing.x = GAP;
        let eye = if is_visible { Icon::Eye } else { Icon::EyeOff };
        for (icon, name, enabled, result) in [
            (eye, strings.show_hide, true, RowAction::ShowOrHide),
            (Icon::Forward, strings.raise, can_raise, RowAction::Raise),
            (Icon::Trash, strings.remove, true, RowAction::Remove),
        ] {
            let palette = &shared.palette;
            if icon_button_sized(ui, palette, icon, name, false, enabled, BUTTON).clicked() {
                action = Some(result);
            }
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_move_hide_and_go() {
        let mut list = vec![(1, true), (2, true)];
        let act = |action: RowAction, list: &mut Vec<_>, index| {
            action.apply(list, index, |(_, visible)| visible);
        };
        act(RowAction::Raise, &mut list, 0);
        act(RowAction::Raise, &mut list, 1);
        assert_eq!(list, [(2, true), (1, true)]);
        act(RowAction::ShowOrHide, &mut list, 1);
        act(RowAction::Remove, &mut list, 0);
        // Other selected items may have fewer layers.
        act(RowAction::Remove, &mut list, 5);
        assert_eq!(list, [(1, false)]);
    }
}
