//! Settings (`~/.config/ricepaper/config.toml`) and rice/skin selection.
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow the active RiceBowl rice.
    #[default]
    System,
    Windows10,
    Luna,
    Macos,
}

impl Theme {
    pub const OFFERED: [Self; 4] = [Self::System, Self::Windows10, Self::Luna, Self::Macos];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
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

/// Detect the active RiceBowl rice the same way Taskotto and Ricefield do:
/// `RICEBOWL_RICE` / `RICEBOWL_THEME`, then the DE recipe id, then the
/// `base_theme` of the generated Ricefield profile.
pub fn detect_rice() -> Option<Theme> {
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
    )
}

pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
) -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME", "RICEBOWL_DE_RECIPE"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    let file = var("RICEBOWL_RICEFIELD_THEME_FILE")?;
    let source = read(&file)?;
    source.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "base_theme")
            .then(|| Theme::parse(value.trim().trim_matches('"')))
            .flatten()
            .filter(|t| *t != Theme::System)
    })
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    German,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontChoice {
    #[default]
    Monospace,
    Proportional,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub language: Language,
    pub word_wrap: bool,
    pub font: FontChoice,
    /// Editor zoom in percent (50..=400).
    pub zoom: u32,
    pub recent: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            language: Language::Auto,
            word_wrap: true,
            font: FontChoice::Monospace,
            zoom: 100,
            recent: Vec::new(),
        }
    }
}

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
            .and_then(|text| toml::from_str::<Self>(&text).ok())
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    fn sanitized(mut self) -> Self {
        self.zoom = clamp_zoom(self.zoom as i64);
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
        assert_eq!(detect_rice_from(none, |_| None), None);
        let recipe = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "meridian".to_owned());
        assert_eq!(detect_rice_from(recipe, |_| None), Some(Theme::Macos));
        let both = |k: &str| match k {
            "RICEBOWL_RICE" => Some("luna".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(detect_rice_from(both, |_| None), Some(Theme::Luna));
        let file = |k: &str| (k == "RICEBOWL_RICEFIELD_THEME_FILE").then(|| "/x".to_owned());
        assert_eq!(
            detect_rice_from(file, |_| Some(
                "name = \"a\"\nbase_theme = \"win10\"\n".to_owned()
            )),
            Some(Theme::Windows10)
        );
        let custom = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "my-custom".to_owned());
        assert_eq!(detect_rice_from(custom, |_| None), None);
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
        let partial: Settings = toml::from_str("zoom = 9999\n").unwrap();
        assert_eq!(partial.sanitized().zoom, ZOOM_MAX);
        assert_eq!(clamp_zoom(1), ZOOM_MIN);
    }
}
