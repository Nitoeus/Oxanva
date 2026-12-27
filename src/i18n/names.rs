//! Names of commands, tools and choices.

use std::sync::Arc;

use crate::canvas::Tool;
use crate::editor::Command;
use crate::model::{Anchor, Axis, Component, ComponentState, GamepadButton, State, Transition};
use crate::ops::arrange::{Order, Side};
use crate::ops::polygon::BooleanOp;
use crate::templates::Kit;

use super::{Language, Strings};

impl Strings {
    pub(super) fn pick(&self, english: &'static str, turkish: &'static str) -> &'static str {
        match self.language {
            Language::En => english,
            Language::Tr => turkish,
        }
    }

    pub fn command(&self, command: Command) -> &'static str {
        let (english, turkish) = match command {
            Command::New => ("New", "Yeni"),
            Command::NewArtboard => ("New artboard…", "Yeni çalışma alanı…"),
            Command::Open => ("Open…", "Aç…"),
            Command::OpenRecent(_) => (self.recent, self.recent),
            Command::ClearRecent => ("Clear list", "Listeyi temizle"),
            Command::Save => ("Save", "Kaydet"),
            Command::SaveAs => ("Save as…", "Farklı kaydet…"),
            Command::Export => ("Export…", "Dışa aktar…"),
            Command::PlaceImage => ("Place picture…", "Görsel yerleştir…"),
            Command::FillImage(_) => (self.choose_picture, self.choose_picture),
            Command::Preview => ("Preview", "Önizle"),
            Command::About => ("About and updates…", "Hakkında ve güncelleme…"),
            Command::Shortcuts => ("Keyboard shortcuts…", "Klavye kısayolları…"),
            Command::Undo => ("Undo", "Geri al"),
            Command::Redo => ("Redo", "Yinele"),
            Command::Cut => ("Cut", "Kes"),
            Command::Copy => ("Copy", "Kopyala"),
            Command::Paste => ("Paste", "Yapıştır"),
            Command::PasteStyle => ("Paste style", "Stili yapıştır"),
            Command::Duplicate => ("Duplicate", "Çoğalt"),
            Command::Delete => ("Delete", "Sil"),
            Command::SelectAll => ("Select all", "Tümünü seç"),
            Command::Deselect => ("Deselect", "Seçimi kaldır"),
            Command::Find => (self.find_replace, self.find_replace),
            Command::Group => ("Group", "Grupla"),
            Command::Ungroup => ("Ungroup", "Grubu çöz"),
            Command::Mask => ("Mask with bottom shape", "Alttaki şekille maskele"),
            Command::Stack => ("Stack", "Yığın yap"),
            Command::RepeatGrid => ("Repeat grid", "Tekrar ızgarası"),
            Command::ScrollArea => ("Scroll area", "Kaydırma alanı"),
            Command::CreateComponent => ("Create component", "Bileşen oluştur"),
            Command::Detach => ("Detach from component", "Bileşenden ayır"),
            Command::Boolean(BooleanOp::Union) => ("Union", "Birleştir"),
            Command::Boolean(BooleanOp::Subtract) => ("Subtract", "Çıkar"),
            Command::Boolean(BooleanOp::Intersect) => ("Intersect", "Kesiştir"),
            Command::Boolean(BooleanOp::Exclude) => ("Exclude", "Kesişimi çıkar"),
            Command::Order(Order::ToFront) => ("Bring to front", "En öne getir"),
            Command::Order(Order::Forward) => ("Bring forward", "Öne getir"),
            Command::Order(Order::Backward) => ("Send backward", "Arkaya gönder"),
            Command::Order(Order::ToBack) => ("Send to back", "En arkaya gönder"),
            Command::Align(axis, side) => match (axis, side) {
                (Axis::Horizontal, Side::Start) => ("Align left", "Sola hizala"),
                (Axis::Horizontal, Side::Center) => ("Center horizontally", "Yatay ortala"),
                (Axis::Horizontal, Side::End) => ("Align right", "Sağa hizala"),
                (Axis::Vertical, Side::Start) => ("Align top", "Üste hizala"),
                (Axis::Vertical, Side::Center) => ("Center vertically", "Dikey ortala"),
                (Axis::Vertical, Side::End) => ("Align bottom", "Alta hizala"),
            },
            Command::Distribute(Axis::Horizontal) => ("Distribute horizontally", "Yatay dağıt"),
            Command::Distribute(Axis::Vertical) => ("Distribute vertically", "Dikey dağıt"),
            Command::Nudge(_) => ("Nudge", "Kaydır"),
            Command::ToggleVisible => ("Show or hide", "Göster veya gizle"),
            Command::ToggleLocked => ("Lock or unlock", "Kilitle veya aç"),
            Command::ZoomIn => ("Zoom in", "Yakınlaştır"),
            Command::ZoomOut => ("Zoom out", "Uzaklaştır"),
            Command::ZoomActual => ("100%", "%100"),
            Command::ZoomFit => ("Show everything", "Tümünü göster"),
            Command::ZoomSelection => ("Show selection", "Seçimi göster"),
            Command::ToggleGrid => ("Grid", "Izgara"),
            Command::ToggleRulers => ("Rulers and guides", "Cetvel ve kılavuzlar"),
            Command::ToggleSnapping => ("Snapping", "Yapışma"),
            Command::ToggleInspector => ("Properties panel", "Özellikler paneli"),
            Command::AiSettings => ("AI and MCP…", "Yapay zeka ve MCP…"),
            Command::ToggleMotion => ("Reduce motion", "Hareketi azalt"),
        };
        self.pick(english, turkish)
    }

    pub fn tool(&self, tool: Tool) -> &'static str {
        let (english, turkish) = match tool {
            Tool::Select => ("Select", "Seç"),
            Tool::Rectangle => ("Rectangle", "Dikdörtgen"),
            Tool::Ellipse => ("Ellipse", "Elips"),
            Tool::Polygon => ("Polygon", "Çokgen"),
            Tool::Star => ("Star", "Yıldız"),
            Tool::Line => ("Line", "Çizgi"),
            Tool::Pen => ("Pen", "Kalem"),
            Tool::Text => ("Text", "Metin"),
            Tool::Eyedropper => ("Eyedropper", "Damlalık"),
            Tool::Artboard => ("Artboard", "Çalışma alanı"),
            Tool::Hand => ("Hand", "El"),
        };
        self.pick(english, turkish)
    }

    /// What to do with the active tool.
    pub fn tool_hint(&self, tool: Tool) -> &'static str {
        match tool {
            Tool::Select => self.hint_select,
            Tool::Pen => self.hint_pen,
            Tool::Text => self.hint_text,
            Tool::Hand => self.hint_hand,
            Tool::Eyedropper => self.hint_eyedropper,
            _ => self.hint_shape,
        }
    }

    pub fn state(&self, state: State) -> &'static str {
        let (english, turkish) = match state {
            State::Default => ("Default", "Varsayılan"),
            State::Hover => ("Hover", "Üzerinde"),
            State::Pressed => ("Pressed", "Basılı"),
            State::Disabled => ("Disabled", "Devre dışı"),
            State::Custom(_) => ("Variant", "Çeşit"),
        };
        self.pick(english, turkish)
    }

    /// The name of a component's state, which variants bring along.
    pub fn state_of(&self, state: &ComponentState) -> String {
        let own = state.name.clone().filter(|name| !name.trim().is_empty());
        own.unwrap_or_else(|| self.state(state.state).to_owned())
    }

    pub fn state_in(&self, component: Option<&Arc<Component>>, state: State) -> String {
        let known = component.and_then(|c| c.states.iter().find(|s| s.state == state));
        known.map_or_else(
            || self.state(state).to_owned(),
            |known| self.state_of(known),
        )
    }

    pub fn horizontal_anchor(&self, anchor: Anchor) -> &'static str {
        let (english, turkish) = match anchor {
            Anchor::Start => ("Keep left", "Solda kal"),
            Anchor::Center => ("Keep center", "Ortada kal"),
            Anchor::End => ("Keep right", "Sağda kal"),
            Anchor::Stretch => ("Stretch", "Esnet"),
            Anchor::Scale => ("Scale", "Ölçekle"),
        };
        self.pick(english, turkish)
    }

    pub fn vertical_anchor(&self, anchor: Anchor) -> &'static str {
        match anchor {
            Anchor::Start => self.pick("Keep top", "Üstte kal"),
            Anchor::End => self.pick("Keep bottom", "Altta kal"),
            other => self.horizontal_anchor(other),
        }
    }

    pub fn font_weight(&self, weight: u16) -> &'static str {
        let (english, turkish) = match weight {
            ..150 => ("Thin", "En ince"),
            150..250 => ("Extra light", "Çok ince"),
            250..350 => ("Light", "İnce"),
            350..450 => ("Regular", "Normal"),
            450..550 => ("Medium", "Orta"),
            550..650 => ("Semibold", "Yarı kalın"),
            650..750 => ("Bold", "Kalın"),
            750..850 => ("Extra bold", "Çok kalın"),
            _ => ("Black", "En kalın"),
        };
        self.pick(english, turkish)
    }

    pub fn transition(&self, transition: Transition) -> &'static str {
        let (english, turkish) = match transition {
            Transition::None => ("No transition", "Geçiş yok"),
            Transition::Fade => ("Fade", "Solma"),
            Transition::SlideLeft => ("Slide left", "Sola kayma"),
            Transition::SlideRight => ("Slide right", "Sağa kayma"),
            Transition::SlideUp => ("Slide up", "Yukarı kayma"),
            Transition::SlideDown => ("Slide down", "Aşağı kayma"),
            Transition::AutoAnimate => ("Auto-animate", "Otomatik canlandırma"),
        };
        self.pick(english, turkish)
    }

    pub fn gamepad_button(&self, button: GamepadButton) -> &'static str {
        let (english, turkish) = match button {
            GamepadButton::A => ("A", "A"),
            GamepadButton::B => ("B", "B"),
            GamepadButton::X => ("X", "X"),
            GamepadButton::Y => ("Y", "Y"),
            GamepadButton::Up => ("Up", "Yukarı"),
            GamepadButton::Down => ("Down", "Aşağı"),
            GamepadButton::Left => ("Left", "Sol"),
            GamepadButton::Right => ("Right", "Sağ"),
            GamepadButton::Start => ("Start", "Start"),
            GamepadButton::Back => ("Back", "Back"),
        };
        self.pick(english, turkish)
    }

    pub fn kit(&self, kit: Kit) -> &'static str {
        let (english, turkish) = match kit {
            Kit::GameHud => ("Game HUD", "Oyun HUD'u"),
            Kit::Web => ("Desktop web", "Masaüstü web"),
            Kit::Mobile => ("Mobile app", "Mobil uygulama"),
        };
        self.pick(english, turkish)
    }
}
