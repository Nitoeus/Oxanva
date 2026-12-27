//! Places the panels around the canvas.

use eframe::egui::{Id, Popup, Rect, RichText, UiBuilder, vec2};

use crate::ai::chat::Chat;
use crate::ui::ai::AiShared;
use crate::ui::controls::{primary_button, segments_sized};
use crate::ui::icons::Icon;
use crate::ui::widgets::empty;

use super::*;

impl App {
    pub(super) fn panels(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let strings = self.strings();
        let palette = self.palette;
        let is_wide = ui.max_rect().width() >= 1000.0;
        let side = if is_wide { PANEL_WIDTH } else { 208.0 };
        let panel = Frame::new().fill(palette.panel);
        let outer = Frame::new().fill(palette.bar);
        let bar = outer.inner_margin(Margin::symmetric(8, 0));
        let zoom = self.canvas.view.zoom;
        let view = self.settings.view;
        let is_labeled = is_wide && ui.max_rect().height() >= toolbar::LABELED_HEIGHT;
        let mut messages = Vec::new();
        let mut shared = Shared {
            editor: &mut self.editor,
            strings,
            palette,
            view,
            reduce_motion: self.settings.reduce_motion,
            inspector: self.settings.inspector,
            recent: &self.settings.recent,
            commands,
        };

        Panel::top("bar")
            .show_separator_line(false)
            .exact_size(BAR_HEIGHT)
            .frame(bar)
            .show(ui, |ui| {
                let state = BarState {
                    mode: &mut self.mode,
                    theme: &mut self.settings.theme,
                    language: &mut self.settings.language,
                    zoom,
                };
                top_bar::show(ui, &mut shared, state);
            });
        Panel::bottom("status")
            .show_separator_line(false)
            .exact_size(24.0)
            .frame(bar)
            .show(ui, |ui| {
                let hint = match self.mode {
                    Mode::Prototype => strings.hint_prototype,
                    Mode::Design if self.canvas.is_editing_path() => strings.hint_path,
                    Mode::Design => strings.tool_hint(self.canvas.tool()),
                };
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(hint).small().weak());
                    if self.export.is_some() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.small(strings.exporting);
                            ui.add(eframe::egui::Spinner::new().size(12.0));
                        });
                    }
                });
            });
        let tools = outer.inner_margin(Margin::symmetric(0, 8));
        Panel::left("tools")
            .show_separator_line(false)
            .exact_size(toolbar::width(is_labeled))
            .frame(tools)
            .show(ui, |ui| {
                let can_draw = shared.editor.board().is_some() && self.mode == Mode::Design;
                let active = self.canvas.tool();
                let commands = &mut *shared.commands;
                let tool = toolbar::show(ui, strings, active, can_draw, is_labeled, commands);
                if let Some(tool) = tool {
                    self.canvas.set_tool(tool, shared.editor);
                }
            });
        Panel::left("left")
            .show_separator_line(false)
            .default_size(side)
            .size_range(200.0..=420.0)
            .frame(panel.inner_margin(Margin::symmetric(0, 8)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let tabs = [
                        (LeftTab::Layers, strings.layers),
                        (LeftTab::Assets, strings.assets),
                        (LeftTab::Assistant, strings.ai().tab),
                    ];
                    let width = ui.available_width() - 8.0;
                    segments_sized(ui, &mut self.left_tab, &tabs, width);
                });
                if shared.editor.component().is_some() {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        if ui.button(strings.back_to_artboards).clicked() {
                            shared.editor.open_component(None);
                        }
                    });
                }
                let id = Id::unique("left tab");
                let shown = motion::appear(ui.ctx(), id, self.left_tab as u64);
                ui.multiply_opacity(shown);
                match self.left_tab {
                    LeftTab::Layers => self.layers.show(ui, &mut shared),
                    LeftTab::Assets => {
                        let event = assets::show(ui, &mut shared);
                        if let Some(AssetEvent::OpenComponent(id)) = event {
                            shared.editor.open_component(Some(id));
                        }
                    }
                    LeftTab::Assistant => {
                        let mut shared = AiShared {
                            settings: &mut self.settings.ai,
                            live: &mut self.settings.live,
                            strings,
                            palette,
                            messages: &mut messages,
                        };
                        let ctx = ui.ctx().clone();
                        let toolbox = self.ai.toolbox.clone();
                        let start = |provider| {
                            Chat::start(provider, toolbox, move || ctx.request_repaint())
                        };
                        if let Some(tab) = self.chat.show(ui, &mut shared, start) {
                            self.ai_dialog = Some(AiDialog::new(tab));
                        }
                    }
                }
            });
        if self.settings.inspector {
            Panel::right("inspector")
                .show_separator_line(false)
                .default_size(side)
                .size_range(200.0..=420.0)
                .frame(panel)
                .show(ui, |ui| {
                    let fonts = FONTS.get().map_or(&[][..], Vec::as_slice);
                    let id = Id::unique("inspector mode");
                    let shown = motion::appear(ui.ctx(), id, self.mode as u64);
                    ui.multiply_opacity(shown);
                    inspector::show(ui, &mut shared, self.mode, fonts);
                });
        }
        CentralPanel::default()
            .frame(Frame::new().fill(palette.canvas))
            .show(ui, |ui| {
                let stage = Stage {
                    editor: &mut *shared.editor,
                    options: &view,
                    mode: self.mode,
                    palette,
                    strings,
                };
                let response = self.canvas.show(ui, stage);
                if shared.editor.boards().is_empty() {
                    let middle = ui.min_rect().center() - vec2(150.0, 90.0);
                    let area = Rect::from_min_size(middle, vec2(300.0, 180.0));
                    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                        empty(ui, Icon::Artboard, strings.empty_canvas);
                        ui.add_space(6.0);
                        ui.vertical_centered(|ui| {
                            if primary_button(ui, strings.new_artboard, true).clicked() {
                                shared.commands.push(Command::NewArtboard);
                            }
                        });
                    });
                }
                response.context_menu(|ui| menu::commands(ui, &mut shared, &menu::ITEM));
            });
        let ids = shared.editor.selection();
        let selected = ops::canvas_union(shared.editor.document(), ids);
        let is_calm = self.mode == Mode::Design && !Popup::is_any_open(ui.ctx());
        if is_calm && let Some((selection, area)) = selected.and_then(|b| self.canvas.at_rest(b)) {
            quick_bar::show(ui.ctx(), &mut shared, selection, area);
        }
        self.report(ui.ctx(), messages);
        self.drop_component(ui.ctx());
    }

    /// Places a component that was dragged out of the assets panel.
    pub(super) fn drop_component(&mut self, ctx: &Context) {
        let is_released = ctx.input(|i| i.pointer.any_released());
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        if !is_released || !DragAndDrop::has_payload_of_type::<DraggedComponent>(ctx) {
            return;
        }
        let point = pointer.and_then(|pointer| self.canvas.point_at(pointer));
        let dragged = DragAndDrop::take_payload::<DraggedComponent>(ctx);
        let (Some(point), Some(component)) = (point, dragged) else {
            return;
        };
        let boards = self.editor.boards();
        if let Some(board) = boards.iter().rev().find(|b| b.bounds.contains(point)) {
            self.editor.select_board(board.id);
        }
        if self.editor.add_instance(component.0, Some(point)).is_none() {
            let strings = self.strings();
            let text = if self.editor.board().is_none() {
                strings.needs_artboard
            } else {
                strings.component_loop
            };
            self.notify(ctx, text, true);
        }
    }
}
