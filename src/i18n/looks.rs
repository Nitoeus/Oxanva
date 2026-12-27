//! Names of choices about how things look.

use crate::model::{
    BlendMode, EffectKind, ImageFit, LineEnd, Scroll, StrokeAlign, StrokeCap, StrokeJoin, TextCase,
};

use super::{Language, Strings};

impl Strings {
    pub fn is_turkish(&self) -> bool {
        self.language == Language::Tr
    }

    pub fn stroke_align(&self, align: StrokeAlign) -> &'static str {
        let (english, turkish) = match align {
            StrokeAlign::Inside => ("Inside", "İçeride"),
            StrokeAlign::Center => ("Centered", "Ortada"),
            StrokeAlign::Outside => ("Outside", "Dışarıda"),
        };
        self.pick(english, turkish)
    }

    pub fn stroke_cap(&self, cap: StrokeCap) -> &'static str {
        let (english, turkish) = match cap {
            StrokeCap::Flat => ("Flat ends", "Düz uç"),
            StrokeCap::Round => ("Round ends", "Yuvarlak uç"),
            StrokeCap::Square => ("Square ends", "Kare uç"),
        };
        self.pick(english, turkish)
    }

    pub fn line_end_name(&self, end: LineEnd) -> &'static str {
        let (english, turkish) = match end {
            LineEnd::None => ("Plain", "Sade"),
            LineEnd::Arrow => ("Arrow", "Ok"),
            LineEnd::Triangle => ("Triangle", "Üçgen"),
            LineEnd::Circle => ("Circle", "Daire"),
            LineEnd::Bar => ("Bar", "Çizgi"),
        };
        self.pick(english, turkish)
    }

    pub fn stroke_join(&self, join: StrokeJoin) -> &'static str {
        let (english, turkish) = match join {
            StrokeJoin::Miter => ("Sharp corners", "Sivri köşe"),
            StrokeJoin::Round => ("Round corners", "Yuvarlak köşe"),
            StrokeJoin::Bevel => ("Cut corners", "Kesik köşe"),
        };
        self.pick(english, turkish)
    }

    pub fn image_fit(&self, fit: ImageFit) -> &'static str {
        let (english, turkish) = match fit {
            ImageFit::Cover => ("Fill", "Kapla"),
            ImageFit::Contain => ("Fit", "Sığdır"),
            ImageFit::Stretch => ("Stretch", "Esnet"),
            ImageFit::Tile => ("Tile", "Döşe"),
        };
        self.pick(english, turkish)
    }

    pub fn text_case(&self, case: TextCase) -> &'static str {
        let (english, turkish) = match case {
            TextCase::AsTyped => ("As typed", "Yazıldığı gibi"),
            TextCase::Upper => ("UPPERCASE", "BÜYÜK HARF"),
            TextCase::Lower => ("lowercase", "küçük harf"),
        };
        self.pick(english, turkish)
    }

    pub fn scroll(&self, scroll: Scroll) -> &'static str {
        let (english, turkish) = match (scroll.horizontal, scroll.vertical) {
            (false, false) => ("Off", "Kapalı"),
            (false, true) => ("Up and down", "Dikey"),
            (true, false) => ("Sideways", "Yatay"),
            (true, true) => ("Both ways", "İki yönde"),
        };
        self.pick(english, turkish)
    }

    pub fn effect_kind(&self, kind: EffectKind) -> &'static str {
        let (english, turkish) = match kind {
            EffectKind::DropShadow => ("Drop shadow", "Gölge"),
            EffectKind::InnerShadow => ("Inner shadow", "İç gölge"),
            EffectKind::OuterGlow => ("Outer glow", "Dış parlama"),
            EffectKind::InnerGlow => ("Inner glow", "İç parlama"),
            EffectKind::LayerBlur => ("Layer blur", "Katman bulanıklığı"),
            EffectKind::BackgroundBlur => ("Background blur", "Arka plan bulanıklığı"),
            EffectKind::Grain => ("Grain", "Gren"),
        };
        self.pick(english, turkish)
    }

    pub fn blend_mode(&self, mode: BlendMode) -> &'static str {
        let (english, turkish) = match mode {
            BlendMode::Normal => ("Normal", "Normal"),
            BlendMode::Darken => ("Darken", "Koyulaştır"),
            BlendMode::Multiply => ("Multiply", "Çarp"),
            BlendMode::ColorBurn => ("Color burn", "Renk yakma"),
            BlendMode::Lighten => ("Lighten", "Açıklaştır"),
            BlendMode::Screen => ("Screen", "Ekran"),
            BlendMode::ColorDodge => ("Color dodge", "Renk soldurma"),
            BlendMode::Overlay => ("Overlay", "Kaplama"),
            BlendMode::SoftLight => ("Soft light", "Yumuşak ışık"),
            BlendMode::HardLight => ("Hard light", "Sert ışık"),
            BlendMode::Difference => ("Difference", "Fark"),
            BlendMode::Exclusion => ("Exclusion", "Dışlama"),
            BlendMode::Hue => ("Hue", "Ton"),
            BlendMode::Saturation => ("Saturation", "Doygunluk"),
            BlendMode::Color => ("Color", "Renk"),
            BlendMode::Luminosity => ("Luminosity", "Parlaklık"),
        };
        self.pick(english, turkish)
    }
}
