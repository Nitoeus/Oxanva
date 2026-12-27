//! Choosing services and adding own ones.

use crate::ai::chat::{AiSettings, Protocol, Provider};

use super::compatible::provider;

#[test]
fn keeps_own_services() {
    let mut settings = AiSettings::default();
    assert_eq!(settings.current().name, "Claude");
    let all = settings.all();
    assert!(
        all.iter().all(|p| p.check().is_ok()),
        "all built-in services are valid"
    );
    assert!(
        all.iter()
            .any(|p| p.name == "Ollama" && p.is_local() && p.has_access())
    );

    settings.provider = "gemini".into();
    settings.set_model(" other ");
    assert_eq!(settings.current().model, "other");
    settings.set_model("");
    assert!(settings.current().model.starts_with("gemini"));

    let own = provider(
        " http://localhost:1234/v1/ ".into(),
        Protocol::ChatCompletions,
    );
    settings.add(&own).unwrap();
    settings.add(&own).unwrap();
    assert_eq!(
        (
            settings.custom[0].id.as_str(),
            settings.custom[1].id.as_str()
        ),
        ("custom-1", "custom-2")
    );
    assert_eq!(settings.current().base_url, "http://localhost:1234/v1");
    let text = serde_json::to_string(&settings).unwrap();
    assert_eq!(serde_json::from_str::<AiSettings>(&text).unwrap(), settings);
    settings.remove_current();
    assert_eq!(
        (settings.custom.len(), settings.current().name.as_str()),
        (1, "Claude")
    );

    let wrong = |change: fn(&mut Provider)| {
        let mut provider = own.clone();
        provider.base_url = "https://example.com/v1".into();
        change(&mut provider);
        AiSettings::default().add(&provider).is_err()
    };
    assert!(!wrong(|_| {}));
    assert!(wrong(|p| p.name.clear()));
    assert!(wrong(|p| p.base_url = "example.com".into()));
    assert!(wrong(|p| p.base_url = "file:///C:/x".into()));
    assert!(
        wrong(|p| p.key_name = "sk-abc123".into()),
        "a key must not be saved"
    );
    assert!(wrong(|p| {
        p.base_url = "http://example.com".into();
        p.key_name = "MY_KEY".into();
    }));
}
