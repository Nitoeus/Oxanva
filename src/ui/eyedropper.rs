//! Hands a color from the canvas to the button that asked for it.

use eframe::egui::{Context, Id};

use crate::model::Color;

#[derive(Clone, Copy)]
enum State {
    /// A button waits until the canvas notices.
    Requested(Id),
    Picked(Id, Color),
}

fn key() -> Id {
    Id::unique("eyedropper")
}

/// Asks the canvas to pick a color for a button.
pub fn request(ctx: &Context, button: Id) {
    ctx.data_mut(|data| data.insert_temp(key(), State::Requested(button)));
    ctx.request_repaint();
}

/// The button that has asked for a color since the last call.
pub fn take_request(ctx: &Context) -> Option<Id> {
    match ctx.data(|data| data.get_temp(key())) {
        Some(State::Requested(button)) => {
            ctx.data_mut(|data| data.remove::<State>(key()));
            Some(button)
        }
        _ => None,
    }
}

pub fn deliver(ctx: &Context, button: Id, color: Color) {
    ctx.data_mut(|data| data.insert_temp(key(), State::Picked(button, color)));
    ctx.request_repaint();
}

/// The color that was picked for a button.
pub fn take_color(ctx: &Context, button: Id) -> Option<Color> {
    match ctx.data(|data| data.get_temp(key())) {
        Some(State::Picked(target, color)) if target == button => {
            ctx.data_mut(|data| data.remove::<State>(key()));
            Some(color)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_reach_only_their_button() {
        let ctx = Context::default();
        let (mine, other) = (Id::unique("mine"), Id::unique("other"));
        request(&ctx, mine);
        assert_eq!(take_color(&ctx, mine), None);
        assert_eq!(take_request(&ctx), Some(mine));
        assert_eq!(take_request(&ctx), None);
        deliver(&ctx, mine, Color::WHITE);
        assert_eq!(take_color(&ctx, other), None);
        assert_eq!(take_color(&ctx, mine), Some(Color::WHITE));
        assert_eq!(take_color(&ctx, mine), None);
    }
}
