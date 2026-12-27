use super::*;

#[test]
fn text_grows_with_content_and_lines() {
    let short = shape(&TextContent::new("Ab", 20.0), 0.0);
    let long = shape(&TextContent::new("Abcdef", 20.0), 0.0);
    let tall = shape(&TextContent::new("Ab\nAb\nAb", 20.0), 0.0);
    assert!(long.size[0] > short.size[0]);
    assert!((tall.size[1] - 3.0 * short.size[1]).abs() < 0.5);
    assert!(short.outline.is_some());
}

#[test]
fn fixed_width_wraps() {
    let mut content = TextContent::new("one two three four five", 20.0);
    content.auto_size = false;
    let wide = shape(&content, 2000.0);
    let narrow = shape(&content, 60.0);
    assert!(narrow.size[1] > wide.size[1]);
    assert!(narrow.size[0] <= 60.5);
}

#[test]
fn alignment_moves_short_lines() {
    let left_edge = |align| {
        let mut content = TextContent::new("i\nlonger line", 20.0);
        content.align = align;
        let shaped = shape(&content, 0.0);
        let path = shaped.outline.clone().unwrap();
        // The first segment belongs to the short first line.
        path.points()[0].x
    };
    assert!(left_edge(TextAlign::Center) > left_edge(TextAlign::Left) + 5.0);
    assert!(left_edge(TextAlign::Right) > left_edge(TextAlign::Center) + 5.0);
}

#[test]
fn empty_and_turkish_text_work() {
    let empty = shape(&TextContent::new("", 20.0), 0.0);
    assert!(empty.outline.is_none());
    assert!(empty.size[1] > 0.0, "an empty text keeps one line height");
    assert!(
        shape(&TextContent::new("ğüşıöçİ", 20.0), 0.0)
            .outline
            .is_some()
    );
}

#[test]
fn styles_change_the_outline() {
    let plain = TextContent::new("Hello there", 20.0);
    let path = |change: fn(&mut TextContent)| {
        let mut content = plain.clone();
        change(&mut content);
        let shaped = shape(&content, 0.0);
        shaped.outline.clone().unwrap()
    };
    let normal = path(|_| {});
    let italic = path(|content| content.italic = true);
    assert_ne!(normal, italic);
    let upper = path(|content| content.case = crate::model::TextCase::Upper);
    assert!(upper.bounds().width() > normal.bounds().width());
    for lined in [
        path(|content| content.underline = true),
        path(|content| content.strikethrough = true),
    ] {
        assert_eq!(lined.len(), normal.len() + 5, "one more rectangle");
    }
}

#[test]
fn justified_lines_fill_the_box() {
    let mut content = TextContent::new("one two three four five six seven", 20.0);
    content.auto_size = false;
    let right = |content: &TextContent| {
        let shaped = shape(content, 130.0);
        shaped.outline.clone().unwrap().bounds().right()
    };
    let left_aligned = right(&content);
    content.align = TextAlign::Justify;
    assert!(right(&content) > left_aligned.max(126.0));
}

#[test]
fn letter_spacing_is_in_canvas_units() {
    let mut content = TextContent::new("abcd", 20.0);
    let normal = shape(&content, 0.0).size[0];
    content.letter_spacing = 10.0;
    let spaced = shape(&content, 0.0).size[0];
    assert!((spaced - normal - 40.0).abs() < 1.0, "{normal} {spaced}");
}

#[test]
fn letters_have_their_own_look() {
    use crate::model::{Color, LetterLook};
    let plain = TextContent::new("one two\nthree", 20.0);
    let with = |look: LetterLook| {
        let mut content = plain.clone();
        content.restyle(Some(4..7), &look);
        shape(&content, 0.0)
    };
    let normal = shape(&plain, 0.0);
    assert!(normal.colors.is_empty());
    let large = with(LetterLook {
        font_size: Some(40.0),
        ..LetterLook::default()
    });
    // Only the first line grows.
    let growth = large.size[1] - normal.size[1];
    assert!((growth - 20.0 * plain.line_height).abs() < 0.5, "{growth}");
    assert!(large.baseline > normal.baseline && large.size[0] > normal.size[0]);

    let red = Color::rgb(0xFF0000);
    let colored = with(LetterLook {
        color: Some(red),
        ..LetterLook::default()
    });
    assert_eq!(colored.size, normal.size);
    let [(None, rest), (Some(color), word)] = colored.colors.as_slice() else {
        panic!("the letters are not split by color");
    };
    assert_eq!(*color, red);
    assert!(word.bounds().left() > 20.0 && word.bounds().bottom() < 26.0);
    let whole = normal.outline.as_ref().unwrap();
    assert_eq!(rest.len() + word.len(), whole.len());
    assert_eq!(rest.bounds().bottom(), whole.bounds().bottom());

    // The line runs under one word only.
    let lined = with(LetterLook {
        underline: Some(true),
        ..LetterLook::default()
    });
    assert_eq!(lined.outline.as_ref().unwrap().len(), whole.len() + 5);
}

#[test]
fn capitals_that_need_more_bytes_keep_their_look() {
    use crate::model::{LetterLook, TextCase};
    let mut content = TextContent::new("ıß ii ıß", 20.0);
    let look = LetterLook {
        font_weight: Some(700),
        ..LetterLook::default()
    };
    content.restyle(Some(5..7), &look);
    content.case = TextCase::Upper;
    content.turkish = true;
    assert!(shape(&content, 0.0).outline.is_some());
}
