//! Persisted user preferences: theme colours, language, recent files.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Colors {
    pub primary: u32,
    pub secondary: u32,
    pub tertiary: u32,
    pub surface: u32,
    pub error: u32,
}

impl Colors {
    pub const fn new(
        primary: u32,
        secondary: u32,
        tertiary: u32,
        surface: u32,
        error: u32,
    ) -> Self {
        Self {
            primary,
            secondary,
            tertiary,
            surface,
            error,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub preset: usize,
    pub light: Colors,
    pub dark: Colors,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub dark: bool,
    pub lang_zh: bool,
    pub theme: ThemeConfig,
    #[serde(default)]
    pub recent_files: Vec<String>,
    #[serde(default = "default_true")]
    pub hex_unicode: bool,
    #[serde(default)]
    pub hex_insert: bool,
}

fn default_true() -> bool {
    true
}

pub const PRESETS: &[(&str, Colors, Colors)] = &[
    (
        "Sage",
        Colors::new(0x386A20, 0x55624C, 0x775A2E, 0xF8FAF2, 0xBA1A1A),
        Colors::new(0x9CD67D, 0xBCCCAF, 0xE8C08C, 0x0F140E, 0xFFB4AB),
    ),
    (
        "Ocean",
        Colors::new(0x00639B, 0x4F616E, 0x006A6A, 0xF7F9FC, 0xBA1A1A),
        Colors::new(0x96CCFF, 0xB7C9D7, 0x4CDADA, 0x0E1418, 0xFFB4AB),
    ),
    (
        "Rose",
        Colors::new(0x8E4956, 0x75565A, 0x7C5635, 0xFFF8F7, 0xBA1A1A),
        Colors::new(0xFFB2BF, 0xE5BDC2, 0xEFBC90, 0x191113, 0xFFB4AB),
    ),
    (
        "Amber",
        Colors::new(0x7A5900, 0x6B5E3F, 0x4C6545, 0xFFF9EF, 0xBA1A1A),
        Colors::new(0xF2C12B, 0xD8C6A0, 0xB4D0A8, 0x17130A, 0xFFB4AB),
    ),
    (
        "Violet",
        Colors::new(0x6750A4, 0x625B71, 0x7D5260, 0xFFFBFF, 0xBA1A1A),
        Colors::new(0xD0BCFF, 0xCCC2DC, 0xEFB8C8, 0x141218, 0xFFB4AB),
    ),
    (
        "Mono",
        Colors::new(0x5D5F5F, 0x5E5E5E, 0x6B6B6B, 0xF9F9F9, 0xBA1A1A),
        Colors::new(0xC6C6C6, 0xC6C6C6, 0xD0D0D0, 0x121212, 0xFFB4AB),
    ),
];

impl ThemeConfig {
    pub fn sage() -> Self {
        Self {
            preset: 0,
            light: PRESETS[0].1,
            dark: PRESETS[0].2,
        }
    }

    pub fn apply_preset(&mut self, index: usize) {
        if let Some((_, light, dark)) = PRESETS.get(index) {
            self.preset = index;
            self.light = *light;
            self.dark = *dark;
        }
    }

    pub fn current(&self, dark: bool) -> &Colors {
        if dark {
            &self.dark
        } else {
            &self.light
        }
    }

    pub fn current_mut(&mut self, dark: bool) -> &mut Colors {
        if dark {
            &mut self.dark
        } else {
            &mut self.light
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            lang_zh: true,
            theme: ThemeConfig::sage(),
            recent_files: Vec::new(),
            hex_unicode: true,
            hex_insert: false,
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into())).join(".config")
        });
    base.join("linhex").join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        let path = config_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }

    pub fn remember(&mut self, path: &str) {
        self.recent_files.retain(|item| item != path);
        self.recent_files.insert(0, path.to_string());
        self.recent_files.truncate(8);
    }
}

/// Converts `0xRRGGBB` into an egui colour. Alpha is always opaque.
pub fn color(value: u32) -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgb(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
    )
}

/// Converts an egui colour into `0xRRGGBB` (alpha dropped).
pub fn value(color: eframe::egui::Color32) -> u32 {
    ((color.r() as u32) << 16) | ((color.g() as u32) << 8) | color.b() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn settings_roundtrip() {
        let mut settings = Settings::default();
        settings.theme.apply_preset(2);
        settings.dark = false;
        settings.lang_zh = false;
        let text = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.theme.preset, 2);
        assert!(!back.dark);
        assert!(!back.lang_zh);
    }

    #[test]
    fn colors_convert_roundtrip() {
        let c = Color32::from_rgb(0x12, 0x34, 0x56);
        assert_eq!(value(c), 0x123456);
        assert_eq!(color(0x123456), c);
    }
}
