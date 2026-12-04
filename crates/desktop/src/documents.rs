//! The open files of the desktop app. They are real files: what is saved is on disk, written so
//! that a failure leaves the old file whole.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Larger files would make the editor slow.
pub const MAX_FILE_BYTES: u64 = 1_000_000;

/// The name of a program that has never been saved.
pub const UNTITLED: &str = "<untitled>";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// Stays the same while the file is open.
    pub id: u64,
    pub path: Option<PathBuf>,
    /// With `\n` line breaks.
    pub text: String,
    /// What is on disk, as far as the app knows.
    saved: String,
    /// The file uses `\r\n`, which saving keeps.
    windows_lines: bool,
    pub breakpoints: BTreeSet<u32>,
}

impl Document {
    fn empty(id: u64) -> Self {
        Self {
            id,
            path: None,
            text: String::new(),
            saved: String::new(),
            windows_lines: cfg!(windows),
            breakpoints: BTreeSet::new(),
        }
    }

    pub fn name(&self) -> String {
        let name = self.path.as_deref().and_then(Path::file_name);
        name.map_or_else(|| UNTITLED.to_owned(), |name| name.to_string_lossy().into_owned())
    }

    /// There are changes that would be lost.
    pub fn is_modified(&self) -> bool {
        self.text != self.saved
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    TooLarge,
    NotText,
    /// What the system said.
    System(String),
}

/// The text of a file as the editor holds it, and whether it used `\r\n`.
fn read(path: &Path) -> Result<(String, bool), Problem> {
    let size = std::fs::metadata(path).map_err(|error| Problem::System(error.to_string()))?.len();
    if size > MAX_FILE_BYTES {
        return Err(Problem::TooLarge);
    }
    let bytes = std::fs::read(path).map_err(|error| Problem::System(error.to_string()))?;
    let text = String::from_utf8(bytes).map_err(|_| Problem::NotText)?;
    if text.contains('\0') {
        return Err(Problem::NotText);
    }
    let text = text.trim_start_matches('\u{feff}');
    Ok((text.replace("\r\n", "\n").replace('\r', "\n"), text.contains("\r\n")))
}

/// Writes beside the file and then replaces it, so a full disk or a crash cannot empty it.
pub fn write_safely(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}.saving", std::process::id()));
    let beside = PathBuf::from(beside);
    let written = std::fs::File::create_new(&beside).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()?;
        // A replaced file keeps what it allowed before, such as being executable.
        if let Ok(old) = std::fs::metadata(path) {
            file.set_permissions(old.permissions())?;
        }
        Ok(())
    });
    let replaced = written.and_then(|()| std::fs::rename(&beside, path));
    if replaced.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    replaced
}

/// The open files. There is always at least one.
#[derive(Clone, Debug)]
pub struct Documents {
    open: Vec<Document>,
    active: usize,
    next_id: u64,
}

impl Default for Documents {
    fn default() -> Self {
        Self { open: vec![Document::empty(1)], active: 0, next_id: 2 }
    }
}

impl Documents {
    pub fn all(&self) -> &[Document] {
        &self.open
    }

    pub fn active(&self) -> &Document {
        // `active` is kept inside the list, which is never empty.
        &self.open[self.active.min(self.open.len() - 1)]
    }

    pub fn active_mut(&mut self) -> &mut Document {
        let at = self.active.min(self.open.len() - 1);
        &mut self.open[at]
    }

    pub fn select(&mut self, id: u64) {
        if let Some(at) = self.open.iter().position(|document| document.id == id) {
            self.active = at;
        }
    }

    fn push(&mut self, mut document: Document) {
        document.id = self.next_id;
        self.next_id += 1;
        self.open.push(document);
        self.active = self.open.len() - 1;
    }

    pub fn new_document(&mut self) {
        self.push(Document::empty(0));
    }

    /// The open document of that file name in `folder`.
    pub fn named_in(&self, folder: &Path, name: &str) -> Option<u64> {
        let wanted = folder.join(name);
        self.open.iter().find(|document| document.path.as_deref() == Some(&wanted)).map(|document| document.id)
    }

    /// Shows the file, reading it unless it is open already.
    pub fn open_file(&mut self, path: &Path) -> Result<(), Problem> {
        let path = std::path::absolute(path).map_err(|error| Problem::System(error.to_string()))?;
        if let Some(at) = self.open.iter().position(|document| document.path.as_deref() == Some(&path)) {
            self.active = at;
            return Ok(());
        }
        let (text, windows_lines) = read(&path)?;
        let untouched = self.active().path.is_none() && !self.active().is_modified() && self.active().text.is_empty();
        let document =
            Document { path: Some(path), saved: text.clone(), text, windows_lines, ..Document::empty(self.next_id) };
        if untouched {
            self.next_id += 1;
            *self.active_mut() = document;
        } else {
            self.push(document);
        }
        Ok(())
    }

    /// Saves the active document, to `to` or to its own file.
    pub fn save(&mut self, to: Option<&Path>) -> Result<(), Problem> {
        let document = self.active();
        let path = match to {
            Some(path) => std::path::absolute(path).map_err(|error| Problem::System(error.to_string()))?,
            None => document.path.clone().ok_or_else(|| Problem::System("the file has no name".to_owned()))?,
        };
        if document.text.len() as u64 > MAX_FILE_BYTES {
            return Err(Problem::TooLarge);
        }
        let bytes = if document.windows_lines { document.text.replace('\n', "\r\n") } else { document.text.clone() };
        write_safely(&path, bytes.as_bytes()).map_err(|error| Problem::System(error.to_string()))?;
        let id = document.id;
        // Another tab of the same file would hold an old text from now on.
        self.open.retain(|other| other.id == id || other.path.as_deref() != Some(&path));
        self.active = self.open.iter().position(|other| other.id == id).unwrap_or(0);
        let document = self.active_mut();
        document.saved = document.text.clone();
        document.path = Some(path);
        Ok(())
    }

    /// Closes the active document; its unsaved changes are gone.
    pub fn close(&mut self) {
        self.open.remove(self.active.min(self.open.len() - 1));
        if self.open.is_empty() {
            self.new_document();
        }
        self.active = self.active.min(self.open.len() - 1);
    }

    pub fn any_modified(&self) -> bool {
        self.open.iter().any(Document::is_modified)
    }

    /// Takes over what programs wrote into open files that have no changes of their own.
    pub fn reload_unchanged(&mut self) {
        for document in &mut self.open {
            let Some(path) = document.path.as_deref() else { continue };
            if document.is_modified() {
                continue;
            }
            if let Ok((text, windows_lines)) = read(path) {
                document.saved = text.clone();
                document.text = text;
                document.windows_lines = windows_lines;
            }
        }
    }
}
