// SPDX-License-Identifier: GPL-3.0-only

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Side;
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::{CursorShape, NamedColor};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, PointerButton, Pos2, Rect, Response, Sense,
    Stroke, Ui, Vec2,
};

use crate::config::Config;
use crate::fonts::TerminalFonts;
use crate::terminal::input;
use crate::terminal::Session;
use crate::theme::{with_alpha, Theme};

pub struct ViewContext<'a> {
    pub theme: &'a Theme,
    pub fonts: &'a TerminalFonts,
    pub config: &'a Config,
    pub focused: bool,
    pub modal: bool,
    pub now: f64,
}

#[derive(Clone, Debug)]
pub struct HoveredLink {
    pub row: usize,
    pub start_col: usize,
    pub end_col: usize,
    pub uri: String,
}

#[derive(Default)]
pub struct ViewState {
    pub scroll_accum: f32,
    pub last_click: Option<(f64, usize, usize, u8)>,
    pub selecting: bool,
    pub mouse_reporting: bool,
    pub hovered_link: Option<HoveredLink>,
    pub last_motion_cell: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub enum ViewAction {
    Focus,
    ClosePane,
    Copy(String),
    Paste,
    OpenSearch,
    OpenUrl(String),
}

pub fn show_terminal(
    ui: &mut Ui,
    session: &mut Session,
    state: &mut ViewState,
    rect: Rect,
    context: &ViewContext<'_>,
) -> (Response, Vec<ViewAction>) {
    let mut actions = Vec::new();
    let metrics = context.fonts.metrics(ui.ctx());
    let padding = context.config.appearance.padding;
    let inner = rect.shrink(padding);

    let columns = ((inner.width() / metrics.width).floor() as usize).max(2);
    let rows = ((inner.height() / metrics.height).floor() as usize).max(1);
    session.resize(
        columns,
        rows,
        metrics.width.round().max(1.0) as u16,
        metrics.height.round().max(1.0) as u16,
    );

    let id = ui.id().with(("rustty-terminal", session.id));
    let response = ui.interact(rect, id, Sense::click_and_drag());

    let terminal_focused = context.focused && !context.modal && response.has_focus();
    if context.focused && !context.modal {
        response.request_focus();
    } else if response.has_focus() {
        response.surrender_focus();
    }
    session.focus_changed(terminal_focused);

    let pointer = response.hover_pos();
    let hover_cell =
        pointer.and_then(|pos| cell_at(pos, inner, metrics.width, metrics.height, columns, rows));

    let mouse_mode = {
        let term = session.term();
        let term = term.lock();
        term.mode().intersects(TermMode::MOUSE_MODE)
    };

    if let Some((row, col)) = hover_cell {
        if let Some(link) = session.hyperlink_at(row, col) {
            let hovered = HoveredLink {
                row,
                start_col: link.start_col,
                end_col: link.end_col,
                uri: link.uri,
            };
            let changed = state
                .hovered_link
                .as_ref()
                .map(|old| {
                    old.uri != hovered.uri
                        || old.row != hovered.row
                        || old.start_col != hovered.start_col
                })
                .unwrap_or(true);
            if changed {
                state.hovered_link = Some(hovered);
            }
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        } else {
            state.hovered_link = None;
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }
    } else {
        state.hovered_link = None;
    }

    // Scrollback / wheel reporting.
    if response.hovered() && !context.modal {
        let raw = ui.input(|input| input.raw_scroll_delta.y);
        if raw.abs() > 0.01 {
            ui.input_mut(|input| {
                input.raw_scroll_delta.y = 0.0;
                input.smooth_scroll_delta.y = 0.0;
            });
            state.scroll_accum += raw;
            let step = metrics.height.max(1.0);
            let mut lines = (state.scroll_accum / step).trunc() as i32;
            if lines == 0 && raw.abs() >= step * 0.5 {
                lines = raw.signum() as i32;
            }
            state.scroll_accum -= lines as f32 * step;

            if mouse_mode {
                if let Some((row, col)) = hover_cell {
                    let modifiers = ui.input(|input| input.modifiers);
                    for _ in 0..lines.unsigned_abs().min(8) {
                        session.wheel_report(lines > 0, row, col, modifiers);
                    }
                }
            } else if lines != 0 {
                // egui: positive scroll delta = wheel up = into history.
                session.scroll(lines);
            }
        }
    }

    // Keyboard input.
    if terminal_focused && !context.modal {
        let events = ui.input(|input| input.events.clone());
        for event in events {
            if session.exited {
                if let egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    ..
                } = event
                {
                    actions.push(ViewAction::ClosePane);
                }
                continue;
            }

            match event {
                egui::Event::Text(text) => {
                    let modifiers = ui.input(|input| input.modifiers);
                    if let Some(bytes) = input::encode_text(&text, modifiers) {
                        session.write(bytes);
                    }
                }
                egui::Event::Paste(text) => {
                    session.paste(&text);
                }
                egui::Event::Copy => {
                    if let Some(text) = session.selection_text() {
                        if !text.is_empty() {
                            actions.push(ViewAction::Copy(text));
                        }
                    } else {
                        session.write(vec![0x03]);
                    }
                }
                egui::Event::Cut => {
                    session.write(vec![0x18]);
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if modifiers.shift && !modifiers.ctrl && !modifiers.alt {
                        match key {
                            egui::Key::PageUp => {
                                session.scroll(rows as i32);
                                continue;
                            }
                            egui::Key::PageDown => {
                                session.scroll(-(rows as i32));
                                continue;
                            }
                            egui::Key::Home => {
                                session.scroll(i32::MAX / 2);
                                continue;
                            }
                            egui::Key::End => {
                                session.scroll_bottom();
                                continue;
                            }
                            _ => {}
                        }
                    }

                    if let Some(bytes) = input::encode_key(key, modifiers, mouse_mode_mode(session))
                    {
                        session.write(bytes);
                    }
                }
                _ => {}
            }
        }
    }

    // Mouse buttons.
    if !context.modal {
        let events = ui.input(|input| input.events.clone());
        let now = context.now;
        for event in events {
            if let egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } = event
            {
                // egui events are global: never react to clicks in the tab bar
                // or another pane.
                if pressed && !rect.contains(pos) {
                    continue;
                }
                if !pressed && !state.selecting && !state.mouse_reporting {
                    continue;
                }

                let Some((row, col)) =
                    cell_at(pos, inner, metrics.width, metrics.height, columns, rows)
                else {
                    if !pressed {
                        if state.selecting {
                            state.selecting = false;
                        }
                        if state.mouse_reporting {
                            state.mouse_reporting = false;
                        }
                    }
                    continue;
                };

                let side = if (pos.x - inner.left()) % metrics.width > metrics.width / 2.0 {
                    Side::Right
                } else {
                    Side::Left
                };

                match button {
                    PointerButton::Primary => {
                        if pressed {
                            actions.push(ViewAction::Focus);
                            if let Some(link) = &state.hovered_link {
                                if modifiers.ctrl || modifiers.command {
                                    actions.push(ViewAction::OpenUrl(link.uri.clone()));
                                    state.selecting = false;
                                    state.mouse_reporting = false;
                                    continue;
                                }
                            }

                            if mouse_mode && !modifiers.shift {
                                session.mouse_report(0, true, row, col, modifiers, false);
                                state.mouse_reporting = true;
                                state.selecting = false;
                            } else {
                                let count = match state.last_click {
                                    Some((time, last_row, last_col, count))
                                        if now - time < 0.42
                                            && last_row == row
                                            && last_col == col =>
                                    {
                                        (count + 1).min(3)
                                    }
                                    _ => 1,
                                };
                                state.last_click = Some((now, row, col, count));
                                let ty = match count {
                                    2 => SelectionType::Semantic,
                                    3 => SelectionType::Lines,
                                    _ => SelectionType::Simple,
                                };
                                session.start_selection(ty, row, col, side);
                                state.selecting = true;
                                state.mouse_reporting = false;
                            }
                        } else if state.mouse_reporting {
                            session.mouse_report(0, false, row, col, modifiers, false);
                            state.mouse_reporting = false;
                        } else if state.selecting {
                            session.update_selection(row, col, side);
                            state.selecting = false;
                            if context.config.terminal.copy_on_select {
                                if let Some(text) = session.selection_text() {
                                    if !text.is_empty() {
                                        actions.push(ViewAction::Copy(text));
                                    }
                                }
                            }
                        }
                    }
                    PointerButton::Middle => {
                        if mouse_mode {
                            if pressed {
                                session.mouse_report(1, true, row, col, modifiers, false);
                            } else {
                                session.mouse_report(1, false, row, col, modifiers, false);
                            }
                        } else if pressed {
                            actions.push(ViewAction::Paste);
                        }
                    }
                    PointerButton::Secondary if mouse_mode => {
                        session.mouse_report(2, pressed, row, col, modifiers, false);
                    }
                    _ => {}
                }
            }
        }

        if state.selecting && response.dragged_by(PointerButton::Primary) {
            if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                let (row, col) =
                    cell_at_clamped(pos, inner, metrics.width, metrics.height, columns, rows);
                let side = if (pos.x - inner.left()) % metrics.width > metrics.width / 2.0 {
                    Side::Right
                } else {
                    Side::Left
                };
                session.update_selection(row, col, side);
            }
        }

        if state.mouse_reporting && response.dragged_by(PointerButton::Primary) {
            if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                let (row, col) =
                    cell_at_clamped(pos, inner, metrics.width, metrics.height, columns, rows);
                if state.last_motion_cell != Some((row, col)) {
                    state.last_motion_cell = Some((row, col));
                    let modifiers = ui.input(|input| input.modifiers);
                    session.mouse_report(0, true, row, col, modifiers, true);
                }
            }
        }
    }

    // Render the grid.
    {
        let term = session.term();
        let term = term.lock();
        render_grid(
            ui,
            session,
            &term,
            rect,
            inner,
            metrics.width,
            metrics.height,
            columns,
            rows,
            context,
            terminal_focused,
            state,
            &actions,
        );
    }

    if !mouse_mode {
        response.context_menu(|ui| {
            let has_selection = session.has_selection();
            if ui
                .add_enabled(has_selection, egui::Button::new("Copy"))
                .clicked()
            {
                if let Some(text) = session.selection_text() {
                    if !text.is_empty() {
                        actions.push(ViewAction::Copy(text));
                    }
                }
                ui.close_menu();
            }
            if ui.button("Paste").clicked() {
                actions.push(ViewAction::Paste);
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Select all").clicked() {
                session.select_all();
                ui.close_menu();
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Clear selection"))
                .clicked()
            {
                session.clear_selection();
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Search…").clicked() {
                actions.push(ViewAction::OpenSearch);
                ui.close_menu();
            }
        });
    }

    if let Some(link) = &state.hovered_link {
        response.clone().on_hover_text(&link.uri);
    }

    if terminal_focused && context.config.cursor.blink {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }

    (response, actions)
}

fn mouse_mode_mode(session: &Session) -> TermMode {
    let term = session.term();
    let term = term.lock();
    *term.mode()
}

#[allow(clippy::too_many_arguments)]
fn render_grid(
    ui: &Ui,
    session: &Session,
    term: &alacritty_terminal::term::Term<crate::terminal::EventProxy>,
    rect: Rect,
    inner: Rect,
    cell_w: f32,
    cell_h: f32,
    columns: usize,
    rows: usize,
    context: &ViewContext<'_>,
    terminal_focused: bool,
    state: &ViewState,
    _actions: &[ViewAction],
) {
    let painter = ui.painter_at(rect);
    let theme = context.theme;
    painter.rect_filled(rect, CornerRadius::ZERO, theme.background);

    let offset = term.grid().display_offset();
    let cursor_point = term.grid().cursor.point;
    let cursor_style = session.cursor_style(term);
    let cursor_visible = term.mode().contains(TermMode::SHOW_CURSOR)
        && cursor_style.shape != CursorShape::Hidden
        && (!cursor_style.blinking || blink_on(context.now));
    let cursor_row = cursor_point.line.0 + offset as i32;
    let cursor_col = cursor_point.column.0;
    let cursor_color = term.colors()[NamedColor::Cursor]
        .map(|rgb| Color32::from_rgb(rgb.r, rgb.g, rgb.b))
        .unwrap_or(theme.cursor);

    let selection_range = term
        .selection
        .as_ref()
        .and_then(|selection| selection.to_range(term));

    let mut highlights: Vec<Vec<(usize, usize, bool)>> = vec![Vec::new(); rows];
    if let Some(search) = &session.search {
        for (index, found) in search.matches.iter().enumerate() {
            let current = index == search.current;
            let start_line = found.start().line.0;
            let end_line = found.end().line.0;
            for line in start_line..=end_line {
                let row = line + offset as i32;
                if row < 0 || row as usize >= rows {
                    continue;
                }
                let start_col = if line == start_line {
                    found.start().column.0
                } else {
                    0
                };
                let end_col = if line == end_line {
                    found.end().column.0
                } else {
                    columns.saturating_sub(1)
                };
                if start_col <= end_col && start_col < columns {
                    highlights[row as usize].push((start_col, end_col.min(columns - 1), current));
                }
            }
        }
    }

    for indexed in term.grid().display_iter() {
        let point = indexed.point;
        let row = point.line.0 + offset as i32;
        if row < 0 || row as usize >= rows {
            continue;
        }
        let row = row as usize;
        let col = point.column.0;
        let cell = indexed.cell;
        let flags = cell.flags;
        if flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }

        let is_wide = flags.contains(Flags::WIDE_CHAR);
        let width = if is_wide { 2.0 } else { 1.0 };
        let x = inner.left() + col as f32 * cell_w;
        let y = inner.top() + row as f32 * cell_h;

        let selected = selection_range
            .as_ref()
            .map(|range| range.contains(point))
            .unwrap_or(false);
        let mut fg = theme.resolve(cell.fg);
        let mut bg = theme.resolve(cell.bg);
        if flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if selected {
            fg = theme.selection_foreground;
            bg = theme.selection_background;
        }
        if flags.intersects(Flags::DIM | Flags::DIM_BOLD) {
            fg = theme.dim(fg);
        }
        if flags.contains(Flags::HIDDEN) {
            fg = bg;
        }

        let cell_rect = Rect::from_min_size(
            Pos2::new(x, y),
            Vec2::new(cell_w * width + 0.5, cell_h + 0.5),
        );

        if bg != theme.background || selected {
            painter.rect_filled(cell_rect, CornerRadius::ZERO, bg);
        }

        for (start, end, current) in &highlights[row] {
            if col >= *start && col <= *end {
                let color = if *current {
                    with_alpha(theme.accent, 120)
                } else {
                    with_alpha(theme.accent, 55)
                };
                painter.rect_filled(cell_rect, CornerRadius::ZERO, color);
            }
        }

        let cursor_here = cursor_visible && cursor_row == row as i32 && cursor_col == col;
        let block_cursor = cursor_here
            && matches!(
                cursor_style.shape,
                CursorShape::Block | CursorShape::HollowBlock
            );
        if block_cursor {
            if terminal_focused {
                painter.rect_filled(cell_rect, CornerRadius::ZERO, cursor_color);
                fg = Color32::from_rgb(
                    theme.background.r(),
                    theme.background.g(),
                    theme.background.b(),
                );
            } else {
                painter.rect_stroke(
                    cell_rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, cursor_color),
                    egui::StrokeKind::Inside,
                );
            }
        }

        if cell.c != ' ' && cell.c != '\t' && !flags.contains(Flags::HIDDEN) {
            let mut text = String::new();
            text.push(cell.c);
            if let Some(zerowidth) = cell.zerowidth() {
                text.extend(zerowidth.iter());
            }

            let bold = flags.intersects(Flags::BOLD | Flags::BOLD_ITALIC);
            let italic = flags.intersects(Flags::ITALIC | Flags::BOLD_ITALIC);
            let font: FontId = context.fonts.font_for(bold, italic);
            let text_width = cell_w * width;
            painter.text(
                Pos2::new(x + text_width / 2.0, y + cell_h / 2.0),
                Align2::CENTER_CENTER,
                text,
                font,
                fg,
            );
        }

        let underline_color = cell
            .underline_color()
            .map(|color| theme.resolve(color))
            .unwrap_or(fg);
        if flags.intersects(Flags::ALL_UNDERLINES) {
            let line_y = y + cell_h - 2.0;
            let line_rect = Rect::from_min_size(
                Pos2::new(x + 1.0, line_y),
                Vec2::new((cell_w * width - 2.0).max(1.0), 1.0),
            );
            if flags.contains(Flags::DOUBLE_UNDERLINE) {
                painter.rect_filled(line_rect, CornerRadius::ZERO, underline_color);
                painter.rect_filled(
                    line_rect.translate(Vec2::new(0.0, -3.0)),
                    CornerRadius::ZERO,
                    underline_color,
                );
            } else if flags
                .intersects(Flags::UNDERCURL | Flags::DOTTED_UNDERLINE | Flags::DASHED_UNDERLINE)
            {
                for x in dash_positions(x + 1.0, x + cell_w * width - 1.0) {
                    painter.rect_filled(
                        Rect::from_min_size(Pos2::new(x, line_y), Vec2::new(2.0, 1.0)),
                        CornerRadius::ZERO,
                        underline_color,
                    );
                }
            } else {
                painter.rect_filled(line_rect, CornerRadius::ZERO, underline_color);
            }
        }

        if flags.contains(Flags::STRIKEOUT) {
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(x + 1.0, y + cell_h * 0.54),
                    Vec2::new((cell_w * width - 2.0).max(1.0), 1.0),
                ),
                CornerRadius::ZERO,
                fg,
            );
        }

        if let Some(link) = &state.hovered_link {
            if link.row == row && col >= link.start_col && col <= link.end_col {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(x, y + cell_h - 1.0),
                        Vec2::new(cell_w * width, 1.0),
                    ),
                    CornerRadius::ZERO,
                    theme.accent,
                );
            }
        }
    }

    if cursor_visible && cursor_row >= 0 && cursor_row < rows as i32 {
        let x = inner.left() + cursor_col as f32 * cell_w;
        let y = inner.top() + cursor_row as f32 * cell_h;
        match cursor_style.shape {
            CursorShape::Beam => {
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(x, y), Vec2::new(2.0, cell_h)),
                    CornerRadius::ZERO,
                    cursor_color,
                );
            }
            CursorShape::Underline => {
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(x, y + cell_h - 2.0), Vec2::new(cell_w, 2.0)),
                    CornerRadius::ZERO,
                    cursor_color,
                );
            }
            _ => {}
        }
    }

    if offset > 0 {
        let history = term.history_size();
        if history > 0 {
            let total = history + rows;
            let thumb_h = (inner.height() * rows as f32 / total as f32).clamp(18.0, inner.height());
            let progress = 1.0 - offset as f32 / history as f32;
            let thumb_y = inner.top() + (inner.height() - thumb_h) * progress;
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(inner.right() - 3.0, thumb_y),
                    Vec2::new(3.0, thumb_h),
                ),
                CornerRadius::same(2),
                with_alpha(theme.foreground, 90),
            );
        }
    }

    if session.exited {
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(150));
        painter.text(
            rect.center() - Vec2::new(0.0, 12.0),
            Align2::CENTER_CENTER,
            "Process exited",
            context.fonts.ui_mono(16.0),
            theme.foreground,
        );
        painter.text(
            rect.center() + Vec2::new(0.0, 14.0),
            Align2::CENTER_CENTER,
            "Press Enter to close this pane",
            context.fonts.ui_font(12.0),
            theme.ui_muted,
        );
    }
}

fn blink_on(now: f64) -> bool {
    (now * 1.6).fract() < 0.55
}

/// X positions for a dotted, dashed or curly underline inside one cell.
fn dash_positions(start: f32, end: f32) -> Vec<f32> {
    let mut positions = Vec::new();
    let mut x = start;
    while x < end {
        positions.push(x);
        x += 4.0;
    }
    positions
}

fn cell_at(
    pos: Pos2,
    inner: Rect,
    cell_w: f32,
    cell_h: f32,
    columns: usize,
    rows: usize,
) -> Option<(usize, usize)> {
    if !inner.contains(pos) {
        return None;
    }
    let col = ((pos.x - inner.left()) / cell_w).floor().max(0.0) as usize;
    let row = ((pos.y - inner.top()) / cell_h).floor().max(0.0) as usize;
    if col >= columns || row >= rows {
        return None;
    }
    Some((row, col))
}

fn cell_at_clamped(
    pos: Pos2,
    inner: Rect,
    cell_w: f32,
    cell_h: f32,
    columns: usize,
    rows: usize,
) -> (usize, usize) {
    let x = pos.x.clamp(inner.left(), inner.right() - 0.1);
    let y = pos.y.clamp(inner.top(), inner.bottom() - 0.1);
    let col = ((x - inner.left()) / cell_w).floor().max(0.0) as usize;
    let row = ((y - inner.top()) / cell_h).floor().max(0.0) as usize;
    (row.min(rows - 1), col.min(columns - 1))
}

#[cfg(test)]
mod tests {
    use super::dash_positions;

    #[test]
    fn dash_positions_are_bounded() {
        assert_eq!(dash_positions(1.0, 10.0), vec![1.0, 5.0, 9.0]);
        assert!(dash_positions(1.0, 1.0).is_empty());
        assert!(dash_positions(1.0, 0.0).is_empty());
    }
}
