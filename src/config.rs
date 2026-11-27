// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Default configuration file. Kept as a string so the written file is
/// self-documenting instead of a bare TOML dump.
pub const DEFAULT_CONFIG: &str = r##"# SPDX-License-Identifier: GPL-3.0-only
# Rustty configuration
# Location: ~/.config/rustty/config.toml
# Reload from the menu: Menu -> Reload config

[font]
# Any installed font family. Nerd Font variants are recommended.
# IntoneMono Nerd Font Propo is used in the Ghostty config; if it is not
# installed, JetBrains Mono Nerd Font is a close substitute.
family = "JetBrainsMono Nerd Font"
size = 11.0
# Multiplier for the terminal line height.
line_height = 1.22
# Load separate bold/italic font files. Disabled by default to save memory.
load_styles = false

[appearance]
# Built-in themes: rustty, rustty-light, ghostty, ghostty-hyprstack,
# ghostty-night, catppuccin-mocha, tokyo-night, dracula, nord,
# gruvbox-dark, solarized-dark
theme = "ghostty-hyprstack"
# Tab strip: "never", "auto" (only with multiple tabs) or "always".
tab_bar = "never"
# Inner terminal padding in logical pixels.
padding = 10
# 1.0 = opaque. Values below 1.0 require a compositing window manager.
opacity = 0.78

[cursor]
# block, beam or underline
style = "block"
blink = true

[terminal]
scrollback = 1000
copy_on_select = false
close_on_exit = false
# Allow applications to copy text to the clipboard with OSC 52.
osc52 = true

[shell]
# Empty program = $SHELL (or /bin/sh).
program = ""
# Extra arguments passed to the shell. Example: ["--login"]
args = []

[window]
width = 1120
height = 720

# Optional per-theme colour overrides. All values are #RRGGBB or #RRGGBBAA.
# [colors]
# background = "#0b0e14"
# foreground = "#bfbdb6"
# cursor = "#e6b450"
# selection_background = "#273747"
# accent = "#e6b450"
# black = "#11151c"
# red = "#f07178"
# green = "#aad94c"
# yellow = "#ffb454"
# blue = "#59c2ff"
# magenta = "#d2a6ff"
# cyan = "#95e6cb"
# white = "#c7c7c7"
# bright_black = "#565b66"
# bright_red = "#f88f95"
# bright_green = "#c2d94c"
# bright_yellow = "#ffcc66"
# bright_blue = "#73d0ff"
# bright_magenta = "#dabaff"
# bright_cyan = "#b8e6d9"
# bright_white = "#ffffff"
"##;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub font: FontConfig,
    pub appearance: AppearanceConfig,
    pub cursor: CursorConfig,
    pub terminal: TerminalConfig,
    pub shell: ShellConfig,
    pub window: WindowConfig,
    pub colors: ColorOverrides,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
    pub line_height: f32,
    pub load_styles: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TabBarMode {
    Auto,
    Always,
    #[default]
    Never,
}

impl TabBarMode {
    pub fn visible(self, tab_count: usize) -> bool {
        match self {
            Self::Always => true,
            Self::Auto => tab_count > 1,
            Self::Never => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub theme: String,
    pub tab_bar: TabBarMode,
    pub padding: f32,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CursorStyleConfig {
    Block,
    Beam,
    Underline,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorConfig {
    pub style: CursorStyleConfig,
    pub blink: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalConfig {
    pub scrollback: usize,
    pub copy_on_select: bool,
    pub close_on_exit: bool,
    pub osc52: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellConfig {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorOverrides {
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub cursor: Option<String>,
    pub selection_background: Option<String>,
    pub selection_foreground: Option<String>,
    pub accent: Option<String>,
    pub black: Option<String>,
    pub red: Option<String>,
    pub green: Option<String>,
    pub yellow: Option<String>,
    pub blue: Option<String>,
    pub magenta: Option<String>,
    pub cyan: Option<String>,
    pub white: Option<String>,
    pub bright_black: Option<String>,
    pub bright_red: Option<String>,
    pub bright_green: Option<String>,
    pub bright_yellow: Option<String>,
    pub bright_blue: Option<String>,
    pub bright_magenta: Option<String>,
    pub bright_cyan: Option<String>,
    pub bright_white: Option<String>,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "JetBrainsMono Nerd Font".to_owned(),
            size: 11.0,
            line_height: 1.22,
            load_styles: false,
        }
    }
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: "ghostty-hyprstack".to_owned(),
            tab_bar: TabBarMode::Never,
            padding: 10.0,
            opacity: 0.78,
        }
    }
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self {
            style: CursorStyleConfig::Block,
            blink: true,
        }
    }
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            scrollback: 1_000,
            copy_on_select: false,
            close_on_exit: false,
            osc52: true,
        }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1120.0,
            height: 720.0,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        if let Ok(path) = std::env::var("RUSTTY_CONFIG") {
            return PathBuf::from(path);
        }

        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustty")
            .join("config.toml")
    }

    /// Load the configuration. The returned path is the path that was read.
    /// A missing file is created with the commented default template.
    pub fn load(path: Option<&Path>) -> Result<(Self, PathBuf, Option<String>)> {
        let path = path.map(Path::to_path_buf).unwrap_or_else(Self::path);

        if !path.exists() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("creating config directory {}", parent.display()))?;
            }
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => file
                    .write_all(DEFAULT_CONFIG.as_bytes())
                    .with_context(|| format!("writing default config {}", path.display()))?,
                // A file appeared after the check above; use the existing one.
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => {
                    return Err(err)
                        .with_context(|| format!("creating default config {}", path.display()))
                }
            }
        }

        let text = fs::read_to_string(&path)
            .with_context(|| format!("reading config {}", path.display()))?;

        match toml::from_str::<Self>(&text) {
            Ok(mut config) => {
                config.validate();
                Ok((config, path, None))
            }
            Err(err) => {
                let warning = format!("Config error in {}: {err}. Using defaults.", path.display());
                let mut config = Self::default();
                config.validate();
                Ok((config, path, Some(warning)))
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self).context("serializing config")?;
        fs::write(path, text).with_context(|| format!("writing config {}", path.display()))?;
        Ok(())
    }

    pub fn validate(&mut self) {
        self.font.size = self.font.size.clamp(7.0, 40.0);
        self.font.line_height = self.font.line_height.clamp(1.0, 2.0);
        if self.font.family.trim().is_empty() {
            self.font.family = FontConfig::default().family;
        }
        self.appearance.padding = self.appearance.padding.clamp(0.0, 40.0);
        self.appearance.opacity = self.appearance.opacity.clamp(0.35, 1.0);
        self.terminal.scrollback = self.terminal.scrollback.clamp(100, 500_000);
        self.window.width = self.window.width.clamp(480.0, 7680.0);
        self.window.height = self.window.height.clamp(320.0, 4320.0);
    }

    pub fn shell_program(&self) -> String {
        if !self.shell.program.trim().is_empty() {
            return self.shell.program.clone();
        }
        std::env::var("SHELL")
            .ok()
            .filter(|shell| !shell.is_empty())
            .unwrap_or_else(|| "/bin/sh".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_template_parses() {
        let config: Config = toml::from_str(DEFAULT_CONFIG).expect("default config must parse");
        assert_eq!(config.appearance.theme, "ghostty-hyprstack");
        assert_eq!(config.appearance.tab_bar, TabBarMode::Never);
        assert_eq!(config.appearance.opacity, 0.78);
        assert_eq!(config.font.size, 11.0);
        assert!(!config.font.load_styles);
        assert_eq!(config.terminal.scrollback, 1_000);
        assert!(config.terminal.osc52);
    }

    #[test]
    fn validate_clamps_values() {
        let mut config = Config::default();
        config.font.size = 100.0;
        config.font.line_height = 9.0;
        config.appearance.opacity = 0.01;
        config.terminal.scrollback = 0;
        config.window.width = 1.0;
        config.validate();

        assert_eq!(config.font.size, 40.0);
        assert_eq!(config.font.line_height, 2.0);
        assert_eq!(config.appearance.opacity, 0.35);
        assert_eq!(config.terminal.scrollback, 100);
        assert_eq!(config.window.width, 480.0);
    }

    #[test]
    fn tab_bar_modes() {
        assert!(!TabBarMode::Never.visible(3));
        assert!(!TabBarMode::Auto.visible(1));
        assert!(TabBarMode::Auto.visible(2));
        assert!(TabBarMode::Always.visible(0));
    }

    #[test]
    fn ghostty_preset_parses() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config.ghostty.toml");
        let text = fs::read_to_string(path).expect("preset is readable");
        let config: Config = toml::from_str(&text).expect("preset parses");
        assert_eq!(config.appearance.theme, "ghostty-hyprstack");
        assert_eq!(config.appearance.tab_bar, TabBarMode::Never);
        assert_eq!(config.appearance.opacity, 0.78);
        assert_eq!(config.font.family, "JetBrainsMono Nerd Font Propo");
        assert_eq!(config.font.size, 14.0);
        assert!(!config.font.load_styles);
        assert_eq!(config.colors.foreground.as_deref(), Some("#c9d1d9"));
    }

    #[test]
    fn load_creates_default_file() {
        let path =
            std::env::temp_dir().join(format!("rustty-config-test-{}.toml", std::process::id()));
        let _ = fs::remove_file(&path);

        let (config, returned, warning) = Config::load(Some(&path)).expect("load succeeds");
        assert_eq!(returned, path);
        assert!(warning.is_none());
        assert!(path.exists());
        assert_eq!(config.terminal.scrollback, 1_000);

        fs::remove_file(&path).expect("cleanup succeeds");
    }

    #[cfg(unix)]
    #[test]
    fn load_does_not_create_through_symlink() {
        use std::os::unix::fs::symlink;

        let dir =
            std::env::temp_dir().join(format!("rustty-config-link-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir created");
        let config = dir.join("config.toml");
        let target = dir.join("target.toml");
        symlink(&target, &config).expect("symlink created");

        assert!(Config::load(Some(&config)).is_err());
        assert!(!target.exists());

        fs::remove_dir_all(&dir).expect("cleanup succeeds");
    }
}
