//! Artboard sizes and ready-made UI kits.

mod builder;
mod hud;
mod mobile;
mod web;

use crate::model::{Artboard, Document};

pub struct Preset {
    pub name: &'static str,
    pub size: [f32; 2],
}

pub const PRESETS: [Preset; 5] = [
    Preset {
        name: "Game HUD FHD",
        size: [1920.0, 1080.0],
    },
    Preset {
        name: "Game HUD QHD",
        size: [2560.0, 1440.0],
    },
    Preset {
        name: "Game HUD 4K",
        size: [3840.0, 2160.0],
    },
    Preset {
        name: "Desktop Web",
        size: [1440.0, 900.0],
    },
    Preset {
        name: "Mobile",
        size: [390.0, 844.0],
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kit {
    GameHud,
    Web,
    Mobile,
}

impl Kit {
    pub const ALL: [Self; 3] = [Self::GameHud, Self::Web, Self::Mobile];

    /// Creates the kit's artboards, starting at the canvas origin. Components,
    /// colors and links go straight into the document.
    pub fn build(self, document: &mut Document) -> Vec<Artboard> {
        match self {
            Self::GameHud => hud::build(document),
            Self::Web => web::build(document),
            Self::Mobile => mobile::build(document),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::model::Action;
    use crate::ops::layout;

    #[test]
    fn kits_are_valid_and_linked() {
        for kit in Kit::ALL {
            let mut document = Document::new("Kit");
            // A second copy must not clash with the first one.
            for _ in 0..2 {
                let boards = kit.build(&mut document);
                assert!(!boards.is_empty());
                document.artboards.extend(boards.into_iter().map(Arc::new));
            }
            layout::resolve(&mut document);
            let links = document.links.clone();
            assert_eq!(document.check_loaded(), Ok(()), "{kit:?}");
            assert_eq!(document.links, links, "{kit:?} has a broken link");
            let has_navigation = links
                .iter()
                .any(|link| matches!(link.action, Action::Navigate(_)));
            assert!(has_navigation, "{kit:?}");
        }
    }
}
