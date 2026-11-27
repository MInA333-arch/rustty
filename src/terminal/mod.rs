// SPDX-License-Identifier: GPL-3.0-only

pub mod input;
pub mod pty_loop;
pub mod view;

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::{Config as TermConfig, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
use egui::Context;
use regex::Regex;

use crate::config::CursorStyleConfig;
use crate::terminal::pty_loop::{prompt_offsets, Msg, PtyLoop, PtySender, ShellState};

#[derive(Clone)]
pub struct EventProxy {
    pub id: u64,
    pub tx: Sender<TerminalEvent>,
    pub ctx: Context,
}

#[derive(Clone)]
pub struct TerminalEvent {
    pub id: u64,
    pub event: Event,
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        let _ = self.tx.send(TerminalEvent { id: self.id, event });
        self.ctx.request_repaint();
    }
}

#[derive(Clone, Debug)]
pub struct SessionOptions {
    pub shell: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub scrollback: usize,
    pub cursor_style: CursorStyleConfig,
    pub cursor_blink: bool,
    pub osc52: bool,
}

impl SessionOptions {
    pub fn from_config(config: &crate::config::Config) -> Self {
        Self {
            shell: config.shell_program(),
            args: config.shell.args.clone(),
            cwd: None,
            scrollback: config.terminal.scrollback,
            cursor_style: config.cursor.style,
            cursor_blink: config.cursor.blink,
            osc52: config.terminal.osc52,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TerminalSize {
    pub columns: usize,
    pub screen_lines: usize,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl Default for TerminalSize {
    fn default() -> Self {
        Self {
            columns: 80,
            screen_lines: 24,
            cell_width: 8,
            cell_height: 16,
        }
    }
}

impl Dimensions for TerminalSize {
    fn total_lines(&self) -> usize {
        self.screen_lines
    }

    fn screen_lines(&self) -> usize {
        self.screen_lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

impl From<TerminalSize> for WindowSize {
    fn from(size: TerminalSize) -> Self {
        Self {
            num_lines: size.screen_lines as u16,
            num_cols: size.columns as u16,
            cell_width: size.cell_width,
            cell_height: size.cell_height,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchState {
    pub matches: Vec<Match>,
    pub current: usize,
}

pub struct LinkInfo {
    pub uri: String,
    pub start_col: usize,
    pub end_col: usize,
}

pub struct Session {
    pub id: u64,
    pub pid: u32,
    pub size: TerminalSize,
    term: Arc<FairMutex<Term<EventProxy>>>,
    sender: PtySender,
    shell: Arc<Mutex<ShellState>>,
    term_config: TermConfig,
    pub search: Option<SearchState>,
    focused: bool,
    pub exited: bool,
}

impl Session {
    pub fn new(
        id: u64,
        options: SessionOptions,
        size: TerminalSize,
        event_tx: Sender<TerminalEvent>,
        ctx: Context,
    ) -> std::io::Result<Self> {
        let mut env = HashMap::new();
        env.insert("TERM".to_owned(), "xterm-256color".to_owned());
        env.insert("COLORTERM".to_owned(), "truecolor".to_owned());
        env.insert("TERM_PROGRAM".to_owned(), "Rustty".to_owned());
        env.insert(
            "TERM_PROGRAM_VERSION".to_owned(),
            env!("CARGO_PKG_VERSION").to_owned(),
        );
        env.insert("RUSTTY".to_owned(), "1".to_owned());

        let pty_options = tty::Options {
            shell: Some(tty::Shell::new(options.shell, options.args)),
            working_directory: options.cwd,
            env,
            ..tty::Options::default()
        };

        let pty = tty::new(&pty_options, size.into(), id)?;
        let pid = pty.child().id();

        let cursor_style = CursorStyle {
            shape: match options.cursor_style {
                CursorStyleConfig::Block => CursorShape::Block,
                CursorStyleConfig::Beam => CursorShape::Beam,
                CursorStyleConfig::Underline => CursorShape::Underline,
            },
            blinking: options.cursor_blink,
        };

        let term_config = TermConfig {
            scrolling_history: options.scrollback,
            default_cursor_style: cursor_style,
            kitty_keyboard: true,
            osc52: if options.osc52 {
                alacritty_terminal::term::Osc52::OnlyCopy
            } else {
                alacritty_terminal::term::Osc52::Disabled
            },
            ..TermConfig::default()
        };

        let proxy = EventProxy {
            id,
            tx: event_tx,
            ctx,
        };
        let term = Term::new(term_config.clone(), &size, proxy.clone());
        let term = Arc::new(FairMutex::new(term));

        let shell = Arc::new(Mutex::new(ShellState::default()));
        let event_loop = PtyLoop::new(term.clone(), proxy, pty, shell.clone(), true)?;
        let sender = event_loop.channel();
        let _ = event_loop.spawn();

        Ok(Self {
            id,
            pid,
            size,
            term,
            sender,
            shell,
            term_config,
            search: None,
            focused: false,
            exited: false,
        })
    }

    pub fn term(&self) -> Arc<FairMutex<Term<EventProxy>>> {
        self.term.clone()
    }

    pub fn resize(
        &mut self,
        columns: usize,
        screen_lines: usize,
        cell_width: u16,
        cell_height: u16,
    ) {
        let columns = columns.max(2);
        let screen_lines = screen_lines.max(1);
        let cell_width = cell_width.max(1);
        let cell_height = cell_height.max(1);

        if self.size.columns == columns
            && self.size.screen_lines == screen_lines
            && self.size.cell_width == cell_width
            && self.size.cell_height == cell_height
        {
            return;
        }

        self.size = TerminalSize {
            columns,
            screen_lines,
            cell_width,
            cell_height,
        };

        let _ = self.sender.send(Msg::Resize(self.size.into()));
        let mut term = self.term.lock();
        term.resize(TerminalSize {
            columns,
            screen_lines,
            cell_width,
            cell_height,
        });
    }

    pub fn write(&mut self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let _ = self.sender.send(Msg::Input(Cow::Owned(bytes)));
        let mut term = self.term.lock();
        term.scroll_display(Scroll::Bottom);
    }

    pub fn paste(&mut self, text: &str) {
        let mode = *self.term.lock().mode();
        self.write(input::paste_sequence(text, mode));
    }

    pub fn focus_changed(&mut self, focused: bool) {
        if self.focused == focused {
            return;
        }
        self.focused = focused;

        let (_mode, should_notify) = {
            let mut term = self.term.lock();
            term.is_focused = focused;
            let mode = *term.mode();
            (mode, mode.contains(TermMode::FOCUS_IN_OUT))
        };

        if should_notify {
            self.write(if focused {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            });
        }
    }

    pub fn scroll(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }

        let mode = *self.term.lock().mode();
        if mode.contains(TermMode::ALT_SCREEN) && mode.contains(TermMode::ALTERNATE_SCROLL) {
            let command = if delta > 0 { b'A' } else { b'B' };
            let mut bytes = Vec::new();
            for _ in 0..delta.unsigned_abs().min(50) {
                bytes.extend_from_slice(&[0x1b, b'O', command]);
            }
            self.write(bytes);
            return;
        }

        let mut term = self.term.lock();
        term.scroll_display(Scroll::Delta(delta));
    }

    pub fn scroll_bottom(&mut self) {
        self.term.lock().scroll_display(Scroll::Bottom);
    }

    pub fn start_selection(&mut self, ty: SelectionType, row: usize, col: usize, side: Side) {
        let mut term = self.term.lock();
        let offset = term.grid().display_offset();
        let point = viewport_to_point(offset, Point::new(row, Column(col)));
        term.selection = Some(Selection::new(ty, point, side));
    }

    pub fn update_selection(&mut self, row: usize, col: usize, side: Side) {
        let mut term = self.term.lock();
        let offset = term.grid().display_offset();
        let point = viewport_to_point(offset, Point::new(row, Column(col)));
        if let Some(selection) = term.selection.as_mut() {
            selection.update(point, side);
        }
    }

    pub fn clear_selection(&mut self) {
        self.term.lock().selection = None;
    }

    pub fn select_all(&mut self) {
        let mut term = self.term.lock();
        let top = term.topmost_line();
        let bottom = term.bottommost_line();
        let last = term.last_column();
        let mut selection = Selection::new(
            SelectionType::Simple,
            Point::new(top, Column(0)),
            Side::Left,
        );
        selection.update(Point::new(bottom, last), Side::Right);
        term.selection = Some(selection);
    }

    pub fn selection_text(&self) -> Option<String> {
        self.term.lock().selection_to_string()
    }

    pub fn has_selection(&self) -> bool {
        self.term.lock().selection.is_some()
    }

    pub fn hyperlink_at(&self, row: usize, col: usize) -> Option<LinkInfo> {
        let term = self.term.lock();
        let offset = term.grid().display_offset();
        let point = viewport_to_point(offset, Point::new(row, Column(col)));
        let cell = &term.grid()[point];

        if let Some(link) = cell.hyperlink() {
            if !is_safe_uri(link.uri()) {
                return None;
            }
            let uri = link.uri().to_owned();
            let mut start = col;
            let mut end = col;
            let line = point.line;
            while start > 0 {
                let p = Point::new(line, Column(start - 1));
                if term.grid()[p].hyperlink().as_ref().map(|l| l.uri()) == Some(uri.as_str()) {
                    start -= 1;
                } else {
                    break;
                }
            }
            while end + 1 < term.columns() {
                let p = Point::new(line, Column(end + 1));
                if term.grid()[p].hyperlink().as_ref().map(|l| l.uri()) == Some(uri.as_str()) {
                    end += 1;
                } else {
                    break;
                }
            }
            return Some(LinkInfo {
                uri,
                start_col: start,
                end_col: end,
            });
        }

        let line = point.line;
        let text = row_text(&term, line);
        let (start, end, uri) = find_url(&text)?;
        if col >= start && col <= end {
            Some(LinkInfo {
                uri,
                start_col: start,
                end_col: end,
            })
        } else {
            None
        }
    }

    pub fn search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            self.search = None;
            return;
        }

        let escaped = regex::escape(query);
        let smart_case = query.chars().any(|c| c.is_uppercase());
        let pattern = if smart_case {
            escaped
        } else {
            format!("(?i){escaped}")
        };

        let mut regex = match RegexSearch::new(&pattern) {
            Ok(regex) => regex,
            Err(_) => return,
        };

        let mut matches = Vec::new();
        {
            let term = self.term.lock();
            let top = term.topmost_line();
            let bottom = term.bottommost_line();
            let start = term.line_search_left(Point::new(top, Column(0)));
            let end = term.line_search_right(Point::new(bottom, Column(0)));
            let iter = RegexIter::new(start, end, Direction::Right, &term, &mut regex);
            for found in iter.take(5_000) {
                matches.push(found);
            }
        }

        self.search = Some(SearchState {
            matches,
            current: 0,
        });
        self.focus_match(0);
    }

    pub fn search_next(&mut self, forward: bool) -> Option<(usize, usize)> {
        let (current, total) = {
            let search = self.search.as_mut()?;
            if search.matches.is_empty() {
                return Some((0, 0));
            }
            if forward {
                search.current = (search.current + 1) % search.matches.len();
            } else if search.current == 0 {
                search.current = search.matches.len() - 1;
            } else {
                search.current -= 1;
            }
            (search.current, search.matches.len())
        };
        self.focus_match(current);
        Some((current, total))
    }

    pub fn clear_search(&mut self) {
        self.search = None;
    }

    fn focus_match(&mut self, index: usize) {
        let target = match self
            .search
            .as_ref()
            .and_then(|search| search.matches.get(index))
        {
            Some(found) => *found.start(),
            None => return,
        };

        let mut term = self.term.lock();
        let history = term.history_size() as i32;
        let screen = term.screen_lines() as i32;
        let desired = (screen / 2 - target.line.0).clamp(0, history);
        let current = term.grid().display_offset() as i32;
        if desired != current {
            term.scroll_display(Scroll::Delta(desired - current));
        }
    }

    pub fn mouse_report(
        &mut self,
        button: u8,
        pressed: bool,
        row: usize,
        col: usize,
        modifiers: egui::Modifiers,
        motion: bool,
    ) {
        let mode = *self.term.lock().mode();
        if !mode.intersects(TermMode::MOUSE_MODE) {
            return;
        }

        let mut code = button;
        if motion {
            code += 32;
        }
        if modifiers.shift {
            code += 4;
        }
        if modifiers.alt {
            code += 8;
        }
        if modifiers.ctrl {
            code += 16;
        }

        let x = col + 1;
        let y = row + 1;
        let sequence = if mode.contains(TermMode::SGR_MOUSE) {
            format!(
                "\x1b[<{};{};{}{}",
                code,
                x,
                y,
                if pressed { 'M' } else { 'm' }
            )
        } else {
            if x > 223 || y > 223 {
                return;
            }
            format!("\x1b[M{}{}{}", 32 + code, 32 + x as u8, 32 + y as u8)
        };

        let _ = self
            .sender
            .send(Msg::Input(Cow::Owned(sequence.into_bytes())));
    }

    pub fn wheel_report(&mut self, up: bool, row: usize, col: usize, modifiers: egui::Modifiers) {
        let code = if up { 64 } else { 65 };
        self.mouse_report(code, true, row, col, modifiers, false);
    }

    pub fn cwd(&self) -> Option<PathBuf> {
        if self.exited {
            return None;
        }
        std::fs::read_link(format!("/proc/{}/cwd", self.pid)).ok()
    }

    fn shell_state(&self) -> MutexGuard<'_, ShellState> {
        self.shell.lock().unwrap_or_else(|err| err.into_inner())
    }

    /// True while a shell with OSC 133 support is showing a prompt.
    pub fn at_prompt(&self) -> bool {
        self.shell_state().at_prompt
    }

    /// Cursor style used by the renderer; fish shows a bar at the prompt.
    ///
    /// The caller already holds the terminal lock while rendering, so pass the
    /// locked terminal in instead of locking it again (which would deadlock).
    pub fn cursor_style(
        &self,
        term: &Term<EventProxy>,
    ) -> alacritty_terminal::vte::ansi::CursorStyle {
        let mut style = term.cursor_style();
        if self.at_prompt() && style.shape != CursorShape::Hidden {
            style.shape = CursorShape::Beam;
        }
        style
    }

    /// Ghostty-compatible `jump_to_prompt`: negative goes up, positive down.
    pub fn jump_prompt(&self, direction: i32) {
        if let Some(target) = self.prompt_jump_target(direction) {
            let mut term = self.term.lock();
            let current = term.grid().display_offset() as i32;
            if target != current {
                term.scroll_display(Scroll::Delta(target - current));
            }
        }
    }

    fn prompt_jump_target(&self, direction: i32) -> Option<i32> {
        let term = self.term.lock();
        let history = term.history_size() as i32;
        let screen_lines = term.screen_lines() as i32;
        let current = term.grid().display_offset() as i32;
        let offsets = prompt_offsets(&self.shell_state().prompts, screen_lines, history);
        if offsets.is_empty() {
            return None;
        }
        let gap = 1;

        if direction < 0 {
            offsets
                .into_iter()
                .filter(|offset| *offset > current + gap)
                .min()
        } else {
            offsets
                .into_iter()
                .filter(|offset| *offset < current - gap)
                .max()
                .or(Some(0))
        }
    }

    /// Apply user-facing settings to a live session without restarting it.
    pub fn apply_config(&mut self, config: &crate::config::Config) {
        self.term_config.scrolling_history = config.terminal.scrollback;
        self.term_config.kitty_keyboard = true;
        self.term_config.osc52 = if config.terminal.osc52 {
            alacritty_terminal::term::Osc52::OnlyCopy
        } else {
            alacritty_terminal::term::Osc52::Disabled
        };
        self.term_config.default_cursor_style = CursorStyle {
            shape: match config.cursor.style {
                CursorStyleConfig::Block => CursorShape::Block,
                CursorStyleConfig::Beam => CursorShape::Beam,
                CursorStyleConfig::Underline => CursorShape::Underline,
            },
            blinking: config.cursor.blink,
        };
        self.term.lock().set_options(self.term_config.clone());
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Stop the reader thread. Dropping its Pty closes the master side, and
        // the kernel hangs up the child's session. Sending SIGHUP to `-pid`
        // here could signal an unrelated process group if the PID was reused
        // after the child exited.
        let _ = self.sender.send(Msg::Shutdown);
    }
}

fn viewport_to_point(display_offset: usize, point: Point<usize>) -> Point {
    alacritty_terminal::term::viewport_to_point(display_offset, point)
}

fn row_text(term: &Term<EventProxy>, line: Line) -> String {
    let mut text = String::new();
    for column in 0..term.columns() {
        let cell = &term.grid()[Point::new(line, Column(column))];
        if cell
            .flags
            .contains(alacritty_terminal::term::cell::Flags::WIDE_CHAR_SPACER)
        {
            continue;
        }
        text.push(cell.c);
    }
    text
}

/// Only open schemes that cannot directly launch local programs or files.
pub(crate) fn is_safe_uri(uri: &str) -> bool {
    let uri = uri.trim();
    if uri.is_empty() || uri.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = uri.to_ascii_lowercase();
    const PREFIXES: [&str; 3] = ["http://", "https://", "mailto:"];
    PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix) && lower.len() > prefix.len())
}

fn find_url(text: &str) -> Option<(usize, usize, String)> {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    let regex = URL_RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:https?://|mailto:)[^\s<>"'`]+"#).expect("valid URL regex")
    });

    let found = regex.find(text)?;
    let mut start = found.start();
    let mut end = found.end();
    let bytes = text.as_bytes();
    while start < end && matches!(bytes[start], b'(' | b'[' | b'{' | b'<' | b'"' | b'\'') {
        start += 1;
    }
    while end > start
        && matches!(
            bytes[end - 1],
            b')' | b']' | b'}' | b'>' | b'"' | b'\'' | b'.' | b',' | b';' | b':'
        )
    {
        end -= 1;
    }
    if end <= start {
        return None;
    }
    let uri = text[start..end].to_owned();
    let start_col = text[..start].chars().count();
    let end_col = start_col + text[start..end].chars().count().saturating_sub(1);
    Some((start_col, end_col, uri))
}

#[cfg(test)]
mod tests {
    use super::{find_url, is_safe_uri};

    #[test]
    fn only_safe_schemes_are_opened() {
        assert!(is_safe_uri("https://example.com/a"));
        assert!(is_safe_uri("HTTP://example.com"));
        assert!(is_safe_uri("mailto:user@example.com"));
        assert!(!is_safe_uri("file:///etc/passwd"));
        assert!(!is_safe_uri("ssh://host"));
        assert!(!is_safe_uri("javascript:alert(1)"));
        assert!(!is_safe_uri("https://example.com/a\nb"));
        assert!(!is_safe_uri("http://"));
    }

    #[test]
    fn url_detection_ignores_local_schemes() {
        assert_eq!(
            find_url("see file:///etc/passwd and https://example.com/x").map(|link| link.2),
            Some("https://example.com/x".to_owned())
        );
    }
}
