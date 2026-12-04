//! Choosing a file to open or a name to save to. The app draws its own list, so that it needs no
//! further dependency and looks the same on every system.

use std::path::{Path, PathBuf};

/// More entries than this are not listed; a name can still be typed.
pub const MAX_ENTRIES: usize = 2_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_folder: bool,
}

#[derive(Clone, Debug)]
pub struct Picker {
    folder: PathBuf,
    entries: Vec<Entry>,
    /// Typed or chosen; may also be a path.
    pub name: String,
    /// The folder could not be read.
    error: Option<String>,
}

/// What the typed name stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// The picker now shows it.
    Folder,
    File(PathBuf),
    Nothing,
}

/// Folders first, then files, both by name without regard to case. Hidden entries are left out.
fn list(folder: &Path) -> std::io::Result<Vec<Entry>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        // One unreadable entry does not hide the others.
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        // Follows links, as opening the entry would.
        let is_folder = entry.path().is_dir();
        found.push(Entry { name, is_folder });
        if found.len() == MAX_ENTRIES {
            break;
        }
    }
    found.sort_by_cached_key(|entry| (!entry.is_folder, entry.name.to_lowercase(), entry.name.clone()));
    Ok(found)
}

impl Picker {
    pub fn new(folder: &Path, name: &str) -> Self {
        let mut picker = Self { folder: folder.to_path_buf(), entries: Vec::new(), name: name.to_owned(), error: None };
        picker.reload();
        picker
    }

    fn reload(&mut self) {
        match list(&self.folder) {
            Ok(entries) => {
                self.entries = entries;
                self.error = None;
            }
            Err(error) => {
                self.entries = Vec::new();
                self.error = Some(error.to_string());
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn enter(&mut self, folder: &Path) {
        self.folder = folder.to_path_buf();
        self.reload();
    }

    /// To the folder around this one, where there is one.
    pub fn up(&mut self) {
        if let Some(parent) = self.folder.parent().map(Path::to_path_buf) {
            self.enter(&parent);
        }
    }

    /// Takes the typed name: a folder is entered, anything else is a file in the folder shown (or
    /// at the typed path).
    pub fn choose(&mut self) -> Chosen {
        let typed = self.name.trim();
        if typed.is_empty() {
            return Chosen::Nothing;
        }
        let path = if typed == ".." {
            self.folder.parent().map_or_else(|| self.folder.clone(), Path::to_path_buf)
        } else {
            self.folder.join(typed)
        };
        if path.is_dir() {
            self.name.clear();
            self.enter(&path);
            Chosen::Folder
        } else {
            Chosen::File(path)
        }
    }
}

/// A new program's name gets `.py` when none was typed.
pub fn with_python_ending(path: PathBuf) -> PathBuf {
    if path.extension().is_none() { path.with_extension("py") } else { path }
}
