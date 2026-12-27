//! The `.rxd` project format: JSON with a small header.

mod upgrade;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::Document;

use super::write_atomically;

pub const EXTENSION: &str = "rxd";
const FORMAT: &str = "oxanva-project";
const VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct ProjectFile<D> {
    format: String,
    version: u32,
    /// In safety copies, the file that the document belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    original: Option<PathBuf>,
    document: D,
}

#[derive(Debug)]
pub enum LoadError {
    Read(io::Error),
    /// Not a project at all, or damaged. The text is meant for the log.
    Malformed(String),
    /// Written by a later version of the app.
    NewerVersion(u32),
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(formatter, "cannot read the file: {error}"),
            Self::Malformed(detail) => write!(formatter, "not a valid project: {detail}"),
            Self::NewerVersion(version) => {
                write!(
                    formatter,
                    "format version {version} is newer than {VERSION}"
                )
            }
        }
    }
}

pub fn save(document: &Document, path: &Path) -> io::Result<()> {
    save_copy(document, path, None)
}

/// Saves a document that belongs to another file.
pub fn save_copy(document: &Document, path: &Path, original: Option<&Path>) -> io::Result<()> {
    let file = ProjectFile {
        format: FORMAT.to_owned(),
        version: VERSION,
        // Rare names that are not valid text cannot be written.
        original: original
            .filter(|o| o.to_str().is_some())
            .map(Path::to_owned),
        document,
    };
    write_atomically(path, |writer| {
        serde_json::to_writer(writer, &file).map_err(io::Error::from)
    })
}

/// The file that a safety copy belongs to.
pub fn original(path: &Path) -> Option<PathBuf> {
    let data = fs::read(path).map_err(LoadError::Read);
    let header = data.and_then(|data| {
        let header = serde_json::from_slice::<ProjectFile<IgnoredAny>>(&data);
        header.map_err(|error| LoadError::Malformed(error.to_string()))
    });
    match header {
        Ok(header) => header.original,
        Err(error) => {
            log::warn!("{}: {error}", path.display());
            None
        }
    }
}

pub fn load(path: &Path) -> Result<Document, LoadError> {
    parse(&fs::read(path).map_err(LoadError::Read)?)
}

fn parse(data: &[u8]) -> Result<Document, LoadError> {
    let malformed = |error: serde_json::Error| LoadError::Malformed(error.to_string());
    // Look at the header first: a newer document may not be readable at all.
    let header: ProjectFile<IgnoredAny> = serde_json::from_slice(data).map_err(malformed)?;
    if header.format != FORMAT {
        let detail = format!("unknown format {:?}", header.format);
        return Err(LoadError::Malformed(detail));
    }
    if header.version > VERSION {
        return Err(LoadError::NewerVersion(header.version));
    }
    let mut document = if header.version < 2 {
        let mut file: ProjectFile<Value> = serde_json::from_slice(data).map_err(malformed)?;
        upgrade::from_version_1(&mut file.document);
        Document::deserialize(file.document).map_err(malformed)?
    } else {
        let file: ProjectFile<Document> = serde_json::from_slice(data).map_err(malformed)?;
        file.document
    };
    document.check_loaded().map_err(LoadError::Malformed)?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::TestFolder;
    use crate::model::{Color, Effect, Fill, NodeKind, Stroke, StrokeAlign, fixtures};

    #[test]
    fn saves_and_loads_every_kind_of_node() {
        let folder = TestFolder::new("project");
        let path = folder.0.join("Ünal's design.rxd");
        let document = fixtures::every_kind();
        save(&document, &path).unwrap();
        assert_eq!(load(&path).unwrap(), document);
    }

    #[test]
    fn opens_files_of_version_1() {
        let text = r#"{"format":"oxanva-project","version":1,"document":{
            "name":"Old","next_id":4,
            "colors":[{"name":"Main","color":[1,2,3,255]}],
            "artboards":[{"id":1,"name":"A","bounds":{"x":0,"y":0,"width":9,"height":9},
            "nodes":[
                {"id":2,"name":"Box","bounds":{"x":1,"y":1,"width":5,"height":5},
                 "fill":{"solid":[255,0,0,255]},"background_blur":3.0,
                 "stroke":{"color":[0,0,255,255],"width":2.0,"align":"inside","dash":null},
                 "shadow":{"color":[0,0,0,90],"offset":[1.0,2.0],"blur":8.0},
                 "kind":{"type":"rectangle","corner_radii":[1,1,1,1]}},
                {"id":3,"name":"Dot","bounds":{"x":1,"y":1,"width":5,"height":5},
                 "fill":null,"stroke":null,"shadow":null,"background_blur":0.0,
                 "kind":{"type":"ellipse"}}
            ]}]}}"#;
        let document = parse(text.as_bytes()).unwrap();
        let node = document.node(2).unwrap();
        assert_eq!(node.fills, [Fill::solid(Color::rgb(0xFF0000))]);
        let stroke = Stroke {
            align: StrokeAlign::Inside,
            ..Stroke::new(Color::rgb(0x0000FF), 2.0)
        };
        assert_eq!(node.strokes, [stroke]);
        let shadow = Effect::shadow(Color::BLACK.with_alpha(90), [1.0, 2.0], 8.0);
        assert_eq!(node.effects, [Effect::background_blur(3.0), shadow]);
        assert_eq!(node.kind, NodeKind::rectangle([1.0; 4]));
        let dot = document.node(3).unwrap();
        assert_eq!(dot.kind, NodeKind::ELLIPSE);
        assert!(dot.fills.is_empty() && dot.strokes.is_empty() && dot.effects.is_empty());
        assert_ne!(document.colors[0].id, 0, "palette colors can be linked");
    }

    #[test]
    fn explains_why_a_file_cannot_be_opened() {
        let missing = load(Path::new("Z:/does/not/exist.rxd"));
        assert!(matches!(missing, Err(LoadError::Read(_))));
        for text in [
            "",
            "{}",
            "not json",
            r#"{"format":"other","version":1,"document":{}}"#,
            r#"{"format":"oxanva-project","version":1,"document":{}}"#,
        ] {
            let result = parse(text.as_bytes());
            assert!(matches!(result, Err(LoadError::Malformed(_))), "{text}");
        }
        let newer = r#"{"format":"oxanva-project","version":7,"document":{"new":1}}"#;
        let result = parse(newer.as_bytes());
        assert!(matches!(result, Err(LoadError::NewerVersion(7))));
    }

    #[test]
    fn a_truncated_file_is_rejected() {
        let file = ProjectFile {
            format: FORMAT.to_owned(),
            version: VERSION,
            original: None,
            document: fixtures::every_kind(),
        };
        let data = serde_json::to_vec(&file).unwrap();
        assert!(parse(&data).is_ok());
        assert!(parse(&data[..data.len() - 10]).is_err());
    }
}
