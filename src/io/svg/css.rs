//! Style sheets inside SVG files, as far as drawing programs use them: rules
//! for element names, classes and ids.

use super::xml::Element;

pub struct Sheet<'a> {
    /// Sorted, so that later rules win.
    rules: Vec<Rule<'a>>,
}

struct Rule<'a> {
    name: Option<&'a str>,
    id: Option<&'a str>,
    classes: Vec<&'a str>,
    declarations: Vec<(&'a str, &'a str)>,
}

/// What is set on one element, from the weakest to the strongest source.
pub struct Declared<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Declared<'a> {
    pub fn get(&self, name: &str) -> Option<&'a str> {
        let found = self.0.iter().rfind(|(known, _)| *known == name);
        found.map(|(_, value)| *value)
    }
}

pub fn without_comments(css: &str) -> String {
    let mut result = String::with_capacity(css.len());
    let mut rest = css;
    while let Some((before, after)) = rest.split_once("/*") {
        result += before;
        rest = after.split_once("*/").map_or("", |(_, rest)| rest);
    }
    result + rest
}

fn declarations(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split(';').filter_map(|part| {
        let (name, value) = part.split_once(':')?;
        let value = value.trim();
        let value = value.strip_suffix("!important").unwrap_or(value);
        Some((name.trim(), value.trim_end()))
    })
}

impl<'a> Sheet<'a> {
    /// Also returns whether every rule was understood.
    pub fn parse(css: &'a str) -> (Self, bool) {
        let mut rules = Vec::new();
        let mut is_complete = true;
        let mut rest = css.trim_start();
        while !rest.is_empty() {
            if rest.starts_with('@') {
                rest = after_at_rule(rest).trim_start();
                continue;
            }
            let Some((selectors, after)) = rest.split_once('{') else {
                break;
            };
            let (body, after) = after.split_once('}').unwrap_or((after, ""));
            for selector in selectors.split(',') {
                match Rule::new(selector.trim(), body) {
                    Some(rule) => rules.push(rule),
                    None => is_complete = false,
                }
            }
            rest = after.trim_start();
        }
        rules.sort_by_key(|rule| (rule.id.is_some(), rule.classes.len(), rule.name.is_some()));
        (Self { rules }, is_complete)
    }

    pub fn declared(&self, element: &'a Element) -> Declared<'a> {
        let attributes = element.attributes.iter();
        let mut all: Vec<_> = attributes
            .map(|(name, value)| (&**name, &**value))
            .collect();
        if !self.rules.is_empty() {
            let classes = element.attribute("class").unwrap_or_default();
            let classes: Vec<&str> = classes.split_whitespace().collect();
            let id = element.attribute("id");
            let matching = self.rules.iter().filter(|rule| {
                rule.name.is_none_or(|name| name == element.name)
                    && rule.id.is_none_or(|wanted| id == Some(wanted))
                    && rule.classes.iter().all(|class| classes.contains(class))
            });
            all.extend(matching.flat_map(|rule| &rule.declarations));
        }
        all.extend(declarations(element.attribute("style").unwrap_or_default()));
        Declared(all)
    }
}

impl<'a> Rule<'a> {
    /// `None` for selectors that depend on more than the element itself.
    fn new(selector: &'a str, body: &'a str) -> Option<Self> {
        let is_simple = |c: char| c.is_alphanumeric() || matches!(c, '.' | '#' | '-' | '_' | '*');
        if selector.is_empty() || !selector.chars().all(is_simple) {
            return None;
        }
        let mut rule = Self {
            name: None,
            id: None,
            classes: Vec::new(),
            declarations: declarations(body).collect(),
        };
        let end = selector.find(['.', '#']).unwrap_or(selector.len());
        let (name, mut rest) = selector.split_at(end);
        rule.name = Some(name).filter(|name| !name.is_empty() && *name != "*");
        while let Some(mark) = rest.chars().next() {
            let end = rest[1..].find(['.', '#']).map_or(rest.len(), |at| at + 1);
            let word = &rest[1..end];
            if mark == '#' {
                rule.id = Some(word);
            } else {
                rule.classes.push(word);
            }
            rest = &rest[end..];
        }
        Some(rule)
    }
}

/// Skips fonts, media queries and imports.
fn after_at_rule(css: &str) -> &str {
    let mut depth = 0_usize;
    for (at, c) in css.char_indices() {
        match c {
            ';' if depth == 0 => return &css[at + 1..],
            '{' => depth += 1,
            '}' if depth <= 1 => return &css[at + 1..],
            '}' => depth -= 1,
            _ => {}
        }
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::svg::xml;

    #[test]
    fn stronger_rules_win() {
        let css = without_comments(
            "@import url(a.css); @media print { .a { fill: red } } /* .a{fill:tan} */
            #one{fill:blue} .a, path { fill : green !important; stroke:red } rect.a{stroke:tan}
            *{color:red}",
        );
        let (sheet, is_complete) = Sheet::parse(&css);
        assert!(is_complete);
        let text = r#"<g><path class="b a" fill="gray"/><path id="one" class="a"/>
            <rect class="a" style="fill:none;"/><text fill="gray"/></g>"#;
        let root = xml::parse(text).unwrap();
        let found: Vec<_> = root
            .elements()
            .map(|element| {
                let declared = sheet.declared(element);
                (declared.get("fill"), declared.get("stroke"))
            })
            .collect();
        let expected = [
            (Some("green"), Some("red")),
            (Some("blue"), Some("red")),
            (Some("none"), Some("tan")),
            (Some("gray"), None),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn unknown_selectors_are_reported() {
        for css in ["g path{fill:red}", "a:hover{fill:red}", "[x]{fill:red}"] {
            assert!(!Sheet::parse(css).1, "{css}");
        }
        assert!(Sheet::parse("").1 && Sheet::parse("a{").1 && Sheet::parse("@x{").1);
    }
}
