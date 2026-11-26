// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use eframe::egui::{self, Context, FontData, FontDefinitions, FontFamily, FontId};
use fontdb::{Database, Family, Query, Source, Style, Weight};

use crate::config::Config;

const FAMILY_BOLD: &str = "rustty-bold";
const FAMILY_ITALIC: &str = "rustty-italic";
const FAMILY_BOLD_ITALIC: &str = "rustty-bold-italic";

// Small symbol-only fallbacks. Large CJK collections are deliberately absent:
// they cost tens of megabytes even when no glyph from them is ever drawn.
const FALLBACK_FAMILIES: &[&str] = &["Noto Sans Symbols 2", "Noto Sans Symbols", "DejaVu Sans"];

/// Resolves fontconfig patterns to individual fontdb faces. Loading only the
/// handful of files we actually use avoids keeping metadata for every font on
/// the system in memory.
struct FontResolver<'a> {
    db: &'a mut Database,
    loaded: HashSet<PathBuf>,
}

impl<'a> FontResolver<'a> {
    fn new(db: &'a mut Database) -> Self {
        Self {
            db,
            loaded: HashSet::new(),
        }
    }

    fn resolve(&mut self, spec: &str) -> Option<fontdb::ID> {
        let (path, index) = fc_match(spec)?;
        if self.loaded.insert(path.clone()) {
            let _ = self.db.load_font_file(&path);
        }

        self.db.faces().find_map(|face| {
            let same_file = match &face.source {
                Source::File(face_path) => face_path == &path,
                Source::SharedFile(face_path, _) => face_path == &path,
                Source::Binary(_) => false,
            };
            (same_file && face.index == index).then_some(face.id)
        })
    }
}

fn fc_match(spec: &str) -> Option<(PathBuf, u32)> {
    let output = Command::new("fc-match")
        .arg("-f")
        .arg("%{file}\n%{index}\n")
        .arg(spec)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let mut lines = output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty());
    let path = PathBuf::from(String::from_utf8_lossy(lines.next()?).trim());
    let index = String::from_utf8_lossy(lines.next()?).trim().parse().ok()?;
    (!path.as_os_str().is_empty() && path.is_file()).then_some((path, index))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CellMetrics {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct TerminalFonts {
    pub family: String,
    pub size: f32,
    pub line_height: f32,
    pub regular: FontId,
    pub bold: FontId,
    pub italic: FontId,
    pub bold_italic: FontId,
}

impl TerminalFonts {
    pub fn load(ctx: &Context, config: &Config) -> Self {
        let primary_family = config.font.family.clone();
        // No bundled fonts: a system monospace face is enough. In the default
        // low-memory mode it is also reused for bold, italic and the UI.
        let mut definitions = FontDefinitions::empty();
        let mut used_faces = HashSet::new();
        let mut db = Database::new();

        let (mut regular, mut bold, mut italic, mut bold_italic, mut fallback_ids) = {
            let mut resolver = FontResolver::new(&mut db);
            let regular = resolver
                .resolve(&primary_family)
                .or_else(|| resolver.resolve("monospace"));
            let (bold, italic, bold_italic) = if config.font.load_styles {
                (
                    resolver.resolve(&format!("{primary_family}:style=Bold")),
                    resolver.resolve(&format!("{primary_family}:style=Italic")),
                    resolver.resolve(&format!("{primary_family}:style=Bold Italic")),
                )
            } else {
                (None, None, None)
            };
            let fallback_ids: Vec<Option<fontdb::ID>> = FALLBACK_FAMILIES
                .iter()
                .map(|family| resolver.resolve(family))
                .collect();
            (regular, bold, italic, bold_italic, fallback_ids)
        };

        // Fontconfig is normally present, but keep the old scan as a fallback.
        if regular.is_none() {
            db.load_system_fonts();
            regular = find_font(&db, &primary_family, Weight::NORMAL, Style::Normal)
                .or_else(|| find_generic_mono(&db, Weight::NORMAL, Style::Normal));
            if config.font.load_styles {
                bold = find_font(&db, &primary_family, Weight::BOLD, Style::Normal).or(regular);
                italic = find_font(&db, &primary_family, Weight::NORMAL, Style::Italic).or(regular);
                bold_italic = find_font(&db, &primary_family, Weight::BOLD, Style::Italic).or(bold);
            }
            fallback_ids = FALLBACK_FAMILIES
                .iter()
                .map(|family| find_font(&db, family, Weight::NORMAL, Style::Normal))
                .collect();
        }

        let regular_name = install_face(&mut definitions, &db, regular, "regular", &mut used_faces)
            .or_else(|| {
                install_face(
                    &mut definitions,
                    &db,
                    find_generic_sans(&db, Weight::NORMAL, Style::Normal),
                    "regular",
                    &mut used_faces,
                )
            })
            .unwrap_or_else(|| "regular".to_owned());

        let (bold_name, italic_name, bold_italic_name) = if config.font.load_styles {
            let bold_name = install_face(&mut definitions, &db, bold, "bold", &mut used_faces)
                .unwrap_or_else(|| regular_name.clone());
            let italic_name =
                install_face(&mut definitions, &db, italic, "italic", &mut used_faces)
                    .unwrap_or_else(|| regular_name.clone());
            let bold_italic_name = install_face(
                &mut definitions,
                &db,
                bold_italic,
                "bold-italic",
                &mut used_faces,
            )
            .unwrap_or_else(|| bold_name.clone());

            (bold_name, italic_name, bold_italic_name)
        } else {
            (
                regular_name.clone(),
                regular_name.clone(),
                regular_name.clone(),
            )
        };

        let mut fallback_names = Vec::new();
        for id in fallback_ids {
            let key = format!("fallback-{}", fallback_names.len());
            if let Some(name) = install_face(&mut definitions, &db, id, &key, &mut used_faces) {
                if !fallback_names.contains(&name) {
                    fallback_names.push(name);
                }
            }
        }

        let mut regular_list = vec![regular_name.clone()];
        regular_list.extend(fallback_names.iter().cloned());

        let mut bold_list = vec![bold_name];
        bold_list.extend(fallback_names.iter().cloned());

        let mut italic_list = vec![italic_name];
        italic_list.extend(fallback_names.iter().cloned());

        let mut bold_italic_list = vec![bold_italic_name];
        bold_italic_list.extend(fallback_names.iter().cloned());

        let mut ui_list = vec![regular_name.clone()];
        ui_list.extend(fallback_names.iter().cloned());

        definitions
            .families
            .insert(FontFamily::Proportional, ui_list);
        definitions
            .families
            .insert(FontFamily::Monospace, regular_list);
        definitions
            .families
            .insert(FontFamily::Name(Arc::from(FAMILY_BOLD)), bold_list);
        definitions
            .families
            .insert(FontFamily::Name(Arc::from(FAMILY_ITALIC)), italic_list);
        definitions.families.insert(
            FontFamily::Name(Arc::from(FAMILY_BOLD_ITALIC)),
            bold_italic_list,
        );

        // Preloading every basic glyph wastes atlas space on characters that
        // may never be drawn. Terminal cells rasterize their glyphs on demand.
        ctx.options_mut(|options| options.preload_font_glyphs = false);
        ctx.set_fonts(definitions);
        // fontdb and fontconfig allocate temporary metadata while resolving
        // faces. Give those free pages back to the OS before the first frame.
        unsafe {
            libc::malloc_trim(0);
        }

        let mut fonts = Self {
            family: primary_family,
            size: config.font.size,
            line_height: config.font.line_height,
            regular: FontId::monospace(config.font.size),
            bold: FontId::new(config.font.size, FontFamily::Name(Arc::from(FAMILY_BOLD))),
            italic: FontId::new(config.font.size, FontFamily::Name(Arc::from(FAMILY_ITALIC))),
            bold_italic: FontId::new(
                config.font.size,
                FontFamily::Name(Arc::from(FAMILY_BOLD_ITALIC)),
            ),
        };
        fonts.set_size(config.font.size);
        fonts
    }

    pub fn set_size(&mut self, size: f32) {
        self.size = size;
        self.regular = FontId::monospace(size);
        self.bold = FontId::new(size, FontFamily::Name(Arc::from(FAMILY_BOLD)));
        self.italic = FontId::new(size, FontFamily::Name(Arc::from(FAMILY_ITALIC)));
        self.bold_italic = FontId::new(size, FontFamily::Name(Arc::from(FAMILY_BOLD_ITALIC)));
    }

    pub fn set_line_height(&mut self, line_height: f32) {
        self.line_height = line_height;
    }

    pub fn metrics(&self, ctx: &Context) -> CellMetrics {
        let (width, height) = ctx.fonts(|fonts| {
            let width = fonts.glyph_width(&self.regular, 'M');
            let height = fonts.row_height(&self.regular);
            (width, height)
        });

        CellMetrics {
            width: if width > 0.0 { width } else { self.size * 0.6 },
            height: (height * self.line_height).max(self.size),
        }
    }

    pub fn font_for(&self, bold: bool, italic: bool) -> FontId {
        match (bold, italic) {
            (false, false) => self.regular.clone(),
            (true, false) => self.bold.clone(),
            (false, true) => self.italic.clone(),
            (true, true) => self.bold_italic.clone(),
        }
    }

    pub fn ui_font(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Proportional)
    }

    pub fn ui_mono(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Monospace)
    }
}

fn find_font(db: &Database, family: &str, weight: Weight, style: Style) -> Option<fontdb::ID> {
    db.query(&Query {
        families: &[Family::Name(family)],
        weight,
        stretch: fontdb::Stretch::Normal,
        style,
    })
}

fn find_generic_mono(db: &Database, weight: Weight, style: Style) -> Option<fontdb::ID> {
    db.query(&Query {
        families: &[Family::Monospace],
        weight,
        stretch: fontdb::Stretch::Normal,
        style,
    })
}

fn find_generic_sans(db: &Database, weight: Weight, style: Style) -> Option<fontdb::ID> {
    db.query(&Query {
        families: &[Family::SansSerif],
        weight,
        stretch: fontdb::Stretch::Normal,
        style,
    })
}

fn install_face(
    definitions: &mut FontDefinitions,
    db: &Database,
    id: Option<fontdb::ID>,
    key: &str,
    used: &mut std::collections::HashSet<fontdb::ID>,
) -> Option<String> {
    let id = id?;
    if !used.insert(id) {
        return None;
    }

    // Check the size before copying: fontdb exposes the file as a slice, so a
    // rejected 20 MB CJK collection never has to be allocated at all.
    let (index, bytes) = db.with_face_data(id, |data, index| {
        let bytes = (!data.is_empty()
            && !(key.starts_with("fallback-") && data.len() > 6 * 1024 * 1024))
            .then(|| data.to_vec());
        (index, bytes)
    })?;
    let bytes = bytes?;

    let mut data = FontData::from_owned(bytes);
    data.index = index;
    definitions.font_data.insert(key.to_owned(), Arc::new(data));
    Some(key.to_owned())
}

/// Sets the global egui visual style to something close to Ghostty's calm,
/// low-contrast chrome.
pub fn apply_ui_style(ctx: &Context, theme: &crate::theme::Theme) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode =
        (theme.background.r() as u32 + theme.background.g() as u32 + theme.background.b() as u32)
            < 384;
    style.visuals.panel_fill = theme.background;
    style.visuals.window_fill = theme.ui_panel;
    style.visuals.extreme_bg_color = theme.background;
    style.visuals.faint_bg_color = theme.ui_panel;
    style.visuals.code_bg_color = theme.ui_panel;
    style.visuals.override_text_color = Some(theme.foreground);
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, theme.ui_border);
    style.visuals.widgets.noninteractive.bg_fill = theme.ui_panel;
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, theme.ui_border);
    style.visuals.widgets.inactive.bg_fill = theme.ui_panel;
    style.visuals.widgets.inactive.weak_bg_fill = theme.ui_panel;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, theme.ui_border);
    style.visuals.widgets.hovered.bg_fill = theme.ui_hover;
    style.visuals.widgets.hovered.weak_bg_fill = theme.ui_hover;
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, theme.accent);
    style.visuals.widgets.active.bg_fill = theme.ui_active;
    style.visuals.widgets.active.weak_bg_fill = theme.ui_active;
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, theme.accent);
    style.visuals.selection.bg_fill = theme.selection_background;
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, theme.selection_foreground);
    style.visuals.hyperlink_color = theme.accent;
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.visuals.window_corner_radius = egui::CornerRadius::same(8);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(6);
    ctx.set_style(style);
}
