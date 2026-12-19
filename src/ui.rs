//! The egui front end: three skins with genuinely different chrome.
use crate::{
    config::{self, FontChoice, Language, Settings, Theme, ZOOM_MAX, ZOOM_MIN},
    document::{Document, OpenError},
    i18n::{Lang, tr},
    text,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Key, Margin,
    Modifiers, RichText, Stroke,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

const BASE_FONT: f32 = 14.0;

#[derive(Clone, Copy)]
struct Palette {
    window: Color32,
    chrome: Color32,
    edit_bg: Color32,
    text: Color32,
    subtle: Color32,
    border: Color32,
    sel_bg: Color32,
    sel_fg: Color32,
    hover: Color32,
    radius: u8,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn palette(skin: Theme) -> Palette {
    match skin {
        Theme::Luna => Palette {
            window: rgb(0xECE9D8),
            chrome: rgb(0xECE9D8),
            edit_bg: Color32::WHITE,
            text: Color32::BLACK,
            subtle: rgb(0x716F64),
            border: rgb(0x7F9DB9),
            sel_bg: rgb(0x316AC5),
            sel_fg: Color32::WHITE,
            hover: rgb(0xF4F2E8),
            radius: 3,
        },
        Theme::Macos => Palette {
            window: rgb(0xFFFFFF),
            chrome: rgb(0xF3F3F3),
            edit_bg: Color32::WHITE,
            text: rgb(0x1D1D1F),
            subtle: rgb(0x8A8A8E),
            border: rgb(0xD8D8DC),
            sel_bg: rgb(0xB3D7FF),
            sel_fg: rgb(0x1D1D1F),
            hover: rgb(0xE4E4E8),
            radius: 6,
        },
        _ => Palette {
            window: Color32::WHITE,
            chrome: Color32::WHITE,
            edit_bg: Color32::WHITE,
            text: Color32::BLACK,
            subtle: rgb(0x606060),
            border: rgb(0xD9D9D9),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0xE5F1FB),
            radius: 0,
        },
    }
}

fn skin_fonts(skin: Theme) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let pattern = match skin {
        Theme::Luna => Some("Tahoma:Verdana:DejaVu Sans"),
        Theme::Macos => Some("SF Pro Text:Inter:Cantarell:Noto Sans"),
        _ => Some("Segoe UI:Noto Sans"),
    };
    if let Some(pattern) = pattern
        && let Some(bytes) = system_font(pattern)
    {
        fonts
            .font_data
            .insert("skin-ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "skin-ui".into());
        }
    }
    fonts
}

/// Ask fontconfig for a system font; only plain `.ttf`/`.otf` files are used.
fn system_font(pattern: &str) -> Option<Vec<u8>> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8(out.stdout).ok()?);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "ttf" && ext != "otf" {
        return None;
    }
    if fs::metadata(&path).ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    fs::read(path).ok()
}

fn apply_skin(ctx: &egui::Context, skin: Theme) {
    let p = palette(skin);
    ctx.set_fonts(skin_fonts(skin));
    let mut visuals = egui::Visuals::light();
    let radius = CornerRadius::same(p.radius);
    visuals.panel_fill = p.chrome;
    visuals.window_fill = p.window;
    visuals.extreme_bg_color = p.edit_bg;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sel_fg);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = radius;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.hyperlink_color = p.sel_bg;
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = radius;
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    match skin {
        Theme::Luna => {
            // XP buttons: light face, dark blue border, orange hover ring.
            visuals.widgets.inactive.weak_bg_fill = rgb(0xF4F3EE);
            visuals.widgets.inactive.bg_fill = rgb(0xF4F3EE);
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, rgb(0x003C74));
            visuals.widgets.hovered.weak_bg_fill = rgb(0xFFF1C9);
            visuals.widgets.hovered.bg_fill = rgb(0xFFF1C9);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, rgb(0xE5A92A));
            visuals.widgets.active.weak_bg_fill = rgb(0xE2DFD2);
            visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, rgb(0x003C74));
        }
        Theme::Macos => {
            visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            visuals.widgets.inactive.bg_stroke = Stroke::NONE;
            visuals.widgets.hovered.weak_bg_fill = p.hover;
            visuals.widgets.hovered.bg_stroke = Stroke::NONE;
            visuals.widgets.active.weak_bg_fill = rgb(0xD6D6DB);
            visuals.widgets.active.bg_stroke = Stroke::NONE;
        }
        _ => {
            visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            visuals.widgets.inactive.bg_stroke = Stroke::NONE;
            visuals.widgets.hovered.weak_bg_fill = p.hover;
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, rgb(0x99C9EF));
            visuals.widgets.active.weak_bg_fill = rgb(0xCCE4F7);
            visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, rgb(0x0078D7));
        }
    }
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(if skin == Theme::Macos { 8.0 } else { 6.0 }, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.interaction.selectable_labels = false;
    });
}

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
    },
    GoTo(String),
    Binary(PathBuf),
    Message {
        title: String,
        text: String,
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
    CloseTab,
    Quit,
    Find,
    Replace,
    FindNext,
    FindPrev,
    GoTo,
    SelectAll,
    ToggleWrap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    OpenPath(PathBuf),
    SetFont(FontChoice),
    SetTheme(Theme),
    SetLanguage(Language),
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

pub struct RicepaperApp {
    settings: Settings,
    lang: Lang,
    skin: Theme,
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
}

impl RicepaperApp {
    pub fn new(ctx: &egui::Context, settings: Settings, files: Vec<PathBuf>) -> Self {
        let lang = Lang::resolve(settings.language);
        let skin = settings.theme.resolve(config::detect_rice());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        apply_skin(ctx, skin);
        let mut app = Self {
            settings,
            lang,
            skin,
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
        };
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

    fn save_settings(&self) {
        if let Err(error) = self.settings.save() {
            eprintln!("ricepaper: could not save settings: {error}");
        }
    }

    fn show_error(&mut self, title: &str, text: String) {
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
                self.show_error("File too large", text);
            }
            Err(OpenError::Io(error)) => {
                let text = format!("{} {}: {error}", self.t("Could not open"), path.display());
                self.show_error("Error", text);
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
            Err(_) => self.show_error("Error", path.display().to_string()),
        }
    }

    fn adopt(&mut self, path: PathBuf, bytes: &[u8]) {
        let id = self.next_id;
        self.next_id += 1;
        let doc = Document::from_bytes(id, path.clone(), bytes);
        let current = &self.docs[self.active];
        if current.path.is_none() && current.text.is_empty() && !current.is_dirty() {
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
            || "untitled.txt".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let dir = doc
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.start_dir());
        self.dialog = Some(Dialog::File(FileDialog::new(
            DialogMode::SaveAs,
            dir,
            name,
            doc.id,
            then,
        )));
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
        match self.docs[index].save_to(path) {
            Ok(()) => {
                text::push_recent(&mut self.settings.recent, &path.display().to_string());
                self.save_settings();
                if let Some(then) = then {
                    self.proceed(then);
                }
            }
            Err(error) => {
                let message = format!("{} {}: {error}", self.t("Could not save"), path.display());
                self.show_error("Error", message);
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

    // ---- find / replace ---------------------------------------------------

    fn selection(&self, ctx: &egui::Context) -> (usize, usize) {
        TextEditState::load(ctx, self.editor_id())
            .and_then(|s| s.cursor.char_range())
            .map_or(self.cursor, |r| {
                let (a, b) = (r.primary.index, r.secondary.index);
                (a.min(b), a.max(b))
            })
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
        let (start, end) = self.selection(ctx);
        let selected: String = self
            .doc()
            .text
            .chars()
            .skip(start)
            .take(end - start)
            .collect();
        let matches = !self.find.query.is_empty()
            && text::find_all(&selected, &self.find.query, self.find.match_case)
                == vec![(0, selected.chars().count())];
        if matches {
            let new = text::replace_range(&self.doc().text, start, end, &self.find.replacement);
            self.docs[self.active].set_text(new);
            let caret = start + self.find.replacement.chars().count();
            self.select_range(ctx, caret, caret);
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
            Action::CloseTab => self.request_close_tab(self.active),
            Action::Quit => self.continue_quit(),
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
            Action::ZoomIn => self.set_zoom(self.settings.zoom as i64 + 10),
            Action::ZoomOut => self.set_zoom(self.settings.zoom as i64 - 10),
            Action::ZoomReset => self.set_zoom(100),
            Action::OpenPath(path) => self.open_path(path),
            Action::SetFont(font) => {
                self.settings.font = font;
                self.save_settings();
            }
            Action::SetTheme(theme) => {
                self.settings.theme = theme;
                self.skin = theme.resolve(config::detect_rice());
                apply_skin(ctx, self.skin);
                self.save_settings();
            }
            Action::SetLanguage(language) => {
                self.settings.language = language;
                self.lang = Lang::resolve(language);
                self.save_settings();
            }
            Action::ShowAbout => self.dialog = Some(Dialog::About),
            Action::ShowShortcuts => self.dialog = Some(Dialog::Shortcuts),
        }
    }

    fn prefill_query(&mut self, ctx: &egui::Context) {
        let (start, end) = self.selection(ctx);
        if end > start && end - start < 200 {
            let selected: String = self
                .doc()
                .text
                .chars()
                .skip(start)
                .take(end - start)
                .collect();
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
            let table: [(Modifiers, Key, Action); 17] = [
                (cmd_shift, Key::S, Action::SaveAs),
                (cmd, Key::N, Action::New),
                (cmd, Key::O, Action::Open),
                (cmd, Key::S, Action::Save),
                (cmd, Key::F, Action::Find),
                (cmd, Key::H, Action::Replace),
                (cmd, Key::G, Action::GoTo),
                (cmd, Key::W, Action::CloseTab),
                (cmd, Key::Q, Action::Quit),
                (Modifiers::SHIFT, Key::F3, Action::FindPrev),
                (Modifiers::NONE, Key::F3, Action::FindNext),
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

    // ---- drawing ------------------------------------------------------------

    fn menu_file(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        if ui.button(format!("{}\tCtrl+N", tr(l, "New"))).clicked() {
            self.actions.push(Action::New);
            ui.close();
        }
        if ui.button(format!("{}\tCtrl+O", tr(l, "Open..."))).clicked() {
            self.actions.push(Action::Open);
            ui.close();
        }
        ui.menu_button(tr(l, "Recent files"), |ui| {
            if self.settings.recent.is_empty() {
                ui.add_enabled(false, egui::Button::new(tr(l, "(none)")));
            }
            for path in self.settings.recent.clone() {
                let name = Path::new(&path)
                    .file_name()
                    .map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                if ui.button(name).on_hover_text(&path).clicked() {
                    self.actions.push(Action::OpenPath(PathBuf::from(path)));
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui.button(format!("{}\tCtrl+S", tr(l, "Save"))).clicked() {
            self.actions.push(Action::Save);
            ui.close();
        }
        if ui
            .button(format!("{}\tCtrl+Shift+S", tr(l, "Save As...")))
            .clicked()
        {
            self.actions.push(Action::SaveAs);
            ui.close();
        }
        ui.separator();
        if ui
            .button(format!("{}\tCtrl+W", tr(l, "Close tab")))
            .clicked()
        {
            self.actions.push(Action::CloseTab);
            ui.close();
        }
        if ui.button(format!("{}\tCtrl+Q", tr(l, "Quit"))).clicked() {
            self.actions.push(Action::Quit);
            ui.close();
        }
    }

    fn menu_edit(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        for (label, key, action) in [
            ("Find...", "Ctrl+F", Action::Find),
            ("Find next", "F3", Action::FindNext),
            ("Find previous", "Shift+F3", Action::FindPrev),
            ("Replace...", "Ctrl+H", Action::Replace),
            ("Go to line...", "Ctrl+G", Action::GoTo),
        ] {
            if ui.button(format!("{}\t{key}", tr(l, label))).clicked() {
                self.actions.push(action);
                ui.close();
            }
        }
        ui.separator();
        if ui.button(tr(l, "Select all")).clicked() {
            self.actions.push(Action::SelectAll);
            ui.close();
        }
    }

    fn menu_format(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let mut wrap = self.settings.word_wrap;
        if ui.checkbox(&mut wrap, tr(l, "Word wrap")).clicked() {
            self.actions.push(Action::ToggleWrap);
        }
        ui.menu_button(tr(l, "Font"), |ui| {
            for (label, font) in [
                ("Monospace", FontChoice::Monospace),
                ("Proportional", FontChoice::Proportional),
            ] {
                if ui.radio(self.settings.font == font, tr(l, label)).clicked() {
                    self.actions.push(Action::SetFont(font));
                    ui.close();
                }
            }
        });
    }

    fn menu_view(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.menu_button(
            format!(
                "{} ({}%)",
                tr(l, "Zoom in")
                    .split(' ')
                    .next()
                    .map_or("Zoom", |_| "Zoom"),
                self.settings.zoom
            ),
            |ui| {
                if ui.button(format!("{}\tCtrl++", tr(l, "Zoom in"))).clicked() {
                    self.actions.push(Action::ZoomIn);
                }
                if ui
                    .button(format!("{}\tCtrl+-", tr(l, "Zoom out")))
                    .clicked()
                {
                    self.actions.push(Action::ZoomOut);
                }
                if ui
                    .button(format!("{}\tCtrl+0", tr(l, "Restore default zoom")))
                    .clicked()
                {
                    self.actions.push(Action::ZoomReset);
                }
            },
        );
        ui.menu_button(tr(l, "Skin"), |ui| {
            for theme in Theme::OFFERED {
                if ui
                    .radio(self.settings.theme == theme, tr(l, theme.label()))
                    .clicked()
                {
                    self.actions.push(Action::SetTheme(theme));
                    ui.close();
                }
            }
        });
        ui.menu_button(tr(l, "Language"), |ui| {
            for (label, language) in [
                ("Automatic", Language::Auto),
                ("English", Language::English),
                ("German", Language::German),
            ] {
                if ui
                    .radio(self.settings.language == language, tr(l, label))
                    .clicked()
                {
                    self.actions.push(Action::SetLanguage(language));
                    ui.close();
                }
            }
        });
    }

    fn menu_help(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        if ui
            .button(format!("{}\tF1", tr(l, "Keyboard shortcuts")))
            .clicked()
        {
            self.actions.push(Action::ShowShortcuts);
            ui.close();
        }
        if ui.button(tr(l, "About Ricepaper")).clicked() {
            self.actions.push(Action::ShowAbout);
            ui.close();
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(tr(l, "File"), |ui| self.menu_file(ui));
            ui.menu_button(tr(l, "Edit"), |ui| self.menu_edit(ui));
            ui.menu_button(tr(l, "Format"), |ui| self.menu_format(ui));
            ui.menu_button(tr(l, "View"), |ui| self.menu_view(ui));
            ui.menu_button(tr(l, "Help"), |ui| self.menu_help(ui));
        });
    }

    /// TextEdit-style toolbar: no menu bar inside the window.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            for (glyph, tip, action) in [
                ("New", "New", Action::New),
                ("Open", "Open...", Action::Open),
                ("Save", "Save", Action::Save),
            ] {
                if ui
                    .button(RichText::new(tr(l, glyph)).size(13.0))
                    .on_hover_text(tr(l, tip))
                    .clicked()
                {
                    self.actions.push(action);
                }
            }
            ui.separator();
            if ui
                .button(RichText::new(tr(l, "Find")).size(13.0))
                .on_hover_text(tr(l, "Find..."))
                .clicked()
            {
                self.actions.push(Action::Find);
            }
            let wrap_label = if self.settings.word_wrap {
                "Word wrap \u{2713}"
            } else {
                "Word wrap"
            };
            if ui
                .button(RichText::new(tr(l, wrap_label)).size(13.0))
                .on_hover_text(tr(l, "Word wrap"))
                .clicked()
            {
                self.actions.push(Action::ToggleWrap);
            }
            ui.separator();
            ui.menu_button(RichText::new(tr(l, "Format")).size(13.0), |ui| {
                self.menu_format(ui)
            });
            ui.menu_button(RichText::new(tr(l, "View")).size(13.0), |ui| {
                self.menu_view(ui)
            });
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                ui.menu_button(RichText::new(tr(l, "More")).size(13.0), |ui| {
                    ui.menu_button(tr(l, "File"), |ui| self.menu_file(ui));
                    ui.menu_button(tr(l, "Edit"), |ui| self.menu_edit(ui));
                    ui.menu_button(tr(l, "Help"), |ui| self.menu_help(ui));
                })
                .response
                .on_hover_text(tr(l, "More"));
            });
        });
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui) {
        let mut close = None;
        let mut select = None;
        ui.horizontal(|ui| {
            for (index, doc) in self.docs.iter().enumerate() {
                let title = if doc.path.is_none() {
                    tr(self.lang, "Untitled").to_owned()
                } else {
                    doc.title()
                };
                let label = if doc.is_dirty() {
                    format!("\u{25CF} {title}")
                } else {
                    title
                };
                if ui.selectable_label(index == self.active, label).clicked() {
                    select = Some(index);
                }
                if ui
                    .small_button("\u{00D7}")
                    .on_hover_text(tr(self.lang, "Close tab"))
                    .clicked()
                {
                    close = Some(index);
                }
                ui.add_space(4.0);
            }
            if ui
                .small_button("+")
                .on_hover_text(tr(self.lang, "New"))
                .clicked()
            {
                self.actions.push(Action::New);
            }
        });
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
                ui.colored_label(rgb(0xB00020), &self.find.status);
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
        match run {
            Some("next") => self.find_step(ctx, true),
            Some("prev") => self.find_step(ctx, false),
            Some("replace") => self.replace_current(ctx),
            Some("all") => self.replace_everything(),
            _ => {}
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let p = palette(self.skin);
        let l = self.lang;
        let doc = self.doc();
        let (line, col) = text::line_col(&doc.text, self.cursor.0);
        let small = |s: String| RichText::new(s).size(12.0).color(p.subtle);
        ui.horizontal(|ui| {
            if self.skin == Theme::Macos {
                ui.add_space(10.0);
                ui.label(small(format!(
                    "{} {line}, {} {col}   \u{00B7}   {} {}",
                    tr(l, "Ln"),
                    tr(l, "Col"),
                    doc.text.chars().count(),
                    tr(l, "characters")
                )));
                return;
            }
            let sep = |ui: &mut egui::Ui| {
                ui.separator();
            };
            ui.add_space(4.0);
            ui.label(small(format!(
                "{} {line}, {} {col}",
                tr(l, "Ln"),
                tr(l, "Col")
            )));
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(doc.encoding.label().to_owned()));
                sep(ui);
                ui.label(small(doc.line_ending.label().to_owned()));
                sep(ui);
                ui.label(small(format!("{}%", self.settings.zoom)));
            });
        });
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let p = palette(self.skin);
        let size = BASE_FONT * self.settings.zoom as f32 / 100.0;
        let family = match self.settings.font {
            FontChoice::Monospace => FontFamily::Monospace,
            FontChoice::Proportional => FontFamily::Proportional,
        };
        let font = FontId::new(size, family);
        let wrap = self.settings.word_wrap;
        let id = self.editor_id();
        let avail = ui.available_size();
        let text_color = p.text;
        let layout_font = font.clone();
        let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            let width = if wrap { wrap_width } else { f32::INFINITY };
            ui.fonts_mut(|f| {
                f.layout(
                    buf.as_str().to_owned(),
                    layout_font.clone(),
                    text_color,
                    width,
                )
            })
        };
        let mut changed = false;
        let mut cursor_info = None;
        let mut scroll_rect = None;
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
            changed = output.response.changed();
            cursor_info = output
                .cursor_range
                .map(|r| (r.primary.index, r.secondary.index));
            if let Some(index) = scroll_to {
                let rect = output
                    .galley
                    .pos_from_cursor(CCursor::new(index))
                    .translate(output.galley_pos.to_vec2());
                scroll_rect = Some(rect);
            }
            if self.focus_editor {
                output.response.request_focus();
                self.focus_editor = false;
            }
            if let Some(rect) = scroll_rect {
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

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let l = self.lang;
        let mut keep: Option<Dialog> = None;
        let mut queued: Vec<Action> = Vec::new();
        match dialog {
            Dialog::Unsaved { doc_id, then } => {
                let name = self
                    .index_of(doc_id)
                    .map(|i| self.docs[i].title())
                    .unwrap_or_default();
                let mut choice = None;
                modal(ctx, tr(l, "Save changes?"), |ui| {
                    ui.label(format!(
                        "{} \"{name}\"?",
                        tr(l, "Do you want to save changes to")
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(l, "Save")).clicked() {
                            choice = Some("save");
                        }
                        if ui.button(tr(l, "Don't save")).clicked() {
                            choice = Some("discard");
                        }
                        if ui.button(tr(l, "Cancel")).clicked() {
                            choice = Some("cancel");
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
                    ui.set_min_width(460.0);
                    ui.horizontal(|ui| {
                        ui.label(tr(l, "Folder"));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut dlg.dir_text).desired_width(300.0),
                        );
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let target = PathBuf::from(&dlg.dir_text);
                            dlg.enter(target);
                        }
                        if ui.button(tr(l, "Up")).clicked()
                            && let Some(parent) = dlg.dir.parent().map(Path::to_path_buf)
                        {
                            dlg.enter(parent);
                        }
                    });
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
                                let response =
                                    ui.selectable_label(dlg.name == *name && !*is_dir, label);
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
                    if let Some(error) = &dlg.error {
                        ui.colored_label(rgb(0xB00020), error);
                    }
                    ui.horizontal(|ui| {
                        ui.label(tr(l, "File name"));
                        let r =
                            ui.add(egui::TextEdit::singleline(&mut dlg.name).desired_width(280.0));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            outcome = Some("ok");
                        }
                        let label = if dlg.mode == DialogMode::Open {
                            tr(l, "Open")
                        } else {
                            tr(l, "Save")
                        };
                        if ui.button(label).clicked() {
                            outcome = Some("ok");
                        }
                        if ui.button(tr(l, "Cancel")).clicked() {
                            outcome = Some("cancel");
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
                                    });
                                } else if let Some(index) = self.index_of(dlg.doc_id) {
                                    self.write_doc(index, &path, dlg.then);
                                }
                            }
                        }
                    }
                    _ => keep = Some(Dialog::File(dlg)),
                }
            }
            Dialog::Overwrite { path, doc_id, then } => {
                let mut choice = None;
                modal(ctx, tr(l, "Overwrite file?"), |ui| {
                    ui.label(format!(
                        "{} {}",
                        path.display(),
                        tr(l, "already exists. Replace it?")
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(l, "Overwrite")).clicked() {
                            choice = Some(true);
                        }
                        if ui.button(tr(l, "Cancel")).clicked() {
                            choice = Some(false);
                        }
                    });
                });
                match choice {
                    Some(true) => {
                        if let Some(index) = self.index_of(doc_id) {
                            self.write_doc(index, &path, then);
                        }
                    }
                    Some(false) => {}
                    None => keep = Some(Dialog::Overwrite { path, doc_id, then }),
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
                    let r = ui.add(egui::TextEdit::singleline(&mut input).desired_width(120.0));
                    r.request_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        choice = Some(true);
                    }
                    ui.horizontal(|ui| {
                        if ui.button(tr(l, "Go")).clicked() {
                            choice = Some(true);
                        }
                        if ui.button(tr(l, "Cancel")).clicked() {
                            choice = Some(false);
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
                    ui.label(format!("{} {}", path.display(), tr(l, "looks like a binary file. Opening it as text may show garbage and saving may damage it.")));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(l, "Open anyway")).clicked() {
                            choice = Some(true);
                        }
                        if ui.button(tr(l, "Cancel")).clicked() {
                            choice = Some(false);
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
                    ui.label(&text);
                    if ui.button(tr(l, "OK")).clicked() {
                        done = true;
                    }
                });
                if !done {
                    keep = Some(Dialog::Message { title, text });
                }
            }
            Dialog::About => {
                let mut done = false;
                modal(ctx, tr(l, "About Ricepaper"), |ui| {
                    ui.heading(format!("Ricepaper {}", env!("CARGO_PKG_VERSION")));
                    ui.label(tr(l, "A small riceable text editor for RiceBowl."));
                    ui.label("MIT License");
                    if ui.button(tr(l, "OK")).clicked() {
                        done = true;
                    }
                });
                if !done {
                    keep = Some(Dialog::About);
                }
            }
            Dialog::Shortcuts => {
                let mut done = false;
                modal(ctx, tr(l, "Keyboard shortcuts"), |ui| {
                    egui::Grid::new("shortcuts").num_columns(2).show(ui, |ui| {
                        for (key, label) in [
                            ("Ctrl+N", "New"),
                            ("Ctrl+O", "Open..."),
                            ("Ctrl+S", "Save"),
                            ("Ctrl+Shift+S", "Save As..."),
                            ("Ctrl+W", "Close tab"),
                            ("Ctrl+F", "Find..."),
                            ("F3 / Shift+F3", "Find next"),
                            ("Ctrl+H", "Replace..."),
                            ("Ctrl+G", "Go to line..."),
                            ("Ctrl + / - / 0", "Zoom in"),
                        ] {
                            ui.label(RichText::new(key).monospace());
                            ui.label(tr(l, label));
                            ui.end_row();
                        }
                    });
                    if ui.button(tr(l, "OK")).clicked() {
                        done = true;
                    }
                });
                if !done {
                    keep = Some(Dialog::Shortcuts);
                }
            }
        }
        if self.dialog.is_none() {
            self.dialog = keep;
        }
        self.actions.append(&mut queued);
    }

    fn window_title(&self) -> String {
        let doc = self.doc();
        let name = if doc.path.is_none() {
            tr(self.lang, "Untitled").to_owned()
        } else {
            doc.title()
        };
        let star = if doc.is_dirty() { "*" } else { "" };
        format!("{star}{name} - Ricepaper")
    }
}

fn modal(ctx: &egui::Context, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, add);
}

impl eframe::App for RicepaperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.continue_quit();
        }
        if self.dialog.is_none() {
            self.handle_shortcuts(ctx);
        }
        let p = palette(self.skin);
        let skin = self.skin;
        let panel = |fill: Color32, margin: Margin, stroke: Stroke| {
            egui::Frame::new()
                .fill(fill)
                .inner_margin(margin)
                .stroke(stroke)
        };

        // Top chrome.
        let top_frame = panel(
            p.chrome,
            if skin == Theme::Macos {
                Margin::symmetric(4, 6)
            } else {
                Margin::symmetric(2, 1)
            },
            Stroke::NONE,
        );
        egui::TopBottomPanel::top("chrome")
            .frame(top_frame)
            .show(ctx, |ui| {
                if skin == Theme::Macos {
                    self.toolbar(ui);
                } else {
                    self.menu_bar(ui);
                }
                if skin == Theme::Luna {
                    ui.add(egui::Separator::default().spacing(1.0));
                }
            });
        egui::TopBottomPanel::top("tabs")
            .frame(panel(
                if skin == Theme::Macos {
                    rgb(0xE9E9EC)
                } else {
                    p.chrome
                },
                Margin::symmetric(6, 2),
                Stroke::new(1.0_f32, p.border),
            ))
            .show(ctx, |ui| self.tab_strip(ui));
        if self.find.open {
            egui::TopBottomPanel::top("find")
                .frame(panel(
                    p.chrome,
                    Margin::symmetric(8, 4),
                    Stroke::new(1.0_f32, p.border),
                ))
                .show(ctx, |ui| self.find_bar(ctx, ui));
        }

        // Status bar.
        let status_fill = match skin {
            Theme::Windows10 => rgb(0xF0F0F0),
            Theme::Macos => rgb(0xF7F7F7),
            _ => p.chrome,
        };
        egui::TopBottomPanel::bottom("status")
            .frame(panel(
                status_fill,
                Margin::symmetric(4, 2),
                Stroke::new(1.0_f32, p.border),
            ))
            .show(ctx, |ui| self.status_bar(ui));

        // Editor: Luna uses a sunken edit field, the others sit flush.
        let (edit_margin, edit_stroke, outer) = match skin {
            Theme::Luna => (
                Margin::same(2),
                Stroke::new(1.0_f32, rgb(0x7F9DB9)),
                Margin::same(3),
            ),
            Theme::Macos => (Margin::symmetric(16, 10), Stroke::NONE, Margin::ZERO),
            _ => (Margin::same(2), Stroke::NONE, Margin::ZERO),
        };
        egui::CentralPanel::default()
            .frame(panel(p.chrome, outer, Stroke::NONE))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.edit_bg)
                    .inner_margin(edit_margin)
                    .stroke(edit_stroke)
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        self.editor(ui);
                    });
            });

        self.dialogs(ctx);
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

pub fn zoom_bounds() -> (u32, u32) {
    (ZOOM_MIN, ZOOM_MAX)
}
