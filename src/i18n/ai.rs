//! Texts of the assistant and its settings.

use super::{Language, Strings};

/// Defines every text in English and Turkish next to each other.
macro_rules! texts {
    ($($name:ident: $english:literal, $turkish:literal;)*) => {
        pub struct AiTexts {
            $(pub $name: &'static str,)*
        }

        static ENGLISH: AiTexts = AiTexts { $($name: $english,)* };
        static TURKISH: AiTexts = AiTexts { $($name: $turkish,)* };

        #[cfg(test)]
        const ALL: &[(&str, &str, &str)] = &[$((stringify!($name), $english, $turkish)),*];
    };
}

texts! {
    tab: "Assistant", "Asistan";
    title: "Connect an AI", "Yapay zekayı bağla";
    question: "How do you want to use it?", "Nasıl kullanmak istiyorsun?";
    own_program: "With my own program", "Kendi programımla";
    own_program_hint: "Claude Code, Codex, Cursor… No key needed",
        "Claude Code, Codex, Cursor… Anahtar gerekmez";
    in_app: "Chat in Oxanva", "Oxanva içinde sohbet";
    in_app_hint: "With an API key or a model on this computer",
        "API anahtarı veya bu bilgisayardaki bir modelle";
    ready: "Ready", "Hazır";
    working: "Working", "Çalışıyor";
    needs_key: "Key missing", "Anahtar gerekli";
    needs_model: "Model missing", "Model gerekli";
    steps: "What was done", "Yapılanlar";
    undo_answer: "Undo", "Geri al";
    show_changes: "Show", "Göster";
    selected: "Selected: {name}", "Seçili: {name}";
    connected_one: "{name} connected", "{name} bağlı";
    connected_many: "{count} AI programs", "{count} yapay zeka bağlı";
    found: "Found on this computer", "Bu bilgisayarda bulundu";
    not_found: "Not found: {count}", "Bulunamayan: {count}";
    restart_hint: "Restart the program after connecting it.",
        "Bağladıktan sonra o programı yeniden başlat.";
    settings: "AI settings", "Yapay zeka ayarları";
    new_chat: "New chat", "Yeni sohbet";
    send: "Send", "Gönder";
    stop: "Stop", "Durdur";
    hint: "What should I design?", "Ne tasarlayayım?";
    intro: "Describe a screen. It is built from normal layers that you can change by hand.",
        "Bir ekran tarif et. Elle değiştirebileceğin normal katmanlardan kurulur.";
    example_login: "Design a mobile login screen", "Mobil giriş ekranı tasarla";
    example_menu: "Make a main menu for a game", "Oyun için ana menü yap";
    example_links: "Connect the screens to a prototype", "Ekranları birbirine bağla";
    setup: "One step left", "Bir adım kaldı";
    add_key: "Add key", "Anahtar ekle";
    pick_model: "Choose a model", "Model seç";
    need_model: "{name} needs a model.", "{name} için bir model gerekiyor.";
    or_program: "Or without a key, with an AI program you already use:",
        "Ya da anahtarsız, zaten kullandığın yapay zeka programıyla:";
    connect_program: "Connect a program", "Program bağla";
    switched: "{name} answers now. It sees the project, but not the earlier messages.",
        "Artık {name} cevaplıyor. Projeyi görür ama önceki mesajları görmez.";
    provider: "AI service", "Yapay zeka servisi";
    model: "AI model", "Yapay zeka modeli";
    model_hint: "Name of the model", "Modelin adı";
    show_models: "Show available models", "Kullanılabilir modelleri göster";
    sent: "Your messages, the design and previews are sent to {host}.",
        "Mesajların, tasarım ve önizlemeler {host} adresine gönderilir.";
    sent_local: "Runs on this computer.", "Bu bilgisayarda çalışır.";
    key: "API key", "API anahtarı";
    key_found: "Key found", "Anahtar bulundu";
    key_missing: "Write your key after {key}= and save the file.",
        "Anahtarını {key}= yazısından sonra yaz ve dosyayı kaydet.";
    key_hint: "Billed by the service, separately from subscriptions. The file is not encrypted.",
        "Ücreti servis alır, aboneliklerden ayrıdır. Dosya şifreli değildir.";
    open_keys: "Open key file", "Anahtar dosyasını aç";
    add_provider: "Add another AI", "Başka yapay zeka ekle";
    add_provider_hint:
        "Works with every service that has an OpenAI-compatible address and supports tools.",
        "OpenAI uyumlu adresi olan ve araç kullanımını destekleyen her servisle çalışır.";
    remove_provider: "Remove this AI", "Bu yapay zekayı kaldır";
    name: "Name", "Ad";
    address: "Address", "Adres";
    key_name: "Key variable", "Anahtar adı";
    key_name_hint: "MY_API_KEY, empty if not needed", "MY_API_KEY, gerekmiyorsa boş";
    add: "Add", "Ekle";
    live: "Let AI programs edit the open project",
        "Yapay zeka programları açık projeyi düzenleyebilsin";
    live_hint: "Works through MCP on this computer only.",
        "MCP üzerinden, yalnızca bu bilgisayarda çalışır.";
    connect: "Connect", "Bağla";
    disconnect: "Disconnect", "Bağlantıyı kes";
    connected: "Connected", "Bağlı";
    elsewhere: "Uses another copy", "Başka kopyaya bağlı";
    unreadable: "Not possible", "Yapılamıyor";
    restart_program: "Done. Restart the program to apply it.",
        "Tamam. Geçerli olması için o programı yeniden başlat.";
    other_program: "Another program?", "Başka bir program mı?";
    other_program_hint:
        "Paste this entry into the MCP settings of any program that supports local servers.",
        "Bu kaydı, yerel sunucu destekleyen herhangi bir programın MCP ayarlarına yapıştır.";
    copy_entry: "Copy MCP entry", "MCP kaydını kopyala";
    copied: "Copied", "Kopyalandı";
}

impl Strings {
    pub fn ai(&self) -> &'static AiTexts {
        match self.language {
            Language::En => &ENGLISH,
            Language::Tr => &TURKISH,
        }
    }

    /// What the assistant is doing with a tool, or what it did.
    pub fn ai_tool(&self, tool: &str, is_done: bool) -> &'static str {
        let [doing, done] = match tool {
            "get_document" => [
                ("Looking at the project", "Projeye bakıyor"),
                ("Looked at the project", "Projeye baktı"),
            ],
            "get_nodes" => [
                ("Looking at layers", "Katmanlara bakıyor"),
                ("Looked at layers", "Katmanlara baktı"),
            ],
            "render_preview" => [
                ("Checking the result", "Sonucu kontrol ediyor"),
                ("Checked the result", "Sonucu kontrol etti"),
            ],
            "add_artboards" => [
                ("Adding artboards", "Çalışma alanı ekliyor"),
                ("Added artboards", "Çalışma alanı ekledi"),
            ],
            "update_artboards" => [
                ("Changing artboards", "Çalışma alanlarını değiştiriyor"),
                ("Changed artboards", "Çalışma alanlarını değiştirdi"),
            ],
            "add_nodes" => [
                ("Adding layers", "Katman ekliyor"),
                ("Added layers", "Katman ekledi"),
            ],
            "update_nodes" => [
                ("Changing layers", "Katmanları değiştiriyor"),
                ("Changed layers", "Katmanları değiştirdi"),
            ],
            "delete_items" => [("Deleting", "Siliyor"), ("Deleted something", "Sildi")],
            "duplicate" => [
                ("Duplicating", "Çoğaltıyor"),
                ("Duplicated something", "Çoğalttı"),
            ],
            "group_nodes" => [("Grouping", "Grupluyor"), ("Grouped layers", "Grupladı")],
            "ungroup" => [
                ("Ungrouping", "Grubu çözüyor"),
                ("Ungrouped layers", "Grubu çözdü"),
            ],
            "create_component" => [
                ("Creating a component", "Bileşen oluşturuyor"),
                ("Created a component", "Bileşen oluşturdu"),
            ],
            "add_component_state" => [
                ("Adding a state", "Durum ekliyor"),
                ("Added a state", "Durum ekledi"),
            ],
            "set_colors" => [
                ("Changing colors", "Renkleri değiştiriyor"),
                ("Changed colors", "Renkleri değiştirdi"),
            ],
            "add_links" => [
                ("Connecting screens", "Ekranları bağlıyor"),
                ("Connected screens", "Ekranları bağladı"),
            ],
            "undo" => [
                ("Undoing", "Geri alıyor"),
                ("Undid a step", "Bir adımı geri aldı"),
            ],
            _ => [
                ("Working", "Çalışıyor"),
                ("Finished a step", "Bir adımı bitirdi"),
            ],
        };
        let (english, turkish) = if is_done { done } else { doing };
        self.pick(english, turkish)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::tools::{definitions, is_offered};

    #[test]
    fn every_text_is_translated() {
        for (name, english, turkish) in ALL {
            assert!(!english.is_empty() && !turkish.is_empty(), "{name}");
            assert_ne!(english, turkish, "{name}");
            for place in ["{name}", "{key}", "{host}", "{count}"] {
                assert_eq!(english.contains(place), turkish.contains(place), "{name}");
            }
        }
    }

    #[test]
    fn every_tool_has_a_name() {
        let strings = Language::En.strings();
        for tool in definitions() {
            if is_offered(tool.name) {
                assert_ne!(
                    strings.ai_tool(tool.name, false),
                    "Working",
                    "{}",
                    tool.name
                );
            }
        }
    }
}
