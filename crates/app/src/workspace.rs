//! The user's files: what the editor tabs show and what Python gets to see. The browser keeps them;
//! every file is a tab.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thonny_protocol::SourceFile;

pub const FIRST_NAME: &str = "main.py";
pub const MAX_FILES: usize = 50;
const MAX_NAME_BYTES: usize = 200;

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
}

impl OpenFile {
    /// Closing or replacing it would lose something.
    pub fn has_unsaved_work(&self) -> bool {
        !self.kept && !self.text.trim().is_empty()
    }

    fn replace_text(&mut self, text: String) {
        self.breakpoints = moved_breakpoints(&self.text, &text, &self.breakpoints);
        self.text = text;
        self.kept = false;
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
}

impl FileError {
    /// English text and translation key.
    pub fn message(self) -> &'static str {
        match self {
            Self::BadName => "This is not a usable file name.",
            Self::NameTaken => "A file with this name is already open.",
            Self::TooMany => "No more than 50 files can be open.",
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

/// Whether `name` can name a file beside the others, without folders.
pub fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && name != "."
        && name != ".."
        && name.trim() == name
        && !name.chars().any(|c| c.is_control() || c == '/' || c == '\\')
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
        let mut seen = BTreeSet::new();
        let files = files
            .into_iter()
            .map(|mut file| {
                if !is_file_name(&file.name) || seen.contains(&file.name) {
                    file.name = free_name(|name| seen.contains(name));
                }
                seen.insert(file.name.clone());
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

    pub fn select(&mut self, id: u64) {
        if let Some(at) = self.files.iter().position(|file| file.id == id) {
            self.active = at;
        }
    }

    pub fn set_text(&mut self, text: String) {
        let file = self.active_mut();
        if file.text != text {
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

    /// The same names with the same texts, whatever is on screen.
    pub fn same_files(&self, other: &Workspace) -> bool {
        self.files.len() == other.files.len()
            && self.files.iter().zip(&other.files).all(|(a, b)| a.name == b.name && a.text == b.text)
    }

    pub fn toggle_breakpoint(&mut self, line: u32) {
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
        let name = free_name(|name| self.position(name).is_some());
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
            .find(|name| blank || self.position(name).is_none())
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

    /// Whether opening `text` as `name` would lose something, so the user must be asked.
    pub fn open_would_lose_work(&self, name: &str, text: &str) -> bool {
        self.position(name).is_some_and(|at| self.files[at].has_unsaved_work() && self.files[at].text != text)
    }

    /// Shows a file from outside. It replaces an open one of the same name, or the untouched empty
    /// file a new user starts with.
    pub fn open(&mut self, name: &str, text: String) -> Result<(), FileError> {
        if !is_file_name(name) {
            return Err(FileError::BadName);
        }
        let blank = self.files.len() == 1 && self.files[0].name == FIRST_NAME && self.files[0].text.is_empty();
        match self.position(name).or(blank.then_some(0)) {
            Some(at) => {
                let file = &mut self.files[at];
                *file = OpenFile { id: file.id, name: name.to_owned(), text, kept: true, ..OpenFile::default() };
                self.active = at;
            }
            None => {
                self.push(OpenFile { name: name.to_owned(), text, kept: true, ..OpenFile::default() })?;
                self.active = self.files.len() - 1;
            }
        }
        Ok(())
    }

    /// Renames the active file.
    pub fn rename(&mut self, name: &str) -> Result<(), FileError> {
        if !is_file_name(name) {
            return Err(FileError::BadName);
        }
        if self.position(name).is_some_and(|at| at != self.active) {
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
        self.files.iter().map(|file| SourceFile { name: file.name.clone(), text: file.text.clone() }).collect()
    }

    /// Takes over what a program wrote. `sent` is what Python was given before it ran. The active
    /// file stays active.
    pub fn take_written(&mut self, sent: &[SourceFile], written: Vec<SourceFile>) -> Taken {
        let mut taken = Taken::default();
        for file in written {
            match self.position(&file.name) {
                Some(at) if self.files[at].text == file.text => {}
                Some(at) => {
                    let open = &mut self.files[at];
                    if sent.iter().any(|before| before.name == open.name && before.text == open.text) {
                        open.replace_text(file.text);
                        taken.written.push(file.name);
                    } else {
                        taken.kept_yours.push(file.name);
                    }
                }
                None => {
                    let name = file.name.clone();
                    let added = is_file_name(&name)
                        && self.push(OpenFile { name: file.name, text: file.text, ..OpenFile::default() }).is_ok();
                    if added { taken.written.push(name) } else { taken.refused.push(name) }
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
        SourceFile { name: name.into(), text: text.into() }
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
        let odd =
            r#"{"files":[{"name":"a.py","text":"1"},{"name":"a.py","text":"2"},{"name":"x/y","text":"3"}],"active":9}"#;
        let odd = Workspace::from_json(odd).unwrap();
        assert_eq!(names(&odd), ["a.py", "main.py", "untitled-1.py"]);
        assert_eq!(odd.sources().iter().map(|file| file.text.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
    }

    #[test]
    fn opening_replaces_the_empty_start_file_and_warns_before_losing_work() {
        let mut workspace = Workspace::default();
        workspace.open("spiel.py", "a".into()).unwrap();
        assert_eq!(names(&workspace), ["spiel.py"]);
        assert!(!workspace.open_would_lose_work("spiel.py", "b"), "a copy of it exists outside");
        workspace.set_text("changed".into());
        assert!(workspace.open_would_lose_work("spiel.py", "b"));
        assert!(!workspace.open_would_lose_work("spiel.py", "changed"));
        workspace.open("daten.txt", "1".into()).unwrap();
        assert_eq!(names(&workspace), ["spiel.py", "daten.txt"]);
    }

    #[test]
    fn names_stay_unique_and_without_folders() {
        let mut workspace = Workspace::default();
        workspace.new_file().unwrap();
        assert_eq!(workspace.rename("main.py"), Err(FileError::NameTaken));
        for bad in ["", "..", "a/b.py", "a\\b.py", " a.py", "a\n.py"] {
            assert_eq!(workspace.rename(bad), Err(FileError::BadName), "{bad:?}");
        }
        assert_eq!(workspace.rename("grüße.py"), Ok(()));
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
