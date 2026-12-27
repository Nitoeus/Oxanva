//! Finding and replacing words in the texts of a project.

use std::ops::Range;
use std::sync::Arc;

use crate::model::{Document, Id, Node, NodeKind};

/// Every item with a text that contains `query`, in the order of the layers.
pub fn find(document: &Document, query: &str, match_case: bool) -> Vec<Id> {
    let mut found = Vec::new();
    for node in document.boards().flat_map(|board| &board.nodes) {
        node.walk(&mut |node| {
            let contains = |text: &str| !matches(text, query, match_case).is_empty();
            if texts(node).into_iter().any(contains) {
                found.push(node.id);
            }
        });
    }
    found
}

/// Replaces the words in the given items. Returns how many there were.
pub fn replace(
    document: &mut Document,
    ids: &[Id],
    query: &str,
    with: &str,
    match_case: bool,
) -> usize {
    let mut count = 0;
    for id in ids {
        let Some(node) = document.node_mut(*id) else {
            continue;
        };
        match &mut node.kind {
            NodeKind::Text(content) => {
                // From the end, so that earlier places stay right. One by one,
                // so that letters around them keep their look.
                for place in matches(&content.text, query, match_case).into_iter().rev() {
                    let mut text = content.text.clone();
                    text.replace_range(place, with);
                    content.set_text(&text);
                    count += 1;
                }
            }
            NodeKind::Instance { overrides, .. } => {
                for text in overrides.iter_mut().filter_map(|o| o.text.as_mut()) {
                    for place in matches(text, query, match_case).into_iter().rev() {
                        text.replace_range(place, with);
                        count += 1;
                    }
                }
            }
            _ => {}
        }
    }
    count
}

/// The texts that belong to the node itself.
fn texts(node: &Node) -> Vec<&str> {
    match &node.kind {
        NodeKind::Text(content) => vec![&content.text],
        NodeKind::Instance { overrides, .. } => {
            let texts = overrides.iter().filter_map(|change| change.text.as_deref());
            texts.collect()
        }
        _ => Vec::new(),
    }
}

/// Where `query` stands in `text`, without overlaps.
fn matches(text: &str, query: &str, match_case: bool) -> Vec<Range<usize>> {
    let same = |a: char, b: char| {
        if match_case {
            a == b
        } else {
            folded(a) == folded(b)
        }
    };
    let query: Vec<char> = query.chars().collect();
    let letters: Vec<(usize, char)> = text.char_indices().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while !query.is_empty() && index + query.len() <= letters.len() {
        let part = &letters[index..index + query.len()];
        if part.iter().zip(&query).all(|((_, a), b)| same(*a, *b)) {
            let end = letters.get(index + query.len());
            found.push(letters[index].0..end.map_or(text.len(), |(at, _)| *at));
            index += query.len();
        } else {
            index += 1;
        }
    }
    found
}

/// One small letter per letter, which keeps places in the text comparable. The
/// Turkish i with and without a dot counts as the same.
fn folded(letter: char) -> char {
    match letter {
        'İ' | 'I' | 'ı' => 'i',
        other => other.to_lowercase().next().unwrap_or(other),
    }
}

/// Finds texts anew only when something has changed.
#[derive(Default)]
pub struct Search {
    known: Option<(Arc<Document>, String, bool)>,
    found: Vec<Id>,
}

impl Search {
    pub fn find(&mut self, document: &Arc<Document>, query: &str, match_case: bool) -> &[Id] {
        let is_known = self.known.as_ref().is_some_and(|(known, text, case)| {
            Arc::ptr_eq(known, document) && text == query && *case == match_case
        });
        if !is_known {
            self.found = find(document, query, match_case);
            self.known = Some((Arc::clone(document), query.to_owned(), match_case));
        }
        &self.found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::rectangles;
    use crate::model::{LetterLook, TextContent};

    #[test]
    fn words_are_found_in_any_case() {
        assert_eq!(matches("Play, PLAY", "play", false), [0..4, 6..10]);
        assert_eq!(matches("Play, PLAY", "PLAY", true).len(), 1);
        assert_eq!(matches("İŞIK ışık", "ışık", false).len(), 2);
        assert_eq!(matches("aaaa", "aa", false).len(), 2);
        assert!(matches("text", "", false).is_empty());
    }

    #[test]
    fn replacing_keeps_the_letters_around() {
        let mut document = rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
        let mut content = TextContent::new("one two one", 10.0);
        let bold = LetterLook {
            font_weight: Some(700),
            ..LetterLook::default()
        };
        content.restyle(Some(4..7), &bold);
        document.node_mut(2).unwrap().kind = NodeKind::Text(content);
        let ids = find(&document, "ONE", false);
        assert_eq!(ids, [2]);
        assert_eq!(replace(&mut document, &ids, "one", "three", false), 2);
        let NodeKind::Text(content) = &document.node(2).unwrap().kind else {
            panic!("expected text");
        };
        assert_eq!(content.text, "three two three");
        assert_eq!((content.spans[0].start, content.spans[0].end), (6, 9));
        assert!(content.has_valid_spans());
    }
}
