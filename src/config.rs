//! Settings (`~/.config/ricepaper/config.toml`) and rice/skin selection.
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow the active RiceBowl rice.
    #[default]
    System,
    Windows10,
    Luna,
    Macos,
    /// Original Noir-Comic look: hard contours, square corners, red accent.
    Phantom,
}

impl Theme {
    pub const OFFERED: [Self; 5] = [
        Self::System,
        Self::Windows10,
        Self::Luna,
        Self::Macos,
        Self::Phantom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
            Self::Phantom => "Phantom",
        }
    }

    /// Parse rice or skin names; unknown names return `None`.
    pub fn parse(name: &str) -> Option<Self> {
        match name
            .trim()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-")
            .as_str()
        {
            "system" | "default" => Some(Self::System),
            "windows10" | "windows-10" | "win10" | "10" | "cobalt" => Some(Self::Windows10),
            "xp" | "xp-luna" | "windows-xp" | "windowsxp" | "luna" => Some(Self::Luna),
            "macos" | "mac-os" | "mac" | "macrice" | "meridian" => Some(Self::Macos),
            "phantom" | "noir" | "noir-comic" => Some(Self::Phantom),
            _ => None,
        }
    }

    /// Resolve `System` to a concrete skin using the detected rice. Without a
    /// recognised rice the neutral Windows 10 chrome is used.
    pub fn resolve(self, detected: Option<Self>) -> Self {
        match self {
            Self::System => detected
                .filter(|t| *t != Self::System)
                .unwrap_or(Self::Windows10),
            concrete => concrete,
        }
    }
}

/// Detect the active RiceBowl rice. Order: explicit `RICEBOWL_RICE` /
/// `RICEBOWL_THEME`, the live RiceBowl selection file
/// (`$XDG_CONFIG_HOME/ricebowl/recipes/.active-recipe`), the `base_theme` of
/// the generated Ricefield profile, and finally the (possibly stale)
/// `RICEBOWL_DE_RECIPE` of the session.
pub fn detect_rice() -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Ok(val) = env::var(key)
            && let Some(theme) = Theme::parse(&val).filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(active) = crate::active_theme::load()
        && let Some(theme) = Theme::parse(&active.base_theme).filter(|t| *t != Theme::System)
    {
        return Some(theme);
    }
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
        || read_active_recipe(&active_recipe_path()?),
    )
}

pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
    selection: impl Fn() -> Option<String>,
) -> Option<Theme> {
    let concrete = |theme: Theme| theme != Theme::System;
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| concrete(*t))
        {
            return Some(theme);
        }
    }
    if let Some(theme) = selection()
        .as_deref()
        .and_then(parse_active_recipe)
        .and_then(recipe_skin)
    {
        return Some(theme);
    }
    let profile = var("RICEBOWL_RICEFIELD_THEME_FILE")
        .and_then(|file| read(&file))
        .and_then(|source| {
            source.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == "base_theme")
                    .then(|| Theme::parse(value.trim().trim_matches('"')))
                    .flatten()
                    .filter(|t| concrete(*t))
            })
        });
    profile.or_else(|| {
        var("RICEBOWL_DE_RECIPE")
            .and_then(|v| Theme::parse(&v))
            .filter(|t| concrete(*t))
    })
}

/// Maps a RiceBowl recipe id to a skin; unknown ids give no answer.
pub fn recipe_skin(id: &str) -> Option<Theme> {
    match id {
        "win10" => Some(Theme::Windows10),
        "xp-luna-columns" | "xp-luna" => Some(Theme::Luna),
        "meridian" => Some(Theme::Macos),
        "phantom" => Some(Theme::Phantom),
        _ => None,
    }
}

/// Largest accepted `.active-recipe` file.
const ACTIVE_RECIPE_MAX_BYTES: u64 = 2048;

/// `$XDG_CONFIG_HOME/ricebowl/recipes/.active-recipe` (the variable only when
/// absolute), else `$HOME/.config/ricebowl/recipes/.active-recipe`.
pub fn active_recipe_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })?;
    Some(base.join("ricebowl/recipes/.active-recipe"))
}

/// Reads the selection file only when it is a regular file (no symlink),
/// owned by the current user, not accessible to group/others, and small.
pub fn read_active_recipe(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).ok()?;
    // SAFETY: geteuid has no preconditions and cannot fail.
    let euid = unsafe { libc::geteuid() };
    if !meta.file_type().is_file()
        || meta.uid() != euid
        || meta.mode() & 0o077 != 0
        || meta.len() > ACTIVE_RECIPE_MAX_BYTES
    {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// Strict extraction of `"active":"<id>"` from the selection JSON. The text
/// must be a JSON object, the key must occur once and the id must match
/// `[a-z][a-z0-9-]{1,31}`; anything else yields `None`.
pub fn parse_active_recipe(text: &str) -> Option<&str> {
    let text = text.trim();
    if !text.starts_with('{') || !text.ends_with('}') {
        return None;
    }
    const KEY: &str = "\"active\"";
    let at = text.find(KEY)?;
    if text[at + KEY.len()..].contains(KEY) {
        return None;
    }
    let rest = text[at + KEY.len()..].trim_start().strip_prefix(':')?;
    let rest = rest.trim_start().strip_prefix('"')?;
    let id = &rest[..rest.find('"')?];
    let mut chars = id.chars();
    let valid = (2..=32).contains(&id.len())
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    valid.then_some(id)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    German,
    Romanian,
    French,
    Spanish,
    Italian,
    Portuguese,
    Dutch,
    Polish,
}

impl Language {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::English,
        Self::German,
        Self::Romanian,
        Self::French,
        Self::Spanish,
        Self::Italian,
        Self::Portuguese,
        Self::Dutch,
        Self::Polish,
    ];

    pub const fn native_label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Romanian => "Română",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Italian => "Italiano",
            Self::Portuguese => "Português",
            Self::Dutch => "Nederlands",
            Self::Polish => "Polski",
        }
    }

    pub const fn is_partial(self) -> bool {
        matches!(
            self,
            Self::French
                | Self::Spanish
                | Self::Italian
                | Self::Portuguese
                | Self::Dutch
                | Self::Polish
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontChoice {
    #[default]
    Monospace,
    Proportional,
}

/// Light or dark editor. `Auto` follows the desktop (RiceBowl's
/// `RICEBOWL_COLOR_SCHEME=prefer-dark`, `GTK_THEME=...:dark`, then the
/// toolkit's system theme).
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

/// An explicit Light/Dark choice wins; Automatic follows the desktop (RiceBowl) value.
pub fn resolve_dark(
    appearance: Appearance,
    system: Option<bool>,
    fallback: impl FnOnce() -> bool,
) -> bool {
    match appearance {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::Auto => system.unwrap_or_else(fallback),
    }
}

/// Desktop dark preference from the environment; `None` when it says nothing.
pub fn env_prefers_dark(var: impl Fn(&str) -> Option<String>) -> Option<bool> {
    if let Some(scheme) = var("RICEBOWL_COLOR_SCHEME").filter(|v| !v.trim().is_empty()) {
        let scheme = scheme.trim().to_ascii_lowercase();
        return Some(scheme == "prefer-dark" || scheme == "dark");
    }
    var("GTK_THEME")
        .filter(|v| !v.is_empty())
        .map(|v| {
            v.to_ascii_lowercase().ends_with(":dark") || v.to_ascii_lowercase().ends_with("-dark")
        })
        .filter(|dark| *dark)
}

/// Current settings layout. 0.1.0 files have no `config_version` (= 1).
pub const CONFIG_VERSION: u32 = 2;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub config_version: u32,
    pub theme: Theme,
    pub language: Language,
    pub appearance: Appearance,
    pub word_wrap: bool,
    pub font: FontChoice,
    /// Editor font size in points before zoom (8..=48).
    pub font_size: u32,
    /// Editor zoom in percent (50..=400).
    pub zoom: u32,
    pub status_bar: bool,
    /// Light syntax highlighting for known formats (never for plain text).
    pub highlight: bool,
    /// Mac skin: TextEdit's "Wrap to Page" centred page column.
    pub wrap_to_page: bool,
    pub recent: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            theme: Theme::System,
            language: Language::Auto,
            appearance: Appearance::Auto,
            word_wrap: true,
            font: FontChoice::Monospace,
            font_size: FONT_SIZE_DEFAULT,
            zoom: 100,
            status_bar: true,
            highlight: true,
            wrap_to_page: false,
            recent: Vec::new(),
        }
    }
}

pub const FONT_SIZE_MIN: u32 = 8;
pub const FONT_SIZE_MAX: u32 = 48;
pub const FONT_SIZE_DEFAULT: u32 = 11;

pub const ZOOM_MIN: u32 = 50;
pub const ZOOM_MAX: u32 = 400;

pub fn clamp_zoom(zoom: i64) -> u32 {
    zoom.clamp(ZOOM_MIN as i64, ZOOM_MAX as i64) as u32
}

impl Settings {
    pub fn load() -> Self {
        let Ok(path) = config_file() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    /// Parse and migrate a settings file; `None` when it is not valid TOML.
    pub fn parse(text: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(text).ok()?;
        let version = table
            .get("config_version")
            .and_then(toml::Value::as_integer)
            .unwrap_or(1);
        let mut settings: Self = table.try_into().ok()?;
        if version < 2 {
            // 0.1.0 had no font size; its fixed 14 px editor font equals
            // 11 pt in 0.2, the new default, so only the version moves.
            settings.font_size = FONT_SIZE_DEFAULT;
        }
        settings.config_version = CONFIG_VERSION;
        Some(settings.sanitized())
    }

    fn sanitized(mut self) -> Self {
        self.zoom = clamp_zoom(self.zoom as i64);
        self.font_size = self.font_size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
        self.recent.truncate(crate::text::MAX_RECENT);
        self
    }

    pub fn save(&self) -> io::Result<()> {
        let path = config_file()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, text)
    }
}

pub fn config_file() -> io::Result<PathBuf> {
    if let Some(base) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(base);
        if base.is_absolute() {
            return Ok(base.join("ricepaper/config.toml"));
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "XDG_CONFIG_HOME must be absolute",
        ));
    }
    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(".config/ricepaper/config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rice_names_map_to_skins() {
        assert_eq!(Theme::parse("cobalt"), Some(Theme::Windows10));
        assert_eq!(Theme::parse("Win10"), Some(Theme::Windows10));
        assert_eq!(Theme::parse("xp-luna"), Some(Theme::Luna));
        assert_eq!(Theme::parse("Luna"), Some(Theme::Luna));
        assert_eq!(Theme::parse("meridian"), Some(Theme::Macos));
        assert_eq!(Theme::parse("macrice"), Some(Theme::Macos));
        assert_eq!(Theme::parse("unknown-rice"), None);
    }

    #[test]
    fn system_follows_the_detected_rice() {
        assert_eq!(Theme::System.resolve(Some(Theme::Macos)), Theme::Macos);
        assert_eq!(Theme::System.resolve(Some(Theme::Luna)), Theme::Luna);
        assert_eq!(Theme::System.resolve(None), Theme::Windows10);
        assert_eq!(Theme::Luna.resolve(Some(Theme::Macos)), Theme::Luna);
    }

    #[test]
    fn detection_order_and_profile_fallback() {
        let none = |_: &str| None;
        assert_eq!(detect_rice_from(none, |_| None, || None), None);
        let recipe = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "meridian".to_owned());
        assert_eq!(
            detect_rice_from(recipe, |_| None, || None),
            Some(Theme::Macos)
        );
        let both = |k: &str| match k {
            "RICEBOWL_RICE" => Some("luna".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(detect_rice_from(both, |_| None, || None), Some(Theme::Luna));
        let file = |k: &str| (k == "RICEBOWL_RICEFIELD_THEME_FILE").then(|| "/x".to_owned());
        assert_eq!(
            detect_rice_from(
                file,
                |_| Some("name = \"a\"\nbase_theme = \"win10\"\n".to_owned()),
                || None
            ),
            Some(Theme::Windows10)
        );
        let custom = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "my-custom".to_owned());
        assert_eq!(detect_rice_from(custom, |_| None, || None), None);
    }

    #[test]
    fn phantom_names_and_offering() {
        for name in ["phantom", "Noir", "noir-comic", "NOIR_COMIC"] {
            assert_eq!(Theme::parse(name), Some(Theme::Phantom), "{name}");
        }
        assert!(Theme::OFFERED.contains(&Theme::Phantom));
        assert_eq!(Theme::Phantom.label(), "Phantom");
        let settings = Settings {
            theme: Theme::Phantom,
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("theme = \"phantom\""));
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
    }

    fn active(id: &str) -> String {
        format!(
            "{{\"schema_version\":2,\"active\":\"{id}\",\"previous\":\"phantom\",\"active_sha256\":\"ab\"}}"
        )
    }

    #[test]
    fn active_recipe_maps_to_skins() {
        let none = |_: &str| None;
        for (id, skin) in [
            ("win10", Theme::Windows10),
            ("xp-luna-columns", Theme::Luna),
            ("xp-luna", Theme::Luna),
            ("meridian", Theme::Macos),
            ("phantom", Theme::Phantom),
        ] {
            let text = active(id);
            assert_eq!(
                detect_rice_from(none, |_| None, || Some(text.clone())),
                Some(skin),
                "{id}"
            );
        }
        let unknown = active("custom-rice");
        assert_eq!(
            detect_rice_from(none, |_| None, || Some(unknown.clone())),
            None
        );
        let v1 = "{\"schema_version\":1,\"active\":\"phantom\",\"previous\":\"win10\"}";
        assert_eq!(parse_active_recipe(v1), Some("phantom"));
    }

    #[test]
    fn active_recipe_precedence() {
        let vars = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/x".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        let profile = |_: &str| Some("base_theme = \"win7\"\n".to_owned());
        let phantom = || Some(active("phantom"));
        // The live file beats a win7 profile and a stale session recipe.
        assert_eq!(
            detect_rice_from(vars, profile, phantom),
            Some(Theme::Phantom)
        );
        // Explicit environment beats the file.
        let explicit = |k: &str| (k == "RICEBOWL_RICE").then(|| "luna".to_owned());
        assert_eq!(
            detect_rice_from(explicit, |_| None, phantom),
            Some(Theme::Luna)
        );
        // Without a file the old logic still applies.
        assert_eq!(detect_rice_from(vars, profile, || None), Some(Theme::Macos));
        let profile10 = |_: &str| Some("base_theme = \"win10\"\n".to_owned());
        assert_eq!(
            detect_rice_from(vars, profile10, || None),
            Some(Theme::Windows10)
        );
        // A session recipe of phantom is understood too.
        let de = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "phantom".to_owned());
        assert_eq!(
            detect_rice_from(de, |_| None, || None),
            Some(Theme::Phantom)
        );
    }

    #[test]
    fn malformed_active_recipe_is_ignored() {
        for bad in [
            "",
            "not json",
            "{\"active\":\"Phantom\"}",
            "{\"active\":\"p\"}",
            "{\"active\":\"phantom\",\"active\":\"win10\"}",
            "{\"active\":\"ph antom\"}",
            "{\"active\":\"1phantom\"}",
            "{\"active\":\"phantom}",
            "{\"active\":phantom}",
            "\"active\":\"phantom\"",
            "{\"active\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"}",
        ] {
            assert_eq!(parse_active_recipe(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn active_recipe_file_checks() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = env::temp_dir().join(format!("ricepaper-active-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good");
        fs::write(&good, active("phantom")).unwrap();
        fs::set_permissions(&good, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_active_recipe(&good), Some(active("phantom")));

        let loose = dir.join("loose");
        fs::write(&loose, active("phantom")).unwrap();
        fs::set_permissions(&loose, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(read_active_recipe(&loose), None);

        let big = dir.join("big");
        fs::write(&big, format!("{}{}", active("phantom"), " ".repeat(3000))).unwrap();
        fs::set_permissions(&big, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_active_recipe(&big), None);

        let link = dir.join("link");
        symlink(&good, &link).unwrap();
        assert_eq!(read_active_recipe(&link), None);
        assert_eq!(read_active_recipe(&dir.join("missing")), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_round_trip_and_sanitize() {
        let settings = Settings {
            theme: Theme::Luna,
            zoom: 150,
            recent: vec!["/a".into()],
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
        let partial = Settings::parse("config_version = 2\nzoom = 9999\nfont_size = 2\n").unwrap();
        assert_eq!(partial.zoom, ZOOM_MAX);
        assert_eq!(partial.font_size, FONT_SIZE_MIN);
        assert_eq!(clamp_zoom(1), ZOOM_MIN);
        assert_eq!(Settings::parse("this is = = not toml"), None);
    }

    #[test]
    fn version_one_config_migrates() {
        let old = "theme = \"luna\"\nlanguage = \"german\"\nword_wrap = false\nfont = \"proportional\"\nzoom = 120\nrecent = [\"/tmp/a.txt\"]\n";
        let migrated = Settings::parse(old).unwrap();
        assert_eq!(migrated.config_version, CONFIG_VERSION);
        assert_eq!(migrated.theme, Theme::Luna);
        assert_eq!(migrated.language, Language::German);
        assert!(!migrated.word_wrap);
        assert_eq!(migrated.font, FontChoice::Proportional);
        assert_eq!(migrated.zoom, 120);
        assert_eq!(migrated.recent, vec!["/tmp/a.txt".to_owned()]);
        assert_eq!(migrated.font_size, FONT_SIZE_DEFAULT);
        assert_eq!(migrated.appearance, Appearance::Auto);
        assert!(migrated.highlight && migrated.status_bar && !migrated.wrap_to_page);
        // A current file keeps its values.
        let current =
            Settings::parse("config_version = 2\nfont_size = 16\nappearance = \"dark\"\n").unwrap();
        assert_eq!(
            (current.font_size, current.appearance),
            (16, Appearance::Dark)
        );
    }

    #[test]
    fn explicit_appearance_beats_system() {
        assert!(!resolve_dark(Appearance::Light, Some(true), || true));
        assert!(resolve_dark(Appearance::Dark, Some(false), || false));
        assert!(resolve_dark(Appearance::Auto, Some(true), || false));
        assert!(!resolve_dark(Appearance::Auto, Some(false), || true));
        assert!(resolve_dark(Appearance::Auto, None, || true));
    }

    #[test]
    fn dark_preference_from_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert_eq!(env_prefers_dark(env(&[])), None);
        assert_eq!(
            env_prefers_dark(env(&[("RICEBOWL_COLOR_SCHEME", "prefer-dark")])),
            Some(true)
        );
        assert_eq!(
            env_prefers_dark(env(&[
                ("RICEBOWL_COLOR_SCHEME", "default"),
                ("GTK_THEME", "Adwaita:dark")
            ])),
            Some(false)
        );
        assert_eq!(
            env_prefers_dark(env(&[("GTK_THEME", "Adwaita:dark")])),
            Some(true)
        );
        assert_eq!(env_prefers_dark(env(&[("GTK_THEME", "Adwaita")])), None);
    }
}
