//! Drawing commands for shapes and pictures.

use super::*;

impl Writer<'_> {
    pub(super) fn leaf(&mut self, node: &Node) -> Result<(), String> {
        let path = shapes::outline(node);
        if let NodeKind::Image(content) = &node.kind {
            self.alpha(node.opacity);
            self.image(content, node.size())?;
        }
        for part in shapes::filled(node) {
            for fill in part.shown_fills() {
                self.fill(&part.path, fill, node)?;
            }
        }
        if let Some(path) = &path {
            let is_closed = shapes::is_closed(node);
            for stroke in node.shown_strokes() {
                let line = (!is_closed).then(|| shapes::with_ends(path, stroke));
                match line.flatten() {
                    Some(line) => self.fill(&line, &stroke.fill, node)?,
                    None => self.stroke(path, stroke, node),
                }
            }
        }
        Ok(())
    }

    fn fill(&mut self, path: &Path, fill: &Fill, node: &Node) -> Result<(), String> {
        let [width, height] = node.size();
        let data = path_commands(path);
        let (place, gradient) = match &fill.paint {
            Paint::Solid(color) => {
                self.alpha(color.alpha() * fill.opacity * node.opacity);
                self.command(&format!("{} rg\n{data}f", color_values(*color)));
                return Ok(());
            }
            Paint::Linear(gradient) => {
                let (from, to) = gradient.line(width, height);
                let coordinates = [from[0], from[1], to[0], to[1]].map(number).join(" ");
                (format!("/ShadingType 2 /Coords [{coordinates}]"), gradient)
            }
            Paint::Radial(gradient) => {
                let [x, y, r] = [width / 2.0, height / 2.0, width.hypot(height) / 2.0].map(number);
                (
                    format!("/ShadingType 3 /Coords [{x} {y} 0 {x} {y} {r}]"),
                    gradient,
                )
            }
            other => {
                self.alpha(fill.opacity * node.opacity);
                self.command(&format!("q\n{data}W n"));
                self.picture_fill(other, node.size(), path_box(path).expanded(1.0))?;
                self.command("Q");
                return Ok(());
            }
        };
        let id = self.add(shading(gradient, &place).into_bytes());
        self.shadings.push(id);
        self.alpha(1.0);
        self.command(&format!("q\n{data}W n /S{id} sh Q"));
        Ok(())
    }

    /// Paint that is, or has to become, a picture.
    fn picture_fill(&mut self, paint: &Paint, size: [f32; 2], area: Bounds) -> Result<(), String> {
        if let Paint::Image { image, fit } = paint
            && *fit != ImageFit::Tile
            && let Some(asset) = self.scene.document.image(*image)
        {
            let (id, pixels) = self.asset(asset)?;
            let place = fitted(pixels.map(|side| side as f32), size, *fit);
            self.place(id, place);
            return Ok(());
        }
        let picture = self.scene.paint_picture(paint, size, area, PICTURE_SCALE);
        let (picture, scale) = picture.ok_or("a picture is too large")?;
        let [width, height] = [picture.width(), picture.height()].map(|side| side as f32 / scale);
        let id = self.embed(&picture)?;
        self.place(id, Bounds::new(area.x, area.y, width, height));
        Ok(())
    }

    fn stroke(&mut self, path: &Path, stroke: &Stroke, node: &Node) {
        let data = path_commands(path);
        let mut width = stroke.width;
        let color = stroke.fill.main_color();
        self.alpha(color.alpha() * node.opacity);
        self.command("q");
        if shapes::is_closed(node) && stroke.align != StrokeAlign::Center {
            // Twice the width, with the unwanted side cut away.
            width *= 2.0;
            if stroke.align == StrokeAlign::Inside {
                self.command(&format!("{data}W n"));
            } else {
                let area = node.local_box().expanded(width + 1.0);
                let [x, y, w, h] = [area.x, area.y, area.width, area.height].map(number);
                self.command(&format!("{x} {y} {w} {h} re\n{data}W* n"));
            }
        }
        let dash = stroke.dash.map_or(String::new(), |dash| {
            format!("[{}] 0 d ", dash.map(number).join(" "))
        });
        let cap = match stroke.cap {
            StrokeCap::Flat => 0,
            StrokeCap::Round => 1,
            StrokeCap::Square => 2,
        };
        let join = match stroke.join {
            StrokeJoin::Miter => 0,
            StrokeJoin::Round => 1,
            StrokeJoin::Bevel => 2,
        };
        self.command(&format!(
            "{} RG {} w 4 M {cap} J {join} j {dash}\n{data}S Q",
            color_values(color),
            number(width)
        ));
    }

    fn image(&mut self, content: &ImageContent, size: [f32; 2]) -> Result<(), String> {
        let Some(asset) = self.scene.document.image(content.image) else {
            return Ok(());
        };
        let (id, pixels) = self.asset(asset)?;
        let source = source_rect(content.crop, pixels);
        for (from, to) in image_parts(source, size, content.nine_slice) {
            // Show the whole picture, moved so that `from` covers `to`.
            let scale = [to.width / from.width, to.height / from.height];
            let whole = Bounds::new(
                to.x - from.x * scale[0],
                to.y - from.y * scale[1],
                pixels[0] as f32 * scale[0],
                pixels[1] as f32 * scale[1],
            );
            let [x, y, w, h] = [to.x, to.y, to.width, to.height].map(number);
            self.command(&format!("q {x} {y} {w} {h} re W n"));
            self.place(id, whole);
            self.command("Q");
        }
        Ok(())
    }

    /// Number and size of a picture from the project, embedded only once.
    fn asset(&mut self, asset: &ImageAsset) -> Result<(usize, [u32; 2]), String> {
        if let Some(known) = self.images.get(&asset.id) {
            return Ok(*known);
        }
        let picture = decode(&asset.data)?;
        let entry = (self.embed(&picture)?, [picture.width(), picture.height()]);
        self.images.insert(asset.id, entry);
        Ok(entry)
    }

    pub(super) fn embed(&mut self, picture: &Pixmap) -> Result<usize, String> {
        let image = PdfImage::new(picture)?;
        let alpha = image.alpha_object().map(|object| self.add(object));
        let id = self.add(image.color_object(alpha));
        self.pictures.push(id);
        Ok(id)
    }

    pub(super) fn place(&mut self, id: usize, area: Bounds) {
        let [w, h, x, y] = [area.width, -area.height, area.x, area.bottom()].map(number);
        self.command(&format!("q {w} 0 0 {h} {x} {y} cm /P{id} Do Q"));
    }
}

pub(super) fn path_commands(path: &Path) -> String {
    let mut text = String::new();
    let mut last = tiny_skia::Point::zero();
    let mut add = |points: &[tiny_skia::Point], command: &str| {
        for point in points {
            text += &format!("{} {} ", number(point.x), number(point.y));
        }
        text += command;
        text.push('\n');
    };
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => add(&[p], "m"),
            PathSegment::LineTo(p) => add(&[p], "l"),
            PathSegment::CubicTo(a, b, p) => add(&[a, b, p], "c"),
            PathSegment::QuadTo(c, p) => {
                // PDF only has cubic curves.
                let toward = |from: tiny_skia::Point| {
                    tiny_skia::Point::from_xy(
                        from.x + (c.x - from.x) * 2.0 / 3.0,
                        from.y + (c.y - from.y) * 2.0 / 3.0,
                    )
                };
                add(&[toward(last), toward(p), p], "c");
            }
            PathSegment::Close => add(&[], "h"),
        }
        if let PathSegment::MoveTo(p)
        | PathSegment::LineTo(p)
        | PathSegment::QuadTo(_, p)
        | PathSegment::CubicTo(_, _, p) = segment
        {
            last = p;
        }
    }
    text
}
