//! Looks that follow a named style of the document.

use std::sync::Arc;

use crate::model::{Document, Fill, Id, Node, NodeKind, Paint};

/// Brings every item in line with the styles that it uses. Links to deleted
/// styles are dropped and the look stays. Runs after every edit.
pub fn resolve(document: &mut Document) {
    let mut boards = Vec::new();
    for board in document.boards() {
        if let Some(nodes) = resolve_nodes(document, &board.nodes) {
            boards.push((board.id, nodes));
        }
    }
    for (id, nodes) in boards {
        if let Some(board) = document.board_mut(id) {
            board.nodes = nodes;
        }
    }
}

/// Returns `None` when nothing changed, so untouched nodes stay shared.
fn resolve_nodes(document: &Document, nodes: &[Arc<Node>]) -> Option<Vec<Arc<Node>>> {
    let mut result: Option<Vec<Arc<Node>>> = None;
    for (index, node) in nodes.iter().enumerate() {
        let children = resolve_nodes(document, node.children());
        if children.is_none() && !uses_style(node) {
            continue;
        }
        let mut changed = Node::clone(node);
        if let (Some(new), NodeKind::Group { children, .. }) = (children, &mut changed.kind) {
            *children = new;
        }
        resolve_node(document, &mut changed);
        if changed != **node {
            result.get_or_insert_with(|| nodes.to_vec())[index] = Arc::new(changed);
        }
    }
    result
}

fn uses_style(node: &Node) -> bool {
    let strokes = node.strokes.iter().map(|stroke| &stroke.fill);
    let mut fills = node.fills.iter().chain(strokes);
    node.effect_style.is_some()
        || fills.any(|fill| fill.style.is_some())
        || match &node.kind {
            NodeKind::Text(content) => {
                let mut spans = content.spans.iter();
                content.style.is_some() || spans.any(|span| span.look.color_style.is_some())
            }
            _ => false,
        }
}

fn resolve_node(document: &Document, node: &mut Node) {
    let strokes = node.strokes.iter_mut().map(|stroke| &mut stroke.fill);
    for fill in node.fills.iter_mut().chain(strokes) {
        resolve_fill(document, fill);
    }
    if let Some(id) = node.effect_style {
        match document.effect_styles.iter().find(|style| style.id == id) {
            Some(style) => node.effects.clone_from(&style.effects),
            None => node.effect_style = None,
        }
    }
    let NodeKind::Text(content) = &mut node.kind else {
        return;
    };
    for look in content.spans.iter_mut().map(|span| &mut span.look) {
        if let Some(id) = look.color_style {
            match document.colors.iter().find(|color| color.id == id) {
                Some(named) => look.color = Some(named.color),
                None => look.color_style = None,
            }
        }
    }
    if let Some(id) = content.style {
        match document.text_styles.iter().find(|style| style.id == id) {
            Some(style) => *content = content.with_style(&style.style),
            None => content.style = None,
        }
    }
}

fn resolve_fill(document: &Document, fill: &mut Fill) {
    let Some(id) = fill.style else {
        return;
    };
    match document.colors.iter().find(|color| color.id == id) {
        Some(named) => fill.paint = Paint::Solid(named.color),
        None => fill.style = None,
    }
}

/// How many items use a style.
pub fn count_users(document: &Document, id: Id) -> usize {
    let mut count = 0;
    for node in document.boards().flat_map(|board| &board.nodes) {
        node.walk(&mut |node| {
            let strokes = node.strokes.iter().map(|stroke| &stroke.fill);
            let mut fills = node.fills.iter().chain(strokes);
            let text = match &node.kind {
                NodeKind::Text(content) => {
                    let mut spans = content.spans.iter();
                    content.style == Some(id) || spans.any(|span| span.look.color_style == Some(id))
                }
                _ => false,
            };
            let uses =
                node.effect_style == Some(id) || text || fills.any(|fill| fill.style == Some(id));
            count += usize::from(uses);
        });
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Color, Effect, EffectKind, LetterLook, NamedColor, NamedEffects, NamedTextStyle,
        TextContent, fixtures::rectangles,
    };
    use crate::ops::group;

    /// Two rectangles in a group; the second one uses every kind of style.
    fn styled() -> Document {
        let mut document = rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
        document.colors.push(NamedColor {
            id: 100,
            name: "Main".to_owned(),
            color: Color::BLACK,
        });
        document.text_styles.push(NamedTextStyle {
            id: 101,
            name: "Title".to_owned(),
            style: TextContent::new("", 40.0),
        });
        document.effect_styles.push(NamedEffects {
            id: 102,
            name: "Raised".to_owned(),
            effects: vec![Effect::new(EffectKind::DropShadow)],
        });
        let node = document.node_mut(3).unwrap();
        let mut content = TextContent::new("Play", 10.0);
        content.style = Some(101);
        node.kind = NodeKind::Text(content);
        node.fills[0].style = Some(100);
        if let NodeKind::Text(content) = &mut node.kind {
            let linked = LetterLook {
                color: Some(Color::BLACK),
                color_style: Some(100),
                ..LetterLook::default()
            };
            content.restyle(Some(0..2), &linked);
        }
        node.effect_style = Some(102);
        group::group(&mut document, &[2, 3]).unwrap();
        resolve(&mut document);
        document
    }

    #[test]
    fn items_follow_their_styles() {
        let mut document = styled();
        assert_eq!(count_users(&document, 100), 1);
        let untouched = Arc::clone(document.node(2).unwrap());
        document.colors[0].color = Color::WHITE;
        document.text_styles[0].style.italic = true;
        document.effect_styles[0].effects.clear();
        resolve(&mut document);
        let node = document.node(3).unwrap();
        assert_eq!(node.fills[0].paint, Paint::Solid(Color::WHITE));
        assert!(node.effects.is_empty());
        let NodeKind::Text(content) = &node.kind else {
            panic!("expected text");
        };
        assert!(content.italic && content.text == "Play" && content.font_size == 40.0);
        assert_eq!(content.spans[0].look.color, Some(Color::WHITE));
        assert!(Arc::ptr_eq(&untouched, document.node(2).unwrap()));
    }

    #[test]
    fn deleting_a_style_keeps_the_look() {
        let mut document = styled();
        document.colors.clear();
        document.text_styles.clear();
        document.effect_styles.clear();
        resolve(&mut document);
        let node = document.node(3).unwrap();
        assert!(!uses_style(node));
        assert_eq!(node.fills[0].paint, Paint::Solid(Color::BLACK));
        assert_eq!(node.effects.len(), 1);
    }
}
