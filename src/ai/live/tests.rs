use serde_json::json;

use super::entry::WATCH;
use super::*;
use crate::io::TestFolder;

#[test]
fn a_program_works_in_the_open_window() {
    let folder = TestFolder::new("live");
    let file = folder.0.join(FILE);
    let args = json!({ "artboards": [{ "name": "Home", "width": 100, "height": 50 }] });
    assert!(
        call_at(&file, "cursor", "get_document", &json!({})).is_none(),
        "nothing is open"
    );

    let toolbox = Toolbox::in_memory();
    let activity = Activity::new(|| {});
    let server = LiveServer::start_at(toolbox.clone(), activity.clone(), file.clone()).unwrap();
    let call = |tool: &str, args: &Value| call_at(&file, "cursor", tool, args).unwrap();
    call(HELLO, &Value::Null).unwrap();
    assert_eq!(activity.active(), ["cursor"]);
    assert!(activity.last().is_none(), "a greeting is no step");
    call("add_artboards", &args).unwrap();
    assert_eq!(toolbox.document().artboards[0].name, "Home");
    let picture = call("render_preview", &json!({})).unwrap().png.unwrap();
    assert!(picture.starts_with(b"\x89PNG"));
    let saving = json!({ "path": folder.0.join("x.rxd") });
    assert!(
        call("save_project", &saving)
            .unwrap_err()
            .contains("only the user")
    );
    let last = activity.last().unwrap();
    assert_eq!(
        (last.tool.as_str(), last.outcome),
        ("save_project", Outcome::Failed)
    );

    let mut endpoint = read_endpoint(&file).unwrap();
    endpoint.token.push('x');
    let real = std::fs::read(&file).unwrap();
    std::fs::write(&file, serde_json::to_vec(&endpoint).unwrap()).unwrap();
    assert_eq!(call("undo", &json!({})), Err("wrong token".into()));
    std::fs::write(&file, real).unwrap();
    drop(server);
    assert!(!file.exists());
}

#[test]
fn windows_take_over_from_each_other() {
    let folder = TestFolder::new("live-windows");
    let file = folder.0.join(FILE);
    let open = || {
        let (toolbox, activity) = (Toolbox::in_memory(), Activity::new(|| {}));
        LiveServer::start_at(toolbox, activity, file.clone()).unwrap()
    };
    let first = open();
    assert!(first.is_current());
    let second = open();
    assert!(!first.is_current() && second.is_current());
    first.claim().unwrap();
    assert!(first.is_current() && !second.is_current());

    // The second one is found again after the first one is gone.
    drop(first);
    let end = std::time::Instant::now() + 3 * WATCH;
    while !second.is_current() {
        assert!(std::time::Instant::now() < end, "nobody took over");
        std::thread::sleep(Duration::from_millis(50));
    }
}
