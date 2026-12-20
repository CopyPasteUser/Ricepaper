//! Tiny string table: English text is the key, German is looked up.
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with(setting, |k| std::env::var(k).ok())
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Auto => {
                let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
                    .iter()
                    .find_map(|k| var(k).filter(|v| !v.is_empty()))
                    .unwrap_or_default();
                if locale.to_ascii_lowercase().starts_with("de") {
                    Self::De
                } else {
                    Self::En
                }
            }
        }
    }
}

/// Translate an English UI string; unknown strings fall back to English.
pub fn tr(lang: Lang, key: &str) -> &str {
    if lang == Lang::En {
        return key;
    }
    German
        .iter()
        .find(|(en, _)| *en == key)
        .map_or(key, |(_, de)| de)
}

/// Whether a German entry exists (used by tests to catch missing strings).
pub fn has_german(key: &str) -> bool {
    German.iter().any(|(en, _)| *en == key)
}

#[allow(non_upper_case_globals)]
static German: &[(&str, &str)] = &[
    ("File", "Datei"),
    ("Edit", "Bearbeiten"),
    ("Format", "Format"),
    ("View", "Ansicht"),
    ("Help", "Hilfe"),
    ("New", "Neu"),
    ("Open...", "Öffnen..."),
    ("Open", "Öffnen"),
    ("Save", "Speichern"),
    ("Save As...", "Speichern unter..."),
    ("Recent files", "Zuletzt verwendet"),
    ("(none)", "(keine)"),
    ("Close tab", "Tab schließen"),
    ("Quit", "Beenden"),
    ("Find...", "Suchen..."),
    ("Find next", "Weitersuchen"),
    ("Find previous", "Vorheriger Treffer"),
    ("Replace...", "Ersetzen..."),
    ("Go to line...", "Gehe zu Zeile..."),
    ("Select all", "Alles auswählen"),
    ("Word wrap", "Zeilenumbruch"),
    ("Font", "Schriftart"),
    ("Monospace", "Festbreite"),
    ("Proportional", "Proportional"),
    ("Zoom in", "Vergrößern"),
    ("Zoom out", "Verkleinern"),
    ("Restore default zoom", "Zoom zurücksetzen"),
    ("Skin", "Darstellung"),
    ("Language", "Sprache"),
    ("Automatic", "Automatisch"),
    ("English", "Englisch"),
    ("German", "Deutsch"),
    ("About Ricepaper", "Über Ricepaper"),
    ("Keyboard shortcuts", "Tastenkürzel"),
    ("Untitled", "Unbenannt"),
    ("Find", "Suchen"),
    ("Replace", "Ersetzen"),
    ("Replace all", "Alle ersetzen"),
    ("Replace with", "Ersetzen durch"),
    ("Match case", "Groß-/Kleinschreibung"),
    ("Previous", "Zurück"),
    ("Next", "Weiter"),
    ("Not found", "Nicht gefunden"),
    ("Close", "Schließen"),
    ("Cancel", "Abbrechen"),
    ("Don't save", "Nicht speichern"),
    ("Save changes?", "Änderungen speichern?"),
    (
        "Do you want to save changes to",
        "Möchten Sie die Änderungen speichern in",
    ),
    ("Go to line", "Gehe zu Zeile"),
    ("Line number", "Zeilennummer"),
    ("Go", "Los"),
    ("Folder", "Ordner"),
    ("File name", "Dateiname"),
    ("Up", "Nach oben"),
    ("Open file", "Datei öffnen"),
    ("Save file as", "Datei speichern unter"),
    ("Overwrite file?", "Datei überschreiben?"),
    (
        "already exists. Replace it?",
        "existiert bereits. Ersetzen?",
    ),
    ("Overwrite", "Überschreiben"),
    ("Binary file", "Binärdatei"),
    (
        "looks like a binary file. Opening it as text may show garbage and saving may damage it.",
        "sieht wie eine Binärdatei aus. Als Text geöffnet kann sie Zeichenmüll zeigen und beim Speichern beschädigt werden.",
    ),
    ("Open anyway", "Trotzdem öffnen"),
    ("File too large", "Datei zu groß"),
    (
        "is larger than 50 MB and was not opened.",
        "ist größer als 50 MB und wurde nicht geöffnet.",
    ),
    (
        "Drop files here to open them",
        "Dateien hier ablegen zum Öffnen",
    ),
    ("Error", "Fehler"),
    ("OK", "OK"),
    ("Ln", "Zeile"),
    ("Col", "Spalte"),
    ("characters", "Zeichen"),
    ("replacements", "Ersetzungen"),
    ("Searching wrapped around", "Suche am Anfang fortgesetzt"),
    (
        "A small riceable text editor for RiceBowl.",
        "Ein kleiner, riceable Texteditor für RiceBowl.",
    ),
    ("Files", "Dateien"),
    ("Cut", "Ausschneiden"),
    ("Copy", "Kopieren"),
    ("Paste", "Einfügen"),
    ("Word wrap \u{2713}", "Zeilenumbruch \u{2713}"),
    ("More", "Mehr"),
    ("Settings", "Einstellungen"),
    ("Could not save", "Konnte nicht speichern"),
    ("Could not open", "Konnte nicht öffnen"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("Phantom", "Phantom"),
    ("System (follow rice)", "System (folgt dem Rice)"),
    ("Undo", "Rückgängig"),
    ("Redo", "Wiederholen"),
    ("Delete", "Löschen"),
    ("Time/Date", "Uhrzeit/Datum"),
    ("Font...", "Schriftart..."),
    ("Status bar", "Statusleiste"),
    ("Syntax highlighting", "Syntaxhervorhebung"),
    ("Print...", "Drucken..."),
    ("Print", "Drucken"),
    ("Exit", "Beenden"),
    ("Zoom", "Zoom"),
    ("Appearance", "Erscheinungsbild"),
    ("Light", "Hell"),
    ("Dark", "Dunkel"),
    (
        "Automatic (follow desktop)",
        "Automatisch (folgt dem Desktop)",
    ),
    (
        "The Luna skin has no dark variant, like Windows XP.",
        "Die Luna-Darstellung hat wie Windows XP keine dunkle Variante.",
    ),
    (
        "Printing needs CUPS (the lp command), which is not installed.",
        "Zum Drucken wird CUPS (der Befehl lp) benötigt, das nicht installiert ist.",
    ),
    ("Printer", "Drucker"),
    ("Default printer", "Standarddrucker"),
    ("Copies", "Exemplare"),
    (
        "No printer is set up in CUPS.",
        "In CUPS ist kein Drucker eingerichtet.",
    ),
    ("Sent to the printer.", "An den Drucker gesendet."),
    ("Printing failed", "Drucken fehlgeschlagen"),
    (
        "The document is sent as plain text through lp.",
        "Das Dokument wird als reiner Text über lp gesendet.",
    ),
    ("Encoding", "Codierung"),
    (
        "Saved as UTF-8: the text contains characters that Latin-1 cannot store.",
        "Als UTF-8 gespeichert: Der Text enthält Zeichen, die Latin-1 nicht speichern kann.",
    ),
    ("Note", "Hinweis"),
    ("Size", "Größe"),
    ("Typeface", "Schrift"),
    ("Sample", "Beispiel"),
    ("Bigger", "Größer"),
    ("Smaller", "Kleiner"),
    ("Show Fonts...", "Schriften einblenden..."),
    ("Window", "Fenster"),
    ("Minimize", "Im Dock ablegen"),
    ("Open Recent", "Benutzte Dokumente"),
    ("Find and Replace...", "Suchen und Ersetzen..."),
    ("Wrap to Page", "An Seite umbrechen"),
    ("Wrap to Window", "An Fenster umbrechen"),
    ("Insert Date and Time", "Datum und Uhrzeit einfügen"),
    ("Ricepaper Help", "Ricepaper-Hilfe"),
    ("Quit Ricepaper", "Ricepaper beenden"),
    ("Hide Status Bar", "Statusleiste ausblenden"),
    ("Show Status Bar", "Statusleiste einblenden"),
    ("Actual Size", "Originalgröße"),
    ("Select All", "Alles auswählen"),
    ("words", "Wörter"),
    ("Edited", "Bearbeitet"),
    ("Looking for printers...", "Drucker werden gesucht..."),
    (
        "Plain text is not highlighted. Markdown, JSON, TOML, shell, Python and Rust files are.",
        "Reiner Text wird nicht hervorgehoben, Markdown-, JSON-, TOML-, Shell-, Python- und Rust-Dateien schon.",
    ),
    (
        "The date command is not available.",
        "Der Befehl date ist nicht verfügbar.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_with_english_fallback() {
        assert_eq!(tr(Lang::De, "File"), "Datei");
        assert_eq!(tr(Lang::En, "File"), "File");
        assert_eq!(tr(Lang::De, "no such key"), "no such key");
    }

    #[test]
    fn language_resolution() {
        let de = |k: &str| (k == "LANG").then(|| "de_DE.UTF-8".to_owned());
        let en = |k: &str| (k == "LANG").then(|| "en_US.UTF-8".to_owned());
        assert_eq!(Lang::resolve_with(Language::Auto, de), Lang::De);
        assert_eq!(Lang::resolve_with(Language::Auto, en), Lang::En);
        assert_eq!(Lang::resolve_with(Language::English, de), Lang::En);
        assert_eq!(Lang::resolve_with(Language::German, en), Lang::De);
    }

    #[test]
    fn no_duplicate_keys() {
        let mut keys: Vec<_> = German.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }
}
