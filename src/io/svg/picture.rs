//! Pictures that are stored inside the file.

use super::reader::{Context, Reader};
use super::shapes::{placed, straight};
use super::xml::Element;
use crate::model::{Bounds, Id, ImageAsset, ImageContent, ImageFit, Node, NodeKind, decode_base64};
use crate::render::{decode, fitted};

impl<'a> Reader<'a> {
    /// The picture of an `image` element. Links to other files are not
    /// followed.
    pub(super) fn picture(&mut self, element: &'a Element) -> Option<Id> {
        let link = element.attribute("href")?;
        if let Some(id) = self.known_pictures.get(link) {
            return Some(*id);
        }
        match read(link) {
            Ok((data, [width, height])) => {
                let id = self.pictures.len() as Id;
                let name = element.attribute("id").unwrap_or("Picture").to_owned();
                self.pictures.push(ImageAsset {
                    id,
                    name,
                    width,
                    height,
                    data,
                });
                self.known_pictures.insert(link, id);
                Some(id)
            }
            Err(error) => {
                self.simplify(&error);
                None
            }
        }
    }

    pub(super) fn image(&mut self, element: &'a Element, context: &Context<'a>) -> Option<Node> {
        let image = self.picture(element)?;
        let asset = &self.pictures[image as usize];
        let own = [asset.width as f32, asset.height as f32];
        let [x, y] = context.pair(element, ["x", "y"]);
        let side = |axis: usize| {
            let name = ["width", "height"][axis];
            context.measure(element, name, context.viewport[axis])
        };
        let size = match (side(0), side(1)) {
            (Some(width), Some(height)) => [width, height],
            (Some(width), None) => [width, width * own[1] / own[0]],
            (None, Some(height)) => [height * own[0] / own[1], height],
            (None, None) => own,
        };
        if size.iter().any(|side| *side <= 0.0) {
            return None;
        }
        let mut area = Bounds::new(x, y, size[0], size[1]);
        let mut crop = [0.0; 4];
        let ratio = element.attribute("preserveAspectRatio").unwrap_or_default();
        if ratio.contains("slice") {
            let place = fitted(own, size, ImageFit::Cover);
            let (left, top) = (-place.x / place.width, -place.y / place.height);
            crop = [left, top, left, top];
        } else if !ratio.contains("none") {
            area = fitted(own, size, ImageFit::Contain).translated(x, y);
        }
        let sides = straight(context.transform);
        let t = context.transform;
        if sides.is_none() || t.sx * t.sy - t.kx * t.ky < 0.0 {
            self.simplify("a picture is mirrored or slanted");
        }
        let (rotation, scale) = sides.unwrap_or((0.0, [context.scale(); 2]));
        let kind = NodeKind::Image(ImageContent {
            image,
            crop,
            nine_slice: None,
        });
        let mut node = placed(area, t, rotation, scale, kind, "Picture");
        node.visible = !context.style.is_hidden;
        node.bounds.is_valid().then_some(node)
    }
}

fn read(link: &str) -> Result<(Vec<u8>, [u32; 2]), String> {
    let data = link.trim().strip_prefix("data:");
    let (kind, data) = data
        .and_then(|data| data.split_once(','))
        .ok_or("a picture is not inside the file")?;
    if !kind.ends_with(";base64") {
        return Err("a picture has an unknown encoding".to_owned());
    }
    let data: String = data.split_whitespace().collect();
    let data = decode_base64(&data).ok_or("a picture is damaged")?;
    let picture = decode(&data)?;
    Ok((data, [picture.width(), picture.height()]))
}
