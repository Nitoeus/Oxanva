//! Text and its font.

mod alignment;
mod letters;

use eframe::egui::{TextEdit, Ui};

use crate::model::{LetterLook, Node, NodeKind, TextCase, TextContent};
use crate::ui::Shared;
use crate::ui::controls::{choice, drop_down, switch_row};
use crate::ui::icons::Icon;
use crate::ui::menu::option;
use crate::ui::widgets::{Number, icon_button, section, share};

use super::{apply, number, set};
use letters::Target;

const WEIGHTS: [u16; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];

fn content_of(node: &mut Node) -> Option<&mut TextContent> {
    match &mut node.kind {
        NodeKind::Text(content) => Some(content),
        _ => None,
    }
}

/// The text whose look is about to change, which ends its link to a style.
fn look_of(node: &mut Node) -> Option<&mut TextContent> {
    let content = content_of(node)?;
    content.style = None;
    Some(content)
}

fn change_look(shared: &mut Shared<'_>, change: impl Fn(&mut TextContent)) {
    set(shared, |node| {
        if let Some(content) = look_of(node) {
            change(content);
        }
    });
}

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, content: &TextContent, fonts: &[String]) {
    let strings = shared.strings;
    section(ui, "text", strings.text, |ui| {
        let mut value = content.text.clone();
        let edit = TextEdit::multiline(&mut value)
            .desired_rows(2)
            .desired_width(f32::INFINITY);
        let response = ui.add(edit);
        apply(shared, &response, "text", |node| {
            if let Some(content) = content_of(node) {
                content.set_text(&value);
            }
        });
        style(ui, shared, content);
        let target = Target::new(shared, content);
        target.show(ui, shared, content);
        font(ui, shared, &target, fonts);
        let width = share(ui, 2);
        ui.horizontal(|ui| {
            let mut weight = target.now.font_weight;
            let name = |weight| strings.font_weight(weight);
            if choice(ui, "font-weight", width, &mut weight, &WEIGHTS, name) {
                let patch = LetterLook {
                    font_weight: Some(weight),
                    ..LetterLook::default()
                };
                target.set(shared, &patch);
            }
            let field = Number::new(strings.size).range(1.0..=2000.0);
            let value = target.now.font_size;
            target.number(ui, shared, field, width, value, |value| LetterLook {
                font_size: Some(value),
                ..LetterLook::default()
            });
        });
        ui.horizontal(|ui| {
            let field = Number::new(strings.line_short)
                .range(0.1..=10.0)
                .speed(0.01);
            number(ui, shared, field, width, content.line_height, |node, v| {
                if let Some(content) = look_of(node) {
                    content.line_height = v;
                }
            });
            let field = Number::new(strings.letter_short)
                .range(-100.0..=1000.0)
                .speed(0.05);
            let value = target.now.letter_spacing;
            target.number(ui, shared, field, width, value, |value| LetterLook {
                letter_spacing: Some(value),
                ..LetterLook::default()
            });
        });
        decoration(ui, shared, content, &target);
        alignment::show(ui, shared, content);
        let mut auto_size = content.auto_size;
        if switch_row(ui, &mut auto_size, strings.auto_size).changed() {
            set(shared, |node| {
                if let Some(content) = content_of(node) {
                    content.auto_size = auto_size;
                }
            });
        }
    });
}

/// Which text style the text follows.
fn style(ui: &mut Ui, shared: &mut Shared<'_>, content: &TextContent) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    if document.text_styles.is_empty() {
        return;
    }
    let current = content.style;
    let linked = document.text_styles.iter().find(|s| Some(s.id) == current);
    let label = linked.map_or(strings.no_style, |style| &style.name);
    let width = ui.available_width();
    let link = |shared: &mut Shared<'_>, style| {
        set(shared, |node| {
            if let Some(content) = content_of(node) {
                content.style = style;
            }
        });
    };
    drop_down("text-style", width, label).show_ui(ui, |ui| {
        if option(ui, linked.is_none(), strings.no_style).clicked() {
            link(shared, None);
        }
        for style in &document.text_styles {
            if option(ui, Some(style.id) == current, &style.name).clicked() {
                link(shared, Some(style.id));
            }
        }
    });
}

fn font(ui: &mut Ui, shared: &mut Shared<'_>, target: &Target<'_>, fonts: &[String]) {
    let width = ui.available_width();
    let search_id = ui.scope_id().with("font search");
    drop_down("font", width, target.now.font_family)
        .close_behavior(eframe::egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
            let field = TextEdit::singleline(&mut search).hint_text(shared.strings.search);
            if ui.add(field).changed() {
                ui.data_mut(|d| d.insert_temp(search_id, search.clone()));
            }
            let search = search.to_lowercase();
            for font in fonts.iter().filter(|f| f.to_lowercase().contains(&search)) {
                let is_selected = *font == target.now.font_family;
                if option(ui, is_selected, font).clicked() {
                    let patch = LetterLook {
                        font_family: Some(font.clone()),
                        ..LetterLook::default()
                    };
                    target.set(shared, &patch);
                    ui.close();
                }
            }
        });
}

/// Italic, lines and capital letters.
fn decoration(ui: &mut Ui, shared: &mut Shared<'_>, content: &TextContent, target: &Target<'_>) {
    let strings = shared.strings;
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 2.0;
        let now = target.now;
        let none = LetterLook::default;
        let italic = LetterLook {
            italic: Some(!now.italic),
            ..none()
        };
        let underline = LetterLook {
            underline: Some(!now.underline),
            ..none()
        };
        let strikethrough = LetterLook {
            strikethrough: Some(!now.strikethrough),
            ..none()
        };
        for (icon, name, is_on, patch) in [
            (Icon::Italic, strings.italic, now.italic, italic),
            (Icon::Underline, strings.underline, now.underline, underline),
            (
                Icon::Strikethrough,
                strings.strikethrough,
                now.strikethrough,
                strikethrough,
            ),
        ] {
            if icon_button(ui, &shared.palette, icon, name, is_on, true).clicked() {
                target.set(shared, &patch);
            }
        }
        ui.add_space(gap - 2.0);
        let width = ui.available_width();
        let mut case = content.case;
        let name = |case| strings.text_case(case);
        if choice(ui, "case", width, &mut case, &TextCase::ALL, name) {
            let turkish = strings.is_turkish();
            change_look(shared, |content| {
                content.case = case;
                content.turkish = turkish;
            });
        }
    });
}
