//! Multi-language string tables: English is the key; German and Romanian are complete.
//! French, Spanish, Italian, Portuguese, Dutch and Polish cover core UI labels.
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
    Ro,
    Fr,
    Es,
    It,
    Pt,
    Nl,
    Pl,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with_prefs(
            setting,
            |k| std::env::var(k).ok(),
            read_ricebowl_ui_language(),
        )
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        Self::resolve_with_prefs(setting, var, None)
    }

    pub fn resolve_with_prefs(
        setting: Language,
        var: impl Fn(&str) -> Option<String>,
        ricebowl_pref: Option<String>,
    ) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Romanian => Self::Ro,
            Language::French => Self::Fr,
            Language::Spanish => Self::Es,
            Language::Italian => Self::It,
            Language::Portuguese => Self::Pt,
            Language::Dutch => Self::Nl,
            Language::Polish => Self::Pl,
            Language::Auto => {
                for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE"] {
                    if let Some(val) = var(key).filter(|v| !v.is_empty()) {
                        return Self::from_locale(&val);
                    }
                }
                if let Some(pref) = ricebowl_pref.filter(|v| !v.is_empty() && v != "auto") {
                    return Self::from_locale(&pref);
                }
                if let Some(val) = var("LANG").filter(|v| !v.is_empty()) {
                    return Self::from_locale(&val);
                }
                Self::En
            }
        }
    }

    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.split(':').next().unwrap_or("");
        let code = primary.split(['_', '-', '.', '@']).next().unwrap_or("");
        if code.eq_ignore_ascii_case("de") {
            Self::De
        } else if code.eq_ignore_ascii_case("ro") {
            Self::Ro
        } else if code.eq_ignore_ascii_case("fr") {
            Self::Fr
        } else if code.eq_ignore_ascii_case("es") {
            Self::Es
        } else if code.eq_ignore_ascii_case("it") {
            Self::It
        } else if code.eq_ignore_ascii_case("pt") {
            Self::Pt
        } else if code.eq_ignore_ascii_case("nl") {
            Self::Nl
        } else if code.eq_ignore_ascii_case("pl") {
            Self::Pl
        } else {
            Self::En
        }
    }
}

/// Safely read ``$XDG_CONFIG_HOME/ricebowl/ui-language.json`` (rejects symlinks & oversized files).
pub fn read_ricebowl_ui_language() -> Option<String> {
    use std::path::PathBuf;
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    let path = base.join("ricebowl").join("ui-language.json");
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > 1024 {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    if !text.contains("\"version\": 1") && !text.contains("\"version\":1") {
        return None;
    }
    let (_, after) = text.split_once("\"language\"")?;
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let rest = after.strip_prefix('"')?;
    let (code, _) = rest.split_once('"')?;
    (code != "auto" && !code.is_empty()).then(|| code.to_owned())
}

fn lookup<'a>(table: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(en, _)| *en == key).map(|(_, val)| *val)
}

/// Translate an English UI string; unknown strings fall back to English.
pub fn tr(lang: Lang, key: &str) -> &str {
    match lang {
        Lang::En => key,
        Lang::De => lookup(German, key).unwrap_or(key),
        Lang::Ro => lookup(Romanian, key).unwrap_or(key),
        Lang::Fr => lookup(French, key).unwrap_or(key),
        Lang::Es => lookup(Spanish, key).unwrap_or(key),
        Lang::It => lookup(Italian, key).unwrap_or(key),
        Lang::Pt => lookup(Portuguese, key).unwrap_or(key),
        Lang::Nl => lookup(Dutch, key).unwrap_or(key),
        Lang::Pl => lookup(Polish, key).unwrap_or(key),
    }
}

/// Format a menu label for a `Language` variant using native names + `(partly English)`.
pub fn language_menu_label(lang: Lang, setting: Language) -> String {
    if setting == Language::Auto {
        tr(lang, "Automatic").to_owned()
    } else if setting.is_partial() {
        format!("{} ({})", setting.native_label(), tr(lang, "partly English"))
    } else {
        setting.native_label().to_owned()
    }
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
    ("partly English", "teilweise Englisch"),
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

#[allow(non_upper_case_globals)]
static Romanian: &[(&str, &str)] = &[
    ("File", "Fișier"),
    ("Edit", "Editare"),
    ("Format", "Format"),
    ("View", "Vizualizare"),
    ("Help", "Ajutor"),
    ("New", "Nou"),
    ("Open...", "Deschide..."),
    ("Open", "Deschide"),
    ("Save", "Salvează"),
    ("Save As...", "Salvează ca..."),
    ("Recent files", "Fișiere recente"),
    ("(none)", "(niciunul)"),
    ("Close tab", "Închide fila"),
    ("Quit", "Ieșire"),
    ("Find...", "Caută..."),
    ("Find next", "Caută următorul"),
    ("Find previous", "Caută anteriorul"),
    ("Replace...", "Înlocuiește..."),
    ("Go to line...", "Mergi la linia..."),
    ("Select all", "Selectează tot"),
    ("Word wrap", "Încadrare text"),
    ("Font", "Font"),
    ("Monospace", "Monospațiat"),
    ("Proportional", "Proporțional"),
    ("Zoom in", "Mărește"),
    ("Zoom out", "Micșorează"),
    ("Restore default zoom", "Resetează zoomul"),
    ("Skin", "Temă"),
    ("Language", "Limbă"),
    ("Automatic", "Automat"),
    ("English", "Engleză"),
    ("German", "Germană"),
    ("partly English", "parțial engleză"),
    ("About Ricepaper", "Despre Ricepaper"),
    ("Keyboard shortcuts", "Comenzi rapide"),
    ("Untitled", "Fără titlu"),
    ("Find", "Caută"),
    ("Replace", "Înlocuiește"),
    ("Replace all", "Înlocuiește tot"),
    ("Replace with", "Înlocuiește cu"),
    ("Match case", "Potrivire majuscule"),
    ("Previous", "Anterior"),
    ("Next", "Următor"),
    ("Not found", "Nu a fost găsit"),
    ("Close", "Închide"),
    ("Cancel", "Anulează"),
    ("Don't save", "Nu salva"),
    ("Save changes?", "Salvați modificările?"),
    ("Do you want to save changes to", "Doriți să salvați modificările pentru"),
    ("Go to line", "Mergi la linie"),
    ("Line number", "Numărul liniei"),
    ("Go", "Mergi"),
    ("Folder", "Dosar"),
    ("File name", "Nume fișier"),
    ("Up", "Sus"),
    ("Open file", "Deschide fișier"),
    ("Save file as", "Salvează fișierul ca"),
    ("Overwrite file?", "Suprascrieți fișierul?"),
    ("already exists. Replace it?", "există deja. Îl înlocuiți?"),
    ("Overwrite", "Suprascrie"),
    ("Binary file", "Fișier binar"),
    ("looks like a binary file. Opening it as text may show garbage and saving may damage it.", "pare a fi un fișier binar. Deschiderea ca text poate afișa caractere invalide, iar salvarea îl poate deteriora."),
    ("Open anyway", "Deschide oricum"),
    ("File too large", "Fișier prea mare"),
    ("is larger than 50 MB and was not opened.", "este mai mare de 50 MB și nu a fost deschis."),
    ("Drop files here to open them", "Trageți fișiere aici pentru a le deschide"),
    ("Error", "Eroare"),
    ("OK", "OK"),
    ("Ln", "Lin"),
    ("Col", "Col"),
    ("characters", "caractere"),
    ("replacements", "înlocuiri"),
    ("Searching wrapped around", "Căutarea a continuat de la început"),
    ("A small riceable text editor for RiceBowl.", "Un mic editor de text adaptabil pentru RiceBowl."),
    ("Files", "Fișiere"),
    ("Cut", "Decupează"),
    ("Copy", "Copiază"),
    ("Paste", "Lipește"),
    ("Word wrap \u{2713}", "Încadrare text \u{2713}"),
    ("More", "Mai mult"),
    ("Settings", "Setări"),
    ("Could not save", "Nu s-a putut salva"),
    ("Could not open", "Nu s-a putut deschide"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("Phantom", "Phantom"),
    ("System (follow rice)", "Sistem (urmează rice-ul)"),
    ("Undo", "Anulează"),
    ("Redo", "Refă"),
    ("Delete", "Șterge"),
    ("Time/Date", "Oră/Dată"),
    ("Font...", "Font..."),
    ("Status bar", "Bară de stare"),
    ("Syntax highlighting", "Evidențiere sintaxă"),
    ("Print...", "Tipărește..."),
    ("Print", "Tipărește"),
    ("Exit", "Ieșire"),
    ("Zoom", "Zoom"),
    ("Appearance", "Aspect"),
    ("Light", "Luminos"),
    ("Dark", "Întunecat"),
    ("Automatic (follow desktop)", "Automat (urmează desktopul)"),
    ("The Luna skin has no dark variant, like Windows XP.", "Tema Luna nu are variantă întunecată, la fel ca Windows XP."),
    ("Printing needs CUPS (the lp command), which is not installed.", "Tipărirea necesită CUPS (comanda lp), care nu este instalată."),
    ("Printer", "Imprimantă"),
    ("Default printer", "Imprimantă implicită"),
    ("Copies", "Exemplare"),
    ("No printer is set up in CUPS.", "Nu există nicio imprimantă configurată în CUPS."),
    ("Sent to the printer.", "Trimis la imprimantă."),
    ("Printing failed", "Tipărirea a eșuat"),
    ("The document is sent as plain text through lp.", "Documentul este trimis ca text simplu prin lp."),
    ("Encoding", "Codare"),
    ("Saved as UTF-8: the text contains characters that Latin-1 cannot store.", "Salvat ca UTF-8: textul conține caractere pe care Latin-1 nu le poate stoca."),
    ("Note", "Notă"),
    ("Size", "Dimensiune"),
    ("Typeface", "Tip de font"),
    ("Sample", "Exemplu"),
    ("Bigger", "Mai mare"),
    ("Smaller", "Mai mic"),
    ("Show Fonts...", "Afișează fonturile..."),
    ("Window", "Fereastră"),
    ("Minimize", "Minimizează"),
    ("Open Recent", "Deschide recente"),
    ("Find and Replace...", "Caută și înlocuiește..."),
    ("Wrap to Page", "Încadrează la pagină"),
    ("Wrap to Window", "Încadrează la fereastră"),
    ("Insert Date and Time", "Inserează data și ora"),
    ("Ricepaper Help", "Ajutor Ricepaper"),
    ("Quit Ricepaper", "Ieșire din Ricepaper"),
    ("Hide Status Bar", "Ascunde bara de stare"),
    ("Show Status Bar", "Afișează bara de stare"),
    ("Actual Size", "Dimensiune reală"),
    ("Select All", "Selectează tot"),
    ("words", "cuvinte"),
    ("Edited", "Modificat"),
    ("Looking for printers...", "Se caută imprimante..."),
    ("Plain text is not highlighted. Markdown, JSON, TOML, shell, Python and Rust files are.", "Textul simplu nu este evidențiat; fișierele Markdown, JSON, TOML, shell, Python și Rust sunt."),
    ("The date command is not available.", "Comanda date nu este disponibilă."),
];

#[allow(non_upper_case_globals)]
static French: &[(&str, &str)] = &[
    ("File", "Fichier"),
    ("Edit", "Édition"),
    ("Format", "Format"),
    ("View", "Affichage"),
    ("Image", "Image"),
    ("Help", "Aide"),
    ("New", "Nouveau"),
    ("Open", "Ouvrir"),
    ("Open...", "Ouvrir..."),
    ("Save", "Enregistrer"),
    ("Save As...", "Enregistrer sous..."),
    ("Quit", "Quitter"),
    ("Close", "Fermer"),
    ("Cancel", "Annuler"),
    ("OK", "OK"),
    ("Error", "Erreur"),
    ("Copy", "Copier"),
    ("Cut", "Couper"),
    ("Paste", "Coller"),
    ("Undo", "Annuler"),
    ("Redo", "Rétablir"),
    ("Delete", "Supprimer"),
    ("Find", "Rechercher"),
    ("Replace", "Remplacer"),
    ("Previous", "Précédent"),
    ("Next", "Suivant"),
    ("Settings", "Paramètres"),
    ("More", "Plus"),
    ("Skin", "Thème"),
    ("Appearance", "Apparence"),
    ("Light", "Clair"),
    ("Dark", "Sombre"),
    ("Automatic (follow desktop)", "Automatique (suivre le bureau)"),
    ("System (follow rice)", "Système (suivre le rice)"),
    ("Language", "Langue"),
    ("Automatic", "Automatique"),
    ("English", "Anglais"),
    ("German", "Allemand"),
    ("partly English", "partiellement en anglais"),
    ("Keyboard shortcuts", "Raccourcis clavier"),
    ("Folder", "Dossier"),
    ("Up", "Monter"),
    ("Name", "Nom"),
    ("Size", "Taille"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Zoom avant"),
    ("Zoom out", "Zoom arrière"),
    ("Rescan", "Rescanner"),
    ("History", "Historique"),
    ("Result", "Résultat"),
    ("Extract", "Extraire"),
    ("Extract all", "Tout extraire"),
    ("Create", "Créer"),
    ("Print", "Imprimer"),
    ("Print...", "Imprimer..."),
];

#[allow(non_upper_case_globals)]
static Spanish: &[(&str, &str)] = &[
    ("File", "Archivo"),
    ("Edit", "Editar"),
    ("Format", "Formato"),
    ("View", "Ver"),
    ("Image", "Imagen"),
    ("Help", "Ayuda"),
    ("New", "Nuevo"),
    ("Open", "Abrir"),
    ("Open...", "Abrir..."),
    ("Save", "Guardar"),
    ("Save As...", "Guardar como..."),
    ("Quit", "Salir"),
    ("Close", "Cerrar"),
    ("Cancel", "Cancelar"),
    ("OK", "Aceptar"),
    ("Error", "Error"),
    ("Copy", "Copiar"),
    ("Cut", "Cortar"),
    ("Paste", "Pegar"),
    ("Undo", "Deshacer"),
    ("Redo", "Rehacer"),
    ("Delete", "Eliminar"),
    ("Find", "Buscar"),
    ("Replace", "Reemplazar"),
    ("Previous", "Anterior"),
    ("Next", "Siguiente"),
    ("Settings", "Configuración"),
    ("More", "Más"),
    ("Skin", "Tema"),
    ("Appearance", "Aspecto"),
    ("Light", "Claro"),
    ("Dark", "Oscuro"),
    ("Automatic (follow desktop)", "Automático (seguir escritorio)"),
    ("System (follow rice)", "Sistema (seguir el rice)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("English", "Inglés"),
    ("German", "Alemán"),
    ("partly English", "parcialmente en inglés"),
    ("Keyboard shortcuts", "Atajos de teclado"),
    ("Folder", "Carpeta"),
    ("Up", "Subir"),
    ("Name", "Nombre"),
    ("Size", "Tamaño"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Acercar"),
    ("Zoom out", "Alejar"),
    ("Rescan", "Volver a escanear"),
    ("History", "Historial"),
    ("Result", "Resultado"),
    ("Extract", "Extraer"),
    ("Extract all", "Extraer todo"),
    ("Create", "Crear"),
    ("Print", "Imprimir"),
    ("Print...", "Imprimir..."),
];

#[allow(non_upper_case_globals)]
static Italian: &[(&str, &str)] = &[
    ("File", "File"),
    ("Edit", "Modifica"),
    ("Format", "Formato"),
    ("View", "Visualizza"),
    ("Image", "Immagine"),
    ("Help", "Aiuto"),
    ("New", "Nuovo"),
    ("Open", "Apri"),
    ("Open...", "Apri..."),
    ("Save", "Salva"),
    ("Save As...", "Salva con nome..."),
    ("Quit", "Esci"),
    ("Close", "Chiudi"),
    ("Cancel", "Annulla"),
    ("OK", "OK"),
    ("Error", "Errore"),
    ("Copy", "Copia"),
    ("Cut", "Taglia"),
    ("Paste", "Incolla"),
    ("Undo", "Annulla"),
    ("Redo", "Ripristina"),
    ("Delete", "Elimina"),
    ("Find", "Trova"),
    ("Replace", "Sostituisci"),
    ("Previous", "Precedente"),
    ("Next", "Successivo"),
    ("Settings", "Impostazioni"),
    ("More", "Altro"),
    ("Skin", "Tema"),
    ("Appearance", "Aspetto"),
    ("Light", "Chiaro"),
    ("Dark", "Scuro"),
    ("Automatic (follow desktop)", "Automatico (segui il desktop)"),
    ("System (follow rice)", "Sistema (segui il rice)"),
    ("Language", "Lingua"),
    ("Automatic", "Automatico"),
    ("English", "Inglese"),
    ("German", "Tedesco"),
    ("partly English", "parzialmente in inglese"),
    ("Keyboard shortcuts", "Scorciatoie da tastiera"),
    ("Folder", "Cartella"),
    ("Up", "Su"),
    ("Name", "Nome"),
    ("Size", "Dimensione"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Ingrandisci"),
    ("Zoom out", "Riduci"),
    ("Rescan", "Riesegui scansione"),
    ("History", "Cronologia"),
    ("Result", "Risultato"),
    ("Extract", "Estrai"),
    ("Extract all", "Estrai tutto"),
    ("Create", "Crea"),
    ("Print", "Stampa"),
    ("Print...", "Stampa..."),
];

#[allow(non_upper_case_globals)]
static Portuguese: &[(&str, &str)] = &[
    ("File", "Ficheiro"),
    ("Edit", "Editar"),
    ("Format", "Formato"),
    ("View", "Ver"),
    ("Image", "Imagem"),
    ("Help", "Ajuda"),
    ("New", "Novo"),
    ("Open", "Abrir"),
    ("Open...", "Abrir..."),
    ("Save", "Guardar"),
    ("Save As...", "Guardar como..."),
    ("Quit", "Sair"),
    ("Close", "Fechar"),
    ("Cancel", "Cancelar"),
    ("OK", "OK"),
    ("Error", "Erro"),
    ("Copy", "Copiar"),
    ("Cut", "Cortar"),
    ("Paste", "Colar"),
    ("Undo", "Desfazer"),
    ("Redo", "Refazer"),
    ("Delete", "Eliminar"),
    ("Find", "Procurar"),
    ("Replace", "Substituir"),
    ("Previous", "Anterior"),
    ("Next", "Seguinte"),
    ("Settings", "Definições"),
    ("More", "Mais"),
    ("Skin", "Tema"),
    ("Appearance", "Aspeto"),
    ("Light", "Claro"),
    ("Dark", "Escuro"),
    ("Automatic (follow desktop)", "Automático (seguir ambiente)"),
    ("System (follow rice)", "Sistema (seguir o rice)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("English", "Inglês"),
    ("German", "Alemão"),
    ("partly English", "parcialmente em inglês"),
    ("Keyboard shortcuts", "Atalhos de teclado"),
    ("Folder", "Pasta"),
    ("Up", "Acima"),
    ("Name", "Nome"),
    ("Size", "Tamanho"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Ampliar"),
    ("Zoom out", "Reduzir"),
    ("Rescan", "Voltar a analisar"),
    ("History", "Histórico"),
    ("Result", "Resultado"),
    ("Extract", "Extrair"),
    ("Extract all", "Extrair tudo"),
    ("Create", "Criar"),
    ("Print", "Imprimir"),
    ("Print...", "Imprimir..."),
];

#[allow(non_upper_case_globals)]
static Dutch: &[(&str, &str)] = &[
    ("File", "Bestand"),
    ("Edit", "Bewerken"),
    ("Format", "Opmaak"),
    ("View", "Beeld"),
    ("Image", "Afbeelding"),
    ("Help", "Help"),
    ("New", "Nieuw"),
    ("Open", "Openen"),
    ("Open...", "Openen..."),
    ("Save", "Opslaan"),
    ("Save As...", "Opslaan als..."),
    ("Quit", "Afsluiten"),
    ("Close", "Sluiten"),
    ("Cancel", "Annuleren"),
    ("OK", "OK"),
    ("Error", "Fout"),
    ("Copy", "Kopiëren"),
    ("Cut", "Knippen"),
    ("Paste", "Plakken"),
    ("Undo", "Ongedaan maken"),
    ("Redo", "Opnieuw"),
    ("Delete", "Verwijderen"),
    ("Find", "Zoeken"),
    ("Replace", "Vervangen"),
    ("Previous", "Vorige"),
    ("Next", "Volgende"),
    ("Settings", "Instellingen"),
    ("More", "Meer"),
    ("Skin", "Thema"),
    ("Appearance", "Weergave"),
    ("Light", "Licht"),
    ("Dark", "Donker"),
    ("Automatic (follow desktop)", "Automatisch (bureaublad volgen)"),
    ("System (follow rice)", "Systeem (rice volgen)"),
    ("Language", "Taal"),
    ("Automatic", "Automatisch"),
    ("English", "Engels"),
    ("German", "Duits"),
    ("partly English", "gedeeltelijk in het Engels"),
    ("Keyboard shortcuts", "Sneltoetsen"),
    ("Folder", "Map"),
    ("Up", "Omhoog"),
    ("Name", "Naam"),
    ("Size", "Grootte"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Inzoomen"),
    ("Zoom out", "Uitzoomen"),
    ("Rescan", "Opnieuw scannen"),
    ("History", "Geschiedenis"),
    ("Result", "Resultaat"),
    ("Extract", "Uitpakken"),
    ("Extract all", "Alles uitpakken"),
    ("Create", "Maken"),
    ("Print", "Afdrukken"),
    ("Print...", "Afdrukken..."),
];

#[allow(non_upper_case_globals)]
static Polish: &[(&str, &str)] = &[
    ("File", "Plik"),
    ("Edit", "Edycja"),
    ("Format", "Format"),
    ("View", "Widok"),
    ("Image", "Obraz"),
    ("Help", "Pomoc"),
    ("New", "Nowy"),
    ("Open", "Otwórz"),
    ("Open...", "Otwórz..."),
    ("Save", "Zapisz"),
    ("Save As...", "Zapisz jako..."),
    ("Quit", "Zakończ"),
    ("Close", "Zamknij"),
    ("Cancel", "Anuluj"),
    ("OK", "OK"),
    ("Error", "Błąd"),
    ("Copy", "Kopiuj"),
    ("Cut", "Wytnij"),
    ("Paste", "Wklej"),
    ("Undo", "Cofnij"),
    ("Redo", "Ponów"),
    ("Delete", "Usuń"),
    ("Find", "Znajdź"),
    ("Replace", "Zamień"),
    ("Previous", "Poprzedni"),
    ("Next", "Następny"),
    ("Settings", "Ustawienia"),
    ("More", "Więcej"),
    ("Skin", "Motyw"),
    ("Appearance", "Wygląd"),
    ("Light", "Jasny"),
    ("Dark", "Ciemny"),
    ("Automatic (follow desktop)", "Automatyczny (jak pulpit)"),
    ("System (follow rice)", "Systemowy (jak rice)"),
    ("Language", "Język"),
    ("Automatic", "Automatyczny"),
    ("English", "Angielski"),
    ("German", "Niemiecki"),
    ("partly English", "częściowo po angielsku"),
    ("Keyboard shortcuts", "Skróty klawiszowe"),
    ("Folder", "Folder"),
    ("Up", "W górę"),
    ("Name", "Nazwa"),
    ("Size", "Rozmiar"),
    ("Zoom", "Powiększenie"),
    ("Zoom in", "Powiększ"),
    ("Zoom out", "Pomniejsz"),
    ("Rescan", "Skanuj ponownie"),
    ("History", "Historia"),
    ("Result", "Wynik"),
    ("Extract", "Rozpakuj"),
    ("Extract all", "Rozpakuj wszystko"),
    ("Create", "Utwórz"),
    ("Print", "Drukuj"),
    ("Print...", "Drukuj..."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_with_english_fallback() {
        assert_eq!(tr(Lang::De, "Quit"), "Beenden");
        assert_eq!(tr(Lang::Ro, "Quit"), "Ieșire");
        assert_eq!(tr(Lang::En, "Quit"), "Quit");
        assert_eq!(tr(Lang::De, "no such key"), "no such key");
    }

    #[test]
    fn romanian_covers_all_german_keys_without_cedillas() {
        for (en, _) in German {
            let ro = lookup(Romanian, en).unwrap_or_else(|| panic!("missing RO for {en:?}"));
            assert!(!ro.trim().is_empty(), "empty RO for {en:?}");
            assert!(!ro.chars().any(|c| matches!(c, 'ş' | 'ţ' | 'Ş' | 'Ţ')), "cedilla in {ro:?}");
        }
    }

    #[test]
    fn unified_language_resolution() {
        let de = |k: &str| (k == "LANG").then(|| "de_DE.UTF-8".to_owned());
        let ro = |k: &str| (k == "LANGUAGE").then(|| "ro:en".to_owned());
        let debug = |k: &str| (k == "LANG").then(|| "debug".to_owned());
        let none = |_k: &str| None;
        assert_eq!(Lang::resolve_with(Language::Auto, de), Lang::De);
        assert_eq!(Lang::resolve_with(Language::Auto, ro), Lang::Ro);
        assert_eq!(Lang::resolve_with(Language::Auto, debug), Lang::En);
        assert_eq!(
            Lang::resolve_with_prefs(Language::Auto, none, Some("fr".to_owned())),
            Lang::Fr
        );
        assert_eq!(
            Lang::resolve_with_prefs(Language::Auto, ro, Some("es".to_owned())),
            Lang::Ro
        );
        assert_eq!(Lang::resolve_with(Language::Polish, de), Lang::Pl);
        assert_eq!(tr(Lang::Fr, "partly English"), "partiellement en anglais");
        assert_eq!(tr(Lang::Es, "Language"), "Idioma");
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
