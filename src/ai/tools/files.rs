//! Project files, only for work without a window.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::io::project::{self, EXTENSION};
use crate::model::Document;

use super::describe;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct New {
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    path: PathBuf,
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    path: Option<PathBuf>,
    #[serde(default)]
    overwrite: bool,
}

fn check_discard(editor: &Editor, may_discard: bool) -> Result<(), String> {
    if editor.is_dirty() && !may_discard {
        return Err("there are unsaved changes; save them or ask the user first".into());
    }
    Ok(())
}

fn check_path(path: &Path) -> Result<(), String> {
    let extension = path.extension();
    if !path.is_absolute() || !extension.is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
        return Err(format!("give an absolute path that ends in .{EXTENSION}"));
    }
    Ok(())
}

pub fn new(editor: &mut Editor, args: &New) -> Result<Value, String> {
    check_discard(editor, args.discard_changes)?;
    *editor = Editor::new(Document::new("Untitled"), None);
    Ok(json!("a new project is open"))
}

pub fn open(editor: &mut Editor, args: &Open) -> Result<Value, String> {
    check_discard(editor, args.discard_changes)?;
    check_path(&args.path)?;
    let document = project::load(&args.path).map_err(|error| error.to_string())?;
    *editor = Editor::new(document, Some(args.path.clone()));
    Ok(describe::document(editor))
}

pub fn save(editor: &mut Editor, args: &Save) -> Result<Value, String> {
    let known = editor.path().cloned();
    let path = args.path.clone().or(known.clone());
    let path = path.ok_or("give the path to save to")?;
    check_path(&path)?;
    if path.exists() && known.as_ref() != Some(&path) && !args.overwrite {
        return Err("the file exists; ask the user before you overwrite it".into());
    }
    project::save(editor.document(), &path)
        .map_err(|error| format!("could not save the project: {error}"))?;
    editor.mark_saved(path.clone());
    Ok(json!({ "saved": path }))
}
