//! How long ago something was.

use std::time::Duration;

use super::{Language, Strings};

impl Strings {
    pub fn ago(&self, age: Duration) -> String {
        let minutes = age.as_secs() / 60;
        let (count, english, turkish) = match minutes {
            0 => return self.pick("just now", "az önce").to_owned(),
            1..60 => (minutes, "minute", "dakika"),
            60..1440 => (minutes / 60, "hour", "saat"),
            _ => (minutes / 1440, "day", "gün"),
        };
        match self.language {
            Language::En if count == 1 => format!("1 {english} ago"),
            Language::En => format!("{count} {english}s ago"),
            Language::Tr => format!("{count} {turkish} önce"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_are_rounded_down() {
        let ago = |language: Language, minutes: u64| {
            let age = Duration::from_secs(minutes * 60);
            language.strings().ago(age)
        };
        assert_eq!(ago(Language::En, 0), "just now");
        assert_eq!(ago(Language::En, 1), "1 minute ago");
        assert_eq!(ago(Language::Tr, 179), "2 saat önce");
        assert_eq!(ago(Language::En, 3000), "2 days ago");
    }
}
