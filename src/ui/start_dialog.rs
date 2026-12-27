//! Choosing an artboard size or a ready-made UI kit.

use std::path::PathBuf;

use eframe::egui::{
    Align2, ColorImage, Context, FontId, Id as UiId, Modal, Rect, Response, RichText, ScrollArea,
    Sense, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::editor::{Command, Editor};
use crate::i18n::Strings;
use crate::model::Document;
use crate::ops::layout;
use crate::render::{ImageCache, Scene};
use crate::templates::{Kit, PRESETS};

use super::controls::primary_button;
use super::theme::{Palette, RADIUS};
use super::widgets::{Number, dialog_frame, dialog_title, named};
use super::{fonts, motion, recent};

const GAP: f32 = 10.0;
const CARD_HEIGHT: f32 = 116.0;
const KIT: Vec2 = vec2(206.0, 160.0);

pub struct StartDialog {
    custom: [f32; 2],
    /// Pictures of the kits, drawn when the dialog first opens.
    previews: Vec<Option<TextureHandle>>,
}

impl Default for StartDialog {
    fn default() -> Self {
        Self {
            custom: [800.0, 600.0],
            previews: Vec::new(),
        }
    }
}

impl StartDialog {
    /// Returns `false` once the dialog is done. `recent` projects can be
    /// opened instead of adding an artboard.
    pub fn show(
        &mut self,
        ctx: &Context,
        editor: &mut Editor,
        recent: &[PathBuf],
        commands: &mut Vec<Command>,
        strings: &Strings,
    ) -> bool {
        let palette = &Palette::of(ctx);
        if self.previews.is_empty() {
            self.previews = Kit::ALL.iter().map(|kit| preview(ctx, *kit)).collect();
        }
        let mut is_open = true;
        let title = if recent.is_empty() {
            strings.new_artboard
        } else {
            "Oxanva"
        };
        let modal = Modal::new(UiId::unique("start")).frame(dialog_frame(ctx));
        let modal = modal.show(ctx, |ui| {
            let window = ui.ctx().content_rect();
            ui.set_width((window.width() - 90.0).clamp(280.0, 660.0));
            is_open &= !dialog_title(ui, title, strings.close);
            ui.add_space(2.0);
            let height = (window.height() - 150.0).max(180.0);
            let area = ScrollArea::vertical().max_height(height);
            area.min_scrolled_height(height).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                if !recent.is_empty() {
                    heading(ui, strings.recent);
                    if let Some(command) = recent::cards(ui, recent, palette) {
                        commands.push(command);
                    }
                    ui.add_space(8.0);
                    heading(ui, strings.new_artboard);
                }
                is_open &= !sizes(ui, editor, palette);
                is_open &= !self.custom_size(ui, editor, strings);
                ui.add_space(8.0);
                heading(ui, strings.ui_kits);
                let columns = columns(ui, KIT.x);
                let size = vec2(card_width(ui, columns), KIT.y);
                ui.horizontal_wrapped(|ui| {
                    for (kit, picture) in Kit::ALL.into_iter().zip(&self.previews) {
                        let name = strings.kit(kit);
                        if kit_card(ui, name, picture.as_ref(), size, palette).clicked() {
                            editor.add_boards(|document| kit.build(document));
                            is_open = false;
                        }
                    }
                });
            });
        });
        is_open && !modal.should_close()
    }

    /// Returns whether an artboard was added.
    fn custom_size(&mut self, ui: &mut Ui, editor: &mut Editor, strings: &Strings) -> bool {
        let row = ui.horizontal(|ui| {
            ui.weak(strings.custom_size);
            let range = 1.0..=16_000.0;
            let [width, height] = &mut self.custom;
            Number::new("W").range(range.clone()).show(ui, 92.0, width);
            Number::new("H").range(range).show(ui, 92.0, height);
            primary_button(ui, strings.create, true).clicked()
        });
        if row.inner {
            editor.add_board(strings.artboard, self.custom.map(f32::round));
        }
        row.inner
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).family(fonts::strong()).size(14.0));
}

/// How many cards of about this width fit next to each other.
fn columns(ui: &Ui, width: f32) -> usize {
    ((ui.available_width() + GAP) / (width + GAP))
        .round()
        .max(1.0) as usize
}

fn card_width(ui: &Ui, columns: usize) -> f32 {
    let gaps = GAP * (columns as f32 - 1.0);
    ((ui.available_width() - gaps) / columns as f32).floor()
}

/// The usual artboard sizes. Returns whether one was added.
fn sizes(ui: &mut Ui, editor: &mut Editor, palette: &Palette) -> bool {
    let mut is_done = false;
    let columns = columns(ui, 122.0).min(PRESETS.len());
    let size = vec2(card_width(ui, columns), CARD_HEIGHT);
    ui.horizontal_wrapped(|ui| {
        for preset in &PRESETS {
            let (rect, response, hover) = card(ui, size, palette);
            named(&response, preset.name, true);
            let [width, height] = preset.size;
            let scale = (66.0 / width).min(46.0 / height) * (1.0 + 0.06 * hover);
            let shape = Rect::from_center_size(
                pos2(rect.center().x, rect.top() + 40.0),
                vec2(width, height) * scale,
            );
            let line = palette.muted.lerp_to_gamma(palette.accent, hover);
            let fill = palette.raised.lerp_to_gamma(palette.select, hover);
            let painter = ui.painter();
            let stroke = eframe::egui::Stroke::new(1.5, line);
            painter.rect(shape, 3.0, fill, stroke, StrokeKind::Inside);
            let text = |y: f32, text: &str, size: f32, color| {
                let at = pos2(rect.center().x, rect.bottom() - y);
                let font = FontId::proportional(size);
                painter.text(at, Align2::CENTER_CENTER, text, font, color);
            };
            text(35.0, preset.name, 12.5, palette.text);
            text(17.0, &format!("{width} × {height}"), 11.0, palette.muted);
            if response.clicked() {
                editor.add_board(preset.name, preset.size);
                is_done = true;
            }
        }
    });
    is_done
}

/// A card and how much it is hovered.
fn card(ui: &mut Ui, size: Vec2, palette: &Palette) -> (Rect, Response, f32) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = motion::hover(&response);
    let fill = palette.control.lerp_to_gamma(palette.hover, 0.7 * hover);
    ui.painter().rect_filled(rect, RADIUS + 4, fill);
    (rect, response, hover)
}

fn kit_card(
    ui: &mut Ui,
    name: &str,
    picture: Option<&TextureHandle>,
    size: Vec2,
    palette: &Palette,
) -> Response {
    let (rect, response, hover) = card(ui, size, palette);
    named(&response, name, true);
    let name_at = pos2(rect.center().x, rect.bottom() - 17.0);
    let font = FontId::proportional(12.5);
    let painter = ui.painter();
    painter.text(name_at, Align2::CENTER_CENTER, name, font, palette.text);
    if let Some(picture) = picture {
        let area = Rect::from_min_max(rect.min + vec2(10.0, 10.0), rect.max - vec2(10.0, 34.0));
        let size = picture.resolution_vec2();
        let scale = (area.width() / size.x).min(area.height() / size.y);
        let grown = 1.0 + 0.03 * hover;
        let place = Rect::from_center_size(area.center(), size * scale * grown);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(picture.id(), place, uv, eframe::egui::Color32::WHITE);
    }
    response
}
fn preview(ctx: &Context, kit: Kit) -> Option<TextureHandle> {
    let mut document = Document::new("");
    let boards = kit.build(&mut document);
    document.artboards = boards.into_iter().map(std::sync::Arc::new).collect();
    layout::resolve(&mut document);
    let images = ImageCache::default();
    let scene = Scene {
        document: &document,
        images: &images,
    };
    let board = document.artboards.first()?;
    // Twice the size of the card, for screens with a high pixel density.
    let scale = 2.0 * (KIT.x / board.bounds.width).min(KIT.y / board.bounds.height);
    let picture = scene.board_picture(board, scale)?;
    let size = [picture.width() as usize, picture.height() as usize];
    let image = ColorImage::from_rgba_premultiplied(size, picture.data());
    Some(ctx.load_texture("kit", image, TextureOptions::LINEAR))
}
