//! All text that people see, in English and Turkish.

mod ai;
mod ai_errors;
mod en;
mod looks;
mod names;
mod times;
mod tr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Tr,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::En, Self::Tr];

    pub fn strings(self) -> &'static Strings {
        match self {
            Self::En => &en::STRINGS,
            Self::Tr => &tr::STRINGS,
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Tr => "TR",
        }
    }
}

/// Defines the texts once, so that a missing translation does not compile.
macro_rules! strings {
    ($($name:ident),* $(,)?) => {
        pub struct Strings {
            language: Language,
            $(pub $name: &'static str,)*
        }

        impl Strings {
            #[cfg(test)]
            fn all(&self) -> Vec<(&'static str, &'static str)> {
                vec![$((stringify!($name), self.$name)),*]
            }
        }
    };
}

strings! {
    menu_file, menu_edit, menu_arrange, menu_view,
    menu_help,
    mode_design, mode_prototype, switch_theme, export,
    layers, assets, search, search_layers, no_layers, empty_canvas,
    show_hide, lock_unlock,
    colors, color, add_color, colors_hint,
    text_styles, style, add_text_style,
    components, component, components_hint, component_tip, edit_component,
    back_to_artboards, remove, enabled,
    arrange, transform, rotation_short, opacity_short, corner_radius, separate_corners,
    sides, constraints,
    points, inner_size, smoothing, arc_start, arc_sweep, arc_hole,
    fill, add_fill, solid, linear, radial, angular, diamond, angle, choose_picture,
    blend, raise, pick_color, no_style,
    stroke, add_stroke, width, dashed, dash, gap,
    line_start, line_end,
    effects, add_effect, blur_short, spread,
    effect_styles, add_effect_style, update_style, style_users, scrolling,
    scroll_in_preview, viewport_hint, visible_height, fixed_on_scroll,
    layout, layout_free, layout_stack, layout_repeat, horizontal, vertical,
    align_start, align_middle, align_end, align_left, align_right,
    padding, columns, rows,
    text, size, line_short, letter_short, auto_size,
    italic, underline, strikethrough, justify,
    selected_letters, reset_letters, reset_all_letters,
    image, crop, left, top, right, bottom, original_size, nine_slice,
    state_label, states,
    add_variant, overrides, reset_overrides,
    artboard, presets, background, guides, safe_area, margin, layout_grid, remove_guides,
    nothing_selected,
    interactions, interaction, add_interaction, start_screen, prototype_hint,
    prototype_component_hint, trigger_click, trigger_hover, trigger_key, trigger_gamepad,
    trigger_after, delay, overlay,
    action_back, duration,
    scope_selection, scope_artboard, scope_project, combine_selection, choose_folder, formats, png_sizes,
    game_json, cancel, close, exporting, export_done, export_failed, export_simplified,
    new_artboard, custom_size, create, ui_kits, place_image,
    untitled, project_file, image_file, unsaved_title, unsaved_question,
    saved, save_failed, open_failed, open_not_project, open_newer, image_failed,
    svg_failed, svg_simplified,
    recent, recovery_title, recovery_text, restore, restored, remove_for_good, later,
    about, about_text, shortcuts, project_page, update_check, update_checking, update_latest, update_available, your_version, update_now, open_download_page, whats_new, update_failed, update_no_connection, update_bad_file, update_no_file, update_closes, try_again, copy_failed,
    settings_failed, error_title, needs_artboard,
    find_replace, find, find_next, replace_with, replace, replace_all, match_case, component_loop,
    hint_select, hint_shape, hint_pen, hint_path, hint_text, hint_hand, hint_eyedropper, hint_prototype,
    preview, preview_hint, preview_empty,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_translated() {
        let [english, turkish] = Language::ALL.map(|language| language.strings().all());
        let mut same = Vec::new();
        for ((name, english), (_, turkish)) in english.into_iter().zip(turkish) {
            assert!(!english.trim().is_empty(), "{name} is empty in English");
            assert!(!turkish.trim().is_empty(), "{name} is empty in Turkish");
            if english == turkish {
                same.push(name);
            }
        }
        assert!(same.is_empty(), "not translated: {same:?}");
    }
}
