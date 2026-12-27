//! Timing of everything that moves in the interface.
//!
//! Frames are only requested while something is still on its way, so a resting
//! window costs nothing.

mod popups;

pub use popups::Popups;

use eframe::egui::{Context, Id, Rect, Response, Sense, Ui, UiBuilder, vec2};

/// For answers to the pointer, such as hovering.
pub const QUICK: f32 = 0.11;
/// For things that move or unfold.
pub const NORMAL: f32 = 0.18;
/// For changes of the whole window.
pub const SLOW: f32 = 0.26;

fn reduced_id() -> Id {
    Id::unique("reduced motion")
}

pub fn is_reduced(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp(reduced_id()).unwrap_or(false))
}

/// Without motion, everything goes straight to its final state.
pub fn set_reduced(ctx: &Context, is_reduced: bool) {
    let known: Option<bool> = ctx.data(|data| data.get_temp(reduced_id()));
    if known != Some(is_reduced) {
        ctx.data_mut(|data| data.insert_temp(reduced_id(), is_reduced));
        let time = if is_reduced { 0.0 } else { NORMAL };
        ctx.all_styles_mut(|style| style.animation_time = time);
    }
}

/// How far along something is that started at `start`: quick at first, then
/// slowing down until it reaches 1.
pub fn progress(ctx: &Context, start: f64, seconds: f32) -> f32 {
    if is_reduced(ctx) {
        return 1.0;
    }
    let age = (ctx.input(|i| i.time) - start) as f32;
    let rest = 1.0 - (age / seconds).clamp(0.0, 1.0);
    if rest > 0.0 {
        ctx.request_repaint();
    }
    1.0 - rest * rest * rest
}

/// Goes to 1 while `is_on`, and back to 0 afterwards.
pub fn toggle(ctx: &Context, id: Id, is_on: bool, seconds: f32) -> f32 {
    if is_reduced(ctx) {
        return f32::from(u8::from(is_on));
    }
    let easing = eframe::egui::emath::easing::cubic_out;
    ctx.animate_bool_with_time_and_easing(id, is_on, seconds, easing)
}

/// 1 while the pointer is on a widget.
pub fn hover(response: &Response) -> f32 {
    let id = response.id.with("hover");
    toggle(&response.ctx, id, response.hovered(), QUICK)
}

/// How far a new page, tab or list has appeared since `key` last changed.
pub fn appear(ctx: &Context, id: Id, key: u64) -> f32 {
    let known: Option<(u64, f64)> = ctx.data(|data| data.get_temp(id));
    let start = match known {
        Some((known, start)) if known == key => start,
        _ => {
            let now = ctx.input(|i| i.time);
            let start = if known.is_some() { now } else { f64::MIN };
            ctx.data_mut(|data| data.insert_temp(id, (key, start)));
            start
        }
    };
    progress(ctx, start, NORMAL)
}

#[derive(Clone, Copy)]
struct Slide {
    key: u64,
    from: Rect,
    to: Rect,
    start: f64,
}

/// Moves a highlight smoothly to `target` when `key`, the highlighted thing,
/// changes. While the key stays the same, the highlight sticks to its target.
/// Positions should be relative to something that scrolls with the target.
pub fn slide(ctx: &Context, id: Id, key: u64, target: Rect) -> Rect {
    let now = ctx.input(|i| i.time);
    let place = |slide: &Slide| {
        let t = progress(ctx, slide.start, NORMAL);
        Rect::from_min_max(
            slide.from.min + (slide.to.min - slide.from.min) * t,
            slide.from.max + (slide.to.max - slide.from.max) * t,
        )
    };
    let known: Option<Slide> = ctx.data(|data| data.get_temp(id));
    let slide = match known {
        Some(slide) if slide.key == key && slide.to == target => return place(&slide),
        Some(slide) if slide.key != key => Slide {
            key,
            from: place(&slide),
            to: target,
            start: now,
        },
        _ => Slide {
            key,
            from: target,
            to: target,
            start: f64::MIN,
        },
    };
    ctx.data_mut(|data| data.insert_temp(id, slide));
    place(&slide)
}

/// Unfolds content while `is_open`, and folds it away afterwards. While that
/// happens, `add` may already have nothing left to show.
pub fn unfold(ui: &mut Ui, name: &str, is_open: bool, add: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(("unfold", name));
    let t = toggle(ui.ctx(), id, is_open, NORMAL);
    if t <= 0.0 && !is_open {
        return;
    }
    // The gap to whatever is above unfolds as well.
    let gap = ui.spacing().item_spacing.y;
    ui.add_space(-gap * (1.0 - t));
    let known: f32 = ui.data(|data| data.get_temp(id).unwrap_or(0.0));
    let area = ui.available_rect_before_wrap();
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(area));
    if t < 1.0 {
        let mut clip = child.clip_rect();
        clip.max.y = clip.max.y.min(area.top() + known * t);
        child.set_clip_rect(clip);
        child.multiply_opacity(t);
    }
    add(&mut child);
    let mut height = known;
    if is_open {
        height = child.min_rect().height();
        if height != known {
            ui.data_mut(|data| data.insert_temp(id, height));
            ui.ctx().request_repaint();
        }
    }
    let size = vec2(area.width(), height * t);
    ui.allocate_rect(Rect::from_min_size(area.min, size), Sense::hover());
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{RawInput, pos2};

    pub(super) fn frame(ctx: &Context, time: f64, add: impl FnMut(&mut Ui)) {
        let input = RawInput {
            time: Some(time),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, add);
        output.textures_delta.clear();
    }

    #[test]
    fn slides_start_in_place_and_end_at_the_target() {
        let ctx = Context::default();
        let [a, b] = [0.0, 100.0].map(|x| Rect::from_min_size(pos2(x, 0.0), vec2(10.0, 10.0)));
        let at = |time: f64, key: u64, target: Rect| {
            let mut left = 0.0;
            frame(&ctx, time, |ui| {
                left = slide(ui.ctx(), Id::unique("test"), key, target).left();
            });
            left
        };
        assert_eq!(at(0.0, 0, a), 0.0);
        assert_eq!(at(1.0, 1, b), 0.0);
        let between = at(1.05, 1, b);
        assert!(between > 10.0 && between < 99.0, "{between}");
        assert_eq!(at(2.0, 1, b), 100.0);
        assert_eq!(at(3.0, 1, a), 0.0, "the target itself moved");
    }

    #[test]
    fn nothing_moves_when_motion_is_reduced() {
        let ctx = Context::default();
        set_reduced(&ctx, true);
        frame(&ctx, 0.0, |ui| {
            let id = Id::unique("test");
            assert_eq!(toggle(ui.ctx(), id, false, SLOW), 0.0);
            assert_eq!(toggle(ui.ctx(), id, true, SLOW), 1.0);
            assert_eq!(progress(ui.ctx(), 0.0, SLOW), 1.0);
        });
    }
}
