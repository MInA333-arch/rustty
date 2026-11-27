// SPDX-License-Identifier: GPL-3.0-only

use alacritty_terminal::vte::ansi::{Color, NamedColor};
use eframe::egui::Color32;

use crate::config::{ColorOverrides, Config};

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub background: Color32,
    pub foreground: Color32,
    pub cursor: Color32,
    pub selection_background: Color32,
    pub selection_foreground: Color32,
    pub accent: Color32,
    pub ansi: [Color32; 16],
    pub ui_panel: Color32,
    pub ui_hover: Color32,
    pub ui_active: Color32,
    pub ui_border: Color32,
    pub ui_muted: Color32,
    pub ui_shadow: Color32,
}

struct ThemeSpec {
    name: &'static str,
    background: &'static str,
    foreground: &'static str,
    cursor: &'static str,
    selection_background: &'static str,
    selection_foreground: &'static str,
    accent: &'static str,
    ansi: [&'static str; 16],
}

const THEMES: &[ThemeSpec] = &[
    ThemeSpec {
        name: "rustty",
        background: "#0b0e14",
        foreground: "#bfbdb6",
        cursor: "#e6b450",
        selection_background: "#273747",
        selection_foreground: "#e6e1cf",
        accent: "#e6b450",
        ansi: [
            "#11151c", "#f07178", "#aad94c", "#ffb454", "#59c2ff", "#d2a6ff", "#95e6cb", "#c7c7c7",
            "#565b66", "#f88f95", "#c2d94c", "#ffcc66", "#73d0ff", "#dabaff", "#b8e6d9", "#ffffff",
        ],
    },
    ThemeSpec {
        name: "rustty-light",
        background: "#f5f0e8",
        foreground: "#35322d",
        cursor: "#b36b00",
        selection_background: "#d8e3f0",
        selection_foreground: "#1c1a17",
        accent: "#b36b00",
        ansi: [
            "#35322d", "#c4314b", "#4f7d1f", "#9a6700", "#1f6feb", "#8250df", "#0f766e", "#6b665c",
            "#8a857b", "#e04b63", "#668f2b", "#b77900", "#3b82f6", "#9a6ee8", "#0e8a80", "#111111",
        ],
    },
    ThemeSpec {
        name: "ghostty",
        background: "#292c33",
        foreground: "#ffffff",
        cursor: "#ffffff",
        selection_background: "#44475a",
        selection_foreground: "#ffffff",
        accent: "#82aaff",
        ansi: [
            "#000000", "#ff5555", "#50fa7b", "#f1fa8c", "#bd93f9", "#ff79c6", "#8be9fd", "#bbbbbb",
            "#555555", "#ff6e6e", "#69ff94", "#ffffa5", "#d6acff", "#ff92df", "#a4ffff", "#ffffff",
        ],
    },
    ThemeSpec {
        name: "ghostty-hyprstack",
        background: "#0d1117",
        foreground: "#c9d1d9",
        cursor: "#58a6ff",
        selection_background: "#58a6ff",
        selection_foreground: "#101018",
        accent: "#58a6ff",
        ansi: [
            "#484f58", "#ff7b72", "#3fb950", "#d29922", "#58a6ff", "#bc8cff", "#39c5cf", "#b1bac4",
            "#6e7681", "#ffa198", "#56d364", "#e3b341", "#79c0ff", "#d2a8ff", "#56d4dd", "#ffffff",
        ],
    },
    ThemeSpec {
        name: "ghostty-night",
        background: "#0e1b2e",
        foreground: "#ccbee2",
        cursor: "#7fb1e6",
        selection_background: "#28599c",
        selection_foreground: "#f0ecf8",
        accent: "#498cdf",
        ansi: [
            "#08080c", "#ff8fa3", "#8fd3b0", "#e8c88f", "#498cdf", "#7a74e7", "#40c0e4", "#d8d2e8",
            "#232636", "#ffa8b8", "#a6e0be", "#f2d8a0", "#7fb1e6", "#b9a6f2", "#67d2ee", "#ffffff",
        ],
    },
    ThemeSpec {
        name: "catppuccin-mocha",
        background: "#1e1e2e",
        foreground: "#cdd6f4",
        cursor: "#f5e0dc",
        selection_background: "#585b70",
        selection_foreground: "#f5e0dc",
        accent: "#cba6f7",
        ansi: [
            "#45475a", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#bac2de",
            "#585b70", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#a6adc8",
        ],
    },
    ThemeSpec {
        name: "tokyo-night",
        background: "#1a1b26",
        foreground: "#c0caf5",
        cursor: "#c0caf5",
        selection_background: "#33467c",
        selection_foreground: "#c0caf5",
        accent: "#7aa2f7",
        ansi: [
            "#15161e", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#a9b1d6",
            "#414868", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#c0caf5",
        ],
    },
    ThemeSpec {
        name: "dracula",
        background: "#282a36",
        foreground: "#f8f8f2",
        cursor: "#f8f8f2",
        selection_background: "#44475a",
        selection_foreground: "#f8f8f2",
        accent: "#bd93f9",
        ansi: [
            "#21222c", "#ff5555", "#50fa7b", "#f1fa8c", "#bd93f9", "#ff79c6", "#8be9fd", "#f8f8f2",
            "#6272a4", "#ff6e6e", "#69ff94", "#ffffa5", "#d6acff", "#ff92df", "#a4ffff", "#ffffff",
        ],
    },
    ThemeSpec {
        name: "nord",
        background: "#2e3440",
        foreground: "#d8dee9",
        cursor: "#d8dee9",
        selection_background: "#4c566a",
        selection_foreground: "#eceff4",
        accent: "#88c0d0",
        ansi: [
            "#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0",
            "#4c566a", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#eceff4",
        ],
    },
    ThemeSpec {
        name: "gruvbox-dark",
        background: "#282828",
        foreground: "#ebdbb2",
        cursor: "#ebdbb2",
        selection_background: "#504945",
        selection_foreground: "#fbf1c7",
        accent: "#fabd2f",
        ansi: [
            "#282828", "#cc241d", "#98971a", "#d79921", "#458588", "#b16286", "#689d6a", "#a89984",
            "#928374", "#fb4934", "#b8bb26", "#fabd2f", "#83a598", "#d3869b", "#8ec07c", "#ebdbb2",
        ],
    },
    ThemeSpec {
        name: "solarized-dark",
        background: "#002b36",
        foreground: "#839496",
        cursor: "#93a1a1",
        selection_background: "#073642",
        selection_foreground: "#eee8d5",
        accent: "#b58900",
        ansi: [
            "#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5",
            "#002b36", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3",
        ],
    },
];

impl Theme {
    pub fn names() -> Vec<&'static str> {
        THEMES.iter().map(|theme| theme.name).collect()
    }

    pub fn from_config(config: &Config) -> (Self, Option<String>) {
        let requested = config.appearance.theme.trim();
        let normalized = normalize(requested);
        let spec = THEMES
            .iter()
            .find(|spec| normalize(spec.name) == normalized)
            .unwrap_or(&THEMES[0]);

        let mut warning = None;
        if !requested.is_empty() && normalize(requested) != normalize(spec.name) {
            warning = Some(format!(
                "Unknown theme '{}'. Using '{}'.",
                requested, spec.name
            ));
        }

        let mut theme = Self::from_spec(spec);
        theme.apply_overrides(&config.colors);
        (theme, warning)
    }

    fn from_spec(spec: &ThemeSpec) -> Self {
        let background = parse_color(spec.background).unwrap_or(Color32::from_rgb(11, 14, 20));
        let foreground = parse_color(spec.foreground).unwrap_or(Color32::from_rgb(191, 189, 182));
        let accent = parse_color(spec.accent).unwrap_or(Color32::from_rgb(230, 180, 80));
        let cursor = parse_color(spec.cursor).unwrap_or(foreground);
        let selection_background = parse_color(spec.selection_background)
            .unwrap_or_else(|| blend(background, accent, 0.3));
        let selection_foreground = parse_color(spec.selection_foreground).unwrap_or(foreground);

        let mut ansi = [background; 16];
        for (slot, value) in ansi.iter_mut().zip(spec.ansi) {
            *slot = parse_color(value).unwrap_or(foreground);
        }

        Self {
            name: spec.name.to_owned(),
            background,
            foreground,
            cursor,
            selection_background,
            selection_foreground,
            accent,
            ansi,
            ui_panel: blend(background, foreground, 0.045),
            ui_hover: blend(background, foreground, 0.085),
            ui_active: blend(background, foreground, 0.13),
            ui_border: with_alpha(foreground, 28),
            ui_muted: with_alpha(foreground, 145),
            ui_shadow: Color32::from_black_alpha(90),
        }
    }

    fn apply_overrides(&mut self, overrides: &ColorOverrides) {
        macro_rules! set {
            ($field:ident, $value:expr) => {
                if let Some(value) = $value.as_deref().and_then(parse_color) {
                    self.$field = value;
                }
            };
        }

        set!(background, overrides.background);
        set!(foreground, overrides.foreground);
        set!(cursor, overrides.cursor);
        set!(selection_background, overrides.selection_background);
        set!(selection_foreground, overrides.selection_foreground);
        set!(accent, overrides.accent);

        let ansi_overrides = [
            &overrides.black,
            &overrides.red,
            &overrides.green,
            &overrides.yellow,
            &overrides.blue,
            &overrides.magenta,
            &overrides.cyan,
            &overrides.white,
            &overrides.bright_black,
            &overrides.bright_red,
            &overrides.bright_green,
            &overrides.bright_yellow,
            &overrides.bright_blue,
            &overrides.bright_magenta,
            &overrides.bright_cyan,
            &overrides.bright_white,
        ];
        for (index, value) in ansi_overrides.into_iter().enumerate() {
            if let Some(color) = value.as_deref().and_then(parse_color) {
                self.ansi[index] = color;
            }
        }

        self.ui_panel = blend(self.background, self.foreground, 0.045);
        self.ui_hover = blend(self.background, self.foreground, 0.085);
        self.ui_active = blend(self.background, self.foreground, 0.13);
        self.ui_border = with_alpha(self.foreground, 28);
        self.ui_muted = with_alpha(self.foreground, 145);
    }

    pub fn with_opacity(&self, opacity: f32) -> Self {
        let mut theme = self.clone();
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        theme.background = with_alpha(theme.background, alpha);
        theme.ui_panel = with_alpha(theme.ui_panel, alpha);
        theme
    }

    pub fn resolve(&self, color: Color) -> Color32 {
        match color {
            Color::Spec(rgb) => Color32::from_rgb(rgb.r, rgb.g, rgb.b),
            Color::Indexed(index) => self.indexed(index),
            Color::Named(named) => self.named(named),
        }
    }

    pub fn indexed(&self, index: u8) -> Color32 {
        match index {
            0..=15 => self.ansi[index as usize],
            16..=231 => {
                let index = index - 16;
                let r = index / 36;
                let g = (index % 36) / 6;
                let b = index % 6;
                let level = |value: u8| -> u8 {
                    if value == 0 {
                        0
                    } else {
                        55 + value * 40
                    }
                };
                Color32::from_rgb(level(r), level(g), level(b))
            }
            232..=255 => {
                let value = 8 + (index - 232) * 10;
                Color32::from_rgb(value, value, value)
            }
        }
    }

    /// Resolve a color index from an OSC query.
    ///
    /// VTE uses `NamedColor` values starting at 256 for OSC 10/11/12. Reading
    /// them as 8-bit palette entries makes Rustty report a bright background,
    /// which is why apps can pick a light theme inside a dark terminal.
    pub fn color_index(&self, index: usize) -> Color32 {
        if index <= u8::MAX as usize {
            return self.indexed(index as u8);
        }

        const NAMED: &[NamedColor] = &[
            NamedColor::Foreground,
            NamedColor::Background,
            NamedColor::Cursor,
            NamedColor::DimBlack,
            NamedColor::DimRed,
            NamedColor::DimGreen,
            NamedColor::DimYellow,
            NamedColor::DimBlue,
            NamedColor::DimMagenta,
            NamedColor::DimCyan,
            NamedColor::DimWhite,
            NamedColor::BrightForeground,
            NamedColor::DimForeground,
        ];
        let Some(named) = NAMED.iter().copied().find(|color| *color as usize == index) else {
            return self.foreground;
        };
        self.named(named)
    }

    fn named(&self, named: NamedColor) -> Color32 {
        match named {
            NamedColor::Foreground => self.foreground,
            NamedColor::Background => self.background,
            NamedColor::Cursor => self.cursor,
            NamedColor::Black => self.ansi[0],
            NamedColor::Red => self.ansi[1],
            NamedColor::Green => self.ansi[2],
            NamedColor::Yellow => self.ansi[3],
            NamedColor::Blue => self.ansi[4],
            NamedColor::Magenta => self.ansi[5],
            NamedColor::Cyan => self.ansi[6],
            NamedColor::White => self.ansi[7],
            NamedColor::BrightBlack => self.ansi[8],
            NamedColor::BrightRed => self.ansi[9],
            NamedColor::BrightGreen => self.ansi[10],
            NamedColor::BrightYellow => self.ansi[11],
            NamedColor::BrightBlue => self.ansi[12],
            NamedColor::BrightMagenta => self.ansi[13],
            NamedColor::BrightCyan => self.ansi[14],
            NamedColor::BrightWhite => self.ansi[15],
            NamedColor::BrightForeground => self.foreground,
            NamedColor::DimForeground => blend(self.foreground, self.background, 0.42),
            NamedColor::DimBlack => blend(self.ansi[0], self.background, 0.42),
            NamedColor::DimRed => blend(self.ansi[1], self.background, 0.42),
            NamedColor::DimGreen => blend(self.ansi[2], self.background, 0.42),
            NamedColor::DimYellow => blend(self.ansi[3], self.background, 0.42),
            NamedColor::DimBlue => blend(self.ansi[4], self.background, 0.42),
            NamedColor::DimMagenta => blend(self.ansi[5], self.background, 0.42),
            NamedColor::DimCyan => blend(self.ansi[6], self.background, 0.42),
            NamedColor::DimWhite => blend(self.ansi[7], self.background, 0.42),
        }
    }

    pub fn dim(&self, color: Color32) -> Color32 {
        blend(color, self.background, 0.38)
    }

    pub fn ui_text(&self) -> Color32 {
        self.foreground
    }
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn parse_color(value: &str) -> Option<Color32> {
    let value = value.trim().trim_start_matches('#');
    // The byte slices below assume one byte per hex digit. Non-ASCII input
    // could otherwise cut through a multibyte character and panic.
    if !value.is_ascii() {
        return None;
    }
    match value.len() {
        6 => {
            let r = u8::from_str_radix(&value[0..2], 16).ok()?;
            let g = u8::from_str_radix(&value[2..4], 16).ok()?;
            let b = u8::from_str_radix(&value[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&value[0..2], 16).ok()?;
            let g = u8::from_str_radix(&value[2..4], 16).ok()?;
            let b = u8::from_str_radix(&value[4..6], 16).ok()?;
            let a = u8::from_str_radix(&value[6..8], 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        _ => None,
    }
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 * (1.0 - t) + y as f32 * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_color_supports_rgb_and_rgba() {
        let rgb = parse_color("#0b0e14").expect("rgb parses");
        assert_eq!((rgb.r(), rgb.g(), rgb.b(), rgb.a()), (11, 14, 20, 255));

        let rgba = parse_color("#0b0e1480").expect("rgba parses");
        assert_eq!(rgba.a(), 128);
        assert!(parse_color("nope").is_none());
        assert!(parse_color("#aébcdef").is_none());
    }

    #[test]
    fn unknown_theme_falls_back_with_warning() {
        let mut config = Config::default();
        config.appearance.theme = "does-not-exist".to_owned();
        let (theme, warning) = Theme::from_config(&config);
        assert_eq!(theme.name, "rustty");
        assert!(warning.is_some());
    }

    #[test]
    fn theme_names_are_stable() {
        let names = Theme::names();
        assert_eq!(names.len(), 11);
        assert_eq!(names[0], "rustty");
        assert!(names.contains(&"ghostty-hyprstack"));
        assert!(names.contains(&"ghostty-night"));
    }

    #[test]
    fn ghostty_themes_match_config_colors() {
        let mut config = Config::default();
        config.appearance.theme = "ghostty-hyprstack".to_owned();
        let (theme, warning) = Theme::from_config(&config);
        assert!(warning.is_none());
        assert_eq!(theme.background, parse_color("#0d1117").unwrap());
        assert_eq!(theme.accent, parse_color("#58a6ff").unwrap());

        config.appearance.theme = "ghostty-night".to_owned();
        let (theme, warning) = Theme::from_config(&config);
        assert!(warning.is_none());
        assert_eq!(theme.background, parse_color("#0e1b2e").unwrap());
        assert_eq!(theme.foreground, parse_color("#ccbee2").unwrap());
    }

    #[test]
    fn osc_color_indices_resolve_named_colors() {
        let (theme, _) = Theme::from_config(&Config::default());
        assert_eq!(
            theme.color_index(NamedColor::Foreground as usize),
            theme.foreground
        );
        assert_eq!(
            theme.color_index(NamedColor::Background as usize),
            theme.background
        );
        assert_eq!(theme.color_index(NamedColor::Cursor as usize), theme.cursor);
        assert_eq!(
            theme.color_index(NamedColor::BrightWhite as usize),
            theme.ansi[15]
        );
        assert_eq!(theme.color_index(255), theme.indexed(255));
    }
}
