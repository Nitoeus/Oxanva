//! The typeface of the interface.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

/// The heavier variant for titles.
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// Uses the system's own typeface, with the built-in fonts for characters it
/// does not have and for systems without it.
pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let built_in = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(strong(), built_in);
    if let Some(windows) = std::env::var_os("WINDIR") {
        let folder = Path::new(&windows).join("Fonts");
        for (family, file) in [
            (FontFamily::Proportional, "segoeui.ttf"),
            (strong(), "seguisb.ttf"),
        ] {
            match std::fs::read(folder.join(file)) {
                Ok(data) => {
                    let data = Arc::new(FontData::from_owned(data));
                    fonts.font_data.insert(file.to_owned(), data);
                    if let Some(names) = fonts.families.get_mut(&family) {
                        names.insert(0, file.to_owned());
                    }
                }
                Err(error) => log::info!("using the built-in font instead of {file}: {error}"),
            }
        }
    }
    ctx.set_fonts(fonts);
}
