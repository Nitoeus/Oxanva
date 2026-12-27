//! Design tokens and the egui styles made from them.

use eframe::egui::style::{HandleShape, Selection, WidgetVisuals, Widgets};
use eframe::egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Id, Margin, Shadow, Stroke, TextStyle,
    Theme, Visuals, vec2,
};
use serde::{Deserialize, Serialize};

use super::{fonts, motion};

pub const RADIUS: u8 = 7;
pub const SPACE: f32 = 8.0;
pub const BAR_HEIGHT: f32 = 46.0;
pub const PANEL_WIDTH: f32 = 256.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
}

/// Lists the colors once for everything that has to go through all of them.
macro_rules! palette {
    ($($(#[$note:meta])* $name:ident: $dark:literal, $light:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Palette {
            $($(#[$note])* pub $name: Color32,)*
        }

        const DARK: Palette = Palette { $($name: rgb($dark),)* };
        const LIGHT: Palette = Palette { $($name: rgb($light),)* };

        impl Palette {
            fn mixed(&self, other: &Self, t: f32) -> Self {
                Self { $($name: self.$name.lerp_to_gamma(other.$name, t),)* }
            }
        }
    };
}

palette! {
    canvas: 0x0F0F10, 0xE4E4E7;
    /// Top bar, tools and status bar.
    bar: 0x1B1B1D, 0xFAFAFA;
    panel: 0x1B1B1D, 0xF3F3F5;
    /// Sections of a panel.
    card: 0x232326, 0xFFFFFF;
    /// Menus, dialogs and messages.
    raised: 0x232326, 0xFFFFFF;
    field: 0x2F2F33, 0xECECEE;
    control: 0x2F2F33, 0xECECEE;
    hover: 0x3D3D42, 0xDFDFE3;
    border: 0x36363A, 0xDCDCE0;
    text: 0xEDEDEF, 0x1D1D20;
    muted: 0x9C9CA3, 0x66666E;
    accent: 0xF08BB0, 0xB02E63;
    on_accent: 0x47122A, 0xFFFFFF;
    /// Behind whatever is selected.
    select: 0x46313A, 0xEBD1DC;
    on_select: 0xF9BCD2, 0x8C2350;
    /// Smart guides and measured distances.
    guide: 0x5DCAA5, 0x0F6E56;
    error: 0xF09595, 0xA32D2D;
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn current_id() -> Id {
    Id::unique("palette")
}

impl Palette {
    /// The colors of this frame.
    pub fn of(ctx: &Context) -> Self {
        ctx.data(|data| data.get_temp(current_id()).unwrap_or(DARK))
    }
}

impl ThemeChoice {
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Dark => DARK,
            Self::Light => LIGHT,
        }
    }

    /// Uses this theme from now on and returns the colors of this frame. A
    /// change blends one theme into the other.
    pub fn apply(self, ctx: &Context) -> Palette {
        let is_light = self == Self::Light;
        let t = motion::toggle(ctx, Id::unique("theme"), is_light, motion::SLOW);
        let palette = DARK.mixed(&LIGHT, t);
        let (theme, base) = match self {
            Self::Dark => (Theme::Dark, Visuals::dark()),
            Self::Light => (Theme::Light, Visuals::light()),
        };
        let known: Option<Palette> = ctx.data(|data| data.get_temp(current_id()));
        if known != Some(palette) || ctx.theme() != theme {
            ctx.data_mut(|data| data.insert_temp(current_id(), palette));
            ctx.set_theme(theme);
            ctx.set_visuals_of(theme, visuals(&palette, base));
        }
        palette
    }
}

/// Sets up fonts and spacing. Called once at the start.
pub fn install(ctx: &Context) {
    fonts::install(ctx);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(SPACE, SPACE);
        style.spacing.button_padding = vec2(10.0, 4.0);
        style.spacing.interact_size = vec2(32.0, 28.0);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.slider_width = 110.0;
        style.spacing.combo_width = 60.0;
        style.spacing.tooltip_width = 280.0;
        style.interaction.selectable_labels = false;
        style.animation_time = motion::NORMAL;
        for (text_style, size, family) in [
            (TextStyle::Small, 11.5, FontFamily::Proportional),
            (TextStyle::Body, 13.0, FontFamily::Proportional),
            (TextStyle::Button, 13.0, FontFamily::Proportional),
            (TextStyle::Heading, 17.0, fonts::strong()),
        ] {
            let font = FontId::new(size, family);
            style.text_styles.insert(text_style, font);
        }
    });
}

fn visuals(palette: &Palette, base: Visuals) -> Visuals {
    let radius = CornerRadius::same(RADIUS);
    let widget = |fill: Color32, text: Color32| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::NONE,
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    };
    let shadow = Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(if base.dark_mode { 120 } else { 45 }),
    };
    Visuals {
        widgets: Widgets {
            noninteractive: WidgetVisuals {
                bg_stroke: Stroke::new(1.0, palette.border),
                ..widget(palette.panel, palette.text)
            },
            inactive: widget(palette.control, palette.text),
            hovered: widget(palette.hover, palette.text),
            active: widget(palette.hover, palette.text),
            open: widget(palette.hover, palette.text),
        },
        selection: Selection {
            bg_fill: palette.select,
            stroke: Stroke::new(1.0, palette.on_select),
        },
        weak_text_color: Some(palette.muted),
        hyperlink_color: palette.accent,
        error_fg_color: palette.error,
        panel_fill: palette.panel,
        window_fill: palette.raised,
        window_stroke: Stroke::NONE,
        window_shadow: shadow,
        popup_shadow: shadow,
        window_corner_radius: CornerRadius::same(14),
        menu_corner_radius: CornerRadius::same(11),
        extreme_bg_color: palette.field,
        faint_bg_color: palette.control,
        handle_shape: HandleShape::Circle,
        ..base
    }
}
