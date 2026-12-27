use serde::{Deserialize, Serialize};

use super::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    DropShadow,
    InnerShadow,
    OuterGlow,
    InnerGlow,
    /// Blurs the item itself.
    LayerBlur,
    /// Blurs whatever is behind the item.
    BackgroundBlur,
    /// Fine noise on the item.
    Grain,
}

impl EffectKind {
    pub const ALL: [Self; 7] = [
        Self::DropShadow,
        Self::InnerShadow,
        Self::OuterGlow,
        Self::InnerGlow,
        Self::LayerBlur,
        Self::BackgroundBlur,
        Self::Grain,
    ];

    pub fn is_shadow(self) -> bool {
        matches!(self, Self::DropShadow | Self::InnerShadow)
    }

    pub fn is_glow(self) -> bool {
        matches!(self, Self::OuterGlow | Self::InnerGlow)
    }

    pub fn is_blur(self) -> bool {
        matches!(self, Self::LayerBlur | Self::BackgroundBlur)
    }

    /// Whether it is painted around the item, below it.
    pub fn is_outside(self) -> bool {
        matches!(self, Self::DropShadow | Self::OuterGlow)
    }
}

/// One effect of a node. All kinds share the same values, so an effect can
/// change its kind and keep what still applies.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub kind: EffectKind,
    #[serde(default = "super::yes")]
    pub visible: bool,
    /// Unused by blurs.
    #[serde(default = "black")]
    pub color: Color,
    /// Only for shadows.
    #[serde(default)]
    pub offset: [f32; 2],
    /// Shadows and glows: the CSS blur radius, twice the Gaussian deviation.
    /// Blurs: the deviation itself. Grain: the size of a grain.
    pub size: f32,
    /// How much a shadow or glow grows before it is blurred.
    #[serde(default)]
    pub spread: f32,
}

fn black() -> Color {
    Color::BLACK
}

impl Effect {
    /// An effect with values that show what it does.
    pub fn new(kind: EffectKind) -> Self {
        let (color, offset, size) = match kind {
            EffectKind::DropShadow => (Color::BLACK.with_alpha(90), [0.0, 4.0], 12.0),
            EffectKind::InnerShadow => (Color::BLACK.with_alpha(110), [0.0, 3.0], 8.0),
            EffectKind::OuterGlow => (Color::rgb(0xFFC2D6).with_alpha(220), [0.0; 2], 24.0),
            EffectKind::InnerGlow => (Color::WHITE.with_alpha(200), [0.0; 2], 16.0),
            EffectKind::LayerBlur => (Color::BLACK, [0.0; 2], 4.0),
            EffectKind::BackgroundBlur => (Color::BLACK, [0.0; 2], 12.0),
            EffectKind::Grain => (Color::BLACK.with_alpha(60), [0.0; 2], 1.0),
        };
        Self {
            kind,
            visible: true,
            color,
            offset,
            size,
            spread: 0.0,
        }
    }

    pub fn shadow(color: Color, offset: [f32; 2], size: f32) -> Self {
        Self {
            color,
            offset,
            size,
            ..Self::new(EffectKind::DropShadow)
        }
    }

    pub fn background_blur(size: f32) -> Self {
        Self {
            size,
            ..Self::new(EffectKind::BackgroundBlur)
        }
    }

    /// Where the effect is shifted to. Glows stay in place.
    pub fn shift(&self) -> [f32; 2] {
        if self.kind.is_shadow() {
            self.offset
        } else {
            [0.0; 2]
        }
    }

    /// How far the effect spreads color, not counting its offset.
    pub fn reach(&self) -> f32 {
        match self.kind {
            EffectKind::LayerBlur => self.size.max(0.0) * 3.0,
            EffectKind::BackgroundBlur | EffectKind::Grain => 0.0,
            _ => self.size.max(0.0) * 1.5 + self.spread.max(0.0),
        }
    }

    pub fn is_shown(&self) -> bool {
        let has_strength = if self.kind.is_blur() {
            self.size > 0.0
        } else {
            self.color.0[3] > 0
        };
        self.visible && has_strength
    }

    pub fn is_valid(&self) -> bool {
        let [x, y] = self.offset;
        [x, y, self.size, self.spread].iter().all(|v| v.is_finite())
    }
}
