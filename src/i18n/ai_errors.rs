//! Problems with the assistant in Turkish. The code reports them in English.

use super::{Language, Strings};

const TURKISH: &[(&str, &str)] = &[
    ("Claude declined this request", "Claude bu isteği reddetti"),
    (
        "no Claude API sign-in found",
        "Claude API oturumu bulunamadı",
    ),
    ("could not use the API key", "API anahtarı kullanılamadı"),
    (
        "the AI declined this request",
        "Yapay zeka bu isteği reddetti",
    ),
    (
        "the AI did not accept the key",
        "Yapay zeka anahtarı kabul etmedi",
    ),
    (
        "the AI is busy or your limit is used up",
        "Yapay zeka meşgul veya limitin doldu",
    ),
    ("the AI reported an error", "Yapay zeka hata bildirdi"),
    (
        "the AI sent an unexpected answer",
        "Yapay zeka beklenmeyen bir cevap gönderdi",
    ),
    (
        "the AI sent an empty answer",
        "Yapay zeka boş cevap gönderdi",
    ),
    (
        "the AI lists no models",
        "Yapay zeka model listesi vermiyor",
    ),
    ("could not reach the AI", "Yapay zekaya ulaşılamadı"),
    ("could not start the connection", "Bağlantı başlatılamadı"),
    ("the API key is missing", "API anahtarı eksik"),
    ("choose a model first", "Önce bir model seç"),
    ("the AI needs a name", "Yapay zekaya bir ad ver"),
    ("the address is not valid", "Adres geçerli değil"),
    (
        "the address must start with http:// or https://",
        "Adres http:// veya https:// ile başlamalı",
    ),
    (
        "enter the name of the variable such as MY_API_KEY, not the key itself",
        "Anahtarın kendisini değil, MY_API_KEY gibi bir ad yaz",
    ),
    (
        "a key is only sent over https or to this computer",
        "Anahtar yalnızca https ile veya bu bilgisayara gönderilir",
    ),
    ("could not read the key file", "Anahtar dosyası okunamadı"),
    ("could not open the key file", "Anahtar dosyası açılamadı"),
    (
        "the settings of this program have an unknown format",
        "Bu programın ayarları bilinmeyen bir biçimde",
    ),
    (
        "the settings of this program cannot be changed automatically",
        "Bu programın ayarları otomatik değiştirilemiyor",
    ),
    (
        "could not read the settings of this program",
        "Bu programın ayarları okunamadı",
    ),
    ("could not make a backup", "Yedek alınamadı"),
    (
        "could not find the program file",
        "Program dosyası bulunamadı",
    ),
    ("could not write", "Yazılamadı"),
    ("the MCP server did not start", "MCP sunucusu başlatılamadı"),
    (
        "the MCP server did not answer in time",
        "MCP sunucusu zamanında cevap vermedi",
    ),
    (
        "the MCP server reported an error",
        "MCP sunucusu hata bildirdi",
    ),
    (
        "the MCP server sent an unexpected answer",
        "MCP sunucusu beklenmeyen bir cevap gönderdi",
    ),
    (
        "the MCP server offers no tools",
        "MCP sunucusu araç sunmuyor",
    ),
    (
        "the MCP server ended",
        "MCP sunucusu beklenmedik şekilde kapandı",
    ),
    ("the project did not answer", "Proje cevap vermedi"),
    (
        "the test did not reach this window. If another window of Oxanva is open, use the button to choose this one",
        "Sunucu çalışıyor ama bu pencereye ulaşmadı. Başka bir Oxanva penceresi açıksa düğmeyle bu pencereyi seç",
    ),
    (
        "the answer became too long; ask for a smaller step",
        "Cevap çok uzadı; daha küçük bir adım iste",
    ),
    ("the answer stopped early", "Cevap yarıda kaldı"),
    ("could not start the chat", "Sohbet başlatılamadı"),
    ("the chat has ended", "Sohbet sona erdi"),
    (
        "live connection",
        "Yapay zeka programları için bağlantı açılamadı",
    ),
];

impl Strings {
    /// A problem as it is shown to the user. Details behind a colon come from
    /// the system and stay as they are.
    pub fn ai_error(&self, message: &str) -> String {
        if self.language == Language::Tr {
            if message.starts_with("stopped after") {
                return "Çok adım sürdü, durdum. Sürdürmek için \"devam et\" yaz".to_owned();
            }
            for (english, turkish) in TURKISH {
                let details = message.strip_prefix(english);
                let details =
                    details.filter(|rest| rest.is_empty() || rest.starts_with([':', ' ']));
                if let Some(details) = details {
                    return format!("{turkish}{details}");
                }
            }
        }
        // Starts like a sentence when shown on its own.
        let mut letters = message.chars();
        let first = letters.next().map(|letter| letter.to_uppercase());
        first.into_iter().flatten().chain(letters).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_are_translated_with_their_details() {
        let [english, turkish] = Language::ALL.map(Language::strings);
        let missing = "the API key is missing: GEMINI_API_KEY";
        assert_eq!(
            english.ai_error(missing),
            "The API key is missing: GEMINI_API_KEY"
        );
        assert_eq!(
            turkish.ai_error(missing),
            "API anahtarı eksik: GEMINI_API_KEY"
        );
        assert_eq!(turkish.ai_error("something new"), "Something new");
    }
}
