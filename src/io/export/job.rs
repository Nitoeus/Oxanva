//! Runs an export on its own thread, so the window stays responsive.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use tiny_skia::Pixmap;

use crate::io::write_atomically;
use crate::model::Document;
use crate::render::{ImageCache, Scene, straight_rgba};

use super::format::{UniqueNames, file_name};
use super::{Content, Format, Target, css, game_json, html, image_file, pdf, svg, used_images};

#[derive(Clone, Debug)]
pub struct Settings {
    pub folder: PathBuf,
    pub formats: Vec<Format>,
    /// Sizes for PNG files: 1 is the original size.
    pub scales: Vec<u32>,
}

#[derive(Debug, Default)]
pub struct Report {
    pub files: usize,
    /// File or item name and what went wrong. Meant for the log.
    pub errors: Vec<(String, String)>,
    /// SVG, HTML or CSS files that do not look exactly like the design.
    pub simplified: bool,
}

pub enum Progress {
    Running,
    Finished(Report),
}

pub struct ExportJob {
    receiver: Receiver<Report>,
}

impl ExportJob {
    pub fn start(
        document: Arc<Document>,
        targets: Vec<Target>,
        settings: Settings,
        wake: impl FnOnce() + Send + 'static,
    ) -> io::Result<Self> {
        let (sender, receiver) = channel();
        thread::Builder::new()
            .name("export".to_owned())
            .spawn(move || {
                let report = run(&document, &targets, &settings);
                if sender.send(report).is_err() {
                    log::warn!("the export finished after its window was closed");
                }
                wake();
            })?;
        Ok(Self { receiver })
    }

    pub fn poll(&self) -> Progress {
        match self.receiver.try_recv() {
            Ok(report) => Progress::Finished(report),
            Err(TryRecvError::Empty) => Progress::Running,
            Err(TryRecvError::Disconnected) => {
                let error = ("export".to_owned(), "the export crashed".to_owned());
                Progress::Finished(Report {
                    errors: vec![error],
                    ..Report::default()
                })
            }
        }
    }
}

fn run(document: &Document, targets: &[Target], settings: &Settings) -> Report {
    let images = ImageCache::default();
    let scene = Scene {
        document,
        images: &images,
    };
    let mut report = Report::default();
    let mut names = UniqueNames::default();
    let mut assets = BTreeMap::new();
    let stems: Vec<String> = targets
        .iter()
        .map(|target| names.get(&file_name(&target.name)))
        .collect();
    let mut pages = css::Pages::new();
    for (target, stem) in targets.iter().zip(&stems) {
        if let Content::Board(id) = target.content {
            let page = html::file_url(&format!("{stem}.html"));
            pages.entry(id).or_insert(page);
        }
    }
    for (target, stem) in targets.iter().zip(&stems) {
        for format in &settings.formats {
            match format {
                Format::Png => {
                    for scale in &settings.scales {
                        let suffix = match scale {
                            1 => String::new(),
                            scale => format!("@{scale}x"),
                        };
                        let name = format!("{stem}{suffix}.png");
                        let data = png(scene, &target.content, *scale as f32);
                        report.write(&settings.folder, &name, data);
                    }
                }
                Format::Svg => {
                    let result = svg::export(scene, &target.content);
                    report.simplified |= result.as_ref().is_some_and(|svg| svg.simplified);
                    let data = result.map(|svg| svg.text.into_bytes()).ok_or_else(empty);
                    report.write(&settings.folder, &format!("{stem}.svg"), data);
                }
                // Both come from one pass below.
                Format::Html | Format::Css => {}
                Format::GameJson => {
                    let value = game_json::export(document, &target.name, &target.content);
                    let data = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string());
                    report.write(&settings.folder, &format!("{stem}.json"), data);
                }
                // All pages go into one file below.
                Format::Pdf => {}
            }
        }
        let has_html = settings.formats.contains(&Format::Html);
        let is_web = has_html || settings.formats.contains(&Format::Css);
        if is_web {
            let css = css::export(
                document,
                &target.name,
                &target.content,
                has_html.then_some(&pages),
            );
            let css_name = format!("{stem}.css");
            if has_html {
                let page = html::page(&target.name, &css_name, &css);
                let name = format!("{stem}.html");
                report.write(&settings.folder, &name, Ok(page.into_bytes()));
            }
            report.simplified |= css.simplified;

            report.write(&settings.folder, &css_name, Ok(css.text.into_bytes()));
        }
        if is_web || settings.formats.contains(&Format::GameJson) {
            for asset in used_images(document, &target.content) {
                assets.insert(asset.id, asset);
            }
        }
    }
    if settings.formats.contains(&Format::Pdf) {
        let contents: Vec<Content> = targets.iter().map(|t| t.content.clone()).collect();
        let name = match targets {
            [target] => &target.name,
            _ => &document.name,
        };
        let name = format!("{}.pdf", file_name(name));
        report.write(&settings.folder, &name, pdf::export(scene, &contents));
    }
    for asset in assets.values() {
        report.write(&settings.folder, &image_file(asset), Ok(asset.data.clone()));
    }
    report
}

impl Report {
    fn write(&mut self, folder: &Path, name: &str, data: Result<Vec<u8>, String>) {
        let result = data.and_then(|data| {
            let path = folder.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            write_atomically(&path, |writer| writer.write_all(&data))
                .map_err(|error| error.to_string())
        });
        match result {
            Ok(()) => self.files += 1,
            Err(error) => self.errors.push((name.to_owned(), error)),
        }
    }
}

fn empty() -> String {
    "nothing to export".to_owned()
}

fn png(scene: Scene<'_>, content: &Content, scale: f32) -> Result<Vec<u8>, String> {
    let picture = match content {
        Content::Board(id) => {
            let board = scene.document.board(*id).ok_or_else(empty)?;
            scene.board_picture(board, scale)
        }
        Content::Nodes(ids) => scene.nodes_picture(ids, scale),
    };
    encode_png(&picture.ok_or("the picture is empty or too large")?)
}

pub fn encode_png(picture: &Pixmap) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    PngEncoder::new(&mut data)
        .write_image(
            &straight_rgba(picture),
            picture.width(),
            picture.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|error| error.to_string())?;
    Ok(data)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
