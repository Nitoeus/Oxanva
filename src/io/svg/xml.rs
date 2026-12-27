//! A small XML reader: elements, attributes, text and simple entities.

use std::borrow::Cow;
use std::collections::HashMap;

/// Deeper files are most likely made to cause trouble.
const MAX_DEPTH: usize = 200;

#[derive(Debug, Default, PartialEq)]
pub struct Element {
    /// Without a namespace prefix.
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Child>,
}

#[derive(Debug, PartialEq)]
pub enum Child {
    Element(Element),
    Text(String),
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        attributes.find(|(known, _)| known == name).map(|a| &*a.1)
    }

    pub fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(|child| match child {
            Child::Element(element) => Some(element),
            Child::Text(_) => None,
        })
    }

    /// The text directly inside the element.
    pub fn text(&self) -> String {
        let text = |child: &Child| match child {
            Child::Text(text) => Some(text.clone()),
            Child::Element(_) => None,
        };
        self.children.iter().filter_map(text).collect()
    }
}

/// Reads a document and returns its outermost element.
pub fn parse(text: &str) -> Result<Element, String> {
    let mut reader = Reader {
        rest: text.trim_start_matches('\u{feff}'),
        entities: HashMap::new(),
    };
    let mut open: Vec<Element> = Vec::new();
    while !reader.rest.is_empty() {
        let Some(start) = reader.rest.find('<') else {
            break;
        };
        let text = &reader.rest[..start];
        if let Some(parent) = open.last_mut()
            && !text.is_empty()
        {
            let text = reader.decode(text).into_owned();
            parent.children.push(Child::Text(text));
        }
        reader.rest = &reader.rest[start..];
        if reader.skip("<!--") {
            reader.until("-->")?;
        } else if reader.skip("<![CDATA[") {
            let text = reader.until("]]>")?.to_owned();
            if let Some(parent) = open.last_mut() {
                parent.children.push(Child::Text(text));
            }
        } else if reader.skip("<?") {
            reader.until("?>")?;
        } else if reader.skip("<!") {
            reader.document_type()?;
        } else {
            let done = if reader.skip("</") {
                let name = local(reader.until(">")?.trim()).to_owned();
                let element = open.pop().ok_or("an end tag has no start")?;
                if element.name != name {
                    return Err(format!("<{}> ends with </{name}>", element.name));
                }
                element
            } else {
                let (element, is_empty) = reader.tag()?;
                if !is_empty {
                    open.push(element);
                    if open.len() > MAX_DEPTH {
                        return Err("the elements are nested too deeply".to_owned());
                    }
                    continue;
                }
                element
            };
            match open.last_mut() {
                Some(parent) => parent.children.push(Child::Element(done)),
                None => return Ok(done),
            }
        }
    }
    Err("the file ends too early".to_owned())
}

struct Reader<'a> {
    rest: &'a str,
    entities: HashMap<&'a str, &'a str>,
}

/// Prefixes such as `svg:` and `xlink:` make no difference here.
fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, name)| name)
}

impl<'a> Reader<'a> {
    fn skip(&mut self, start: &str) -> bool {
        let rest = self.rest.strip_prefix(start);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn until(&mut self, end: &str) -> Result<&'a str, String> {
        let found = self.rest.split_once(end);
        let (text, rest) = found.ok_or_else(|| format!("{end} is missing"))?;
        self.rest = rest;
        Ok(text)
    }

    fn word(&mut self) -> &'a str {
        let is_end = |c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/');
        let end = self.rest.find(is_end).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }

    fn quoted(&mut self) -> Result<&'a str, String> {
        self.rest = self.rest.trim_start();
        for quote in ["\"", "'"] {
            if self.skip(quote) {
                return self.until(quote);
            }
        }
        Err("a value has no quotes".to_owned())
    }

    /// Reads a start tag, and whether the element ends with it.
    fn tag(&mut self) -> Result<(Element, bool), String> {
        self.skip("<");
        let name = local(self.word()).to_owned();
        if name.is_empty() {
            return Err("an element has no name".to_owned());
        }
        let mut element = Element {
            name,
            ..Element::default()
        };
        loop {
            self.rest = self.rest.trim_start();
            if self.skip("/>") {
                return Ok((element, true));
            }
            if self.skip(">") {
                return Ok((element, false));
            }
            let name = self.word();
            self.rest = self.rest.trim_start();
            if name.is_empty() || !self.skip("=") {
                return Err(format!("<{}> has a broken attribute", element.name));
            }
            let value = self.quoted()?;
            let value = self.decode(value).into_owned();
            // `xml:id` and the like must not replace the real ones.
            let short = local(name);
            let mut known = element.attributes.iter_mut();
            match known.find(|(known, _)| known == short) {
                Some(known) if short == name => known.1 = value,
                Some(_) => {}
                None => element.attributes.push((short.to_owned(), value)),
            }
        }
    }

    /// Drawing programs define short names for long addresses here.
    fn document_type(&mut self) -> Result<(), String> {
        let end = self.rest.find(['[', '>']).ok_or("> is missing")?;
        let has_entities = self.rest[end..].starts_with('[');
        self.rest = &self.rest[end + 1..];
        if !has_entities {
            return Ok(());
        }
        loop {
            self.rest = self.rest.trim_start();
            if self.skip("]") {
                self.until(">")?;
                return Ok(());
            }
            if self.skip("<!ENTITY") {
                self.rest = self.rest.trim_start();
                let name = self.word();
                if let Ok(value) = self.quoted() {
                    self.entities.insert(name, value);
                }
            }
            self.until(">")?;
        }
    }

    fn decode<'t>(&self, text: &'t str) -> Cow<'t, str> {
        if !text.contains('&') {
            return Cow::Borrowed(text);
        }
        let mut result = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('&') {
            result += before;
            let entity = after.split_once(';');
            let decoded = entity.and_then(|(name, rest)| Some((self.entity(name)?, rest)));
            if let Some((value, after)) = decoded {
                result += &value;
                rest = after;
            } else {
                result.push('&');
                rest = after;
            }
        }
        result += rest;
        Cow::Owned(result)
    }

    fn entity(&self, name: &str) -> Option<Cow<'a, str>> {
        let text = match name {
            "lt" => "<",
            "gt" => ">",
            "amp" => "&",
            "quot" => "\"",
            "apos" => "'",
            _ => {
                let Some(number) = name.strip_prefix('#') else {
                    // Entities inside of entities are left alone, so they
                    // cannot blow up.
                    return self.entities.get(name).map(|value| Cow::Borrowed(*value));
                };
                let code = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => number.parse(),
                };
                let character = char::from_u32(code.ok()?)?;
                return Some(Cow::Owned(character.to_string()));
            }
        };
        Some(Cow::Borrowed(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_drawing_programs_write() {
        let text = r##"<?xml version="1.0"?>
            <!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "a.dtd" [
                <!ENTITY ns "http://www.w3.org/2000/svg">
            ]>
            <!-- a > comment -->
            <svg:svg xmlns:svg="&ns;" viewBox='0 0 1 1'>
                <a xlink:href="#b" title="&lt;&#65;&#x42; &amp; &unknown;"/>
                <style><![CDATA[a > b {}]]></style>
            </svg:svg>"##;
        let root = parse(text).unwrap();
        assert_eq!(root.name, "svg");
        assert_eq!(root.attribute("svg"), Some("http://www.w3.org/2000/svg"));
        assert_eq!(root.attribute("viewBox"), Some("0 0 1 1"));
        let children: Vec<&Element> = root.elements().collect();
        assert_eq!(children[0].attribute("href"), Some("#b"));
        assert_eq!(children[0].attribute("title"), Some("<AB & &unknown;"));
        assert_eq!(children[1].text(), "a > b {}");
    }

    #[test]
    fn broken_files_are_errors() {
        for text in [
            "",
            "text",
            "<a>",
            "<a></b>",
            "<a b></a>",
            "<a b=c></a>",
            "<a b=\"c></a>",
            "</a>",
            "<",
            "<!--",
            "<!DOCTYPE a [",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
        assert!(parse(&"<a>".repeat(MAX_DEPTH + 1)).is_err());
    }
}
