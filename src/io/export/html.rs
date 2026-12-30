//! HTML export: a page whose elements use the classes of the CSS export.

use super::css::Css;
use super::format::{escape_xml, number};

/// Elements of a page, one per line.
#[derive(Default)]
pub struct Body {
    text: String,
    depth: usize,
}

impl Body {
    pub fn open(&mut self, tag: &str, attributes: &[(&str, &str)]) {
        self.start(tag, attributes);
        self.text.push('\n');
        self.depth += 1;
    }

    pub fn close(&mut self, tag: &str) {
        self.depth -= 1;
        self.indent();
        self.text += &format!("</{tag}>\n");
    }

    /// An element on a single line. `content` is already HTML.
    pub fn leaf(&mut self, tag: &str, attributes: &[(&str, &str)], content: &str) {
        self.start(tag, attributes);
        self.text += &format!("{content}</{tag}>\n");
    }

    /// The current end, for `drop_from` and `repeat_from`.
    pub fn position(&self) -> usize {
        self.text.len()
    }

    pub fn drop_from(&mut self, position: usize) {
        self.text.truncate(position);
    }

    /// Makes everything since `position` appear `count` times.
    pub fn repeat_from(&mut self, position: usize, count: usize) {
        let part = self.text.split_off(position);
        self.text += &part.repeat(count);
    }

    pub fn into_text(self) -> String {
        self.text
    }

    fn start(&mut self, tag: &str, attributes: &[(&str, &str)]) {
        self.indent();
        self.text += &format!("<{tag}");
        for (name, value) in attributes {
            self.text += &format!(" {name}=\"{}\"", escape_xml(value));
        }
        self.text.push('>');
    }

    fn indent(&mut self) {
        // Everything is inside the body.
        self.text += &"  ".repeat(self.depth + 1);
    }
}

/// A whole page around a body. `css_file` is the name of its style sheet.
pub fn page(title: &str, css_file: &str, css: &Css) -> String {
    let viewport = css.viewport.map_or("device-width".to_owned(), number);
    let background = css.background.as_ref();
    let background = background.map_or(String::new(), |color| format!(" background: {color};"));
    let body = &css.body;
    format!(
        "<!DOCTYPE html>\n\
         <html>\n\
         <head>\n  \
           <meta charset=\"utf-8\">\n  \
           <meta name=\"viewport\" content=\"width={viewport}\">\n  \
           <title>{}</title>\n  \
           <style>\n    \
             body {{ margin: 0;{background} }}\n    \
             a {{ color: inherit; text-decoration: none; }}\n    \
             svg {{ display: block; overflow: visible; }}\n  \
           </style>\n  \
           <link rel=\"stylesheet\" href=\"{}\">\n\
         </head>\n\
         <body>\n{body}</body>\n\
         </html>\n",
        escape_xml(title),
        file_url(css_file),
    )
}

/// Escapes text, but keeps its line breaks.
pub fn escape_text(text: &str) -> String {
    let lines: Vec<String> = text.split('\n').map(escape_xml).collect();
    lines.join("\n")
}

/// Link to a file in the same folder.
pub fn file_url(name: &str) -> String {
    let mut url = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url += &format!("%{byte:02X}");
        }
    }
    url
}
