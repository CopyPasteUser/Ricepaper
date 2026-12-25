//! The egui front end: four skins with genuinely different chrome.
//!
//! * Windows 10: Notepad layout, white page, File/Edit/Format/View/Help menu
//!   bar and Notepad's right-aligned status cells.
//! * Luna: XP Notepad, beige menu bar with blue highlight, sunken edit field
//!   and sunken status panels with a size grip.
//! * Mac: TextEdit in plain-text mode, Mac menu naming (Ricepaper / File /
//!   Edit / Format / View / Window / Help), optional "Wrap to Page" column.
//! * Phantom: noir-comic surface with its own window frame (`ui/surface.rs`).
mod surface;

use crate::{
    config::{
        self, Appearance, FONT_SIZE_MAX, FONT_SIZE_MIN, FontChoice, Language, Settings, Theme,
        ZOOM_MAX, ZOOM_MIN,
    },
    document::{Document, OpenError},
    highlight::{self, MAX_HIGHLIGHT_BYTES, Span, Syntax},
    i18n::{Lang, tr},
    phantom,
    skin::{self, Palette, rgb},
    system_scheme,
    text::{self, Encoding, LocalTime},
};
use eframe::egui::{
    self, Align, Align2, AtomExt, Color32, CornerRadius, FontFamily, FontId, Key, Margin,
    Modifiers, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    text_edit::TextEditState,
};
use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

const FONT_SIZES: [u32; 15] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48];

#[derive(Clone, Debug, Eq, PartialEq)]
enum Then {
    CloseTab(u64),
    Quit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DialogMode {
    Open,
    SaveAs,
}

struct FileDialog {
    mode: DialogMode,
    dir: PathBuf,
    dir_text: String,
    name: String,
    entries: Vec<(String, bool)>,
    error: Option<String>,
    doc_id: u64,
    then: Option<Then>,
    /// Save As only: the encoding to write.
    encoding: Encoding,
}

impl FileDialog {
    fn new(mode: DialogMode, dir: PathBuf, name: String, doc_id: u64, then: Option<Then>) -> Self {
        let mut dialog = Self {
            mode,
            dir_text: String::new(),
            dir,
            name,
            entries: Vec::new(),
            error: None,
            doc_id,
            then,
            encoding: Encoding::Utf8,
        };
        dialog.refresh();
        dialog
    }

    fn refresh(&mut self) {
        self.dir_text = self.dir.display().to_string();
        match list_dir(&self.dir) {
            Ok(entries) => {
                self.entries = entries;
                self.error = None;
            }
            Err(error) => {
                self.entries.clear();
                self.error = Some(error.to_string());
            }
        }
    }

    fn enter(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.refresh();
    }
}

/// Directories first, then files; hidden entries are skipped.
fn list_dir(dir: &Path) -> std::io::Result<Vec<(String, bool)>> {
    let mut entries: Vec<(String, bool)> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (!name.starts_with('.')).then(|| (name, e.path().is_dir()))
        })
        .collect();
    entries.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    Ok(entries)
}

enum Dialog {
    Unsaved {
        doc_id: u64,
        then: Then,
    },
    File(FileDialog),
    Overwrite {
        path: PathBuf,
        doc_id: u64,
        then: Option<Then>,
        encoding: Encoding,
    },
    GoTo(String),
    Binary(PathBuf),
    Message {
        title: String,
        text: String,
    },
    Font {
        size: u32,
        font: FontChoice,
    },
    Print {
        copies: String,
        /// `None` while `lpstat` is still running.
        printers: Option<Vec<String>>,
        printer: Option<String>,
    },
    About,
    Shortcuts,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    CloseTab,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    TimeDate,
    Find,
    Replace,
    FindNext,
    FindPrev,
    GoTo,
    SelectAll,
    ToggleWrap,
    ToggleWrapToPage,
    ToggleStatusBar,
    ToggleHighlight,
    FontDialog,
    FontBigger,
    FontSmaller,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    OpenPath(PathBuf),
    SelectTab(usize),
    SetTheme(Theme),
    SetLanguage(Language),
    SetAppearance(Appearance),
    Minimize,
    ToggleMaximize,
    ShowAbout,
    ShowShortcuts,
}

#[derive(Default)]
struct FindBar {
    open: bool,
    replace: bool,
    query: String,
    replacement: String,
    match_case: bool,
    focus: bool,
    status: String,
}

/// Highlighting result for the last text seen by the layouter.
#[derive(Default)]
struct HighlightCache {
    key: Option<(u64, usize, Syntax)>,
    spans: Arc<Vec<Span>>,
}

impl HighlightCache {
    fn spans_for(&mut self, text: &str, syntax: Syntax) -> Arc<Vec<Span>> {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let key = (hasher.finish(), text.len(), syntax);
        if self.key != Some(key) {
            self.spans = Arc::new(highlight::tokenize(text, syntax));
            self.key = Some(key);
        }
        Arc::clone(&self.spans)
    }
}

/// Status bar numbers, recomputed only when the text or caret changes.
#[derive(Clone, Copy, Default)]
struct Stats {
    key: (u64, u64, usize),
    line: usize,
    col: usize,
    chars: usize,
    words: Option<usize>,
}

/// Fills one drop-down menu.
type MenuFn = fn(&mut RicepaperApp, &mut egui::Ui);

pub struct RicepaperApp {
    settings: Settings,
    lang: Lang,
    skin: Theme,
    dark: bool,
    /// Desktop preference from the RiceBowl rice (portal), `None` when unknown.
    system_dark: Option<bool>,
    _scheme_watcher: system_scheme::Watcher,
    active_theme: Option<crate::active_theme::ActiveTheme>,
    _theme_watcher: Option<crate::active_theme::Watcher>,
    /// Last seen window focus, to re-detect the live rice on regaining it.
    was_focused: bool,
    docs: Vec<Document>,
    active: usize,
    next_id: u64,
    dialog: Option<Dialog>,
    find: FindBar,
    actions: Vec<Action>,
    allow_close: bool,
    scroll_to: Option<usize>,
    focus_editor: bool,
    last_title: String,
    cursor: (usize, usize),
    lp: Option<PathBuf>,
    highlight_cache: HighlightCache,
    stats: Stats,
    maximized: bool,
    icon: Option<egui::TextureHandle>,
    printer_list: Option<mpsc::Receiver<Vec<String>>>,
    /// Frames left to wait for the clipboard after Edit > Paste.
    pending_paste: u8,
}

/// Find an executable on `PATH`.
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// The 128 px app icon, for the window/taskbar and the About box.
pub fn app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/ricepaper-128.png")).ok()
}

/// Clipboard text through `wl-paste` (Wayland) or `xclip` (X11).
fn system_clipboard() -> Option<String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let (tool, args): (&str, &[&str]) = if wayland {
        ("wl-paste", &["--no-newline", "--type", "text"])
    } else {
        ("xclip", &["-o", "-selection", "clipboard"])
    };
    let tool = find_in_path(tool)?;
    let out = Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !text.is_empty()).then_some(text)
}

fn local_time() -> Option<LocalTime> {
    let out = Command::new("date").arg("+%Y %m %d %H %M").output().ok()?;
    LocalTime::parse(&String::from_utf8_lossy(&out.stdout))
}

impl RicepaperApp {
    pub fn new(ctx: &egui::Context, settings: Settings, files: Vec<PathBuf>) -> Self {
        let lang = Lang::resolve(settings.language);
        let skin = settings.theme.resolve(config::detect_rice());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        skin::load_fonts(ctx, skin);
        let mut app = Self {
            settings,
            lang,
            skin,
            dark: false,
            system_dark: system_scheme::current(),
            _scheme_watcher: system_scheme::Watcher::start(ctx.clone()),
            active_theme: crate::active_theme::load(),
            _theme_watcher: crate::active_theme::Watcher::start(ctx.clone()),
            was_focused: true,
            docs: vec![Document::new(0)],
            active: 0,
            next_id: 1,
            dialog: None,
            find: FindBar::default(),
            actions: Vec::new(),
            allow_close: false,
            scroll_to: None,
            focus_editor: true,
            last_title: String::new(),
            cursor: (0, 0),
            lp: find_in_path("lp"),
            highlight_cache: HighlightCache::default(),
            stats: Stats {
                key: (u64::MAX, 0, 0),
                ..Stats::default()
            },
            maximized: false,
            printer_list: None,
            pending_paste: 0,
            icon: app_icon().map(|icon| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                ctx.load_texture("ricepaper-icon", image, egui::TextureOptions::LINEAR)
            }),
        };
        app.dark = app.wants_dark(ctx);
        skin::apply_visuals(ctx, skin, app.dark);
        for file in files {
            app.open_path(file);
        }
        app
    }

    fn t(&self, key: &'static str) -> &'static str {
        tr(self.lang, key)
    }

    fn doc(&self) -> &Document {
        &self.docs[self.active]
    }

    fn editor_id(&self) -> egui::Id {
        egui::Id::new(("ricepaper-editor", self.doc().id))
    }

    fn palette(&self) -> Palette {
        let custom = (self.settings.theme == Theme::System)
            .then_some(self.active_theme.as_ref())
            .flatten();
        skin::palette_with_override(self.skin, self.dark, custom)
    }

    fn syntax(&self) -> Option<Syntax> {
        Syntax::from_path(self.doc().path.as_deref())
    }

    fn wants_dark(&self, ctx: &egui::Context) -> bool {
        config::resolve_dark(self.settings.appearance, self.system_dark, || {
            ctx.system_theme() == Some(egui::Theme::Dark)
        })
    }

    fn refresh_visuals(&mut self, ctx: &egui::Context) {
        self.dark = self.wants_dark(ctx);
        skin::apply_visuals_with_palette(ctx, self.skin, self.palette());
    }

    /// Re-resolve the `System` skin from the live rice. Only a real change
    /// reloads fonts and visuals; explicit skins are left alone. No timer:
    /// called at focus gain, when `active-theme.toml` changes, or on scheme change.
    fn refresh_live_skin(&mut self, ctx: &egui::Context) {
        if self.settings.theme != Theme::System {
            return;
        }
        let next_active = crate::active_theme::load();
        let skin = self.settings.theme.resolve(config::detect_rice());
        if skin != self.skin || next_active != self.active_theme {
            let skin_changed = skin != self.skin;
            self.active_theme = next_active;
            self.skin = skin;
            if skin_changed {
                skin::load_fonts(ctx, skin);
            }
            self.refresh_visuals(ctx);
            ctx.request_repaint();
        }
    }

    fn save_settings(&self) {
        if let Err(error) = self.settings.save() {
            eprintln!("ricepaper: could not save settings: {error}");
        }
    }

    fn show_message(&mut self, title: &str, text: String) {
        self.dialog = Some(Dialog::Message {
            title: title.to_owned(),
            text,
        });
    }

    fn start_dir(&self) -> PathBuf {
        self.doc()
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/"))
    }

    // ---- file operations -------------------------------------------------

    fn open_path(&mut self, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        if let Some(index) = self
            .docs
            .iter()
            .position(|d| d.path.as_deref() == Some(path.as_path()))
        {
            self.active = index;
            self.focus_editor = true;
            return;
        }
        match Document::read_bytes(&path) {
            Err(OpenError::TooLarge(_)) => {
                let text = format!(
                    "{} {}",
                    path.display(),
                    self.t("is larger than 50 MB and was not opened.")
                );
                self.show_message("File too large", text);
            }
            Err(OpenError::Io(error)) => {
                let text = format!("{} {}: {error}", self.t("Could not open"), path.display());
                self.show_message("Error", text);
            }
            Ok(bytes) => {
                if text::looks_binary(&bytes) {
                    self.dialog = Some(Dialog::Binary(path));
                } else {
                    self.adopt(path, &bytes);
                }
            }
        }
    }

    fn open_binary_anyway(&mut self, path: PathBuf) {
        match Document::read_bytes(&path) {
            Ok(bytes) => {
                let lossy = String::from_utf8_lossy(&bytes).replace('\0', "\u{FFFD}");
                self.adopt(path, lossy.as_bytes());
            }
            Err(_) => self.show_message("Error", path.display().to_string()),
        }
    }

    /// Files dropped on the window open like File > Open; a hover shows a highlight.
    fn handle_file_drop(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            return;
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let p = self.palette();
            let rect = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("file_drop_hint"),
            ));
            let [r, g, b, _] = p.sel_bg.to_array();
            painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(r, g, b, 36));
            painter.rect_stroke(
                rect.shrink(3.0),
                0.0,
                Stroke::new(2.0_f32, p.sel_bg),
                StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                self.t("Drop files here to open them"),
                FontId::proportional(18.0),
                p.text,
            );
        }
        let dropped = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        for path in droppable_paths(dropped) {
            self.open_path(path);
            if self.dialog.is_some() {
                // Keep the first problem visible instead of stacking dialogs.
                break;
            }
        }
    }

    fn adopt(&mut self, path: PathBuf, bytes: &[u8]) {
        let id = self.next_id;
        self.next_id += 1;
        let doc = Document::from_bytes(id, path.clone(), bytes);
        let current = &self.docs[self.active];
        if is_blank_untitled(current) {
            self.docs[self.active] = doc;
        } else {
            self.docs.push(doc);
            self.active = self.docs.len() - 1;
        }
        text::push_recent(&mut self.settings.recent, &path.display().to_string());
        self.save_settings();
        self.focus_editor = true;
        self.scroll_to = Some(0);
    }

    fn new_tab(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        self.docs.push(Document::new(id));
        self.active = self.docs.len() - 1;
        self.focus_editor = true;
    }

    fn open_file_dialog(&mut self) {
        let dir = self.start_dir();
        self.dialog = Some(Dialog::File(FileDialog::new(
            DialogMode::Open,
            dir,
            String::new(),
            0,
            None,
        )));
    }

    fn save_as_dialog(&mut self, index: usize, then: Option<Then>) {
        let doc = &self.docs[index];
        let name = doc.path.as_deref().and_then(Path::file_name).map_or_else(
            || format!("{}.txt", tr(self.lang, "Untitled")),
            |n| n.to_string_lossy().into_owned(),
        );
        let dir = doc
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.start_dir());
        let mut dialog = FileDialog::new(DialogMode::SaveAs, dir, name, doc.id, then);
        dialog.encoding = doc.encoding;
        self.dialog = Some(Dialog::File(dialog));
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.docs.iter().position(|d| d.id == id)
    }

    /// Save a document; opens Save As when it has no path yet.
    fn save_doc(&mut self, index: usize, then: Option<Then>) {
        match self.docs[index].path.clone() {
            Some(path) => self.write_doc(index, &path, then),
            None => self.save_as_dialog(index, then),
        }
    }

    fn write_doc(&mut self, index: usize, path: &Path, then: Option<Then>) {
        let requested = self.docs[index].encoding;
        match self.docs[index].save_to(path) {
            Ok(()) => {
                text::push_recent(&mut self.settings.recent, &path.display().to_string());
                self.save_settings();
                if self.docs[index].encoding != requested {
                    let text = self
                        .t("Saved as UTF-8: the text contains characters that Latin-1 cannot store.")
                        .to_owned();
                    self.show_message("Note", text);
                }
                if let Some(then) = then {
                    self.proceed(then);
                }
            }
            Err(error) => {
                let message = format!("{} {}: {error}", self.t("Could not save"), path.display());
                self.show_message("Error", message);
            }
        }
    }

    fn proceed(&mut self, then: Then) {
        match then {
            Then::CloseTab(id) => self.remove_doc(id),
            Then::Quit => self.continue_quit(),
        }
    }

    fn remove_doc(&mut self, id: u64) {
        if let Some(index) = self.index_of(id) {
            self.docs.remove(index);
            if self.docs.is_empty() {
                let new_id = self.next_id;
                self.next_id += 1;
                self.docs.push(Document::new(new_id));
            }
            self.active = self.active.min(self.docs.len() - 1);
            if index < self.active {
                self.active -= 1;
            }
            self.focus_editor = true;
        }
    }

    fn request_close_tab(&mut self, index: usize) {
        let doc = &self.docs[index];
        if doc.is_dirty() {
            self.active = index;
            self.dialog = Some(Dialog::Unsaved {
                doc_id: doc.id,
                then: Then::CloseTab(doc.id),
            });
        } else {
            let id = doc.id;
            self.remove_doc(id);
        }
    }

    /// Walk the dirty documents one by one, then close the window.
    fn continue_quit(&mut self) {
        if let Some(index) = self.docs.iter().position(Document::is_dirty) {
            self.active = index;
            self.dialog = Some(Dialog::Unsaved {
                doc_id: self.docs[index].id,
                then: Then::Quit,
            });
        } else {
            self.allow_close = true;
        }
    }

    // ---- printing -----------------------------------------------------------

    fn open_print_dialog(&mut self) {
        if self.lp.is_none() {
            let text = self
                .t("Printing needs CUPS (the lp command), which is not installed.")
                .to_owned();
            self.show_message("Print", text);
            return;
        }
        // `lpstat -e` lists the configured destinations, one per line. It can
        // take a second when CUPS is slow, so it runs off the UI thread.
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let printers: Vec<String> = Command::new("lpstat")
                .arg("-e")
                .stdin(Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let _ = tx.send(printers);
        });
        self.printer_list = Some(rx);
        self.dialog = Some(Dialog::Print {
            copies: "1".into(),
            printers: None,
            printer: None,
        });
    }

    fn print(&mut self, printer: Option<String>, copies: u32) {
        let Some(lp) = self.lp.clone() else {
            return;
        };
        let doc = self.doc();
        let title = if doc.path.is_none() {
            self.t("Untitled").to_owned()
        } else {
            doc.title()
        };
        let mut command = Command::new(lp);
        command
            .arg("-t")
            .arg(&title)
            .arg("-n")
            .arg(copies.clamp(1, 99).to_string());
        if let Some(printer) = &printer {
            command.arg("-d").arg(printer);
        }
        let body = doc.text.clone();
        let result = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(body.as_bytes())?;
                }
                child.wait_with_output()
            });
        match result {
            Ok(out) if out.status.success() => {
                let detail = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                let text = format!("{}\n{detail}", self.t("Sent to the printer."));
                self.show_message("Print", text);
            }
            Ok(out) => {
                let detail = String::from_utf8_lossy(&out.stderr).trim().to_owned();
                let text = format!("{}: {detail}", self.t("Printing failed"));
                self.show_message("Error", text);
            }
            Err(error) => {
                let text = format!("{}: {error}", self.t("Printing failed"));
                self.show_message("Error", text);
            }
        }
    }

    // ---- selection and editing ----------------------------------------------

    fn selection(&self, ctx: &egui::Context) -> (usize, usize) {
        TextEditState::load(ctx, self.editor_id())
            .and_then(|s| s.cursor.char_range())
            .map_or(self.cursor, |r| {
                let (a, b) = (r.primary.index, r.secondary.index);
                (a.min(b), a.max(b))
            })
    }

    fn selected_text(&self, ctx: &egui::Context) -> String {
        let (start, end) = self.selection(ctx);
        self.doc()
            .text
            .chars()
            .skip(start)
            .take(end - start)
            .collect()
    }

    fn select_range(&mut self, ctx: &egui::Context, start: usize, end: usize) {
        let id = self.editor_id();
        let mut state = TextEditState::load(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(start),
            CCursor::new(end),
        )));
        state.store(ctx, id);
        self.scroll_to = Some(end);
        self.focus_editor = true;
    }

    /// Replace the selection (or insert at the caret) with `with`.
    fn replace_selection(&mut self, ctx: &egui::Context, with: &str) {
        let (start, end) = self.selection(ctx);
        let new = text::replace_range(&self.doc().text, start, end, with);
        self.docs[self.active].set_text(new);
        let caret = start + with.chars().count();
        self.select_range(ctx, caret, caret);
    }

    /// Insert the clipboard text requested by Edit > Paste, independent of
    /// which widget has keyboard focus after the menu closed.
    fn take_menu_paste(&mut self, ctx: &egui::Context) {
        if self.pending_paste == 0 {
            return;
        }
        self.pending_paste -= 1;
        let pasted = ctx.input_mut(|i| {
            let index = i
                .events
                .iter()
                .position(|e| matches!(e, egui::Event::Paste(_)))?;
            match i.events.remove(index) {
                egui::Event::Paste(text) => Some(text),
                _ => None,
            }
        });
        // Some compositors do not answer the toolkit's clipboard request
        // outside a key event; fall back to wl-paste / xclip when present.
        let pasted = pasted.or_else(|| (self.pending_paste == 0).then(system_clipboard).flatten());
        if let Some(text) = pasted {
            self.pending_paste = 0;
            self.replace_selection(ctx, &text::LineEnding::normalize(&text));
        } else if self.pending_paste > 0 {
            ctx.request_repaint();
        }
    }

    fn undo_redo(&mut self, ctx: &egui::Context, redo: bool) {
        let id = self.editor_id();
        let Some(mut state) = TextEditState::load(ctx, id) else {
            return;
        };
        let mut undoer = state.undoer();
        let current = (
            state.cursor.char_range().unwrap_or_default(),
            self.doc().text.clone(),
        );
        let target = if redo {
            undoer.redo(&current).cloned()
        } else {
            undoer.undo(&current).cloned()
        };
        if let Some((range, text)) = target {
            self.docs[self.active].set_text(text);
            state.cursor.set_char_range(Some(range));
            self.scroll_to = Some(range.primary.index);
        }
        state.set_undoer(undoer);
        state.store(ctx, id);
        self.focus_editor = true;
    }

    fn can_undo_redo(&self, ctx: &egui::Context) -> (bool, bool) {
        TextEditState::load(ctx, self.editor_id()).map_or((false, false), |state| {
            let undoer = state.undoer();
            let current = (
                state.cursor.char_range().unwrap_or_default(),
                self.doc().text.clone(),
            );
            (undoer.has_undo(&current), undoer.has_redo(&current))
        })
    }

    // ---- find / replace ---------------------------------------------------

    fn find_step(&mut self, ctx: &egui::Context, forward: bool) {
        if self.find.query.is_empty() {
            self.find.open = true;
            self.find.focus = true;
            return;
        }
        let (start, end) = self.selection(ctx);
        let text = &self.doc().text;
        let hit = if forward {
            text::find_next(text, &self.find.query, end, self.find.match_case)
        } else {
            text::find_prev(text, &self.find.query, start, self.find.match_case)
        };
        match hit {
            Some((a, b)) => {
                self.find.status.clear();
                self.select_range(ctx, a, b);
            }
            None => self.find.status = self.t("Not found").to_owned(),
        }
    }

    fn replace_current(&mut self, ctx: &egui::Context) {
        let selected = self.selected_text(ctx);
        let matches = !self.find.query.is_empty()
            && text::find_all(&selected, &self.find.query, self.find.match_case)
                == vec![(0, selected.chars().count())];
        if matches {
            let replacement = self.find.replacement.clone();
            self.replace_selection(ctx, &replacement);
        }
        self.find_step(ctx, true);
    }

    fn replace_everything(&mut self) {
        let (new, count) = text::replace_all(
            &self.doc().text,
            &self.find.query,
            &self.find.replacement,
            self.find.match_case,
        );
        if count > 0 {
            self.docs[self.active].set_text(new);
        }
        self.find.status = if count == 0 {
            self.t("Not found").to_owned()
        } else {
            format!("{count} {}", self.t("replacements"))
        };
    }

    fn go_to_line(&mut self, ctx: &egui::Context, line: usize) {
        let index = text::line_start(&self.doc().text, line);
        self.select_range(ctx, index, index);
    }

    // ---- actions ----------------------------------------------------------

    fn run(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::New => self.new_tab(),
            Action::Open => self.open_file_dialog(),
            Action::Save => self.save_doc(self.active, None),
            Action::SaveAs => self.save_as_dialog(self.active, None),
            Action::Print => self.open_print_dialog(),
            Action::CloseTab => self.request_close_tab(self.active),
            Action::Quit => self.continue_quit(),
            Action::Undo => self.undo_redo(ctx, false),
            Action::Redo => self.undo_redo(ctx, true),
            Action::Copy | Action::Cut => {
                let selected = self.selected_text(ctx);
                if !selected.is_empty() {
                    ctx.copy_text(selected);
                    if action == Action::Cut {
                        self.replace_selection(ctx, "");
                    }
                }
                self.focus_editor = true;
            }
            Action::Paste => {
                // The toolkit reads the clipboard and delivers a paste event
                // with the next frame; `take_menu_paste` inserts it.
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                self.pending_paste = 8;
                ctx.request_repaint();
            }
            Action::Delete => {
                let (start, end) = self.selection(ctx);
                if end > start {
                    self.replace_selection(ctx, "");
                } else if start < self.doc().text.chars().count() {
                    // Like Notepad's Del: remove the character after the caret.
                    self.select_range(ctx, start, start + 1);
                    self.replace_selection(ctx, "");
                }
            }
            Action::TimeDate => match local_time() {
                Some(now) => {
                    let stamp = now.notepad_format(self.lang == Lang::De);
                    self.replace_selection(ctx, &stamp);
                }
                None => {
                    let text = self.t("The date command is not available.").to_owned();
                    self.show_message("Error", text);
                }
            },
            Action::Find => {
                self.find.open = true;
                self.find.replace = false;
                self.find.focus = true;
                self.prefill_query(ctx);
            }
            Action::Replace => {
                self.find.open = true;
                self.find.replace = true;
                self.find.focus = true;
                self.prefill_query(ctx);
            }
            Action::FindNext => self.find_step(ctx, true),
            Action::FindPrev => self.find_step(ctx, false),
            Action::GoTo => self.dialog = Some(Dialog::GoTo(String::new())),
            Action::SelectAll => {
                let len = self.doc().text.chars().count();
                self.select_range(ctx, 0, len);
            }
            Action::ToggleWrap => {
                self.settings.word_wrap = !self.settings.word_wrap;
                self.save_settings();
            }
            Action::ToggleWrapToPage => {
                self.settings.wrap_to_page = !self.settings.wrap_to_page;
                if self.settings.wrap_to_page {
                    self.settings.word_wrap = true;
                }
                self.save_settings();
            }
            Action::ToggleStatusBar => {
                self.settings.status_bar = !self.settings.status_bar;
                self.save_settings();
            }
            Action::ToggleHighlight => {
                self.settings.highlight = !self.settings.highlight;
                self.save_settings();
            }
            Action::FontDialog => {
                self.dialog = Some(Dialog::Font {
                    size: self.settings.font_size,
                    font: self.settings.font,
                });
            }
            Action::FontBigger | Action::FontSmaller => {
                let current = self.settings.font_size;
                let next = if action == Action::FontBigger {
                    FONT_SIZES.iter().copied().find(|s| *s > current)
                } else {
                    FONT_SIZES.iter().rev().copied().find(|s| *s < current)
                };
                self.settings.font_size =
                    next.unwrap_or(current).clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
                self.save_settings();
            }
            Action::ZoomIn => self.set_zoom(self.settings.zoom as i64 + 10),
            Action::ZoomOut => self.set_zoom(self.settings.zoom as i64 - 10),
            Action::ZoomReset => self.set_zoom(100),
            Action::OpenPath(path) => self.open_path(path),
            Action::SelectTab(index) => {
                if index < self.docs.len() {
                    self.active = index;
                    self.focus_editor = true;
                }
            }
            Action::SetTheme(theme) => {
                self.settings.theme = theme;
                self.skin = theme.resolve(config::detect_rice());
                skin::load_fonts(ctx, self.skin);
                self.refresh_visuals(ctx);
                self.save_settings();
            }
            Action::SetLanguage(language) => {
                self.settings.language = language;
                self.lang = Lang::resolve(language);
                self.save_settings();
            }
            Action::SetAppearance(appearance) => {
                self.settings.appearance = appearance;
                self.refresh_visuals(ctx);
                self.save_settings();
            }
            Action::Minimize => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            Action::ToggleMaximize => {
                self.maximized = !self.maximized;
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.maximized));
            }
            Action::ShowAbout => self.dialog = Some(Dialog::About),
            Action::ShowShortcuts => self.dialog = Some(Dialog::Shortcuts),
        }
    }

    fn prefill_query(&mut self, ctx: &egui::Context) {
        let (start, end) = self.selection(ctx);
        if end > start && end - start < 200 {
            let selected = self.selected_text(ctx);
            if !selected.contains('\n') {
                self.find.query = selected;
            }
        }
    }

    fn set_zoom(&mut self, zoom: i64) {
        self.settings.zoom = config::clamp_zoom(zoom);
        self.save_settings();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let mut found = Vec::new();
        ctx.input_mut(|i| {
            let table: [(Modifiers, Key, Action); 19] = [
                (cmd_shift, Key::S, Action::SaveAs),
                (cmd, Key::N, Action::New),
                (cmd, Key::O, Action::Open),
                (cmd, Key::S, Action::Save),
                (cmd, Key::P, Action::Print),
                (cmd, Key::F, Action::Find),
                (cmd, Key::H, Action::Replace),
                (cmd, Key::G, Action::GoTo),
                (cmd, Key::W, Action::CloseTab),
                (cmd, Key::Q, Action::Quit),
                (Modifiers::SHIFT, Key::F3, Action::FindPrev),
                (Modifiers::NONE, Key::F3, Action::FindNext),
                (Modifiers::NONE, Key::F5, Action::TimeDate),
                (cmd_shift, Key::Equals, Action::ZoomIn),
                (cmd, Key::Equals, Action::ZoomIn),
                (cmd, Key::Plus, Action::ZoomIn),
                (cmd, Key::Minus, Action::ZoomOut),
                (cmd, Key::Num0, Action::ZoomReset),
                (Modifiers::NONE, Key::F1, Action::ShowShortcuts),
            ];
            for (mods, key, action) in table {
                if i.consume_key(mods, key) {
                    found.push(action);
                }
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.find.open && self.dialog.is_none() {
            self.find.open = false;
            self.focus_editor = true;
        }
        self.actions.extend(found);
    }

    // ---- menus ----------------------------------------------------------------

    fn print_item(&mut self, ui: &mut egui::Ui, label: &str) {
        let enabled = self.lp.is_some();
        let response = ui.add_enabled(enabled, menu_button(label, "Ctrl+P", None));
        if response.clicked() {
            self.actions.push(Action::Print);
            ui.close();
        }
        if !enabled {
            response.on_disabled_hover_text(tr(
                self.lang,
                "Printing needs CUPS (the lp command), which is not installed.",
            ));
        }
    }

    fn recent_menu(&mut self, ui: &mut egui::Ui, label: &str) {
        let l = self.lang;
        ui.menu_button((gutter(None), label), |ui| {
            if self.settings.recent.is_empty() {
                ui.add_enabled(false, menu_button(tr(l, "(none)"), "", None));
            }
            for path in self.settings.recent.clone() {
                let name = Path::new(&path)
                    .file_name()
                    .map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                if ui
                    .add(menu_button(&name, "", None))
                    .on_hover_text(&path)
                    .clicked()
                {
                    self.actions.push(Action::OpenPath(PathBuf::from(path)));
                    ui.close();
                }
            }
        });
    }

    fn push_item(&mut self, ui: &mut egui::Ui, label: &str, shortcut: &str, action: Action) {
        if item(ui, label, shortcut, None, true) {
            self.actions.push(action);
        }
    }

    fn push_check(&mut self, ui: &mut egui::Ui, label: &str, on: bool, action: Action) {
        if item(ui, label, "", Some(on), true) {
            self.actions.push(action);
        }
    }

    /// Notepad's File menu (Windows 10 and Luna).
    fn menu_file_windows(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        self.push_item(ui, tr(l, "New"), "Ctrl+N", Action::New);
        self.push_item(ui, tr(l, "Open..."), "Ctrl+O", Action::Open);
        self.recent_menu(ui, tr(l, "Recent files"));
        self.push_item(ui, tr(l, "Save"), "Ctrl+S", Action::Save);
        self.push_item(ui, tr(l, "Save As..."), "Ctrl+Shift+S", Action::SaveAs);
        ui.separator();
        self.print_item(ui, tr(l, "Print..."));
        ui.separator();
        self.push_item(ui, tr(l, "Close tab"), "Ctrl+W", Action::CloseTab);
        self.push_item(ui, tr(l, "Exit"), "Ctrl+Q", Action::Quit);
    }

    /// Notepad's Edit menu, including Time/Date (F5).
    fn menu_edit_windows(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let (can_undo, can_redo) = self.can_undo_redo(ui.ctx());
        let has_selection = {
            let (a, b) = self.selection(ui.ctx());
            b > a
        };
        if item(ui, tr(l, "Undo"), "Ctrl+Z", None, can_undo) {
            self.actions.push(Action::Undo);
        }
        if item(ui, tr(l, "Redo"), "Ctrl+Y", None, can_redo) {
            self.actions.push(Action::Redo);
        }
        ui.separator();
        if item(ui, tr(l, "Cut"), "Ctrl+X", None, has_selection) {
            self.actions.push(Action::Cut);
        }
        if item(ui, tr(l, "Copy"), "Ctrl+C", None, has_selection) {
            self.actions.push(Action::Copy);
        }
        self.push_item(ui, tr(l, "Paste"), "Ctrl+V", Action::Paste);
        self.push_item(ui, tr(l, "Delete"), "Del", Action::Delete);
        ui.separator();
        self.push_item(ui, tr(l, "Find..."), "Ctrl+F", Action::Find);
        self.push_item(ui, tr(l, "Find next"), "F3", Action::FindNext);
        self.push_item(ui, tr(l, "Find previous"), "Shift+F3", Action::FindPrev);
        self.push_item(ui, tr(l, "Replace..."), "Ctrl+H", Action::Replace);
        self.push_item(ui, tr(l, "Go to line..."), "Ctrl+G", Action::GoTo);
        ui.separator();
        self.push_item(ui, tr(l, "Select all"), "Ctrl+A", Action::SelectAll);
        self.push_item(ui, tr(l, "Time/Date"), "F5", Action::TimeDate);
    }

    fn highlight_label(&self) -> String {
        match self.syntax() {
            Some(syntax) => format!(
                "{} ({})",
                tr(self.lang, "Syntax highlighting"),
                syntax.label()
            ),
            None => tr(self.lang, "Syntax highlighting").to_owned(),
        }
    }

    fn menu_format_windows(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        self.push_check(
            ui,
            tr(l, "Word wrap"),
            self.settings.word_wrap,
            Action::ToggleWrap,
        );
        self.push_item(ui, tr(l, "Font..."), "", Action::FontDialog);
        ui.separator();
        self.highlight_item(ui);
    }

    /// Off (and disabled) for plain text, which is never highlighted.
    fn highlight_item(&mut self, ui: &mut egui::Ui) {
        let label = self.highlight_label();
        let known = self.syntax().is_some();
        let on = self.settings.highlight && known;
        let response = ui.add_enabled(known, menu_button(&label, "", Some(on)));
        if response.clicked() {
            self.actions.push(Action::ToggleHighlight);
            ui.close();
        }
        if !known {
            response.on_disabled_hover_text(tr(
                self.lang,
                "Plain text is not highlighted. Markdown, JSON, TOML, shell, Python and Rust files are.",
            ));
        }
    }

    fn zoom_menu(&mut self, ui: &mut egui::Ui, label: &str) {
        let l = self.lang;
        ui.menu_button((gutter(None), label), |ui| {
            self.push_item(ui, tr(l, "Zoom in"), "Ctrl+Plus", Action::ZoomIn);
            self.push_item(ui, tr(l, "Zoom out"), "Ctrl+Minus", Action::ZoomOut);
            self.push_item(
                ui,
                tr(l, "Restore default zoom"),
                "Ctrl+0",
                Action::ZoomReset,
            );
        });
    }

    fn appearance_menu(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let supported = skin::supports_dark(self.skin);
        let response = ui
            .add_enabled_ui(supported, |ui| {
                ui.menu_button((gutter(None), tr(l, "Appearance")), |ui| {
                    for (label, appearance) in [
                        ("Automatic (follow desktop)", Appearance::Auto),
                        ("Light", Appearance::Light),
                        ("Dark", Appearance::Dark),
                    ] {
                        let on = self.settings.appearance == appearance;
                        self.push_check(ui, tr(l, label), on, Action::SetAppearance(appearance));
                    }
                });
            })
            .response;
        if !supported {
            response.on_hover_text(tr(l, "The Luna skin has no dark variant, like Windows XP."));
        }
    }

    fn skin_menu(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.menu_button((gutter(None), tr(l, "Skin")), |ui| {
            for theme in Theme::OFFERED {
                let on = self.settings.theme == theme;
                self.push_check(ui, tr(l, theme.label()), on, Action::SetTheme(theme));
            }
        });
        self.appearance_menu(ui);
        ui.menu_button((gutter(None), tr(l, "Language")), |ui| {
            for (label, language) in [
                ("Automatic", Language::Auto),
                ("English", Language::English),
                ("German", Language::German),
            ] {
                let on = self.settings.language == language;
                self.push_check(ui, tr(l, label), on, Action::SetLanguage(language));
            }
        });
    }

    fn menu_view_windows(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        self.zoom_menu(ui, tr(l, "Zoom"));
        self.push_check(
            ui,
            tr(l, "Status bar"),
            self.settings.status_bar,
            Action::ToggleStatusBar,
        );
        ui.separator();
        self.skin_menu(ui);
    }

    fn menu_help_windows(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        self.push_item(ui, tr(l, "Keyboard shortcuts"), "F1", Action::ShowShortcuts);
        ui.separator();
        self.push_item(ui, tr(l, "About Ricepaper"), "", Action::ShowAbout);
    }

    /// Menu titles of Notepad (Windows 10, Luna) and Phantom.
    const WINDOWS_MENUS: [(&'static str, MenuFn); 5] = [
        ("File", Self::menu_file_windows),
        ("Edit", Self::menu_edit_windows),
        ("Format", Self::menu_format_windows),
        ("View", Self::menu_view_windows),
        ("Help", Self::menu_help_windows),
    ];

    fn menu_bar_windows(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let config = egui::containers::menu::MenuConfig::new()
            .style(skin::menu_popup_style(self.skin, self.dark));
        egui::MenuBar::new()
            .style(skin::menu_bar_style(self.skin, self.dark))
            .config(config)
            .ui(ui, |ui| {
                for (title, menu) in Self::WINDOWS_MENUS {
                    ui.menu_button(tr(l, title), |ui| menu(self, ui));
                }
            });
    }

    /// Mac menu bar: Ricepaper / File / Edit / Format / View / Window / Help.
    fn menu_bar_mac(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let config = egui::containers::menu::MenuConfig::new()
            .style(skin::menu_popup_style(self.skin, self.dark));
        egui::MenuBar::new()
            .style(skin::menu_bar_style(self.skin, self.dark))
            .config(config)
            .ui(ui, |ui| {
                ui.add_space(6.0);
                ui.menu_button(
                    RichText::new("Ricepaper").family(skin::bold_family()),
                    |ui| {
                        self.push_item(ui, tr(l, "About Ricepaper"), "", Action::ShowAbout);
                        ui.separator();
                        ui.menu_button((gutter(None), tr(l, "Settings")), |ui| self.skin_menu(ui));
                        ui.separator();
                        self.push_item(ui, tr(l, "Quit Ricepaper"), "Ctrl+Q", Action::Quit);
                    },
                );
                ui.menu_button(tr(l, "File"), |ui| {
                    self.push_item(ui, tr(l, "New"), "Ctrl+N", Action::New);
                    self.push_item(ui, tr(l, "Open..."), "Ctrl+O", Action::Open);
                    self.recent_menu(ui, tr(l, "Open Recent"));
                    ui.separator();
                    self.push_item(ui, tr(l, "Close"), "Ctrl+W", Action::CloseTab);
                    self.push_item(ui, tr(l, "Save"), "Ctrl+S", Action::Save);
                    self.push_item(ui, tr(l, "Save As..."), "Ctrl+Shift+S", Action::SaveAs);
                    ui.separator();
                    self.print_item(ui, tr(l, "Print..."));
                });
                ui.menu_button(tr(l, "Edit"), |ui| {
                    let (can_undo, can_redo) = self.can_undo_redo(ui.ctx());
                    let (a, b) = self.selection(ui.ctx());
                    if item(ui, tr(l, "Undo"), "Ctrl+Z", None, can_undo) {
                        self.actions.push(Action::Undo);
                    }
                    if item(ui, tr(l, "Redo"), "Ctrl+Shift+Z", None, can_redo) {
                        self.actions.push(Action::Redo);
                    }
                    ui.separator();
                    if item(ui, tr(l, "Cut"), "Ctrl+X", None, b > a) {
                        self.actions.push(Action::Cut);
                    }
                    if item(ui, tr(l, "Copy"), "Ctrl+C", None, b > a) {
                        self.actions.push(Action::Copy);
                    }
                    self.push_item(ui, tr(l, "Paste"), "Ctrl+V", Action::Paste);
                    self.push_item(ui, tr(l, "Delete"), "", Action::Delete);
                    self.push_item(ui, tr(l, "Select All"), "Ctrl+A", Action::SelectAll);
                    ui.separator();
                    self.push_item(ui, tr(l, "Insert Date and Time"), "F5", Action::TimeDate);
                    ui.menu_button((gutter(None), tr(l, "Find")), |ui| {
                        self.push_item(ui, tr(l, "Find..."), "Ctrl+F", Action::Find);
                        self.push_item(ui, tr(l, "Find and Replace..."), "Ctrl+H", Action::Replace);
                        self.push_item(ui, tr(l, "Find next"), "F3", Action::FindNext);
                        self.push_item(ui, tr(l, "Find previous"), "Shift+F3", Action::FindPrev);
                        ui.separator();
                        self.push_item(ui, tr(l, "Go to line..."), "Ctrl+G", Action::GoTo);
                    });
                });
                ui.menu_button(tr(l, "Format"), |ui| {
                    ui.menu_button((gutter(None), tr(l, "Font")), |ui| {
                        self.push_item(ui, tr(l, "Show Fonts..."), "", Action::FontDialog);
                        self.push_item(ui, tr(l, "Bigger"), "", Action::FontBigger);
                        self.push_item(ui, tr(l, "Smaller"), "", Action::FontSmaller);
                    });
                    ui.separator();
                    let page = self.settings.wrap_to_page;
                    let label = if page {
                        "Wrap to Window"
                    } else {
                        "Wrap to Page"
                    };
                    self.push_item(ui, tr(l, label), "", Action::ToggleWrapToPage);
                    if !page {
                        self.push_check(
                            ui,
                            tr(l, "Word wrap"),
                            self.settings.word_wrap,
                            Action::ToggleWrap,
                        );
                    }
                    ui.separator();
                    self.highlight_item(ui);
                });
                ui.menu_button(tr(l, "View"), |ui| {
                    self.push_item(ui, tr(l, "Actual Size"), "Ctrl+0", Action::ZoomReset);
                    self.push_item(ui, tr(l, "Zoom in"), "Ctrl+Plus", Action::ZoomIn);
                    self.push_item(ui, tr(l, "Zoom out"), "Ctrl+Minus", Action::ZoomOut);
                    ui.separator();
                    let label = if self.settings.status_bar {
                        "Hide Status Bar"
                    } else {
                        "Show Status Bar"
                    };
                    self.push_item(ui, tr(l, label), "", Action::ToggleStatusBar);
                    self.appearance_menu(ui);
                });
                ui.menu_button(tr(l, "Window"), |ui| {
                    self.push_item(ui, tr(l, "Minimize"), "", Action::Minimize);
                    self.push_item(ui, tr(l, "Zoom"), "", Action::ToggleMaximize);
                    ui.separator();
                    let titles: Vec<String> = self.docs.iter().map(|d| self.tab_title(d)).collect();
                    for (index, title) in titles.iter().enumerate() {
                        let on = index == self.active;
                        self.push_check(ui, title, on, Action::SelectTab(index));
                    }
                });
                ui.menu_button(tr(l, "Help"), |ui| {
                    self.push_item(ui, tr(l, "Ricepaper Help"), "F1", Action::ShowShortcuts);
                });
            });
    }

    // ---- chrome -------------------------------------------------------------

    fn tab_title(&self, doc: &Document) -> String {
        if doc.path.is_none() {
            tr(self.lang, "Untitled").to_owned()
        } else {
            doc.title()
        }
    }

    /// Painted tab strip; only shown with two or more documents, like
    /// Notepad and TextEdit windows that gain tabs.
    fn tab_strip(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let skin = self.skin;
        let height = if skin == Theme::Macos { 26.0 } else { 25.0 };
        let (bar, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let painter = ui.painter_at(bar);
        painter.rect_filled(bar, 0.0, p.tab_bar);
        let plus_w = 28.0;
        let n = self.docs.len() as f32;
        let tab_w = if skin == Theme::Macos {
            (bar.width() - plus_w) / n
        } else {
            ((bar.width() - plus_w - 8.0) / n).min(210.0)
        };
        let font = FontId::proportional(skin::ui_text_size(skin) - 0.5);
        let mut select = None;
        let mut close = None;
        let mut x = bar.left() + if skin == Theme::Macos { 0.0 } else { 6.0 };
        for (index, doc) in self.docs.iter().enumerate() {
            let active = index == self.active;
            let top = if skin == Theme::Macos {
                bar.top()
            } else {
                bar.top() + 3.0
            };
            let rect = Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + tab_w, bar.bottom()));
            x += tab_w + if skin == Theme::Macos { 0.0 } else { 2.0 };
            let response = ui.interact(rect, ui.id().with(("tab", doc.id)), Sense::click());
            let hovered = response.hovered();
            let close_rect = Rect::from_center_size(
                Pos2::new(
                    if skin == Theme::Macos {
                        rect.left() + 14.0
                    } else {
                        rect.right() - 13.0
                    },
                    rect.center().y,
                ),
                Vec2::splat(16.0),
            );
            let close_resp = ui.interact(
                close_rect,
                ui.id().with(("tab-close", doc.id)),
                Sense::click(),
            );
            match skin {
                Theme::Luna => {
                    let fill = if active {
                        p.tab_active
                    } else if hovered {
                        rgb(0xFAFAF7)
                    } else {
                        rgb(0xF1EFE2)
                    };
                    let rect = if active {
                        rect.expand2(Vec2::new(0.0, 2.0))
                            .translate(Vec2::new(0.0, -1.0))
                    } else {
                        rect
                    };
                    painter.rect(
                        rect,
                        CornerRadius {
                            nw: 3,
                            ne: 3,
                            sw: 0,
                            se: 0,
                        },
                        fill,
                        Stroke::new(1.0_f32, rgb(0x919B9C)),
                        StrokeKind::Inside,
                    );
                    if active || hovered {
                        let line = Rect::from_min_max(
                            rect.left_top(),
                            Pos2::new(rect.right(), rect.top() + 3.0),
                        );
                        painter.rect_filled(
                            line,
                            CornerRadius {
                                nw: 3,
                                ne: 3,
                                sw: 0,
                                se: 0,
                            },
                            rgb(0xFFC83C),
                        );
                    }
                }
                Theme::Macos => {
                    let fill = if active {
                        p.tab_active
                    } else if hovered {
                        p.tab_bar.gamma_multiply(0.92)
                    } else {
                        p.tab_bar
                    };
                    painter.rect_filled(rect, 0.0, fill);
                    if index > 0 {
                        painter.vline(
                            rect.left(),
                            rect.y_range().shrink(4.0),
                            Stroke::new(1.0_f32, p.border),
                        );
                    }
                }
                _ => {
                    let fill = if active {
                        p.tab_active
                    } else if hovered {
                        p.hover
                    } else {
                        p.tab_bar
                    };
                    painter.rect_filled(rect, 0.0, fill);
                    if active {
                        let line = Rect::from_min_max(
                            rect.left_top(),
                            Pos2::new(rect.right(), rect.top() + 2.0),
                        );
                        painter.rect_filled(line, 0.0, rgb(0x0078D7));
                    }
                }
            }
            let title = self.tab_title(doc);
            let dirty_mark = doc.is_dirty() && skin != Theme::Macos;
            let label = if dirty_mark {
                format!("*{title}")
            } else {
                title
            };
            let text_rect = if skin == Theme::Macos {
                rect.shrink2(Vec2::new(28.0, 0.0))
            } else {
                Rect::from_min_max(
                    rect.left_top() + Vec2::new(8.0, 0.0),
                    Pos2::new(close_rect.left() - 2.0, rect.bottom()),
                )
            };
            let color = if active || hovered { p.text } else { p.subtle };
            let clip = painter.with_clip_rect(text_rect);
            if skin == Theme::Macos {
                clip.text(
                    text_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    font.clone(),
                    color,
                );
            } else {
                clip.text(
                    text_rect.left_center(),
                    Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    color,
                );
            }
            // Close button: shown on hover and for the active tab; on the Mac
            // an edited document shows a dot there instead, like TextEdit.
            let show_close = hovered || close_resp.hovered() || (active && skin != Theme::Macos);
            if show_close {
                if close_resp.hovered() {
                    painter.rect_filled(
                        close_rect,
                        CornerRadius::same(if skin == Theme::Macos { 3 } else { 2 }),
                        p.border,
                    );
                }
                painter.text(
                    close_rect.center(),
                    Align2::CENTER_CENTER,
                    "\u{00D7}",
                    FontId::proportional(14.0),
                    p.text,
                );
            } else if doc.is_dirty() && skin == Theme::Macos {
                painter.circle_filled(close_rect.center(), 3.5, p.subtle);
            }
            if close_resp.clicked() || response.middle_clicked() {
                close = Some(index);
            } else if response.clicked() {
                select = Some(index);
            }
            response.on_hover_text(
                doc.path
                    .as_deref()
                    .map_or_else(String::new, |p| p.display().to_string()),
            );
        }
        let plus = Rect::from_center_size(
            Pos2::new(x + plus_w / 2.0, bar.center().y + 1.0),
            Vec2::splat(20.0),
        );
        let plus_resp = ui.interact(plus, ui.id().with("tab-new"), Sense::click());
        if plus_resp.hovered() {
            painter.rect_filled(plus, CornerRadius::same(p.radius.min(4)), p.border);
        }
        painter.text(
            plus.center(),
            Align2::CENTER_CENTER,
            "+",
            FontId::proportional(16.0),
            p.text,
        );
        if plus_resp.on_hover_text(tr(self.lang, "New")).clicked() {
            self.actions.push(Action::New);
        }
        painter.hline(
            bar.x_range(),
            bar.bottom() - 0.5,
            Stroke::new(1.0_f32, p.border),
        );
        if let Some(index) = select {
            self.active = index;
            self.focus_editor = true;
        }
        if let Some(index) = close {
            self.request_close_tab(index);
        }
    }

    fn find_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let l = self.lang;
        let error = self.palette().error;
        let mut run: Option<&'static str> = None;
        ui.horizontal(|ui| {
            ui.label(tr(l, "Find"));
            let response =
                ui.add(egui::TextEdit::singleline(&mut self.find.query).desired_width(180.0));
            if self.find.focus {
                response.request_focus();
                self.find.focus = false;
            }
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                run = Some("next");
                response.request_focus();
            }
            if ui.button(tr(l, "Previous")).clicked() {
                run = Some("prev");
            }
            if ui.button(tr(l, "Next")).clicked() {
                run = Some("next");
            }
            ui.checkbox(&mut self.find.match_case, tr(l, "Match case"));
            if !self.find.status.is_empty() {
                ui.colored_label(error, &self.find.status);
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("\u{00D7}")
                    .on_hover_text(tr(l, "Close"))
                    .clicked()
                {
                    self.find.open = false;
                    self.focus_editor = true;
                }
            });
        });
        if self.find.replace {
            ui.horizontal(|ui| {
                ui.label(tr(l, "Replace with"));
                ui.add(egui::TextEdit::singleline(&mut self.find.replacement).desired_width(180.0));
                if ui.button(tr(l, "Replace")).clicked() {
                    run = Some("replace");
                }
                if ui.button(tr(l, "Replace all")).clicked() {
                    run = Some("all");
                }
            });
        }
        self.run_find(ctx, run);
    }

    fn run_find(&mut self, ctx: &egui::Context, run: Option<&str>) {
        match run {
            Some("next") => self.find_step(ctx, true),
            Some("prev") => self.find_step(ctx, false),
            Some("replace") => self.replace_current(ctx),
            Some("all") => self.replace_everything(),
            _ => {}
        }
    }

    fn update_stats(&mut self) {
        let doc = &self.docs[self.active];
        let key = (doc.id, doc.revision(), self.cursor.0);
        if self.stats.key == key {
            return;
        }
        let (line, col) = text::line_col(&doc.text, self.cursor.0);
        let small = doc.text.len() <= MAX_HIGHLIGHT_BYTES;
        self.stats = Stats {
            key,
            line,
            col,
            chars: if small {
                doc.text.chars().count()
            } else {
                doc.text.len()
            },
            words: small.then(|| doc.text.split_whitespace().count()),
        };
    }

    /// Notepad (Windows 10): right-aligned cells with thin separators.
    fn status_windows10(&self, ui: &mut egui::Ui) {
        let p = self.palette();
        let l = self.lang;
        let doc = self.doc();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, p.status_bg);
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0_f32, p.border),
        );
        let font = FontId::proportional(12.0);
        let cells = [
            (
                format!(
                    "{} {}, {} {}",
                    tr(l, "Ln"),
                    self.stats.line,
                    tr(l, "Col"),
                    self.stats.col
                ),
                140.0,
            ),
            (format!("{}%", self.settings.zoom), 56.0),
            (doc.line_ending.label().to_owned(), 124.0),
            (doc.encoding.label().to_owned(), 120.0),
        ];
        let mut x = rect.right() - cells.iter().map(|c| c.1).sum::<f32>() - 14.0;
        for (label, width) in cells {
            painter.vline(
                x,
                (rect.top() + 4.0)..=(rect.bottom() - 4.0),
                Stroke::new(1.0_f32, p.border),
            );
            painter.text(
                Pos2::new(x + 9.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                p.text,
            );
            x += width;
        }
    }

    /// XP Notepad: sunken status panels and a size grip.
    fn status_luna(&self, ui: &mut egui::Ui) {
        let p = self.palette();
        let l = self.lang;
        let doc = self.doc();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, p.status_bg);
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0_f32, rgb(0xFFFFFF)),
        );
        let font = FontId::proportional(11.5);
        let sunken = |r: Rect| {
            let dark = Stroke::new(1.0_f32, rgb(0xACA899));
            let light = Stroke::new(1.0_f32, Color32::WHITE);
            painter.hline(r.x_range(), r.top() + 0.5, dark);
            painter.vline(r.left() + 0.5, r.y_range(), dark);
            painter.hline(r.x_range(), r.bottom() - 0.5, light);
            painter.vline(r.right() - 0.5, r.y_range(), light);
        };
        let grip = 16.0;
        let widths = [150.0, 120.0];
        let mut right = rect.right() - grip;
        let mut cells = Vec::new();
        for w in widths.iter().rev() {
            cells.push(Rect::from_min_max(
                Pos2::new(right - w, rect.top() + 3.0),
                Pos2::new(right - 2.0, rect.bottom() - 2.0),
            ));
            right -= w;
        }
        let stretch = Rect::from_min_max(
            Pos2::new(rect.left() + 2.0, rect.top() + 3.0),
            Pos2::new(right - 2.0, rect.bottom() - 2.0),
        );
        sunken(stretch);
        let labels = [
            doc.encoding.label().to_owned(),
            format!(
                "   {} {}, {} {}",
                tr(l, "Ln"),
                self.stats.line,
                tr(l, "Col"),
                self.stats.col
            ),
        ];
        for (cell, label) in cells.iter().zip(labels) {
            sunken(*cell);
            painter.text(
                Pos2::new(cell.left() + 4.0, cell.center().y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                p.text,
            );
        }
        // Size grip: three diagonal rows of dots.
        let corner = rect.right_bottom() - Vec2::new(3.0, 3.0);
        for row in 0..3 {
            for dot in 0..=row {
                let pos = corner - Vec2::new((row - dot) as f32 * 4.0, dot as f32 * 4.0);
                painter.rect_filled(
                    Rect::from_min_size(pos - Vec2::splat(2.0), Vec2::splat(2.0)),
                    0.0,
                    Color32::WHITE,
                );
                painter.rect_filled(
                    Rect::from_min_size(pos - Vec2::splat(3.0), Vec2::splat(2.0)),
                    0.0,
                    rgb(0xACA899),
                );
            }
        }
    }

    /// TextEdit has no status bar; the Mac skin shows a quiet counter line.
    fn status_mac(&self, ui: &mut egui::Ui) {
        let p = self.palette();
        let l = self.lang;
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, p.status_bg);
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0_f32, p.border),
        );
        let font = FontId::proportional(11.5);
        let mut left = format!(
            "{} {}, {} {}",
            tr(l, "Ln"),
            self.stats.line,
            tr(l, "Col"),
            self.stats.col
        );
        if let Some(words) = self.stats.words {
            left.push_str(&format!("   \u{00B7}   {words} {}", tr(l, "words")));
        }
        left.push_str(&format!(
            "   \u{00B7}   {} {}",
            self.stats.chars,
            tr(l, "characters")
        ));
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            left,
            font.clone(),
            p.subtle,
        );
        let doc = self.doc();
        let right = format!(
            "{}   \u{00B7}   {}%",
            doc.encoding.label(),
            self.settings.zoom
        );
        painter.text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            right,
            font,
            p.subtle,
        );
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let size = self.settings.font_size as f32 * 4.0 / 3.0 * self.settings.zoom as f32 / 100.0;
        let family = match self.settings.font {
            FontChoice::Monospace => FontFamily::Monospace,
            FontChoice::Proportional => FontFamily::Proportional,
        };
        let font = FontId::new(size, family);
        let wrap =
            self.settings.word_wrap || (self.skin == Theme::Macos && self.settings.wrap_to_page);
        let id = self.editor_id();
        let avail = ui.available_size();
        let text_color = p.text;
        let dark = p.dark;
        let syntax = self.syntax().filter(|_| self.settings.highlight);
        let layout_font = font.clone();
        let syntax_style = if self.skin == Theme::Phantom {
            skin::phantom_syntax_style
        } else {
            skin::syntax_style
        };
        let cache = &mut self.highlight_cache;
        let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            let text = buf.as_str();
            let width = if wrap { wrap_width } else { f32::INFINITY };
            let job = match syntax {
                Some(syntax) if !text.is_empty() && text.len() <= MAX_HIGHLIGHT_BYTES => {
                    let spans = cache.spans_for(text, syntax);
                    let plain = TextFormat::simple(layout_font.clone(), text_color);
                    let mut job = LayoutJob::default();
                    job.wrap.max_width = width;
                    let mut last = 0;
                    for span in spans.iter() {
                        if span.start > last {
                            job.append(&text[last..span.start], 0.0, plain.clone());
                        }
                        let (color, italics) = syntax_style(span.kind, dark);
                        let mut format = TextFormat::simple(layout_font.clone(), color);
                        format.italics = italics;
                        job.append(&text[span.start..span.end], 0.0, format);
                        last = span.end;
                    }
                    if last < text.len() {
                        job.append(&text[last..], 0.0, plain);
                    }
                    job
                }
                _ => LayoutJob::simple(text.to_owned(), layout_font.clone(), text_color, width),
            };
            ui.fonts_mut(|f| f.layout_job(job))
        };
        // A freshly opened document starts with the caret at the top, like
        // Notepad and TextEdit (egui would put it at the end).
        if TextEditState::load(ui.ctx(), id).is_none() {
            let mut state = TextEditState::default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(0))));
            state.store(ui.ctx(), id);
        }
        let mut changed = false;
        let mut cursor_info = None;
        let scroll_to = self.scroll_to.take();
        let area = if wrap {
            egui::ScrollArea::vertical()
        } else {
            egui::ScrollArea::both()
        };
        area.auto_shrink([false, false]).show(ui, |ui| {
            let doc = &mut self.docs[self.active];
            let width = if wrap {
                ui.available_width()
            } else {
                f32::INFINITY
            };
            let output = egui::TextEdit::multiline(&mut doc.text)
                .id(id)
                .font(font.clone())
                .frame(false)
                .lock_focus(true)
                .desired_width(width)
                .min_size(avail)
                .layouter(&mut layouter)
                .show(ui);
            if output.response.has_focus()
                && let Some(range) = output.cursor_range
                && let Some(fix) = selected_line_ends(&output.galley, &range, p.sel_fg)
            {
                ui.painter().galley(output.galley_pos, fix, p.sel_fg);
            }
            changed = output.response.changed();
            cursor_info = output
                .cursor_range
                .map(|r| (r.primary.index, r.secondary.index));
            if self.focus_editor {
                output.response.request_focus();
                self.focus_editor = false;
            }
            if let Some(index) = scroll_to {
                let rect = output
                    .galley
                    .pos_from_cursor(CCursor::new(index))
                    .translate(output.galley_pos.to_vec2());
                ui.scroll_to_rect(rect.expand2(egui::vec2(0.0, 24.0)), Some(Align::Center));
            }
        });
        if changed {
            self.docs[self.active].mark_edited();
        }
        if let Some((primary, _)) = cursor_info {
            self.cursor = (primary, primary);
        }
    }

    // ---- dialogs ------------------------------------------------------------

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let l = self.lang;
        let p = self.palette();
        let mut keep: Option<Dialog> = None;
        match dialog {
            Dialog::Unsaved { doc_id, then } => {
                let name = self
                    .index_of(doc_id)
                    .map(|i| self.tab_title(&self.docs[i]))
                    .unwrap_or_default();
                let mut choice = None;
                modal(ctx, "Ricepaper", |ui| {
                    ui.label(format!(
                        "{} \"{name}\"?",
                        tr(l, "Do you want to save changes to")
                    ));
                    ui.add_space(10.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            choice = Some("cancel");
                        }
                        if dialog_button(ui, tr(l, "Don't save"), false, true).clicked() {
                            choice = Some("discard");
                        }
                        if dialog_button(ui, tr(l, "Save"), true, true).clicked() {
                            choice = Some("save");
                        }
                    });
                });
                match (choice, self.index_of(doc_id)) {
                    (Some("save"), Some(index)) => self.save_doc(index, Some(then)),
                    (Some("discard"), Some(index)) => {
                        self.docs[index].mark_clean();
                        self.proceed(then);
                    }
                    (Some("cancel"), _) => {}
                    (None, _) => keep = Some(Dialog::Unsaved { doc_id, then }),
                    _ => {}
                }
            }
            Dialog::File(mut dlg) => {
                let mut outcome = None;
                let title = if dlg.mode == DialogMode::Open {
                    tr(l, "Open file")
                } else {
                    tr(l, "Save file as")
                };
                modal(ctx, title, |ui| {
                    ui.set_min_width(480.0);
                    ui.horizontal(|ui| {
                        ui.label(tr(l, "Folder"));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut dlg.dir_text).desired_width(320.0),
                        );
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let target = PathBuf::from(&dlg.dir_text);
                            dlg.enter(target);
                        }
                        if dialog_button(ui, tr(l, "Up"), false, true).clicked()
                            && let Some(parent) = dlg.dir.parent().map(Path::to_path_buf)
                        {
                            dlg.enter(parent);
                        }
                    });
                    egui::Frame::new()
                        .fill(p.edit_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(260.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let mut go = None;
                                    let mut open_now = None;
                                    for (name, is_dir) in &dlg.entries {
                                        let label = if *is_dir {
                                            format!("\u{1F4C1} {name}")
                                        } else {
                                            format!("    {name}")
                                        };
                                        let response = ui
                                            .selectable_label(dlg.name == *name && !*is_dir, label);
                                        if response.clicked() {
                                            if *is_dir {
                                                go = Some(dlg.dir.join(name));
                                            } else {
                                                dlg.name = name.clone();
                                            }
                                        }
                                        if response.double_clicked() && !*is_dir {
                                            open_now = Some(name.clone());
                                        }
                                    }
                                    if let Some(dir) = go {
                                        dlg.enter(dir);
                                    }
                                    if let Some(name) = open_now {
                                        dlg.name = name;
                                        outcome = Some("ok");
                                    }
                                });
                        });
                    if let Some(error) = &dlg.error {
                        ui.colored_label(p.error, error);
                    }
                    egui::Grid::new("file-fields")
                        .num_columns(2)
                        .show(ui, |ui| {
                            ui.label(tr(l, "File name"));
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut dlg.name).desired_width(320.0),
                            );
                            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                outcome = Some("ok");
                            }
                            ui.end_row();
                            if dlg.mode == DialogMode::SaveAs {
                                ui.label(tr(l, "Encoding"));
                                let mut choices = Encoding::SAVE_CHOICES.to_vec();
                                if !choices.contains(&dlg.encoding) {
                                    choices.push(dlg.encoding);
                                }
                                egui::ComboBox::from_id_salt("encoding")
                                    .selected_text(dlg.encoding.label())
                                    .width(200.0)
                                    .show_ui(ui, |ui| {
                                        for encoding in choices {
                                            ui.selectable_value(
                                                &mut dlg.encoding,
                                                encoding,
                                                encoding.label(),
                                            );
                                        }
                                    });
                                ui.end_row();
                            }
                        });
                    ui.add_space(4.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            outcome = Some("cancel");
                        }
                        let label = if dlg.mode == DialogMode::Open {
                            tr(l, "Open")
                        } else {
                            tr(l, "Save")
                        };
                        if dialog_button(ui, label, true, true).clicked() {
                            outcome = Some("ok");
                        }
                    });
                });
                match outcome {
                    Some("cancel") => {}
                    Some("ok") if !dlg.name.trim().is_empty() => {
                        let path = dlg.dir.join(dlg.name.trim());
                        match dlg.mode {
                            DialogMode::Open if path.is_dir() => {
                                dlg.enter(path);
                                keep = Some(Dialog::File(dlg));
                            }
                            DialogMode::Open => self.open_path(path),
                            DialogMode::SaveAs => {
                                let same = self.index_of(dlg.doc_id).is_some_and(|i| {
                                    self.docs[i].path.as_deref() == Some(path.as_path())
                                });
                                if path.exists() && !same {
                                    keep = Some(Dialog::Overwrite {
                                        path,
                                        doc_id: dlg.doc_id,
                                        then: dlg.then,
                                        encoding: dlg.encoding,
                                    });
                                } else if let Some(index) = self.index_of(dlg.doc_id) {
                                    self.docs[index].encoding = dlg.encoding;
                                    self.write_doc(index, &path, dlg.then);
                                }
                            }
                        }
                    }
                    _ => keep = Some(Dialog::File(dlg)),
                }
            }
            Dialog::Overwrite {
                path,
                doc_id,
                then,
                encoding,
            } => {
                let mut choice = None;
                modal(ctx, tr(l, "Overwrite file?"), |ui| {
                    ui.label(format!(
                        "{} {}",
                        path.display(),
                        tr(l, "already exists. Replace it?")
                    ));
                    ui.add_space(10.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            choice = Some(false);
                        }
                        if dialog_button(ui, tr(l, "Overwrite"), true, true).clicked() {
                            choice = Some(true);
                        }
                    });
                });
                match choice {
                    Some(true) => {
                        if let Some(index) = self.index_of(doc_id) {
                            self.docs[index].encoding = encoding;
                            self.write_doc(index, &path, then);
                        }
                    }
                    Some(false) => {}
                    None => {
                        keep = Some(Dialog::Overwrite {
                            path,
                            doc_id,
                            then,
                            encoding,
                        })
                    }
                }
            }
            Dialog::GoTo(mut input) => {
                let mut choice = None;
                modal(ctx, tr(l, "Go to line"), |ui| {
                    ui.label(format!(
                        "{} (1-{})",
                        tr(l, "Line number"),
                        text::line_count(&self.doc().text)
                    ));
                    let r = ui.add(egui::TextEdit::singleline(&mut input).desired_width(220.0));
                    r.request_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        choice = Some(true);
                    }
                    ui.add_space(6.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            choice = Some(false);
                        }
                        if dialog_button(ui, tr(l, "Go"), true, true).clicked() {
                            choice = Some(true);
                        }
                    });
                });
                match choice {
                    Some(true) => {
                        if let Ok(line) = input.trim().parse::<usize>() {
                            self.go_to_line(ctx, line);
                        }
                    }
                    Some(false) => {}
                    None => keep = Some(Dialog::GoTo(input)),
                }
            }
            Dialog::Binary(path) => {
                let mut choice = None;
                modal(ctx, tr(l, "Binary file"), |ui| {
                    ui.set_max_width(420.0);
                    ui.label(format!("{} {}", path.display(), tr(l, "looks like a binary file. Opening it as text may show garbage and saving may damage it.")));
                    ui.add_space(10.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            choice = Some(false);
                        }
                        if dialog_button(ui, tr(l, "Open anyway"), true, true).clicked() {
                            choice = Some(true);
                        }
                    });
                });
                match choice {
                    Some(true) => self.open_binary_anyway(path),
                    Some(false) => {}
                    None => keep = Some(Dialog::Binary(path)),
                }
            }
            Dialog::Message { title, text } => {
                let mut done = false;
                modal(ctx, tr(l, &title).to_owned().as_str(), |ui| {
                    ui.set_max_width(420.0);
                    ui.label(&text);
                    ui.add_space(10.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "OK"), true, true).clicked() {
                            done = true;
                        }
                    });
                });
                if !done {
                    keep = Some(Dialog::Message { title, text });
                }
            }
            Dialog::Font { mut size, mut font } => {
                let mut choice = None;
                modal(ctx, tr(l, "Font"), |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.label(tr(l, "Typeface"));
                            ui.radio_value(&mut font, FontChoice::Monospace, tr(l, "Monospace"));
                            ui.radio_value(
                                &mut font,
                                FontChoice::Proportional,
                                tr(l, "Proportional"),
                            );
                        });
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            ui.label(tr(l, "Size"));
                            egui::Frame::new()
                                .fill(p.edit_bg)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(150.0)
                                        .id_salt("font-sizes")
                                        .show(ui, |ui| {
                                            ui.set_width(70.0);
                                            for s in FONT_SIZES {
                                                ui.selectable_value(&mut size, s, s.to_string());
                                            }
                                        });
                                });
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(tr(l, "Sample"));
                    let family = match font {
                        FontChoice::Monospace => FontFamily::Monospace,
                        FontChoice::Proportional => FontFamily::Proportional,
                    };
                    egui::Frame::new()
                        .fill(p.edit_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(300.0, 56.0));
                            ui.label(
                                RichText::new("AaBbYyZz 0123 äöü")
                                    .font(FontId::new(size as f32 * 4.0 / 3.0, family))
                                    .color(p.text),
                            );
                        });
                    ui.add_space(8.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            choice = Some(false);
                        }
                        if dialog_button(ui, tr(l, "OK"), true, true).clicked() {
                            choice = Some(true);
                        }
                    });
                });
                match choice {
                    Some(true) => {
                        self.settings.font_size = size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
                        self.settings.font = font;
                        self.save_settings();
                    }
                    Some(false) => {}
                    None => keep = Some(Dialog::Font { size, font }),
                }
            }
            Dialog::Print {
                mut copies,
                mut printers,
                mut printer,
            } => {
                if printers.is_none() {
                    match self.printer_list.as_ref().map(mpsc::Receiver::try_recv) {
                        Some(Ok(list)) => {
                            printers = Some(list);
                            self.printer_list = None;
                        }
                        Some(Err(mpsc::TryRecvError::Empty)) => {
                            ctx.request_repaint_after(std::time::Duration::from_millis(100));
                        }
                        _ => printers = Some(Vec::new()),
                    }
                }
                let ready = printers.as_ref().is_some_and(|p| !p.is_empty());
                let mut choice = None;
                modal(ctx, tr(l, "Print"), |ui| {
                    egui::Grid::new("print").num_columns(2).show(ui, |ui| {
                        ui.label(tr(l, "Printer"));
                        if printers.is_none() {
                            ui.label(tr(l, "Looking for printers..."));
                        } else if !ready {
                            ui.label(tr(l, "No printer is set up in CUPS."));
                        } else {
                            let default = tr(l, "Default printer").to_owned();
                            egui::ComboBox::from_id_salt("printer")
                                .selected_text(printer.clone().unwrap_or_else(|| default.clone()))
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut printer, None, default);
                                    for name in printers.iter().flatten() {
                                        ui.selectable_value(&mut printer, Some(name.clone()), name);
                                    }
                                });
                        }
                        ui.end_row();
                        ui.label(tr(l, "Copies"));
                        ui.add(egui::TextEdit::singleline(&mut copies).desired_width(60.0));
                        ui.end_row();
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(l, "The document is sent as plain text through lp."))
                            .small()
                            .color(p.subtle),
                    );
                    ui.add_space(8.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "Cancel"), false, true).clicked() {
                            choice = Some(false);
                        }
                        if dialog_button(ui, tr(l, "Print"), true, ready).clicked() {
                            choice = Some(true);
                        }
                    });
                });
                match choice {
                    Some(true) => {
                        let n = copies.trim().parse::<u32>().unwrap_or(1);
                        self.print(printer, n);
                    }
                    Some(false) => {}
                    None => {
                        keep = Some(Dialog::Print {
                            copies,
                            printers,
                            printer,
                        })
                    }
                }
            }
            Dialog::About => {
                let mut done = false;
                modal(ctx, tr(l, "About Ricepaper"), |ui| {
                    ui.horizontal(|ui| {
                        if let Some(icon) = &self.icon {
                            ui.add(egui::Image::new(icon).fit_to_exact_size(Vec2::splat(56.0)));
                        }
                        ui.vertical(|ui| {
                            ui.heading(skin::heading_text(
                                self.skin,
                                &format!("Ricepaper {}", env!("CARGO_PKG_VERSION")),
                            ));
                            ui.label(tr(l, "A small riceable text editor for RiceBowl."));
                            ui.label(RichText::new("MIT License").color(p.subtle));
                        });
                    });
                    ui.add_space(8.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "OK"), true, true).clicked() {
                            done = true;
                        }
                    });
                });
                if !done {
                    keep = Some(Dialog::About);
                }
            }
            Dialog::Shortcuts => {
                let mut done = false;
                modal(ctx, tr(l, "Keyboard shortcuts"), |ui| {
                    let mut grid = egui::Grid::new("shortcuts").num_columns(2).striped(true);
                    // Tighter rows keep the list inside a low Phantom window.
                    if self.skin == Theme::Phantom && ctx.content_rect().height() < 560.0 {
                        grid = grid.min_row_height(16.0).spacing(egui::vec2(12.0, 1.0));
                    }
                    // The title, the button and the margins keep their place; only the list scrolls.
                    let room = (ctx.content_rect().height() - 130.0).max(80.0);
                    egui::ScrollArea::vertical()
                        .max_height(room)
                        .show(ui, |ui| {
                            grid.show(ui, |ui| {
                                for (key, label) in [
                                    ("Ctrl+N", tr(l, "New")),
                                    ("Ctrl+O", tr(l, "Open...")),
                                    ("Ctrl+S", tr(l, "Save")),
                                    ("Ctrl+Shift+S", tr(l, "Save As...")),
                                    ("Ctrl+P", tr(l, "Print...")),
                                    ("Ctrl+W", tr(l, "Close tab")),
                                    ("Ctrl+Z / Ctrl+Y", tr(l, "Undo")),
                                    ("Ctrl+X / C / V", tr(l, "Cut")),
                                    ("Ctrl+A", tr(l, "Select all")),
                                    ("F5", tr(l, "Time/Date")),
                                    ("Ctrl+F", tr(l, "Find...")),
                                    ("F3 / Shift+F3", tr(l, "Find next")),
                                    ("Ctrl+H", tr(l, "Replace...")),
                                    ("Ctrl+G", tr(l, "Go to line...")),
                                    ("Ctrl + / - / 0", tr(l, "Zoom")),
                                    ("Ctrl+Q", tr(l, "Exit")),
                                ] {
                                    ui.label(RichText::new(key).monospace());
                                    ui.label(label);
                                    ui.end_row();
                                }
                            });
                        });
                    ui.add_space(8.0);
                    buttons_row(ui, |ui| {
                        if dialog_button(ui, tr(l, "OK"), true, true).clicked() {
                            done = true;
                        }
                    });
                });
                if !done {
                    keep = Some(Dialog::Shortcuts);
                }
            }
        }
        if self.dialog.is_none() {
            self.dialog = keep;
        }
    }

    fn window_title(&self) -> String {
        let doc = self.doc();
        let name = self.tab_title(doc);
        if self.skin == Theme::Macos {
            // TextEdit: "name — Edited".
            if doc.is_dirty() {
                return format!("{name} \u{2014} {}", tr(self.lang, "Edited"));
            }
            return name;
        }
        let star = if doc.is_dirty() { "*" } else { "" };
        format!("{star}{name} - Ricepaper")
    }
}

/// Fixed-width check-mark column so all menu labels line up.
fn gutter<'a>(checked: Option<bool>) -> egui::Atom<'a> {
    // The Phantom fallback chain has only the heavy check mark.
    let mark = match checked {
        Some(true) if PHANTOM_DIALOGS.load(Ordering::Relaxed) => "\u{2714}",
        Some(true) => "\u{2713}",
        _ => "",
    };
    RichText::new(mark).atom_size(Vec2::new(16.0, 14.0))
}

/// German keyboards label Ctrl as "Strg"; set once per frame from the UI language.
static GERMAN_KEYS: AtomicBool = AtomicBool::new(false);
/// Set each frame: dialogs use uppercase titles and slanted buttons in Phantom.
static PHANTOM_DIALOGS: AtomicBool = AtomicBool::new(false);

/// Shortcut label in the UI language ("Ctrl+S" or "Strg+S").
pub fn shortcut_label(shortcut: &str, german: bool) -> String {
    if german {
        shortcut
            .replace("Ctrl", "Strg")
            .replace("Shift", "Umschalt")
            .replace("Del", "Entf")
    } else {
        shortcut.to_owned()
    }
}

fn menu_button<'a>(label: &'a str, shortcut: &'a str, checked: Option<bool>) -> egui::Button<'a> {
    let button = egui::Button::new((gutter(checked), label));
    if shortcut.is_empty() {
        button
    } else {
        let german = GERMAN_KEYS.load(Ordering::Relaxed);
        button.right_text(RichText::new(shortcut_label(shortcut, german)))
    }
}

/// A menu entry; returns `true` when clicked (and closes the menu).
fn item(
    ui: &mut egui::Ui,
    label: &str,
    shortcut: &str,
    checked: Option<bool>,
    enabled: bool,
) -> bool {
    let clicked = ui
        .add_enabled(enabled, menu_button(label, shortcut, checked))
        .clicked();
    if clicked {
        ui.close();
    }
    clicked
}

fn modal(ctx: &egui::Context, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let title = if PHANTOM_DIALOGS.load(Ordering::Relaxed) {
        title.to_uppercase()
    } else {
        title.to_owned()
    };
    egui::Window::new(RichText::new(title).strong())
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, add);
}

/// egui leaves the last character of every selected line but the final one in
/// its normal colour. Returns just those characters in `color`, laid out so
/// they cover the originals when painted at the same position.
fn selected_line_ends(
    galley: &egui::Galley,
    range: &CCursorRange,
    color: Color32,
) -> Option<std::sync::Arc<egui::Galley>> {
    let [min, max] = range.sorted_cursors();
    let (min, max) = (
        galley.layout_from_cursor(min),
        galley.layout_from_cursor(max),
    );
    if min.row >= max.row {
        return None;
    }
    let mut rows = Vec::new();
    for (index, placed) in galley.rows[min.row..max.row].iter().enumerate() {
        let count = placed.row.glyphs.len();
        let Some(last) = placed.row.glyphs.last() else {
            continue;
        };
        if index == 0 && min.column >= count {
            continue;
        }
        // One quad per character; egui appends the selection rectangle behind the text.
        let quad = last.first_vertex..last.first_vertex + 4;
        let mut placed = placed.clone();
        let mesh = &mut std::sync::Arc::make_mut(&mut placed.row).visuals.mesh;
        mesh.indices = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| t.iter().all(|i| quad.contains(i)))
            .flatten()
            .copied()
            .collect();
        for v in mesh.vertices[quad.start as usize..quad.end as usize].iter_mut() {
            v.color = color;
        }
        rows.push(placed);
    }
    if rows.is_empty() {
        return None;
    }
    let mut ends = galley.clone();
    ends.rows = rows;
    Some(std::sync::Arc::new(ends))
}

/// A dialog button; slanted in Phantom, `primary` marks the confirming one.
fn dialog_button(ui: &mut egui::Ui, label: &str, primary: bool, enabled: bool) -> egui::Response {
    if !PHANTOM_DIALOGS.load(Ordering::Relaxed) {
        return ui.add_enabled(enabled, egui::Button::new(label));
    }
    let tone = if primary {
        phantom::Tone::Main
    } else {
        phantom::Tone::Light
    };
    phantom::button(ui, label, label, tone, enabled)
}

/// Dialog buttons, right-aligned. Added right to left: the first button is
/// rightmost, so "Cancel, Don't save, Save" reads "Save | Don't save | Cancel"
/// like Notepad.
fn buttons_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let size = Vec2::new(ui.available_width(), ui.spacing().interact_size.y + 6.0);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().button_padding = egui::vec2(14.0, 4.0);
        add(ui);
    });
}

impl eframe::App for RicepaperApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        phantom::fix_input(ctx, raw);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.continue_quit();
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let regained = focused && !self.was_focused;
        self.was_focused = focused;
        if self._theme_watcher.as_ref().is_some_and(|w| w.take_changed()) {
            self.refresh_live_skin(ctx);
        }
        if let Some(dark) = self._scheme_watcher.take_change() {
            self.system_dark = Some(dark);
            self.refresh_live_skin(ctx);
        } else if regained {
            self.refresh_live_skin(ctx);
        }
        if self.settings.appearance == Appearance::Auto && self.wants_dark(ctx) != self.dark {
            self.refresh_visuals(ctx);
        }
        if self.dialog.is_none() {
            self.handle_shortcuts(ctx);
        }
        self.take_menu_paste(ctx);
        self.handle_file_drop(ctx);
        self.update_stats();
        GERMAN_KEYS.store(self.lang == Lang::De, Ordering::Relaxed);
        PHANTOM_DIALOGS.store(self.skin == Theme::Phantom, Ordering::Relaxed);
        phantom::sync_frame(ctx, self.skin == Theme::Phantom);
        if self.skin == Theme::Phantom {
            self.show_phantom(ctx);
        } else {
            self.show_classic(ctx);
        }

        self.dialogs(ctx);
        if self.skin == Theme::Phantom {
            phantom::edges(ctx);
        }
        let actions = std::mem::take(&mut self.actions);
        for action in actions {
            self.run(ctx, action);
        }

        let title = self.window_title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl RicepaperApp {
    /// Windows 10, Luna and Mac chrome.
    fn show_classic(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        let skin = self.skin;
        let panel =
            |fill: Color32, margin: Margin| egui::Frame::new().fill(fill).inner_margin(margin);

        // Menu bar.
        egui::TopBottomPanel::top("menubar")
            .frame(panel(
                p.menu_bar,
                match skin {
                    Theme::Macos => Margin::symmetric(4, 2),
                    _ => Margin::symmetric(0, 0),
                },
            ))
            .show_separator_line(false)
            .show(ctx, |ui| {
                if skin == Theme::Macos {
                    self.menu_bar_mac(ui);
                } else {
                    self.menu_bar_windows(ui);
                }
                let rect = ui.max_rect();
                let line = match skin {
                    Theme::Macos => p.border,
                    Theme::Luna => rgb(0xD6D2C2),
                    _ => p.edit_bg,
                };
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom() + 0.5,
                    Stroke::new(1.0_f32, line),
                );
            });
        if self.docs.len() > 1 {
            egui::TopBottomPanel::top("tabs")
                .frame(panel(p.tab_bar, Margin::ZERO))
                .show_separator_line(false)
                .show(ctx, |ui| self.tab_strip(ui));
        }
        if self.find.open {
            egui::TopBottomPanel::top("find")
                .frame(panel(p.chrome, Margin::symmetric(8, 4)))
                .show(ctx, |ui| self.find_bar(ctx, ui));
        }
        if self.settings.status_bar {
            egui::TopBottomPanel::bottom("status")
                .frame(panel(p.status_bg, Margin::ZERO))
                .show_separator_line(false)
                .show(ctx, |ui| match skin {
                    Theme::Luna => self.status_luna(ui),
                    Theme::Macos => self.status_mac(ui),
                    _ => self.status_windows10(ui),
                });
        }

        // Editor.
        let page = skin == Theme::Macos && self.settings.wrap_to_page;
        let outer = match skin {
            Theme::Luna => Margin::ZERO,
            _ => Margin::ZERO,
        };
        egui::CentralPanel::default()
            .frame(panel(if page { p.page_bg } else { p.edit_bg }, outer))
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                if page {
                    // TextEdit "Wrap to Page": a centred sheet on a grey desk.
                    let width = (612.0 * self.settings.zoom as f32 / 100.0)
                        .min(full.width() - 32.0)
                        .max(200.0);
                    let sheet = Rect::from_min_max(
                        Pos2::new(full.center().x - width / 2.0, full.top() + 14.0),
                        Pos2::new(full.center().x + width / 2.0, full.bottom()),
                    );
                    let shadow = egui::Shadow {
                        offset: [0, 1],
                        blur: 8,
                        spread: 0,
                        color: Color32::from_black_alpha(if p.dark { 140 } else { 45 }),
                    };
                    ui.painter().add(shadow.as_shape(sheet, CornerRadius::ZERO));
                    ui.painter().rect_filled(sheet, 0.0, p.edit_bg);
                    let inner = sheet
                        .shrink2(Vec2::new(54.0, 0.0))
                        .with_min_y(sheet.top() + 36.0);
                    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| self.editor(ui));
                } else {
                    let inner = match skin {
                        // Luna: Notepad's sunken client edge.
                        Theme::Luna => {
                            let edge = full;
                            let painter = ui.painter();
                            painter.hline(
                                edge.x_range(),
                                edge.top() + 0.5,
                                Stroke::new(1.0_f32, rgb(0xACA899)),
                            );
                            painter.vline(
                                edge.left() + 0.5,
                                edge.y_range(),
                                Stroke::new(1.0_f32, rgb(0xACA899)),
                            );
                            painter.hline(
                                edge.x_range(),
                                edge.top() + 1.5,
                                Stroke::new(1.0_f32, rgb(0x716F64)),
                            );
                            painter.vline(
                                edge.left() + 1.5,
                                edge.y_range(),
                                Stroke::new(1.0_f32, rgb(0x716F64)),
                            );
                            painter.hline(
                                edge.x_range(),
                                edge.bottom() - 0.5,
                                Stroke::new(1.0_f32, rgb(0xF1EFE2)),
                            );
                            painter.vline(
                                edge.right() - 0.5,
                                edge.y_range(),
                                Stroke::new(1.0_f32, rgb(0xF1EFE2)),
                            );
                            Rect::from_min_max(
                                edge.min + Vec2::new(4.0, 3.0),
                                edge.max - Vec2::new(2.0, 1.0),
                            )
                        }
                        Theme::Macos => full.shrink2(Vec2::new(14.0, 8.0)),
                        _ => Rect::from_min_max(full.min + Vec2::new(4.0, 2.0), full.max),
                    };
                    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| self.editor(ui));
                }
            });
    }
}

pub fn zoom_bounds() -> (u32, u32) {
    (ZOOM_MIN, ZOOM_MAX)
}

/// An untitled, empty, unchanged tab: the next file opened replaces it.
fn is_blank_untitled(doc: &Document) -> bool {
    doc.path.is_none() && doc.text.is_empty() && !doc.is_dirty()
}

/// Dropped items that can be opened as files (directories and non-path drops are skipped).
fn droppable_paths(files: Vec<egui::DroppedFile>) -> Vec<PathBuf> {
    files
        .into_iter()
        .filter_map(|f| f.path)
        .filter(|p| !p.is_dir())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_ends_cover_only_fully_selected_lines() {
        let ctx = egui::Context::default();
        let mut found = Vec::new();
        let mut output = ctx.run(egui::RawInput::default(), |ctx| {
            let galley = ctx.fonts_mut(|f| {
                f.layout_no_wrap(
                    "ab\n\ncd\nef".into(),
                    FontId::monospace(14.0),
                    Color32::BLACK,
                )
            });
            let ends = |a, b| {
                let range = CCursorRange::two(CCursor::new(a), CCursor::new(b));
                selected_line_ends(&galley, &range, Color32::WHITE).map_or(0, |g| g.rows.len())
            };
            // One line; past the first line's end; empty line skipped; two full lines.
            found = vec![ends(0, 2), ends(2, 5), ends(0, 5), ends(0, 8)];
            // With egui's selection painted in, still only the character itself.
            let mut painted = galley.clone();
            let range = CCursorRange::two(CCursor::new(0), CCursor::new(8));
            egui::text_selection::visuals::paint_text_selection(
                &mut painted,
                &ctx.style().visuals,
                &range,
                None,
            );
            let ends = selected_line_ends(&painted, &range, Color32::WHITE).unwrap();
            for placed in &ends.rows {
                assert_eq!(placed.row.visuals.mesh.indices.len(), 6);
            }
        });
        output.textures_delta.clear();
        assert_eq!(found, [0, 0, 1, 2]);
    }

    #[test]
    fn dropped_files_open_and_directories_are_skipped() {
        let dir = std::env::temp_dir().join(format!("ricepaper-drop-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("note.txt");
        fs::write(&file, b"hi").unwrap();
        let dropped = vec![
            egui::DroppedFile {
                path: Some(dir.clone()),
                ..Default::default()
            },
            egui::DroppedFile {
                path: Some(file.clone()),
                ..Default::default()
            },
            egui::DroppedFile::default(),
        ];
        assert_eq!(droppable_paths(dropped), vec![file.clone()]);
        let bytes = Document::read_bytes(&file).unwrap();
        let doc = Document::from_bytes(1, file.clone(), &bytes);
        assert_eq!(doc.text, "hi");
        assert!(!is_blank_untitled(&doc));
        assert!(is_blank_untitled(&Document::new(2)));
        let _ = fs::remove_dir_all(dir);
    }

    /// Every literal passed to `tr(..)` in this file has a German entry.
    #[test]
    fn every_ui_string_has_a_german_translation() {
        let full = include_str!("ui.rs");
        let source = &full[..full.find("#[cfg(test)]").unwrap()];
        let mut missing = Vec::new();
        // `tr(<lang>, "key")` and `self.t("key")`, however rustfmt wrapped them.
        for marker in ["tr(", "self.t("] {
            let mut rest = source;
            while let Some(pos) = rest.find(marker) {
                rest = &rest[pos + marker.len()..];
                let head: String = rest
                    .chars()
                    .take_while(|c| *c != '"' && *c != ')')
                    .collect();
                let is_call = head
                    .chars()
                    .all(|c| c.is_alphanumeric() || c.is_whitespace() || "_.,".contains(c));
                let needs_lang = marker == "tr(";
                if !is_call
                    || rest[head.len()..].starts_with(')')
                    || (needs_lang && !head.contains(','))
                {
                    continue;
                }
                let literal = &rest[head.len() + 1..];
                let key = &literal[..literal.find('"').unwrap()];
                if key.is_empty() || key.contains('\\') {
                    continue;
                }
                if !crate::i18n::has_german(key) {
                    missing.push(key.to_owned());
                }
            }
        }
        // Keys picked from tables (labels, menus) are checked here too.
        for key in [
            "Automatic (follow desktop)",
            "Light",
            "Dark",
            "Automatic",
            "English",
            "German",
            "Wrap to Page",
            "Wrap to Window",
            "Hide Status Bar",
            "Show Status Bar",
            "Monospace",
            "Proportional",
            "File too large",
            "Error",
            "Note",
            "Print",
        ] {
            if !crate::i18n::has_german(key) {
                missing.push(key.to_owned());
            }
        }
        for theme in Theme::OFFERED {
            if !crate::i18n::has_german(theme.label()) {
                missing.push(theme.label().to_owned());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated: {missing:?}");
    }

    #[test]
    fn highlight_cache_reuses_spans_until_text_changes() {
        let mut cache = HighlightCache::default();
        let a = cache.spans_for("x = 1", Syntax::Toml);
        let b = cache.spans_for("x = 1", Syntax::Toml);
        assert!(Arc::ptr_eq(&a, &b));
        let c = cache.spans_for("x = 2", Syntax::Toml);
        assert!(!Arc::ptr_eq(&a, &c));
    }

    #[test]
    fn german_shortcut_labels() {
        assert_eq!(shortcut_label("Ctrl+Shift+S", true), "Strg+Umschalt+S");
        assert_eq!(shortcut_label("Del", true), "Entf");
        assert_eq!(shortcut_label("Ctrl+S", false), "Ctrl+S");
    }

    #[test]
    fn lp_lookup_is_honest() {
        assert!(find_in_path("definitely-not-a-ricepaper-tool").is_none());
        assert!(find_in_path("sh").is_some());
    }
}
