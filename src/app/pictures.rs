//! Placing pictures from files and the clipboard.

use std::path::Path;

use eframe::egui::Context;

use crate::io::svg;
use crate::render;

use super::App;

fn is_drawing(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(svg::EXTENSION))
}

impl App {
    pub(super) fn place_file(&mut self, ctx: &Context, path: &Path, center: Option<[f32; 2]>) {
        if self.editor.board().is_none() {
            self.notify(ctx, self.strings().needs_artboard, true);
        } else if is_drawing(path) {
            self.place_drawing_file(ctx, path, center);
        } else if let Some((name, data, size)) = self.read_picture(ctx, path) {
            self.editor.add_image(&name, data, size, center);
        }
    }

    fn place_drawing_file(&mut self, ctx: &Context, path: &Path, center: Option<[f32; 2]>) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let result = std::fs::read(path)
            .map_err(|error| error.to_string())
            // Only names and texts can hold characters in another encoding.
            .and_then(|data| self.place_svg(ctx, &name, &String::from_utf8_lossy(&data), center));
        if let Err(error) = result {
            log::error!("cannot use the drawing {}: {error}", path.display());
            self.notify(ctx, self.strings().svg_failed, true);
        }
    }

    /// Places an SVG file as items that can be edited.
    pub(super) fn place_svg(
        &mut self,
        ctx: &Context,
        name: &str,
        text: &str,
        center: Option<[f32; 2]>,
    ) -> Result<(), String> {
        let source = svg::Source::parse(text)?;
        let scale = self.editor.fitting_scale(source.size());
        let scale = scale.ok_or("there is no artboard")?;
        let drawing = source.draw(name, scale)?;
        let size = source.size().map(|side| side * scale);
        self.editor
            .add_drawing(drawing.node, drawing.pictures, size, center);
        if drawing.simplified {
            self.notify(ctx, self.strings().svg_simplified, false);
        }
        Ok(())
    }

    /// Name, content and size of a picture file. Tells the user if it cannot
    /// be used.
    pub(super) fn read_picture(
        &mut self,
        ctx: &Context,
        path: &Path,
    ) -> Option<(String, Vec<u8>, [u32; 2])> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let data = std::fs::read(path).map_err(|error| error.to_string());
        let picture = data.and_then(|data| Ok((render::decode(&data)?, data)));
        match picture {
            Ok((picture, data)) => {
                let size = [picture.width(), picture.height()];
                Some((name.into_owned(), data, size))
            }
            Err(error) => {
                log::error!("cannot use the picture {}: {error}", path.display());
                self.notify(ctx, self.strings().image_failed, true);
                None
            }
        }
    }

    pub(super) fn place_picture(
        &mut self,
        ctx: &Context,
        name: &str,
        data: Vec<u8>,
        center: Option<[f32; 2]>,
    ) {
        if self.editor.board().is_none() {
            self.notify(ctx, self.strings().needs_artboard, true);
            return;
        }
        match render::decode(&data) {
            Ok(picture) => {
                let size = [picture.width(), picture.height()];
                self.editor.add_image(name, data, size, center);
            }
            Err(error) => {
                log::error!("cannot decode the picture {name}: {error}");
                self.notify(ctx, self.strings().image_failed, true);
            }
        }
    }
}
