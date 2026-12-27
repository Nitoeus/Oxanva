use serde::{Deserialize, Serialize};

/// Straight (not premultiplied) sRGB color as `[red, green, blue, alpha]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color(pub [u8; 4]);

impl Color {
    pub const BLACK: Self = Self::rgb(0x000000);
    pub const WHITE: Self = Self::rgb(0xFFFFFF);

    /// Opaque color from `0xRRGGBB`.
    pub const fn rgb(hex: u32) -> Self {
        Self([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255])
    }

    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self([self.0[0], self.0[1], self.0[2], alpha])
    }

    pub fn alpha(self) -> f32 {
        f32::from(self.0[3]) / 255.0
    }

    /// `#RRGGBB`, without alpha.
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0[0], self.0[1], self.0[2])
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Self(std::array::from_fn(|i| mix(self.0[i], other.0[i])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_helpers() {
        assert_eq!(Color::rgb(0xED93B1).0, [0xED, 0x93, 0xB1, 255]);
        assert_eq!(Color::rgb(0x0A0B0C).hex(), "#0A0B0C");
        let middle = Color::BLACK.lerp(Color::WHITE, 0.5);
        assert_eq!(middle.0, [128, 128, 128, 255]);
    }
}
