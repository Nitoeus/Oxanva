use super::*;

fn bold() -> LetterLook {
    LetterLook {
        font_weight: Some(700),
        ..LetterLook::default()
    }
}

fn red() -> LetterLook {
    LetterLook {
        color: Some(Color::rgb(0xFF0000)),
        ..LetterLook::default()
    }
}

fn ranges(content: &TextContent) -> Vec<(usize, usize)> {
    assert!(content.has_valid_spans());
    content.spans.iter().map(|s| (s.start, s.end)).collect()
}

#[test]
fn looks_overlap_join_and_vanish() {
    let mut content = TextContent::new("one two three", 10.0);
    content.restyle(Some(0..7), &bold());
    content.restyle(Some(4..13), &red());
    assert_eq!(ranges(&content), [(0, 4), (4, 7), (7, 13)]);
    assert_eq!(content.letters_at(5).font_weight, 700);
    assert!(content.letters_at(5).color.is_some());
    assert_eq!(content.letters_at(8).font_weight, 400);
    // The look of the text itself is not worth a span.
    let normal = LetterLook {
        font_weight: Some(400),
        ..LetterLook::default()
    };
    content.restyle(Some(0..7), &normal);
    assert_eq!(ranges(&content), [(4, 13)]);
    content.clear_looks(Some(6..8));
    assert_eq!(ranges(&content), [(4, 6), (8, 13)]);
    content.clear_looks(None);
    assert!(content.spans.is_empty());
}

#[test]
fn a_change_to_the_whole_text_reaches_all_letters() {
    let mut content = TextContent::new("one two", 10.0);
    content.restyle(Some(0..3), &bold());
    content.restyle(Some(2..5), &red());
    content.restyle(None, &bold());
    assert_eq!(content.font_weight, 700);
    assert_eq!(ranges(&content), [(2, 5)], "only the color is left");
}

#[test]
fn typing_keeps_looks_in_place() {
    let typed = |text: &str| {
        let mut content = TextContent::new("ab cd ef", 10.0);
        content.restyle(Some(3..5), &bold());
        content.set_text(text);
        ranges(&content)
    };
    assert_eq!(typed("xab cd ef"), [(4, 6)]);
    assert_eq!(typed("ab cXd ef"), [(3, 6)]);
    assert_eq!(typed("ab cdX ef"), [(3, 6)], "goes on in bold");
    assert_eq!(typed("ab Xcd ef"), [(4, 6)]);
    assert!(typed("ab ef").is_empty());
    assert_eq!(typed("ab d ef"), [(3, 4)]);
    assert_eq!(typed("aXd ef"), [(2, 3)]);
    assert_eq!(typed("ab cğğ"), [(3, 8)]);
    assert!(typed("").is_empty());
    let mut content = TextContent::new("ab", 10.0);
    content.restyle(Some(0..2), &bold());
    content.set_text("xab");
    assert_eq!(ranges(&content), [(0, 3)]);
}

#[test]
fn broken_ranges_are_safe() {
    let mut content = TextContent::new("ığ", 10.0);
    content.restyle(Some(1..99), &bold());
    assert_eq!(ranges(&content), [(0, 4)]);
    let reversed = Range { start: 4, end: 1 };
    content.restyle(Some(reversed), &red());
    assert_eq!(ranges(&content), [(0, 4)]);
    content.spans[0].end = 3;
    assert!(!content.has_valid_spans());
}

#[test]
fn old_files_open_and_plain_looks_stay_out_of_new_ones() {
    let plain = TextContent::new("one", 10.0);
    let mut value = serde_json::to_value(&plain).unwrap();
    assert!(value.get("spans").is_none());
    let read: TextContent = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(read, plain);
    let mut styled = plain;
    styled.restyle(Some(1..2), &red());
    value = serde_json::to_value(&styled).unwrap();
    assert_eq!(value["spans"][0]["look"].as_object().unwrap().len(), 1);
    let read: TextContent = serde_json::from_value(value).unwrap();
    assert_eq!(read, styled);
}
