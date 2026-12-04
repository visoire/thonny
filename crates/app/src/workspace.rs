//! The user's files: what the editor tabs show and what Python gets to see. The browser keeps them;
//! every file is a tab. A name may hold folders (`daten/werte.csv`), and a file need not be text.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thonny_protocol::SourceFile;

pub const FIRST_NAME: &str = "main.py";
// The limits are also in `python/thonny_rt/files.py`.
pub const MAX_FILES: usize = 100;
pub const MAX_TEXT_BYTES: usize = 1_000_000;
/// Files that are not text may be this large each, and [`MAX_BINARY_TOTAL`] all together: they go
/// to Python with every run.
pub const MAX_BINARY_BYTES: usize = 5_000_000;
pub const MAX_BINARY_TOTAL: usize = 20_000_000;
const MAX_NAME_BYTES: usize = 200;
const MAX_PARTS: usize = 8;

/// A file's content as it comes from outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Text(String),
    Binary(Arc<[u8]>),
}

impl Content {
    /// Text if it reads as text the editor can hold, with its line breaks made `\n`.
    pub fn of(bytes: Vec<u8>) -> Self {
        if bytes.len() > MAX_TEXT_BYTES || bytes.contains(&0) {
            return Self::Binary(bytes.into());
        }
        match String::from_utf8(bytes) {
            Ok(text) => Self::Text(text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n")),
            Err(error) => Self::Binary(error.into_bytes().into()),
        }
    }
}

impl From<String> for Content {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for Content {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

/// Names a content in the shell's storage: its length and a hash, so the same bytes get the same
/// name.
pub fn blob_key(data: &[u8]) -> String {
    // FNV-1a, 64 bit.
    let hash = data
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{}-{hash:016x}", data.len())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenFile {
    /// Stays the same while the file is open, also across renames.
    #[serde(skip)]
    pub id: u64,
    pub name: String,
    pub text: String,
    /// This text also exists outside the browser: it was opened from a file or saved to one.
    pub kept: bool,
    /// Line numbers, from 1. They stay with their lines while the text changes.
    pub breakpoints: BTreeSet<u32>,
    /// For a file that is not text: the name its content has in the shell's storage. `text` is
    /// then empty and the file is not edited.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
    /// That content; `None` until the shell has read it back from storage.
    #[serde(skip)]
    pub data: Option<Arc<[u8]>>,
}

impl OpenFile {
    pub fn is_binary(&self) -> bool {
        self.blob.is_some()
    }

    /// Closing or replacing it would lose something.
    pub fn has_unsaved_work(&self) -> bool {
        !self.kept && (self.is_binary() || !self.text.trim().is_empty())
    }

    /// The size of a file that is not text.
    pub fn binary_size(&self) -> Option<usize> {
        // The key starts with it, also while the content is not read back yet.
        self.blob.as_ref()?.split('-').next()?.parse().ok()
    }

    fn replace_text(&mut self, text: String) {
        self.breakpoints = moved_breakpoints(&self.text, &text, &self.breakpoints);
        self.text = text;
        self.kept = false;
    }

    /// Takes a new content, which is not kept outside the browser yet.
    fn replace_content(&mut self, content: Content) {
        match content {
            Content::Text(text) => {
                (self.blob, self.data) = (None, None);
                self.replace_text(text);
            }
            Content::Binary(data) => {
                self.text = String::new();
                self.breakpoints.clear();
                self.blob = Some(blob_key(&data));
                self.data = Some(data);
                self.kept = false;
            }
        }
    }

    fn has_content(&self, content: &Content) -> bool {
        match content {
            Content::Text(text) => !self.is_binary() && self.text == *text,
            Content::Binary(data) => self.blob.as_deref() == Some(blob_key(data).as_str()),
        }
    }

    /// What Python gets; nothing while the content is not read back.
    fn source(&self) -> Option<SourceFile> {
        if self.is_binary() {
            self.data.as_ref().map(|data| SourceFile::binary(self.name.clone(), data))
        } else {
            Some(SourceFile::text(self.name.clone(), self.text.clone()))
        }
    }
}

/// Where the breakpoints of `old` are in `new`. Lines before and after the changed part keep their
/// place in the text; one inside it stays only while that part still has a line at its number.
fn moved_breakpoints(old: &str, new: &str, lines: &BTreeSet<u32>) -> BTreeSet<u32> {
    if lines.is_empty() {
        return BTreeSet::new();
    }
    let old: Vec<&str> = old.split('\n').collect();
    let new: Vec<&str> = new.split('\n').collect();
    let before = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - before;
    let after = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
    lines
        .iter()
        .filter_map(|&line| {
            let at = (line as usize).checked_sub(1)?;
            if at < before {
                Some(line)
            } else if at >= old.len() - after && at < old.len() {
                u32::try_from(at + new.len() - old.len() + 1).ok()
            } else if at < new.len() - after {
                Some(line)
            } else {
                None
            }
        })
        .collect()
}

/// Why a file cannot be created or renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    BadName,
    NameTaken,
    TooMany,
    TooLarge,
}

impl FileError {
    /// English text and translation key.
    pub fn message(self) -> &'static str {
        match self {
            Self::BadName => "This is not a usable file name.",
            Self::NameTaken => "A file with this name is already open.",
            Self::TooMany => "No more than 100 files can be open.",
            Self::TooLarge => "The file is too large: text up to 1 MB, other files up to 5 MB each and 20 MB together.",
        }
    }
}

/// What became of the files a program wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// New or changed, and now in a tab.
    pub written: Vec<String>,
    /// The user changed the tab while the program ran; the user's text stays.
    pub kept_yours: Vec<String>,
    /// Unusable name or no room.
    pub refused: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    files: Vec<OpenFile>,
    active: usize,
    next_id: u64,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    files: Vec<OpenFile>,
    #[serde(default)]
    active: usize,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::of(vec![OpenFile { name: FIRST_NAME.to_owned(), ..OpenFile::default() }], 0)
    }
}

/// Whether `name` can name a file or folder beside the others.
pub fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && name != "."
        && name != ".."
        && name.trim() == name
        && !name.chars().any(|c| c.is_control() || c == '/' || c == '\\')
}

/// Whether `name` can name a file, with `/` between its folders and its own name.
pub fn is_file_path(name: &str) -> bool {
    name.len() <= MAX_NAME_BYTES && name.split('/').count() <= MAX_PARTS && name.split('/').all(is_file_name)
}

fn is_inside(name: &str, folder: &str) -> bool {
    name.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether two files of these names cannot be there together: the same name, or one is a folder of
/// the other.
fn collide(a: &str, b: &str) -> bool {
    a == b || is_inside(a, b) || is_inside(b, a)
}

impl Workspace {
    /// `files` must not be empty.
    fn of(mut files: Vec<OpenFile>, active: usize) -> Self {
        for (id, file) in (1..).zip(&mut files) {
            file.id = id;
        }
        let next_id = files.len() as u64 + 1;
        let active = active.min(files.len().saturating_sub(1));
        Self { files, active, next_id }
    }

    /// The one program an earlier version kept.
    pub fn from_single(name: &str, text: &str) -> Self {
        let name = if is_file_name(name) { name } else { FIRST_NAME };
        Self::of(vec![OpenFile { name: name.to_owned(), text: text.to_owned(), ..OpenFile::default() }], 0)
    }

    /// `None` when the stored text is unreadable, so the caller can set it aside rather than
    /// overwrite it. A bad or doubled name is replaced; no text is dropped.
    pub fn from_json(text: &str) -> Option<Self> {
        let Stored { files, active } = serde_json::from_str(text).ok()?;
        if files.is_empty() {
            return Some(Self::default());
        }
        let mut seen: Vec<String> = Vec::new();
        let files = files
            .into_iter()
            .map(|mut file| {
                let taken = |name: &str| seen.iter().any(|other| collide(other, name));
                if !is_file_path(&file.name) || taken(&file.name) {
                    file.name = free_name(taken);
                }
                seen.push(file.name.clone());
                if file.is_binary() {
                    file.text.clear();
                }
                file
            })
            .collect();
        Some(Self::of(files, active))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&Stored { files: self.files.clone(), active: self.active }).unwrap_or_default()
    }

    pub fn files(&self) -> &[OpenFile] {
        &self.files
    }

    pub fn active(&self) -> &OpenFile {
        // `active` is kept in range and there is always a file.
        &self.files[self.active]
    }

    fn active_mut(&mut self) -> &mut OpenFile {
        &mut self.files[self.active]
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.files.iter().position(|file| file.name == name)
    }

    /// Whether a file other than the one at `except` stands in the way of `name`.
    fn clashes(&self, name: &str, except: Option<usize>) -> bool {
        self.files.iter().enumerate().any(|(at, file)| Some(at) != except && collide(&file.name, name))
    }

    /// Whether `content` fits, in place of the file at `at` if there is one.
    fn room_for(&self, content: &Content, at: Option<usize>) -> Result<(), FileError> {
        let fits = match content {
            Content::Text(text) => text.len() <= MAX_TEXT_BYTES,
            Content::Binary(data) => {
                let others = self.files.iter().enumerate().filter(|(index, _)| Some(*index) != at);
                let used: usize = others.filter_map(|(_, file)| file.binary_size()).sum();
                data.len() <= MAX_BINARY_BYTES && used + data.len() <= MAX_BINARY_TOTAL
            }
        };
        if fits { Ok(()) } else { Err(FileError::TooLarge) }
    }

    pub fn select(&mut self, id: u64) {
        if let Some(at) = self.files.iter().position(|file| file.id == id) {
            self.active = at;
        }
    }

    pub fn set_text(&mut self, text: String) {
        let file = self.active_mut();
        if !file.is_binary() && file.text != text {
            file.replace_text(text);
        }
    }

    /// The active file now exists outside the browser too.
    pub fn mark_kept(&mut self) {
        self.active_mut().kept = true;
    }

    /// Every file now exists outside the browser too.
    pub fn mark_all_kept(&mut self) {
        self.files.iter_mut().for_each(|file| file.kept = true);
    }

    /// The same names with the same contents, whatever is on screen.
    pub fn same_files(&self, other: &Workspace) -> bool {
        self.files.len() == other.files.len()
            && (self.files.iter().zip(&other.files))
                .all(|(a, b)| a.name == b.name && a.text == b.text && a.blob == b.blob)
    }

    /// The contents of the files that are not text, with their names in the shell's storage.
    pub fn contents(&self) -> impl Iterator<Item = (&str, &Arc<[u8]>)> {
        self.files.iter().filter_map(|file| Some((file.blob.as_deref()?, file.data.as_ref()?)))
    }

    /// The names under which contents have yet to be read back.
    pub fn missing_contents(&self) -> Vec<String> {
        let missing = self.files.iter().filter(|file| file.data.is_none());
        missing.filter_map(|file| file.blob.clone()).collect()
    }

    /// Gives the files stored under `key` their content, if it is the right one.
    pub fn provide_content(&mut self, key: &str, data: Arc<[u8]>) -> bool {
        if blob_key(&data) != key {
            return false;
        }
        for file in self.files.iter_mut().filter(|file| file.blob.as_deref() == Some(key)) {
            file.data = Some(data.clone());
        }
        true
    }

    pub fn toggle_breakpoint(&mut self, line: u32) {
        if self.active().is_binary() {
            return;
        }
        let lines = &mut self.active_mut().breakpoints;
        if !lines.remove(&line) {
            lines.insert(line);
        }
    }

    fn push(&mut self, mut file: OpenFile) -> Result<(), FileError> {
        if self.files.len() >= MAX_FILES {
            return Err(FileError::TooMany);
        }
        file.id = self.next_id;
        self.next_id += 1;
        self.files.push(file);
        Ok(())
    }

    pub fn new_file(&mut self) -> Result<(), FileError> {
        let name = free_name(|name| self.clashes(name, None));
        self.push(OpenFile { name, ..OpenFile::default() })?;
        self.active = self.files.len() - 1;
        Ok(())
    }

    /// Shows a program that came with a link, without replacing anything: one that is already
    /// open is selected, a taken name gets a number. Returns the name used.
    pub fn open_shared(&mut self, name: &str, text: String) -> Result<String, FileError> {
        if !is_file_name(name) {
            return Err(FileError::BadName);
        }
        if let Some(at) = self.files.iter().position(|file| file.name == name && file.text == text) {
            self.active = at;
            return Ok(name.to_owned());
        }
        let blank = self.files.len() == 1 && self.files[0].name == FIRST_NAME && self.files[0].text.is_empty();
        let (stem, ending) = name.rfind('.').map_or((name, ""), |dot| name.split_at(dot));
        let used = std::iter::once(name.to_owned())
            .chain((2..=MAX_FILES + 1).map(|number| format!("{stem}-{number}{ending}")))
            .find(|name| blank || !self.clashes(name, None))
            .filter(|name| is_file_name(name))
            .ok_or(FileError::NameTaken)?;
        // Not kept: the user has it nowhere but in the link, so closing it asks.
        let mut file = OpenFile { name: used.clone(), text, ..OpenFile::default() };
        if blank {
            file.id = self.files[0].id;
            self.files[0] = file;
            self.active = 0;
        } else {
            self.push(file)?;
            self.active = self.files.len() - 1;
        }
        Ok(used)
    }

    /// Whether opening `content` as `name` would lose something, so the user must be asked.
    pub fn open_would_lose_work(&self, name: &str, content: &Content) -> bool {
        self.position(name).is_some_and(|at| self.files[at].has_unsaved_work() && !self.files[at].has_content(content))
    }

    /// Shows a file from outside. It replaces an open one of the same name, or the untouched empty
    /// file a new user starts with.
    pub fn open(&mut self, name: &str, content: Content) -> Result<(), FileError> {
        if !is_file_path(name) {
            return Err(FileError::BadName);
        }
        let blank = self.files.len() == 1
            && self.files[0].name == FIRST_NAME
            && self.files[0].text.is_empty()
            && !self.files[0].is_binary();
        let at = self.position(name).or(blank.then_some(0));
        if self.clashes(name, at) {
            return Err(FileError::NameTaken);
        }
        self.room_for(&content, at)?;
        let mut file = OpenFile { name: name.to_owned(), ..OpenFile::default() };
        file.replace_content(content);
        file.kept = true;
        match at {
            Some(at) => {
                file.id = self.files[at].id;
                self.files[at] = file;
                self.active = at;
            }
            None => {
                self.push(file)?;
                self.active = self.files.len() - 1;
            }
        }
        Ok(())
    }

    /// Opens several files, as from a ZIP. Shows the first program among them that lies in no
    /// folder, else the first in one.
    pub fn import(&mut self, files: Vec<(String, Content)>) -> Taken {
        let mut taken = Taken::default();
        for (name, content) in files {
            match self.open(&name, content) {
                Ok(()) => taken.written.push(name),
                Err(_) => taken.refused.push(name),
            }
        }
        let programs = || taken.written.iter().filter(|name| name.ends_with(".py"));
        let first = programs().find(|name| !name.contains('/')).or_else(|| programs().next());
        if let Some(at) = first.and_then(|name| self.position(name)) {
            self.active = at;
        }
        taken
    }

    /// Renames the active file.
    pub fn rename(&mut self, name: &str) -> Result<(), FileError> {
        if !is_file_path(name) {
            return Err(FileError::BadName);
        }
        if self.clashes(name, Some(self.active)) {
            return Err(FileError::NameTaken);
        }
        self.active_mut().name = name.to_owned();
        Ok(())
    }

    /// Removes the active file. There is always one left to type into.
    pub fn close(&mut self) {
        self.files.remove(self.active);
        if self.files.is_empty() {
            let id = self.next_id;
            self.next_id += 1;
            self.files.push(OpenFile { id, name: FIRST_NAME.to_owned(), ..OpenFile::default() });
        }
        self.active = self.active.min(self.files.len() - 1);
    }

    /// What Python gets.
    pub fn sources(&self) -> Vec<SourceFile> {
        self.files.iter().filter_map(OpenFile::source).collect()
    }

    /// Takes over what a program wrote. `sent` is what Python was given before it ran. The active
    /// file stays active.
    pub fn take_written(&mut self, sent: &[SourceFile], written: Vec<SourceFile>) -> Taken {
        let mut taken = Taken::default();
        for file in written {
            let content = match file.content() {
                None => Content::Text(file.text),
                Some(Some(bytes)) => Content::Binary(bytes.into()),
                Some(None) => {
                    taken.refused.push(file.name);
                    continue;
                }
            };
            match self.position(&file.name) {
                Some(at) if self.files[at].has_content(&content) => {}
                Some(at) => {
                    let unchanged = self.files[at].source().is_some_and(|now| sent.contains(&now));
                    if !unchanged {
                        taken.kept_yours.push(file.name);
                    } else if self.room_for(&content, Some(at)).is_ok() {
                        self.files[at].replace_content(content);
                        taken.written.push(file.name);
                    } else {
                        taken.refused.push(file.name);
                    }
                }
                None => {
                    let name = file.name;
                    let fits =
                        is_file_path(&name) && !self.clashes(&name, None) && self.room_for(&content, None).is_ok();
                    let mut new = OpenFile { name: name.clone(), ..OpenFile::default() };
                    new.replace_content(content);
                    if fits && self.push(new).is_ok() { taken.written.push(name) } else { taken.refused.push(name) }
                }
            }
        }
        taken
    }
}

/// `main.py`, else the first free `untitled-N.py`.
fn free_name(taken: impl Fn(&str) -> bool) -> String {
    if !taken(FIRST_NAME) {
        return FIRST_NAME.to_owned();
    }
    let mut number = 1u32;
    loop {
        let name = format!("untitled-{number}.py");
        if !taken(&name) {
            return name;
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(name: &str, text: &str) -> SourceFile {
        SourceFile::text(name, text)
    }

    fn names(workspace: &Workspace) -> Vec<&str> {
        workspace.files().iter().map(|file| file.name.as_str()).collect()
    }

    #[test]
    fn stored_files_survive_and_unreadable_storage_is_not_mistaken_for_empty() {
        let mut workspace = Workspace::default();
        workspace.set_text("print(1)\n".into());
        workspace.new_file().unwrap();
        workspace.set_text("zahl = 2\n".into());
        let again = Workspace::from_json(&workspace.to_json()).unwrap();
        assert_eq!(again.sources(), workspace.sources());
        assert_eq!(again.active().name, "untitled-1.py");
        assert_eq!(Workspace::from_json("{broken"), None);

        // Doubled or unusable names are replaced, the texts stay.
        let odd = r#"{"files":[{"name":"a.py","text":"1"},{"name":"a.py","text":"2"},{"name":"../y","text":"3"}],"active":9}"#;
        let odd = Workspace::from_json(odd).unwrap();
        assert_eq!(names(&odd), ["a.py", "main.py", "untitled-1.py"]);
        assert_eq!(odd.sources().iter().map(|file| file.text.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
    }

    #[test]
    fn opening_replaces_the_empty_start_file_and_warns_before_losing_work() {
        let mut workspace = Workspace::default();
        workspace.open("spiel.py", "a".into()).unwrap();
        assert_eq!(names(&workspace), ["spiel.py"]);
        assert!(!workspace.open_would_lose_work("spiel.py", &"b".into()), "a copy of it exists outside");
        workspace.set_text("changed".into());
        assert!(workspace.open_would_lose_work("spiel.py", &"b".into()));
        assert!(!workspace.open_would_lose_work("spiel.py", &"changed".into()));
        workspace.open("daten.txt", "1".into()).unwrap();
        assert_eq!(names(&workspace), ["spiel.py", "daten.txt"]);
    }

    #[test]
    fn names_stay_unique_and_stay_inside() {
        let mut workspace = Workspace::default();
        workspace.new_file().unwrap();
        assert_eq!(workspace.rename("main.py"), Err(FileError::NameTaken));
        for bad in ["", "..", "/a.py", "a/", "a//b.py", "a/../b.py", "a\\b.py", " a.py", "a/ b.py", "a\n.py"] {
            assert_eq!(workspace.rename(bad), Err(FileError::BadName), "{bad:?}");
        }
        assert_eq!(workspace.rename("grüße.py"), Ok(()));
        assert_eq!(workspace.rename("paket/grüße.py"), Ok(()));
        // A name cannot be both a file and a folder.
        workspace.new_file().unwrap();
        assert_eq!(workspace.rename("paket"), Err(FileError::NameTaken));
        assert_eq!(workspace.rename("main.py/x.py"), Err(FileError::NameTaken));
        assert_eq!(workspace.rename("paket/zwei.py"), Ok(()));
    }

    #[test]
    fn files_that_are_not_text_keep_their_content_beside_the_stored_list() {
        let picture: Arc<[u8]> = vec![0xff, 0, 1].into();
        let mut workspace = Workspace::default();
        workspace.open("bild/a.bin", Content::Binary(picture.clone())).unwrap();
        assert_eq!(names(&workspace), ["bild/a.bin"]);
        // Typing and breakpoints do not apply.
        workspace.set_text("x".into());
        workspace.toggle_breakpoint(1);
        assert!(workspace.active().is_binary() && workspace.active().text.is_empty());
        assert!(workspace.active().breakpoints.is_empty());
        assert_eq!(workspace.sources(), [SourceFile::binary("bild/a.bin", &picture)]);

        // The stored list names the content; it is given back apart.
        let key = blob_key(&picture);
        let mut again = Workspace::from_json(&workspace.to_json()).unwrap();
        assert!(again.same_files(&workspace) && again.sources().is_empty());
        assert_eq!(again.missing_contents(), [key.as_str()]);
        assert_eq!(again.active().binary_size(), Some(3));
        assert!(!again.provide_content(&key, vec![1, 2, 3].into()), "not that content");
        assert!(again.provide_content(&key, picture.clone()));
        assert_eq!(again.sources(), workspace.sources());
        assert_eq!(again.contents().count(), 1);
    }

    #[test]
    fn programs_may_write_files_that_are_not_text_into_folders() {
        let mut workspace = Workspace::from_single("main.py", "code");
        workspace.open("daten.txt", "alt".into()).unwrap();
        let sent = workspace.sources();
        let taken = workspace.take_written(
            &sent,
            vec![
                SourceFile::binary("daten.txt", &[0xff]),
                SourceFile::binary("neu/bild.bin", &[0, 1]),
                source("daten.txt/x", "no folder there"),
            ],
        );
        assert_eq!(taken.written, ["daten.txt", "neu/bild.bin"]);
        assert_eq!(taken.refused, ["daten.txt/x"]);
        assert!(workspace.files()[1].is_binary() && workspace.files()[1].has_unsaved_work());
        // Written again unchanged, nothing happens.
        let sent = workspace.sources();
        assert_eq!(workspace.take_written(&sent, vec![SourceFile::binary("neu/bild.bin", &[0, 1])]), Taken::default());
    }

    #[test]
    fn limits_hold_for_files_from_outside() {
        let mut workspace = Workspace::default();
        let large = |size: usize, byte: u8| Content::Binary(vec![byte; size].into());
        assert_eq!(workspace.open("zu.bin", large(MAX_BINARY_BYTES + 1, 0)), Err(FileError::TooLarge));
        for number in 0..4 {
            assert_eq!(workspace.open(&format!("{number}.bin"), large(MAX_BINARY_BYTES, number)), Ok(()));
        }
        assert_eq!(workspace.open("mehr.bin", large(1, 9)), Err(FileError::TooLarge));
        // In place of one of them there is room.
        assert_eq!(workspace.open("0.bin", large(1, 9)), Ok(()));

        let taken = workspace.import(vec![("a/b.txt".into(), "1".into()), ("../x".into(), "2".into())]);
        assert_eq!((taken.written, taken.refused), (vec!["a/b.txt".to_owned()], vec!["../x".to_owned()]));
        // A program that lies in no folder is shown before one in a folder.
        workspace.import(vec![("paket/modul.py".into(), "".into()), ("start.py".into(), "".into())]);
        assert_eq!(workspace.active().name, "start.py");
        // The text of a file that is not UTF-8, has a zero byte or is very long stays as it is.
        assert_eq!(Content::of(b"\xef\xbb\xbfa\r\nb\rc".to_vec()), "a\nb\nc".into());
        for bytes in [vec![0xff], b"a\0".to_vec(), vec![b'a'; MAX_TEXT_BYTES + 1]] {
            assert!(matches!(Content::of(bytes), Content::Binary(_)));
        }
    }

    #[test]
    fn closing_the_last_file_leaves_an_empty_one() {
        let mut workspace = Workspace::from_single("a.py", "1");
        let old = workspace.active().id;
        workspace.close();
        assert_eq!(names(&workspace), ["main.py"]);
        assert_ne!(workspace.active().id, old);
    }

    #[test]
    fn breakpoints_stay_with_their_lines_and_between_visits() {
        let breakpoints = |workspace: &Workspace| workspace.active().breakpoints.iter().copied().collect::<Vec<_>>();
        let mut workspace = Workspace::from_single("a.py", "eins\nzwei\ndrei");
        workspace.toggle_breakpoint(2);
        for (text, expected) in [
            ("neu\neins\nzwei\ndrei", vec![3]),
            ("neu\neins\n\nzwei\ndrei", vec![4]),
            ("neu\neins\n\nzwei\n\ndrei", vec![4]),
            ("neu\neins\n\nzwei = 2\n\ndrei", vec![4]),
            ("eins\n\nzwei = 2\n\ndrei", vec![3]),
        ] {
            workspace.set_text(text.into());
            assert_eq!(breakpoints(&workspace), expected, "{text:?}");
        }
        let again = Workspace::from_json(&workspace.to_json()).unwrap();
        assert_eq!(breakpoints(&again), [3]);
        // Emptying the line keeps its breakpoint; deleting the line takes it along.
        workspace.set_text("eins\n\n\n\ndrei".into());
        assert_eq!(breakpoints(&workspace), [3]);
        workspace.set_text("eins\n\nzwei\n\ndrei".into());
        workspace.set_text("eins\n\n\ndrei".into());
        assert!(breakpoints(&workspace).is_empty());
    }

    #[test]
    fn only_names_and_texts_make_files_differ() {
        let mut ours = Workspace::from_single("a.py", "1");
        ours.new_file().unwrap();
        let mut theirs = ours.clone();
        theirs.select(1);
        theirs.toggle_breakpoint(1);
        theirs.mark_all_kept();
        assert!(ours.same_files(&theirs));
        theirs.set_text("2".into());
        assert!(!ours.same_files(&theirs));
        ours.close();
        assert!(!ours.same_files(&Workspace::default()));
    }

    #[test]
    fn written_files_never_overwrite_what_the_user_typed_meanwhile() {
        let mut workspace = Workspace::from_single("main.py", "code");
        workspace.open("log.txt", "a\n".into()).unwrap();
        workspace.open("notiz.txt", "x".into()).unwrap();
        let sent = workspace.sources();
        // The user types into notiz.txt while the program runs.
        workspace.set_text("x, edited".into());

        let taken = workspace.take_written(
            &sent,
            vec![source("log.txt", "a\nb\n"), source("notiz.txt", "y"), source("neu.csv", "1;2\n")],
        );
        assert_eq!(taken.written, ["log.txt", "neu.csv"]);
        assert_eq!(taken.kept_yours, ["notiz.txt"]);
        assert_eq!(workspace.active().text, "x, edited");
        assert_eq!(workspace.files()[1].text, "a\nb\n");
        assert!(workspace.files()[3].has_unsaved_work());
    }
}
