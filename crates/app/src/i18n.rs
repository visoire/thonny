//! Translations with the English text as the key. A missing entry shows in English.
//!
//! This table covers the Phase 0 shell. Importing Thonny's `.po` catalogues is planned once their
//! licence has been checked.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    German,
    English,
}

impl Language {
    /// The BCP 47 tag.
    pub fn tag(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
        }
    }
}

pub fn tr(language: Language, key: &str) -> &str {
    match language {
        Language::English => key,
        Language::German => german(key).unwrap_or(key),
    }
}

fn german(key: &str) -> Option<&'static str> {
    Some(match key {
        "File" => "Datei",
        "Edit" => "Bearbeiten",
        "View" => "Ansicht",
        "Run" => "Ausführen",
        "New" => "Neu",
        "Open…" => "Öffnen…",
        "Open" => "Öffnen",
        "Save" => "Speichern",
        "Toggle comment" => "Kommentar an/aus",
        "Comment" => "Kommentar",
        "Run current script" => "Aktuelles Skript ausführen",
        "Debug current script (nicer)" => "Aktuelles Skript debuggen (schöner)",
        "Debug current script (faster)" => "Aktuelles Skript debuggen (schneller)",
        "Debug" => "Debuggen",
        "Fast" => "Schnell",
        "Step over" => "Drüber springen",
        "Over" => "Drüber",
        "Step into" => "Hineinspringen",
        "Into" => "Hinein",
        "Step out" => "Herausspringen",
        "Out" => "Heraus",
        "Resume" => "Weiter",
        "Run to cursor" => "Bis zum Cursor ausführen",
        "To cursor" => "Zum Cursor",
        "Step back" => "Schritt zurück",
        "Back" => "Zurück",
        "Stop/Restart backend" => "Anhalten/Neustarten",
        "Stop" => "Stopp",
        "Send EOF" => "EOF senden",
        "EOF" => "EOF",
        "Clear shell" => "Kommandozeile leeren",
        "Clear" => "Leeren",
        "Variables" => "Variablen",
        "Stack" => "Aufrufstapel",
        "Assistant" => "Assistent",
        "Editor" => "Editor",
        "Shell" => "Kommandozeile",
        "Switch to simple mode" => "Zum einfachen Modus wechseln",
        "Simple" => "Einfach",
        "Switch to regular mode" => "Zum normalen Modus wechseln",
        "Regular" => "Normal",
        "Change theme" => "Design wechseln",
        "Theme" => "Design",
        "Change language" => "Sprache wechseln",
        "Language" => "Sprache",
        "Increase font size" => "Schrift vergrößern",
        "Larger" => "Größer",
        "Decrease font size" => "Schrift verkleinern",
        "Smaller" => "Kleiner",
        "Name" => "Name",
        "Value" => "Wert",
        "Type" => "Typ",
        "Planned, not built yet" => "Geplant, noch nicht eingebaut",
        "Loading Python…" => "Python wird geladen…",
        "Python is not available" => "Python ist nicht verfügbar",
        "Ready" => "Bereit",
        "Running" => "Läuft",
        "Debugging" => "Debuggen",
        "Looking at an earlier step" => "Ansicht eines früheren Schritts",
        "No variables yet" => "Noch keine Variablen",
        "No call is active" => "Kein Aufruf aktiv",
        "No errors" => "Keine Fehler",
        "Explanations of errors are not built yet." => "Erklärungen zu Fehlern sind noch nicht eingebaut.",
        "Shell input" => "Eingabe in der Kommandozeile",
        "Program code" => "Programmcode",
        "Symbols" => "Zeichen",
        "Toolbar" => "Werkzeugleiste",
        "Breakpoint on line" => "Haltepunkt in Zeile",
        "The Python runtime is not installed on this server." => {
            "Die Python-Laufzeit ist auf diesem Server nicht installiert."
        }
        "input() and debugging need cross-origin isolation. Reload the page once." => {
            "input() und Debuggen brauchen Cross-Origin-Isolation. Bitte die Seite einmal neu laden."
        }
        "Python was restarted." => "Python wurde neu gestartet.",
        "Replace the current program? Changes that were not saved are lost." => {
            "Das aktuelle Programm ersetzen? Nicht gespeicherte Änderungen gehen verloren."
        }
        "The browser refused the download." => "Der Browser hat das Speichern abgelehnt.",
        "The file could not be read." => "Die Datei konnte nicht gelesen werden.",
        "The file is too large for the editor (more than 1 MB)." => {
            "Die Datei ist zu groß für den Editor (mehr als 1 MB)."
        }
        "Your program is not being kept in this browser. Use Save before you close the page." => {
            "Dein Programm wird in diesem Browser nicht aufbewahrt. Vor dem Schließen bitte speichern."
        }
        "The command could not be sent to Python." => "Der Befehl konnte nicht an Python gesendet werden.",
        "Python could not be answered" => "Python konnte keine Antwort erhalten",
        "Python stopped working. Press Stop to restart it." => "Python reagiert nicht mehr. Mit Stopp neu starten.",
        "(older output was removed)" => "(ältere Ausgabe wurde entfernt)",
        "Auto" => "Auto",
        "Light" => "Hell",
        "Dark" => "Dunkel",
        "Pre-alpha, partly usable · not a 1:1 copy of Thonny" => {
            "Pre-Alpha, teilweise produktiv · keine 1:1-Kopie von Thonny"
        }
        "Stop to edit the program" => "Zum Bearbeiten erst Stopp drücken",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MENUS;
    use crate::{CommandId, PanelId};

    #[test]
    fn every_command_menu_and_panel_has_a_german_text() {
        let keys = CommandId::ALL
            .iter()
            .flat_map(|command| [command.label(), command.caption()])
            .chain(MENUS.iter().map(|menu| menu.title))
            .chain(
                [PanelId::Editor, PanelId::Shell, PanelId::Variables, PanelId::Stack, PanelId::Assistant]
                    .map(PanelId::title),
            );
        for key in keys {
            assert!(german(key).is_some(), "no German text for {key:?}");
        }
    }
}
