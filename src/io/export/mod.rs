//! Export of artboards and single items to other formats.

mod css;
mod format;
mod game_json;
mod html;
mod job;
mod pdf;
mod pdf_image;
mod svg;

pub use job::{ExportJob, Progress, Settings, encode_png};

use std::sync::Arc;

use tiny_skia::Transform;

use crate::model::{Bounds, Color, Document, Id, ImageAsset, Node, NodeKind, Paint};
use crate::ops::components;
use crate::render::Scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Svg,
    Pdf,
    Html,
    Css,
    GameJson,
}

impl Format {
    pub const ALL: [Self; 6] = [
        Self::Png,
        Self::Svg,
        Self::Pdf,
        Self::Html,
        Self::Css,
        Self::GameJson,
    ];
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Board(Id),
    Nodes(Vec<Id>),
}

/// One picture or file to export.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub name: String,
    pub content: Content,
}

/// The content of a target, placed on a sheet that starts at 0, 0.
struct Sheet {
    size: [f32; 2],
    background: Option<Color>,
    /// Nodes with the transform of their surroundings.
    items: Vec<(Transform, Arc<Node>)>,
}

impl Sheet {
    fn new(scene: Scene<'_>, content: &Content) -> Option<Self> {
        let document = scene.document;
        match content {
            Content::Board(id) => {
                let board = document.board(*id)?;
                let place = |node: &Arc<Node>| (Transform::identity(), Arc::clone(node));
                Some(Self {
                    size: [board.bounds.width, board.bounds.height],
                    background: board.background,
                    items: board.nodes.iter().map(place).collect(),
                })
            }
            Content::Nodes(ids) => {
                let area = scene.nodes_area(ids)?;
                let origin = Transform::from_translate(-area.x, -area.y);
                let place = |id: &Id| {
                    let container = document.container_of(*id)?;
                    let transform = document.container_transform(container)?;
                    Some((
                        origin.pre_concat(transform),
                        Arc::clone(document.node(*id)?),
                    ))
                };
                Some(Self {
                    size: [area.width, area.height],
                    background: None,
                    items: ids.iter().filter_map(place).collect(),
                })
            }
        }
    }

    fn bounds(&self) -> Bounds {
        Bounds::new(0.0, 0.0, self.size[0], self.size[1])
    }
}

/// File name of a picture used by web and game exports. Starts with its id, so
/// it is unique within the project.
fn image_file(asset: &ImageAsset) -> String {
    let stem = asset.name.rsplit_once('.').map_or(&*asset.name, |(s, _)| s);
    let extension = match asset.mime_type() {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    };
    format!(
        "images/{}-{}.{extension}",
        asset.id,
        format::slug(stem, "image")
    )
}

/// All pictures that a target shows, including those inside components.
fn used_images(document: &Document, content: &Content) -> Vec<Arc<ImageAsset>> {
    let nodes: Vec<Arc<Node>> = match content {
        Content::Board(id) => document.children(*id).unwrap_or_default().to_vec(),
        Content::Nodes(ids) => ids
            .iter()
            .filter_map(|id| document.node(*id).cloned())
            .collect(),
    };
    let mut ids = Vec::new();
    collect_images(document, &nodes, &mut ids);
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .filter_map(|id| document.image(id).cloned())
        .collect()
}

fn collect_images(document: &Document, nodes: &[Arc<Node>], ids: &mut Vec<Id>) {
    for node in nodes {
        let strokes = node.shown_strokes().map(|stroke| &stroke.fill);
        for fill in node.shown_fills().chain(strokes) {
            if let Paint::Image { image, .. } = fill.paint {
                ids.push(image);
            }
        }
        match &node.kind {
            NodeKind::Image(content) => ids.push(content.image),
            NodeKind::Instance { .. } => {
                collect_images(document, &components::expand(document, node), ids);
            }
            _ => collect_images(document, node.children(), ids),
        }
    }
}
