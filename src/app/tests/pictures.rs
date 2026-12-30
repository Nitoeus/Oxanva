//! Draws the window into pictures without a graphics card or a visible window,
//! to look at the design in every language and theme.

use std::collections::HashMap;
use std::path::Path;

use eframe::egui::epaint::{ClippedShape, ImageData, Mesh, Primitive};
use eframe::egui::{Color32, Rect, TextureId, TexturesDelta};

use super::*;
use crate::ai::activity::Outcome;
use crate::ai::connect::programs;
use crate::io::TestFolder;
use crate::ui::ai::{AiDialog, AiTab};
use crate::ui::theme::ThemeChoice;

type Texture = ([usize; 2], Vec<Color32>);

/// Keeps the textures between frames, like a graphics card.
#[derive(Default)]
pub struct Screen {
    textures: HashMap<TextureId, Texture>,
    shapes: Vec<ClippedShape>,
}

impl Screen {
    pub fn update(&mut self, delta: &TexturesDelta, shapes: Vec<ClippedShape>) {
        for (id, parts) in &delta.set {
            for part in parts {
                let ImageData::Color(image) = &part.image;
                let [width, height] = image.resolution();
                let Some([left, top]) = part.pos else {
                    let whole = ([width, height], image.pixels().to_vec());
                    self.textures.insert(*id, whole);
                    continue;
                };
                let (size, pixels) = self.textures.get_mut(id).expect("a known texture");
                for (y, row) in image.pixels().chunks(width).enumerate() {
                    let start = (top + y) * size[0] + left;
                    pixels[start..start + width].copy_from_slice(row);
                }
            }
        }
        self.shapes = shapes;
    }

    fn save(&self, ctx: &Context, path: &Path) {
        let [width, height] = [SIZE.x as usize, SIZE.y as usize];
        let mut pixels = vec![Color32::BLACK; width * height];
        for part in ctx.tessellate(self.shapes.clone(), 1.0) {
            if let Primitive::Mesh(mesh) = &part.primitive {
                let texture = self.textures.get(&mesh.texture_id);
                let texture = texture.expect("a known texture");
                draw(&mut pixels, width, mesh, texture, part.clip_rect);
            }
        }
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
        let format = image::ColorType::Rgb8;
        image::save_buffer(path, &bytes, width as u32, height as u32, format).unwrap();
    }
}

fn draw(pixels: &mut [Color32], width: usize, mesh: &Mesh, texture: &Texture, clip: Rect) {
    let clip = clip.intersect(Rect::from_min_size(Pos2::ZERO, SIZE));
    for corners in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[corners[i] as usize]);
        let cross = |p: Pos2, q: Pos2, r: Pos2| (q - p).x * (r - p).y - (q - p).y * (r - p).x;
        let area = cross(a.pos, b.pos, c.pos);
        if area == 0.0 {
            continue;
        }
        let place = Rect::from_points(&[a.pos, b.pos, c.pos]).intersect(clip);
        if !place.is_positive() {
            continue;
        }
        let inside = |weight: f32, p: Pos2, q: Pos2| {
            // Pixels on an edge belong to only one of the triangles beside it.
            let edge = (q - p) * area.signum();
            weight > 0.0 || (weight == 0.0 && (edge.y > 0.0 || (edge.y == 0.0 && edge.x < 0.0)))
        };
        for y in place.top().floor() as usize..(place.bottom().ceil() as usize) {
            for x in place.left().floor() as usize..(place.right().ceil() as usize) {
                let at = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let u = cross(b.pos, c.pos, at) / area;
                let v = cross(c.pos, a.pos, at) / area;
                let w = cross(a.pos, b.pos, at) / area;
                if !clip.contains(at)
                    || !inside(u, b.pos, c.pos)
                    || !inside(v, c.pos, a.pos)
                    || !inside(w, a.pos, b.pos)
                {
                    continue;
                }
                let mix = |f: [f32; 3]| f[0] * u + f[1] * v + f[2] * w;
                let uv = [mix([a.uv.x, b.uv.x, c.uv.x]), mix([a.uv.y, b.uv.y, c.uv.y])];
                let texel = sample(texture, uv);
                let pixel = &mut pixels[y * width + x];
                let source: [f32; 4] = std::array::from_fn(|i| {
                    let color = mix([a, b, c].map(|corner| f32::from(corner.color[i])));
                    color * texel[i] / 255.0
                });
                let below = *pixel;
                let [r, g, b, _] = std::array::from_fn(|i| {
                    let kept = f32::from(below[i]) * (1.0 - source[3] / 255.0);
                    (source[i] + kept).round().min(255.0) as u8
                });
                *pixel = Color32::from_rgb(r, g, b);
            }
        }
    }
}

/// The color between the four closest pixels.
fn sample(([width, height], pixels): &Texture, uv: [f32; 2]) -> [f32; 4] {
    let x = (uv[0] * *width as f32 - 0.5).clamp(0.0, *width as f32 - 1.0);
    let y = (uv[1] * *height as f32 - 0.5).clamp(0.0, *height as f32 - 1.0);
    let (left, top) = (x as usize, y as usize);
    let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
    let (s, t) = (x.fract(), y.fract());
    let at = |x: usize, y: usize, i: usize| f32::from(pixels[y * width + x][i]);
    std::array::from_fn(|i| {
        let above = at(left, top, i) * (1.0 - s) + at(right, top, i) * s;
        let below = at(left, bottom, i) * (1.0 - s) + at(right, bottom, i) * s;
        above * (1.0 - t) + below * t
    })
}

fn save(robot: &mut Robot, folder: &Path, name: &str) {
    for _ in 0..4 {
        robot.frame(vec![]);
    }
    let screen = robot.screen.as_ref().unwrap();
    screen.save(&robot.ctx, &folder.join(format!("{name}.png")));
}

/// Programs in every state: added, moved, found and with unreadable settings.
fn some_programs(home: &Path) -> Vec<crate::ai::connect::Program> {
    let write = |file: &str, text: &str| {
        let path = home.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(".claude.json", "{}");
    write(
        ".codex/config.toml",
        "[mcp_servers.oxanva]\ncommand = 'C:\\old.exe'\n",
    );
    write(".gemini/settings.json", "{}");
    write(".cursor/mcp.json", "{}");
    let all = programs(home, &home.join("roaming"), |_| None);
    for name in ["Claude Code", "Cursor"] {
        let program = all.iter().find(|program| program.name == name);
        program.unwrap().connect().unwrap();
    }
    all
}

/// `OXANVA_PICTURES=<folder> cargo test writes_pictures -- --ignored`
#[test]
#[ignore = "needs OXANVA_PICTURES"]
fn writes_pictures_of_the_window() {
    let folder = std::env::var("OXANVA_PICTURES").expect("OXANVA_PICTURES names a folder");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    let home = TestFolder::new("pictures");
    for (name, language, theme) in [
        ("tr-dark", Language::Tr, ThemeChoice::Dark),
        ("tr-light", Language::Tr, ThemeChoice::Light),
        ("en-dark", Language::En, ThemeChoice::Dark),
        ("en-light", Language::En, ThemeChoice::Light),
    ] {
        let mut robot = Robot::new();
        robot.screen = Some(Screen::default());
        robot.app.settings.language = language;
        robot.app.settings.theme = theme;
        save(&mut robot, folder, &format!("start-{name}"));
        robot.app.start_dialog = None;
        robot
            .app
            .editor
            .add_boards(|document| Kit::ALL[0].build(document));
        let board = &robot.app.editor.document().artboards[0];
        let id = board.nodes.last().unwrap().id;
        robot.app.editor.select(vec![id]);
        robot.app.zoom_to_fit();
        robot.app.added = vec!["Claude Code", "Cursor"];
        save(&mut robot, folder, &format!("editor-{name}"));

        let activity = robot.app.ai.activity.clone();
        activity.set_open(true);
        activity.step("claude-code", "add_nodes", Outcome::Done);
        let before = Arc::clone(robot.app.editor.document());
        robot.app.editor.edit(|document| {
            let board = Arc::make_mut(&mut document.artboards[0]);
            for node in &mut board.nodes[4..8] {
                Arc::make_mut(node).opacity = 0.9;
            }
        });
        robot.pace = 0.1;
        let ctx = robot.ctx.clone();
        robot.app.pretend_changes(&ctx, "claude-code", before);
        robot.app.left_tab = LeftTab::Assistant;
        save(&mut robot, folder, &format!("assistant-{name}"));

        robot.pace = 0.3;
        let found = some_programs(&home.0);
        let mut dialog = AiDialog::with_programs(AiTab::Programs, found);
        dialog.pretend_test(Ok(19));
        robot.app.ai_dialog = Some(dialog);
        save(&mut robot, folder, &format!("connect-{name}"));

        let other = super::assistant::open_two_windows(&mut robot, &home);
        let found = some_programs(&home.0);
        robot.app.ai_dialog = Some(AiDialog::with_programs(AiTab::Programs, found));
        save(&mut robot, folder, &format!("elsewhere-{name}"));
        robot.app.ai.live = None;
        drop(other);

        robot.app.settings.live = false;
        activity.set_open(false);
        robot.app.ai_dialog = Some(AiDialog::with_programs(AiTab::Assistant, Vec::new()));
        save(&mut robot, folder, &format!("chat-{name}"));
        robot.app.ai_dialog = None;
        robot.press(Modifiers::COMMAND, Key::E);
        save(&mut robot, folder, &format!("export-{name}"));
    }
}

/// The pictures in the README: `OXANVA_PICTURES=docs/images cargo test
/// writes_the_readme -- --ignored`
#[test]
#[ignore = "needs OXANVA_PICTURES"]
fn writes_the_readme_pictures() {
    let folder = std::env::var("OXANVA_PICTURES").expect("OXANVA_PICTURES names a folder");
    let folder = Path::new(&folder);
    let show = |kit: Kit, node: &str, mode: Mode| {
        let mut robot = Robot::new();
        robot.screen = Some(Screen::default());
        robot.app.start_dialog = None;
        robot.app.mode = mode;
        robot.app.editor.add_boards(|document| kit.build(document));
        let board = &robot.app.editor.document().artboards[0];
        let id = board.nodes.iter().find(|n| n.name == node).unwrap().id;
        robot.app.editor.select(vec![id]);
        robot.app.zoom_to_fit();
        robot
    };
    for (short, language) in [("en", Language::En), ("tr", Language::Tr)] {
        let mut robot = show(Kit::Mobile, "Hero", Mode::Design);
        robot.app.settings.language = language;
        for (name, theme) in [("light", ThemeChoice::Light), ("dark", ThemeChoice::Dark)] {
            robot.app.settings.theme = theme;
            save(&mut robot, folder, &format!("design-{short}-{name}"));
        }
        robot.press(Modifiers::COMMAND, Key::E);
        save(&mut robot, folder, &format!("export-{short}-dark"));
        let mut robot = show(Kit::GameHud, "Play", Mode::Prototype);
        robot.app.settings.language = language;
        save(&mut robot, folder, &format!("prototype-{short}-dark"));
    }
}
