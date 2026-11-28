// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event as TermEvent, WindowSize};
use alacritty_terminal::vte::ansi::Rgb;
use eframe::egui::{
    self, Align, Align2, Area, Button, CentralPanel, Color32, ComboBox, Context, CornerRadius,
    Frame, Id, Key, Layout, Margin, Modifiers, Order, Rect, RichText, ScrollArea, Sense, Slider,
    Stroke, TextEdit, TopBottomPanel, Ui, Vec2, ViewportCommand,
};

use crate::config::{Config, TabBarMode};
use crate::fonts::{apply_ui_style, TerminalFonts};
use crate::terminal::view::{show_terminal, ViewAction, ViewContext, ViewState};
use crate::terminal::{is_safe_uri, Session, SessionOptions, TerminalEvent, TerminalSize};
use crate::theme::Theme;

const MAX_EVENTS_PER_FRAME: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAxis {
    /// Side by side: first pane on the left.
    Horizontal,
    /// Stacked: first pane on top.
    Vertical,
}

#[derive(Clone, Copy, Debug)]
pub enum FocusDirection {
    Left,
    Right,
    Up,
    Down,
}

pub struct Pane {
    pub session: Session,
    pub view: ViewState,
    pub title: String,
    pub custom_title: Option<String>,
    pub bell_at: f64,
}

impl Pane {
    fn display_title(&self) -> &str {
        self.custom_title.as_deref().unwrap_or(&self.title)
    }
}

#[allow(clippy::large_enum_variant)]
pub enum PaneNode {
    Leaf(Pane),
    Split {
        axis: SplitAxis,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
    /// Temporary placeholder used while a node is being moved during edits.
    Empty,
}

impl PaneNode {
    fn find_mut(&mut self, id: u64) -> Option<&mut Pane> {
        match self {
            PaneNode::Leaf(pane) => (pane.session.id == id).then_some(pane),
            PaneNode::Split { first, second, .. } => {
                first.find_mut(id).or_else(|| second.find_mut(id))
            }
            PaneNode::Empty => None,
        }
    }

    fn find(&self, id: u64) -> Option<&Pane> {
        match self {
            PaneNode::Leaf(pane) => (pane.session.id == id).then_some(pane),
            PaneNode::Split { first, second, .. } => first.find(id).or_else(|| second.find(id)),
            PaneNode::Empty => None,
        }
    }

    fn node_at(&self, path: &[bool]) -> Option<&PaneNode> {
        match self {
            PaneNode::Leaf(_) => path.is_empty().then_some(self),
            PaneNode::Split { first, second, .. } => {
                if path.is_empty() {
                    Some(self)
                } else if path[0] {
                    second.node_at(&path[1..])
                } else {
                    first.node_at(&path[1..])
                }
            }
            PaneNode::Empty => None,
        }
    }

    fn by_path_mut(&mut self, path: &[bool]) -> Option<&mut Pane> {
        match self {
            PaneNode::Leaf(pane) => path.is_empty().then_some(pane),
            PaneNode::Split { first, second, .. } => {
                if path.is_empty() {
                    None
                } else if path[0] {
                    second.by_path_mut(&path[1..])
                } else {
                    first.by_path_mut(&path[1..])
                }
            }
            PaneNode::Empty => None,
        }
    }

    fn first_leaf_path(&self) -> Vec<bool> {
        let mut path = Vec::new();
        let mut node = self;
        while let PaneNode::Split { first, .. } = node {
            path.push(false);
            node = first;
        }
        path
    }

    fn suffix_to_first_leaf(&self) -> Vec<bool> {
        let mut path = Vec::new();
        let mut node = self;
        while let PaneNode::Split { first, .. } = node {
            path.push(false);
            node = first;
        }
        path
    }

    fn count(&self) -> usize {
        match self {
            PaneNode::Leaf(_) => 1,
            PaneNode::Split { first, second, .. } => first.count() + second.count(),
            PaneNode::Empty => 0,
        }
    }

    fn for_each_mut(&mut self, f: &mut impl FnMut(&mut Pane)) {
        match self {
            PaneNode::Leaf(pane) => f(pane),
            PaneNode::Split { first, second, .. } => {
                first.for_each_mut(f);
                second.for_each_mut(f);
            }
            PaneNode::Empty => {}
        }
    }

    fn axis_at(&self, path: &[bool]) -> Option<SplitAxis> {
        match self {
            PaneNode::Split {
                axis,
                first,
                second,
                ..
            } => {
                if path.is_empty() {
                    Some(*axis)
                } else if path[0] {
                    second.axis_at(&path[1..])
                } else {
                    first.axis_at(&path[1..])
                }
            }
            _ => None,
        }
    }

    fn split_at(&mut self, path: &[bool], axis: SplitAxis, new_pane: Pane) -> bool {
        if path.is_empty() {
            let old = std::mem::replace(self, PaneNode::Empty);
            *self = PaneNode::Split {
                axis,
                ratio: 0.5,
                first: Box::new(old),
                second: Box::new(PaneNode::Leaf(new_pane)),
            };
            return true;
        }

        match self {
            PaneNode::Split { first, second, .. } => {
                let child = if path[0] { &mut **second } else { &mut **first };
                child.split_at(&path[1..], axis, new_pane)
            }
            _ => false,
        }
    }

    fn remove_at(&mut self, path: &[bool]) -> Option<Pane> {
        match self {
            PaneNode::Split { first, second, .. } => {
                if path.is_empty() {
                    return None;
                }
                if path.len() == 1 {
                    let (target, other): (&mut Box<PaneNode>, &mut Box<PaneNode>) = if path[0] {
                        (second, first)
                    } else {
                        (first, second)
                    };
                    let removed = std::mem::replace(&mut **target, PaneNode::Empty);
                    let kept = std::mem::replace(&mut **other, PaneNode::Empty);
                    let pane = match removed {
                        PaneNode::Leaf(pane) => Some(pane),
                        _ => None,
                    };
                    *self = kept;
                    pane
                } else {
                    let child = if path[0] { &mut **second } else { &mut **first };
                    child.remove_at(&path[1..])
                }
            }
            _ => None,
        }
    }
}

pub struct Tab {
    pub root: PaneNode,
    pub focused: Vec<bool>,
    pub custom_title: Option<String>,
    pub zoomed: bool,
}

impl Tab {
    fn display_title(&self) -> String {
        if let Some(title) = &self.custom_title {
            return title.clone();
        }
        self.root
            .by_path_ref(&self.focused)
            .map(Pane::display_title)
            .unwrap_or("Terminal")
            .to_owned()
    }

    fn has_bell(&self, now: f64) -> bool {
        let mut found = false;
        self.root.for_each_ref(&mut |pane| {
            if now - pane.bell_at < 1.2 {
                found = true;
            }
        });
        found
    }
}

impl PaneNode {
    fn by_path_ref(&self, path: &[bool]) -> Option<&Pane> {
        match self {
            PaneNode::Leaf(pane) => path.is_empty().then_some(pane),
            PaneNode::Split { first, second, .. } => {
                if path.is_empty() {
                    None
                } else if path[0] {
                    second.by_path_ref(&path[1..])
                } else {
                    first.by_path_ref(&path[1..])
                }
            }
            PaneNode::Empty => None,
        }
    }

    fn for_each_ref(&self, f: &mut impl FnMut(&Pane)) {
        match self {
            PaneNode::Leaf(pane) => f(pane),
            PaneNode::Split { first, second, .. } => {
                first.for_each_ref(f);
                second.for_each_ref(f);
            }
            PaneNode::Empty => {}
        }
    }
}

pub struct AppOptions {
    pub config: Config,
    pub config_path: PathBuf,
    pub config_warning: Option<String>,
    pub cwd: Option<PathBuf>,
    pub command: Option<(String, Vec<String>)>,
    pub title: Option<String>,
    pub theme: Option<String>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
enum Action {
    NewTab,
    SelectTab(usize),
    NextTab,
    PrevTab,
    CloseTab(usize),
    Split(SplitAxis),
    ClosePane(Option<Vec<bool>>),
    FocusPane(Vec<bool>),
    FocusDir(FocusDirection),
    ToggleZoom,
    Copy(String),
    CopySelection,
    Paste,
    SelectAll,
    OpenSearch,
    CloseSearch,
    SearchNext(bool),
    JumpPrompt(i32),
    OpenPalette,
    OpenSettings,
    CloseSettings,
    OpenAbout,
    Rename(usize),
    RenameApply(usize, String),
    SetTheme(String),
    ReloadConfig,
    ApplyConfig(Config),
    SaveConfig,
    SetFontSize(f32),
    ResetFont,
    ToggleFullscreen,
    Quit,
    OpenUrl(String),
}

struct SearchUi {
    open: bool,
    query: String,
    target: Option<u64>,
    focus: bool,
}

struct PaletteUi {
    open: bool,
    query: String,
    filter: String,
    selected: usize,
    focus: bool,
}

struct SettingsState {
    draft: Config,
}

struct RenameState {
    tab: usize,
    text: String,
}

struct Toast {
    text: String,
    until: f64,
}

pub struct RusttyApp {
    ctx: Context,
    config: Config,
    config_path: PathBuf,
    theme: Theme,
    fonts: TerminalFonts,
    event_tx: Sender<TerminalEvent>,
    event_rx: Receiver<TerminalEvent>,
    tabs: Vec<Tab>,
    active_tab: usize,
    next_id: u64,
    initial_cwd: Option<PathBuf>,
    pending_command: Option<(String, Vec<String>)>,
    search: SearchUi,
    palette: PaletteUi,
    settings: Option<SettingsState>,
    about: bool,
    rename: Option<RenameState>,
    toast: Option<Toast>,
    startup: Instant,
    fullscreen: bool,
    window_title: String,
}

impl RusttyApp {
    pub fn new(ctx: &Context, options: AppOptions) -> Self {
        let mut config = options.config;
        if let Some(theme) = options.theme {
            config.appearance.theme = theme;
        }
        config.validate();

        let (theme, _warning) = Theme::from_config(&config);
        let theme = theme.with_opacity(config.appearance.opacity);
        let fonts = TerminalFonts::load(ctx, &config);
        apply_ui_style(ctx, &theme);
        let (event_tx, event_rx) = std::sync::mpsc::channel();

        let mut app = Self {
            ctx: ctx.clone(),
            config,
            config_path: options.config_path,
            theme,
            fonts,
            event_tx,
            event_rx,
            tabs: Vec::new(),
            active_tab: 0,
            next_id: 1,
            initial_cwd: options.cwd,
            pending_command: options.command,
            search: SearchUi {
                open: false,
                query: String::new(),
                target: None,
                focus: false,
            },
            palette: PaletteUi {
                open: false,
                query: String::new(),
                filter: String::new(),
                selected: 0,
                focus: false,
            },
            settings: None,
            about: false,
            rename: None,
            toast: options
                .config_warning
                .map(|text| Toast { text, until: 4.0 }),
            startup: Instant::now(),
            fullscreen: false,
            window_title: String::new(),
        };

        if let Err(err) = app.new_tab(options.title) {
            app.toast = Some(Toast {
                text: err,
                until: 6.0,
            });
        }
        app
    }

    fn now(&self) -> f64 {
        self.startup.elapsed().as_secs_f64()
    }

    fn create_pane(
        &mut self,
        cwd: Option<PathBuf>,
        command: Option<(String, Vec<String>)>,
    ) -> Result<Pane, String> {
        let mut options = SessionOptions::from_config(&self.config);
        options.cwd = cwd;
        if let Some((program, args)) = command {
            options.shell = program;
            options.args = args;
        }

        let id = self.next_id;
        self.next_id += 1;
        let session = Session::new(
            id,
            options,
            TerminalSize::default(),
            self.event_tx.clone(),
            self.ctx.clone(),
        )
        .map_err(|err| format!("Failed to start shell: {err}"))?;

        Ok(Pane {
            session,
            view: ViewState::default(),
            title: "Terminal".to_owned(),
            custom_title: None,
            bell_at: -10.0,
        })
    }

    fn new_tab(&mut self, title: Option<String>) -> Result<(), String> {
        let cwd = self
            .active_pane()
            .and_then(|pane| pane.session.cwd())
            .or_else(|| self.initial_cwd.clone());
        let command = self.pending_command.take();
        let pane = self.create_pane(cwd, command)?;
        self.tabs.push(Tab {
            root: PaneNode::Leaf(pane),
            focused: Vec::new(),
            custom_title: title,
            zoomed: false,
        });
        self.active_tab = self.tabs.len() - 1;
        Ok(())
    }

    fn active_pane(&self) -> Option<&Pane> {
        self.tabs
            .get(self.active_tab)?
            .root
            .by_path_ref(&self.tabs[self.active_tab].focused)
    }

    fn active_pane_mut(&mut self) -> Option<&mut Pane> {
        let focused = self.tabs.get(self.active_tab)?.focused.clone();
        self.tabs
            .get_mut(self.active_tab)?
            .root
            .by_path_mut(&focused)
    }

    fn terminal_input_blocked(&self) -> bool {
        self.search.open
            || self.palette.open
            || self.settings.is_some()
            || self.about
            || self.rename.is_some()
    }

    fn split_active(&mut self, axis: SplitAxis) -> Result<(), String> {
        let cwd = self
            .active_pane()
            .and_then(|pane| pane.session.cwd())
            .or_else(|| self.initial_cwd.clone());
        let pane = self.create_pane(cwd, None)?;

        let tab = &mut self.tabs[self.active_tab];
        let mut path = tab.focused.clone();
        if tab.root.split_at(&path, axis, pane) {
            path.push(true);
            tab.focused = path;
            tab.zoomed = false;
        }
        Ok(())
    }

    fn close_pane(&mut self, path: Option<Vec<bool>>) {
        let index = self.active_tab;
        if self
            .tabs
            .get(index)
            .map(|tab| tab.root.count())
            .unwrap_or(0)
            <= 1
        {
            self.close_tab(index);
            return;
        }

        let path = path.unwrap_or_else(|| self.tabs[index].focused.clone());
        drop(self.tabs[index].root.remove_at(&path));
        let tab = &mut self.tabs[index];
        if tab.root.by_path_ref(&tab.focused).is_none() {
            tab.focused = tab.root.first_leaf_path();
        }
        tab.zoomed = false;
    }

    fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            self.active_tab = self.active_tab.min(self.tabs.len() - 1);
        }
    }

    fn pane_path_of(&self, id: u64) -> Option<(usize, Vec<bool>)> {
        for (tab_index, tab) in self.tabs.iter().enumerate() {
            let mut path = Vec::new();
            if find_path(&tab.root, id, &mut path) {
                return Some((tab_index, path));
            }
        }
        None
    }

    fn focus_direction(&mut self, direction: FocusDirection) {
        let tab = &mut self.tabs[self.active_tab];
        let path = tab.focused.clone();
        for depth in (0..path.len()).rev() {
            let axis = match tab.root.axis_at(&path[..depth]) {
                Some(axis) => axis,
                None => continue,
            };
            let side = path[depth];
            let correct_axis = matches!(
                (axis, direction),
                (
                    SplitAxis::Horizontal,
                    FocusDirection::Left | FocusDirection::Right
                ) | (
                    SplitAxis::Vertical,
                    FocusDirection::Up | FocusDirection::Down
                )
            );
            let needs_first = matches!(direction, FocusDirection::Left | FocusDirection::Up);
            if !correct_axis || side != !needs_first {
                continue;
            }

            let mut target = path[..depth].to_vec();
            target.push(!side);
            if let Some(node) = tab.root.node_at(&target) {
                target.extend(node.suffix_to_first_leaf());
            }
            tab.focused = target;
            return;
        }
    }

    fn apply_config(&mut self, config: Config) {
        let mut config = config;
        config.validate();
        self.config = config;
        let opacity = self.config.appearance.opacity;
        let (theme, warning) = Theme::from_config(&self.config);
        self.theme = theme.with_opacity(opacity);
        self.fonts = TerminalFonts::load(&self.ctx, &self.config);
        self.fonts.set_line_height(self.config.font.line_height);
        apply_ui_style(&self.ctx, &self.theme);
        self.ctx.send_viewport_cmd(ViewportCommand::Transparent(
            self.config.appearance.opacity < 1.0,
        ));

        let config = &self.config;
        for tab in &mut self.tabs {
            tab.root
                .for_each_mut(&mut |pane| pane.session.apply_config(config));
        }
        if let Some(message) = warning {
            self.push_toast(message, 4.0);
        }
    }

    fn push_toast(&mut self, text: impl Into<String>, seconds: f64) {
        let until = self.now() + seconds;
        self.toast = Some(Toast {
            text: text.into(),
            until,
        });
    }

    fn handle_terminal_events(&mut self, ctx: &Context, now: f64, actions: &mut Vec<Action>) {
        for _ in 0..MAX_EVENTS_PER_FRAME {
            let event = match self.event_rx.try_recv() {
                Ok(event) => event,
                Err(_) => break,
            };

            let is_exit = matches!(&event.event, TermEvent::Exit);
            match event.event {
                TermEvent::Title(title) => {
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        if pane.custom_title.is_none() {
                            pane.title = title;
                        }
                    }
                }
                TermEvent::ResetTitle => {
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        if pane.custom_title.is_none() {
                            pane.title = "Terminal".to_owned();
                        }
                    }
                }
                TermEvent::ClipboardStore(_, text) => {
                    ctx.copy_text(text);
                }
                TermEvent::ClipboardLoad(_, formatter) => {
                    let text = read_clipboard().unwrap_or_default();
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        pane.session.write(formatter(&text).into_bytes());
                    }
                }
                TermEvent::ColorRequest(index, formatter) => {
                    let color = self.theme.color_index(index);
                    let response = formatter(Rgb {
                        r: color.r(),
                        g: color.g(),
                        b: color.b(),
                    });
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        pane.session.write(response.into_bytes());
                    }
                }
                TermEvent::PtyWrite(text) => {
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        pane.session.write(text.into_bytes());
                    }
                }
                TermEvent::TextAreaSizeRequest(formatter) => {
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        let size: WindowSize = pane.session.size.into();
                        let response = formatter(size);
                        pane.session.write(response.into_bytes());
                    }
                }
                TermEvent::Bell => {
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        pane.bell_at = now;
                    }
                    ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                        egui::UserAttentionType::Informational,
                    ));
                }
                TermEvent::Exit | TermEvent::ChildExit(_) => {
                    let close = is_exit && self.config.terminal.close_on_exit;
                    if let Some(pane) = find_pane_mut(&mut self.tabs, event.id) {
                        pane.session.exited = true;
                        pane.title = "Exited".to_owned();
                    }
                    if close {
                        let path = self.pane_path_of(event.id).map(|(_, path)| path);
                        actions.push(Action::ClosePane(path));
                    }
                }
                TermEvent::Wakeup
                | TermEvent::MouseCursorDirty
                | TermEvent::CursorBlinkingChange => {}
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let cs = Modifiers::CTRL | Modifiers::SHIFT;

        // egui uses Tab for its own focus navigation and hides the key press
        // from the terminal view. Forward it to the focused pane first.
        let tab_modifiers: Vec<Modifiers> = ctx.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } => Some(*modifiers),
                    _ => None,
                })
                .collect()
        });
        if !tab_modifiers.is_empty() && !self.terminal_input_blocked() {
            for modifiers in tab_modifiers {
                let bytes = if modifiers.shift {
                    b"\x1b[Z".to_vec()
                } else if modifiers.alt {
                    b"\x1b\t".to_vec()
                } else {
                    vec![b'\t']
                };
                if let Some(pane) = self.active_pane_mut() {
                    pane.session.write(bytes);
                }
            }
            ctx.input_mut(|input| {
                input.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Key {
                            key: Key::Tab,
                            pressed: true,
                            ..
                        }
                    )
                });
            });
        }

        ctx.input_mut(|input| {
            if input.consume_key(cs, Key::T) {
                actions.push(Action::NewTab);
            }
            if input.consume_key(cs, Key::D) {
                actions.push(Action::Split(SplitAxis::Horizontal));
            }
            if input.consume_key(cs, Key::E) {
                actions.push(Action::Split(SplitAxis::Vertical));
            }
            if input.consume_key(cs, Key::W) {
                actions.push(Action::ClosePane(None));
            }
            if input.consume_key(cs, Key::Q) {
                actions.push(Action::Quit);
            }
            if input.consume_key(cs, Key::F) {
                actions.push(Action::OpenSearch);
            }
            if input.consume_key(cs, Key::P) {
                actions.push(Action::OpenPalette);
            }
            if input.consume_key(cs, Key::A) {
                actions.push(Action::SelectAll);
            }
            if input.consume_key(cs, Key::V) {
                actions.push(Action::Paste);
            }
            if input.consume_key(cs, Key::C) {
                if let Some(text) = self
                    .active_pane()
                    .and_then(|pane| pane.session.selection_text())
                {
                    actions.push(Action::Copy(text));
                }
            }
            if input.consume_key(cs, Key::Z) {
                actions.push(Action::ToggleZoom);
            }
            if input.consume_key(cs, Key::R) {
                actions.push(Action::ReloadConfig);
            }
            if input.consume_key(cs, Key::Comma) {
                actions.push(Action::OpenSettings);
            }
            if input.consume_key(cs, Key::Plus) || input.consume_key(cs, Key::Equals) {
                actions.push(Action::SetFontSize((self.config.font.size + 1.0).min(40.0)));
            }
            if input.consume_key(cs, Key::Minus) {
                actions.push(Action::SetFontSize((self.config.font.size - 1.0).max(7.0)));
            }
            if input.consume_key(cs, Key::Num0) {
                actions.push(Action::ResetFont);
            }
            if input.consume_key(cs, Key::ArrowLeft) {
                actions.push(Action::FocusDir(FocusDirection::Left));
            }
            if input.consume_key(cs, Key::ArrowRight) {
                actions.push(Action::FocusDir(FocusDirection::Right));
            }
            if input.consume_key(cs, Key::ArrowUp) {
                actions.push(Action::FocusDir(FocusDirection::Up));
            }
            if input.consume_key(cs, Key::ArrowDown) {
                actions.push(Action::FocusDir(FocusDirection::Down));
            }
            if input.consume_key(Modifiers::CTRL, Key::PageUp) {
                actions.push(Action::PrevTab);
            }
            if input.consume_key(Modifiers::CTRL, Key::PageDown) {
                actions.push(Action::NextTab);
            }
            if input.consume_key(cs, Key::PageUp) {
                actions.push(Action::JumpPrompt(-1));
            }
            if input.consume_key(cs, Key::PageDown) {
                actions.push(Action::JumpPrompt(1));
            }
            for (index, key) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ]
            .into_iter()
            .enumerate()
            {
                if input.consume_key(Modifiers::ALT, key) && index < self.tabs.len() {
                    actions.push(Action::SelectTab(index));
                }
            }
            if input.consume_key(Modifiers::NONE, Key::F11) {
                actions.push(Action::ToggleFullscreen);
            }
        });
    }

    fn process_actions(&mut self, ctx: &Context, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::NewTab => {
                    if let Err(err) = self.new_tab(None) {
                        self.push_toast(err, 5.0);
                    }
                }
                Action::SelectTab(index) => {
                    if index < self.tabs.len() {
                        self.active_tab = index;
                    }
                }
                Action::NextTab => {
                    if !self.tabs.is_empty() {
                        self.active_tab = (self.active_tab + 1) % self.tabs.len();
                    }
                }
                Action::PrevTab => {
                    if !self.tabs.is_empty() {
                        self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
                    }
                }
                Action::CloseTab(index) => self.close_tab(index),
                Action::Split(axis) => {
                    if let Err(err) = self.split_active(axis) {
                        self.push_toast(err, 5.0);
                    }
                }
                Action::ClosePane(path) => self.close_pane(path),
                Action::FocusPane(path) => {
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        if tab.root.by_path_ref(&path).is_some() {
                            tab.focused = path;
                        }
                    }
                }
                Action::FocusDir(direction) => self.focus_direction(direction),
                Action::ToggleZoom => {
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        tab.zoomed = !tab.zoomed;
                        if tab.root.by_path_ref(&tab.focused).is_none() {
                            tab.focused = tab.root.first_leaf_path();
                        }
                    }
                }
                Action::Copy(text) => {
                    ctx.copy_text(text);
                }
                Action::CopySelection => {
                    let text = self
                        .tabs
                        .get_mut(self.active_tab)
                        .and_then(|tab| tab.root.by_path_mut(&tab.focused))
                        .and_then(|pane| pane.session.selection_text());
                    match text {
                        Some(text) if !text.is_empty() => ctx.copy_text(text),
                        _ => self.push_toast("Nothing to copy", 2.0),
                    }
                }
                Action::Paste => match read_clipboard() {
                    Some(text) => {
                        if let Some(pane) = self
                            .tabs
                            .get_mut(self.active_tab)
                            .and_then(|tab| tab.root.by_path_mut(&tab.focused))
                        {
                            pane.session.paste(&text);
                        }
                    }
                    None => self.push_toast("Clipboard is empty or unavailable", 3.0),
                },
                Action::SelectAll => {
                    if let Some(pane) = self
                        .tabs
                        .get_mut(self.active_tab)
                        .and_then(|tab| tab.root.by_path_mut(&tab.focused))
                    {
                        pane.session.select_all();
                    }
                }
                Action::OpenSearch => {
                    if let Some(pane) = self.active_pane() {
                        self.search.target = Some(pane.session.id);
                    }
                    self.search.open = true;
                    self.search.focus = true;
                    self.palette.open = false;
                    if !self.search.query.is_empty() {
                        if let Some(id) = self.search.target {
                            if let Some(pane) = find_pane_mut(&mut self.tabs, id) {
                                pane.session.search(&self.search.query.clone());
                            }
                        }
                    }
                }
                Action::CloseSearch => {
                    self.search.open = false;
                    if let Some(id) = self.search.target.take() {
                        if let Some(pane) = find_pane_mut(&mut self.tabs, id) {
                            pane.session.clear_search();
                        }
                    }
                }
                Action::SearchNext(forward) => {
                    if let Some(id) = self.search.target {
                        if let Some(pane) = find_pane_mut(&mut self.tabs, id) {
                            pane.session.search_next(forward);
                        }
                    }
                }
                Action::JumpPrompt(direction) => {
                    if let Some(pane) = self.active_pane() {
                        pane.session.jump_prompt(direction);
                    }
                }
                Action::OpenPalette => {
                    self.palette.open = true;
                    self.palette.query.clear();
                    self.palette.filter.clear();
                    self.palette.selected = 0;
                    self.palette.focus = true;
                    self.search.open = false;
                }
                Action::OpenSettings => {
                    self.settings = Some(SettingsState {
                        draft: self.config.clone(),
                    });
                }
                Action::CloseSettings => self.settings = None,
                Action::OpenAbout => self.about = true,
                Action::Rename(index) => {
                    if let Some(tab) = self.tabs.get(index) {
                        self.rename = Some(RenameState {
                            tab: index,
                            text: tab.display_title(),
                        });
                    }
                }
                Action::RenameApply(index, text) => {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        let text = text.trim().to_owned();
                        tab.custom_title = (!text.is_empty()).then_some(text);
                    }
                    self.rename = None;
                }
                Action::SetTheme(name) => {
                    self.config.appearance.theme = name.clone();
                    let opacity = self.config.appearance.opacity;
                    let (theme, warning) = Theme::from_config(&self.config);
                    self.theme = theme.with_opacity(opacity);
                    apply_ui_style(ctx, &self.theme);
                    match warning {
                        Some(message) => self.push_toast(message, 4.0),
                        None => self.push_toast(format!("Theme: {name}"), 2.0),
                    }
                }
                Action::ReloadConfig => match Config::load(Some(&self.config_path)) {
                    Ok((config, _, warning)) => {
                        self.apply_config(config);
                        match warning {
                            Some(message) => self.push_toast(message, 5.0),
                            None => self.push_toast("Configuration reloaded", 2.0),
                        }
                    }
                    Err(err) => self.push_toast(format!("Reload failed: {err}"), 5.0),
                },
                Action::ApplyConfig(config) => {
                    self.apply_config(config);
                    self.push_toast("Settings applied", 2.0);
                }
                Action::SaveConfig => match self.config.save(&self.config_path) {
                    Ok(()) => self.push_toast("Configuration saved", 2.0),
                    Err(err) => self.push_toast(format!("Save failed: {err}"), 5.0),
                },
                Action::SetFontSize(size) => {
                    self.config.font.size = size.clamp(7.0, 40.0);
                    self.fonts.set_size(self.config.font.size);
                }
                Action::ResetFont => {
                    self.config.font.size = 13.0;
                    self.fonts.set_size(13.0);
                }
                Action::ToggleFullscreen => {
                    self.fullscreen = !self.fullscreen;
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
                }
                Action::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
                Action::OpenUrl(uri) => {
                    let uri = uri.trim();
                    if !is_safe_uri(uri) {
                        self.push_toast("Blocked unsafe link scheme", 4.0);
                    } else if let Err(err) = open::that(uri) {
                        self.push_toast(format!("Could not open link: {err}"), 4.0);
                    }
                }
            }
        }
    }
}

impl eframe::App for RusttyApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let now = self.now();
        let mut actions = Vec::with_capacity(8);

        self.handle_terminal_events(ctx, now, &mut actions);
        self.handle_shortcuts(ctx, &mut actions);

        let input_blocked = self.terminal_input_blocked();

        let theme = &self.theme;
        let fonts = &self.fonts;
        let config = &self.config;
        let show_tab_bar = config.appearance.tab_bar.visible(self.tabs.len());
        let tabs = &mut self.tabs;
        let active_tab = self.active_tab;
        let theme_names: Vec<String> = Theme::names().into_iter().map(str::to_owned).collect();
        let actions_ref = &mut actions;

        if show_tab_bar {
            TopBottomPanel::top("rustty-tab-bar")
                .frame(
                    Frame::NONE
                        .fill(theme.ui_panel)
                        .inner_margin(Margin::symmetric(8, 5)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("Rustty")
                                    .color(theme.accent)
                                    .strong()
                                    .size(13.0),
                            )
                            .selectable(false),
                        );
                        ui.add_space(6.0);

                        for (index, tab) in tabs.iter().enumerate() {
                            let selected = index == active_tab;
                            let mut label = truncate(&tab.display_title(), 28);
                            if tab.has_bell(now) {
                                label.insert_str(0, "● ");
                            }
                            let button = ui.add(
                                Button::new(
                                    RichText::new(label)
                                        .color(if selected {
                                            theme.ui_text()
                                        } else {
                                            theme.ui_muted
                                        })
                                        .font(fonts.ui_font(12.0)),
                                )
                                .fill(if selected {
                                    theme.ui_active
                                } else {
                                    theme.ui_panel
                                })
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(64.0, 24.0)),
                            );
                            if button.clicked() {
                                actions_ref.push(Action::SelectTab(index));
                            }
                            if button.middle_clicked() {
                                actions_ref.push(Action::CloseTab(index));
                            }
                            if button.double_clicked() {
                                actions_ref.push(Action::Rename(index));
                            }
                            let close = ui.add(
                                Button::new(RichText::new("×").size(13.0))
                                    .frame(false)
                                    .small(),
                            );
                            if close.clicked() {
                                actions_ref.push(Action::CloseTab(index));
                            }
                        }

                        if ui.add(Button::new("+").frame(false).small()).clicked() {
                            actions_ref.push(Action::NewTab);
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.menu_button(RichText::new("☰").size(16.0), |ui| {
                                menu_item(
                                    ui,
                                    "New tab",
                                    "Ctrl+Shift+T",
                                    actions_ref,
                                    Action::NewTab,
                                );
                                menu_item(
                                    ui,
                                    "Split right",
                                    "Ctrl+Shift+D",
                                    actions_ref,
                                    Action::Split(SplitAxis::Horizontal),
                                );
                                menu_item(
                                    ui,
                                    "Split down",
                                    "Ctrl+Shift+E",
                                    actions_ref,
                                    Action::Split(SplitAxis::Vertical),
                                );
                                menu_item(
                                    ui,
                                    "Toggle zoom",
                                    "Ctrl+Shift+Z",
                                    actions_ref,
                                    Action::ToggleZoom,
                                );
                                ui.separator();
                                menu_item(
                                    ui,
                                    "Copy",
                                    "Ctrl+Shift+C",
                                    actions_ref,
                                    Action::CopySelection,
                                );
                                menu_item(ui, "Paste", "Ctrl+Shift+V", actions_ref, Action::Paste);
                                menu_item(
                                    ui,
                                    "Select all",
                                    "Ctrl+Shift+A",
                                    actions_ref,
                                    Action::SelectAll,
                                );
                                menu_item(
                                    ui,
                                    "Search",
                                    "Ctrl+Shift+F",
                                    actions_ref,
                                    Action::OpenSearch,
                                );
                                menu_item(
                                    ui,
                                    "Previous prompt",
                                    "Ctrl+Shift+PageUp",
                                    actions_ref,
                                    Action::JumpPrompt(-1),
                                );
                                menu_item(
                                    ui,
                                    "Next prompt",
                                    "Ctrl+Shift+PageDown",
                                    actions_ref,
                                    Action::JumpPrompt(1),
                                );
                                menu_item(
                                    ui,
                                    "Command palette",
                                    "Ctrl+Shift+P",
                                    actions_ref,
                                    Action::OpenPalette,
                                );
                                ui.separator();
                                ui.menu_button("Theme", |ui| {
                                    for name in &theme_names {
                                        let checked = *name == config.appearance.theme;
                                        let text = if checked {
                                            format!("✓ {name}")
                                        } else {
                                            format!("  {name}")
                                        };
                                        if ui.button(text).clicked() {
                                            actions_ref.push(Action::SetTheme(name.clone()));
                                            ui.close_menu();
                                        }
                                    }
                                });
                                menu_item(
                                    ui,
                                    "Increase font size",
                                    "Ctrl+Shift++",
                                    actions_ref,
                                    Action::SetFontSize((config.font.size + 1.0).min(40.0)),
                                );
                                menu_item(
                                    ui,
                                    "Decrease font size",
                                    "Ctrl+Shift+-",
                                    actions_ref,
                                    Action::SetFontSize((config.font.size - 1.0).max(7.0)),
                                );
                                menu_item(
                                    ui,
                                    "Reset font size",
                                    "Ctrl+Shift+0",
                                    actions_ref,
                                    Action::ResetFont,
                                );
                                ui.separator();
                                menu_item(
                                    ui,
                                    "Settings",
                                    "Ctrl+Shift+,",
                                    actions_ref,
                                    Action::OpenSettings,
                                );
                                menu_item(
                                    ui,
                                    "Reload config",
                                    "Ctrl+Shift+R",
                                    actions_ref,
                                    Action::ReloadConfig,
                                );
                                menu_item(ui, "About", "", actions_ref, Action::OpenAbout);
                                menu_item(ui, "Quit", "Ctrl+Shift+Q", actions_ref, Action::Quit);
                            });
                        });
                    });
                });
        }

        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            if tabs.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.34).max(40.0));
                    ui.add(
                        egui::Label::new(
                            RichText::new("Rustty")
                                .size(38.0)
                                .color(theme.accent)
                                .strong(),
                        )
                        .selectable(false),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("A small, Ghostty-inspired terminal written in Rust")
                            .color(theme.ui_muted),
                    );
                    ui.add_space(20.0);
                    let button = ui.add(
                        Button::new("New terminal")
                            .fill(theme.accent)
                            .min_size(Vec2::new(140.0, 34.0)),
                    );
                    if button.clicked() {
                        actions_ref.push(Action::NewTab);
                    }
                });
            } else {
                let tab = &mut tabs[active_tab];
                render_tab(
                    ui,
                    tab,
                    theme,
                    fonts,
                    config,
                    input_blocked,
                    now,
                    actions_ref,
                );
            }
        });

        self.show_search(ctx, &mut actions);
        self.show_palette(ctx, &mut actions);
        self.show_settings(ctx, &mut actions);
        self.show_about(ctx);
        self.show_rename(ctx, &mut actions);

        self.process_actions(ctx, actions);

        let title = match self.tabs.get(self.active_tab) {
            Some(tab) => format!("{} — Rustty", tab.display_title()),
            None => "Rustty".to_owned(),
        };
        if title != self.window_title {
            self.window_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }

        if self
            .toast
            .as_ref()
            .map(|toast| now < toast.until)
            .unwrap_or(false)
        {
            let toast = self.toast.as_ref().unwrap();
            let toast_theme = &self.theme;
            let toast_fonts = &self.fonts;
            let alpha = ((toast.until - now).min(0.6) / 0.6 * 255.0) as u8;
            Area::new(Id::new("rustty-toast"))
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -22.0))
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(egui::Color32::from_rgba_unmultiplied(
                            toast_theme.ui_panel.r(),
                            toast_theme.ui_panel.g(),
                            toast_theme.ui_panel.b(),
                            alpha,
                        ))
                        .stroke(Stroke::new(1.0_f32, toast_theme.ui_border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&toast.text)
                                    .font(toast_fonts.ui_font(12.0))
                                    .color(toast_theme.ui_text()),
                            );
                        });
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        } else {
            self.toast = None;
        }
    }

    fn raw_input_hook(&mut self, _ctx: &Context, raw_input: &mut egui::RawInput) {
        // eframe refreshes this from GL every frame, so cap it in the hook.
        // A smaller atlas keeps both the CPU image and the GPU upload modest.
        raw_input.max_texture_side = Some(raw_input.max_texture_side.unwrap_or(2048).min(2048));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.config.appearance.opacity < 1.0 {
            return [0.0, 0.0, 0.0, 0.0];
        }
        let color = self.theme.background;
        [
            color.r() as f32 / 255.0,
            color.g() as f32 / 255.0,
            color.b() as f32 / 255.0,
            1.0,
        ]
    }
}

impl RusttyApp {
    fn show_search(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        if !self.search.open {
            return;
        }

        let counts = self
            .search
            .target
            .and_then(|id| find_pane(&self.tabs, id))
            .and_then(|pane| pane.session.search.as_ref())
            .map(|search| (search.matches.len(), search.current.saturating_add(1)))
            .unwrap_or((0, 0));

        let mut changed = false;
        let mut close = false;
        let mut direction = None;
        let theme = &self.theme;
        let fonts = &self.fonts;

        Area::new(Id::new("rustty-search-bar"))
            .anchor(Align2::RIGHT_TOP, Vec2::new(-14.0, 46.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(theme.ui_panel)
                    .stroke(Stroke::new(1.0_f32, theme.ui_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let field = ui.add(
                                TextEdit::singleline(&mut self.search.query)
                                    .desired_width(220.0)
                                    .hint_text("Search terminal…")
                                    .font(fonts.ui_mono(12.0)),
                            );
                            if self.search.focus {
                                field.request_focus();
                                self.search.focus = false;
                            }
                            if field.changed() {
                                changed = true;
                            }
                            ui.label(
                                RichText::new(format!("{}/{}", counts.1, counts.0))
                                    .color(theme.ui_muted)
                                    .font(fonts.ui_mono(11.0)),
                            );
                            if ui.button("◀").clicked() {
                                direction = Some(false);
                            }
                            if ui.button("▶").clicked() {
                                direction = Some(true);
                            }
                            if ui.add(Button::new("×").frame(false).small()).clicked() {
                                close = true;
                            }
                        });
                    });
            });

        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            close = true;
        }
        if ctx.input(|input| input.key_pressed(Key::Enter)) {
            direction = Some(!ctx.input(|input| input.modifiers.shift));
        }

        if changed {
            if let Some(id) = self.search.target {
                let query = self.search.query.clone();
                if let Some(pane) = find_pane_mut(&mut self.tabs, id) {
                    pane.session.search(&query);
                }
            }
        }
        if let Some(forward) = direction {
            actions.push(Action::SearchNext(forward));
        }
        if close {
            actions.push(Action::CloseSearch);
        }
    }

    fn show_palette(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        if !self.palette.open {
            return;
        }

        let commands = palette_commands();
        let query = self.palette.filter.to_lowercase();
        let matches: Vec<usize> = commands
            .iter()
            .enumerate()
            .filter(|(_, command)| command.0.to_lowercase().contains(&query))
            .map(|(index, _)| index)
            .collect();
        if self.palette.selected >= matches.len() {
            self.palette.selected = 0;
        }

        let mut execute = false;
        let mut close = false;
        let theme = &self.theme;
        let fonts = &self.fonts;
        let selected = self.palette.selected;
        let commands_ref = &commands;
        let matches_ref = &matches;

        Area::new(Id::new("rustty-palette"))
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 62.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(theme.ui_panel)
                    .stroke(Stroke::new(1.0_f32, theme.ui_border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(430.0);
                        let field = ui.add(
                            TextEdit::singleline(&mut self.palette.query)
                                .desired_width(410.0)
                                .hint_text("Type a command… Tab completes")
                                .font(fonts.ui_font(13.0)),
                        );
                        if self.palette.focus {
                            field.request_focus();
                            self.palette.focus = false;
                        }
                        if field.changed() {
                            self.palette.filter = self.palette.query.clone();
                            self.palette.selected = 0;
                        }
                        ui.add_space(4.0);
                        ui.separator();
                        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for (row, index) in matches_ref.iter().take(20).enumerate() {
                                let command = &commands_ref[*index];
                                let label = if command.1.is_empty() {
                                    command.0.clone()
                                } else {
                                    format!("{}\t{}", command.0, command.1)
                                };
                                let active = row == selected;
                                let button = ui.add(
                                    Button::new(
                                        RichText::new(label).font(fonts.ui_font(12.5)).color(
                                            if active {
                                                theme.accent
                                            } else {
                                                theme.foreground
                                            },
                                        ),
                                    )
                                    .frame(false)
                                    .fill(if active {
                                        theme.ui_active
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .min_size(Vec2::new(410.0, 22.0)),
                                );
                                if button.clicked() {
                                    actions.push(command.2.clone());
                                    execute = true;
                                }
                                if active {
                                    button.scroll_to_me(None);
                                }
                            }
                        });
                    });
            });

        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            close = true;
        }
        if ctx.input(|input| input.key_pressed(Key::ArrowDown)) && !matches.is_empty() {
            self.palette.selected = (selected + 1) % matches.len();
        }
        if ctx.input(|input| input.key_pressed(Key::ArrowUp)) && !matches.is_empty() {
            self.palette.selected = (selected + matches.len() - 1) % matches.len();
        }
        if ctx.input(|input| input.key_pressed(Key::Tab)) && !matches.is_empty() {
            let current = matches[selected.min(matches.len() - 1)];
            let next = if self
                .palette
                .query
                .eq_ignore_ascii_case(&commands[current].0)
            {
                matches[(selected + 1) % matches.len()]
            } else {
                current
            };
            self.palette.query = commands[next].0.clone();
            self.palette.selected = matches.iter().position(|&index| index == next).unwrap_or(0);
            self.palette.focus = true;
        }
        if ctx.input(|input| input.key_pressed(Key::Enter)) && !matches.is_empty() {
            actions.push(commands[matches[self.palette.selected]].2.clone());
            execute = true;
        }

        if execute || close {
            self.palette.open = false;
            self.palette.query.clear();
            self.palette.filter.clear();
        }
    }

    fn show_settings(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let Some(settings) = self.settings.as_mut() else {
            return;
        };

        let mut apply = false;
        let mut save = false;
        let mut reset = false;
        let theme = &self.theme;
        let fonts = &self.fonts;
        let theme_names: Vec<String> = Theme::names().into_iter().map(str::to_owned).collect();

        let response = egui::Modal::new(Id::new("rustty-settings"))
            .backdrop_color(theme.ui_shadow)
            .frame(
                Frame::NONE
                    .fill(theme.ui_panel)
                    .stroke(Stroke::new(1.0_f32, theme.ui_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                ui.set_width(500.0);
                ui.heading(
                    RichText::new("Settings")
                        .size(18.0)
                        .color(theme.accent)
                        .strong(),
                );
                ui.add_space(4.0);
                ui.separator();

                ScrollArea::vertical()
                    .max_height(430.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Appearance").strong());
                        ComboBox::from_label("Theme")
                            .selected_text(settings.draft.appearance.theme.clone())
                            .show_ui(ui, |ui| {
                                for name in &theme_names {
                                    ui.selectable_value(
                                        &mut settings.draft.appearance.theme,
                                        name.clone(),
                                        name,
                                    );
                                }
                            });

                        ui.horizontal(|ui| {
                            ui.label("Tab bar");
                            let current = match settings.draft.appearance.tab_bar {
                                TabBarMode::Auto => "auto",
                                TabBarMode::Always => "always",
                                TabBarMode::Never => "never",
                            };
                            ComboBox::from_id_salt("tab-bar-mode")
                                .selected_text(current)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut settings.draft.appearance.tab_bar,
                                        TabBarMode::Never,
                                        "never",
                                    );
                                    ui.selectable_value(
                                        &mut settings.draft.appearance.tab_bar,
                                        TabBarMode::Auto,
                                        "auto",
                                    );
                                    ui.selectable_value(
                                        &mut settings.draft.appearance.tab_bar,
                                        TabBarMode::Always,
                                        "always",
                                    );
                                });
                        });

                        ui.add(
                            Slider::new(&mut settings.draft.appearance.opacity, 0.35..=1.0)
                                .text("Opacity")
                                .step_by(0.01),
                        );
                        ui.add(
                            Slider::new(&mut settings.draft.appearance.padding, 0.0..=24.0)
                                .text("Padding"),
                        );
                        ui.separator();

                        ui.label(RichText::new("Font").strong());
                        ui.horizontal(|ui| {
                            ui.label("Family");
                            ui.text_edit_singleline(&mut settings.draft.font.family);
                        });
                        ui.add(
                            Slider::new(&mut settings.draft.font.size, 8.0..=30.0)
                                .text("Size")
                                .step_by(0.5),
                        );
                        ui.add(
                            Slider::new(&mut settings.draft.font.line_height, 1.0..=1.8)
                                .text("Line height")
                                .step_by(0.01),
                        );

                        ui.horizontal(|ui| {
                            ui.label("Cursor");
                            let current = match settings.draft.cursor.style {
                                crate::config::CursorStyleConfig::Block => "Block",
                                crate::config::CursorStyleConfig::Beam => "Beam",
                                crate::config::CursorStyleConfig::Underline => "Underline",
                            };
                            ComboBox::from_id_salt("cursor-style")
                                .selected_text(current)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut settings.draft.cursor.style,
                                        crate::config::CursorStyleConfig::Block,
                                        "Block",
                                    );
                                    ui.selectable_value(
                                        &mut settings.draft.cursor.style,
                                        crate::config::CursorStyleConfig::Beam,
                                        "Beam",
                                    );
                                    ui.selectable_value(
                                        &mut settings.draft.cursor.style,
                                        crate::config::CursorStyleConfig::Underline,
                                        "Underline",
                                    );
                                });
                        });
                        ui.checkbox(&mut settings.draft.cursor.blink, "Blink cursor");
                        ui.separator();

                        ui.label(RichText::new("Terminal").strong());
                        ui.add(
                            Slider::new(&mut settings.draft.terminal.scrollback, 1_000..=100_000)
                                .text("Scrollback lines")
                                .step_by(1_000.0),
                        );
                        ui.checkbox(
                            &mut settings.draft.terminal.copy_on_select,
                            "Copy on select",
                        );
                        ui.checkbox(
                            &mut settings.draft.terminal.close_on_exit,
                            "Close pane when the process exits",
                        );
                        ui.checkbox(
                            &mut settings.draft.terminal.osc52,
                            "Allow OSC 52 clipboard writes",
                        );
                        ui.separator();

                        ui.label(RichText::new("Shell").strong());
                        ui.horizontal(|ui| {
                            ui.label("Program");
                            ui.text_edit_singleline(&mut settings.draft.shell.program);
                        });
                        let mut args = settings.draft.shell.args.join(" ");
                        if ui
                            .horizontal(|ui| {
                                ui.label("Arguments");
                                ui.text_edit_singleline(&mut args)
                            })
                            .inner
                            .changed()
                        {
                            settings.draft.shell.args =
                                args.split_whitespace().map(str::to_owned).collect();
                        }
                        ui.label(
                            RichText::new("Empty program uses $SHELL")
                                .color(theme.ui_muted)
                                .size(11.0),
                        );
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(Button::new("Apply").fill(theme.accent)).clicked() {
                        apply = true;
                    }
                    if ui.button("Save").clicked() {
                        apply = true;
                        save = true;
                    }
                    if ui.button("Defaults").clicked() {
                        reset = true;
                    }
                    if ui.button("Close").clicked() {
                        actions.push(Action::CloseSettings);
                    }
                });
                let _ = fonts;
            });

        if reset {
            settings.draft = Config::default();
        }
        if apply {
            actions.push(Action::ApplyConfig(settings.draft.clone()));
            if save {
                actions.push(Action::SaveConfig);
            }
        }
        if response.should_close() {
            actions.push(Action::CloseSettings);
        }
    }

    fn show_about(&mut self, ctx: &Context) {
        if !self.about {
            return;
        }
        let theme = &self.theme;
        let theme_name = self.theme.name.clone();
        let font_family = self.fonts.family.clone();
        let mut close = false;
        let response = egui::Modal::new(Id::new("rustty-about"))
            .backdrop_color(theme.ui_shadow)
            .frame(
                Frame::NONE
                    .fill(theme.ui_panel)
                    .stroke(Stroke::new(1.0_f32, theme.ui_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.heading(
                    RichText::new("Rustty")
                        .size(24.0)
                        .color(theme.accent)
                        .strong(),
                );
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label(
                    RichText::new(format!("Theme: {theme_name}\nFont: {font_family}"))
                        .color(theme.ui_muted)
                        .size(11.0),
                );
                ui.add_space(8.0);
                ui.label(
                    "A GPU-accelerated, low-memory terminal emulator for Linux,\n\
                     inspired by Ghostty and built with Rust.",
                );
                ui.add_space(10.0);
                ui.label(RichText::new("Highlights").strong());
                ui.label(
                    "• Tabs and recursive splits\n\
                     • 256 colours, true colour, Unicode and font fallback\n\
                     • Shell integration: OSC 52, hyperlinks, title, bells\n\
                     • Search, selection, clipboard and command palette\n\
                     • Nine built-in themes and hot config reload",
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Free software licensed under GNU GPL v3.0 only.")
                        .color(theme.ui_muted),
                );
                ui.add_space(6.0);
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        if close || response.should_close() {
            self.about = false;
        }
    }

    fn show_rename(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let Some(rename) = self.rename.as_mut() else {
            return;
        };
        let theme = &self.theme;
        let index = rename.tab;
        let mut apply = false;
        let mut cancel = false;

        let response = egui::Modal::new(Id::new("rustty-rename"))
            .backdrop_color(theme.ui_shadow)
            .frame(
                Frame::NONE
                    .fill(theme.ui_panel)
                    .stroke(Stroke::new(1.0_f32, theme.ui_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.heading("Rename tab");
                let field = ui.text_edit_singleline(&mut rename.text);
                field.request_focus();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("Rename").fill(theme.accent)).clicked() {
                        apply = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });

        if apply {
            actions.push(Action::RenameApply(index, rename.text.clone()));
        }
        if cancel || response.should_close() {
            self.rename = None;
        }
    }
}

fn find_pane_mut(tabs: &mut [Tab], id: u64) -> Option<&mut Pane> {
    tabs.iter_mut().find_map(|tab| tab.root.find_mut(id))
}

fn find_pane(tabs: &[Tab], id: u64) -> Option<&Pane> {
    tabs.iter().find_map(|tab| tab.root.find(id))
}

fn find_path(node: &PaneNode, id: u64, path: &mut Vec<bool>) -> bool {
    match node {
        PaneNode::Leaf(pane) => pane.session.id == id,
        PaneNode::Split { first, second, .. } => {
            path.push(false);
            if find_path(first, id, path) {
                return true;
            }
            path.pop();
            path.push(true);
            if find_path(second, id, path) {
                return true;
            }
            path.pop();
            false
        }
        PaneNode::Empty => false,
    }
}

fn read_clipboard() -> Option<String> {
    // arboard's Wayland backend can block forever while waiting for the
    // clipboard owner. `wl-paste` is available on Hyprland and returns
    // promptly; bound it with `timeout` so a stuck owner cannot freeze the UI.
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if let Ok(output) = Command::new("timeout")
            .args(["1", "wl-paste", "--type", "text"])
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout).into_owned();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }

    // Fallback for X11 and systems without wl-clipboard. Never do the
    // potentially blocking read on the UI thread.
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let result = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text());
        let _ = sender.send(result);
    });
    match receiver.recv_timeout(Duration::from_millis(750)) {
        Ok(Ok(text)) if !text.is_empty() => Some(text),
        _ => None,
    }
}

fn truncate(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_owned();
    }
    let mut result: String = chars[..max.saturating_sub(1)].iter().collect();
    result.push('…');
    result
}

fn menu_item(ui: &mut Ui, label: &str, shortcut: &str, actions: &mut Vec<Action>, action: Action) {
    let text = if shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label}\t{shortcut}")
    };
    if ui.button(text).clicked() {
        actions.push(action);
        ui.close_menu();
    }
}

type PaletteCommand = (String, String, Action);

fn palette_commands() -> Vec<PaletteCommand> {
    let mut commands: Vec<PaletteCommand> = vec![
        ("New tab".into(), "Ctrl+Shift+T".into(), Action::NewTab),
        (
            "Split right".into(),
            "Ctrl+Shift+D".into(),
            Action::Split(SplitAxis::Horizontal),
        ),
        (
            "Split down".into(),
            "Ctrl+Shift+E".into(),
            Action::Split(SplitAxis::Vertical),
        ),
        (
            "Toggle zoom".into(),
            "Ctrl+Shift+Z".into(),
            Action::ToggleZoom,
        ),
        (
            "Close pane".into(),
            "Ctrl+Shift+W".into(),
            Action::ClosePane(None),
        ),
        ("Next tab".into(), "Ctrl+PageDown".into(), Action::NextTab),
        ("Previous tab".into(), "Ctrl+PageUp".into(), Action::PrevTab),
        (
            "Copy selection".into(),
            "Ctrl+Shift+C".into(),
            Action::CopySelection,
        ),
        ("Paste".into(), "Ctrl+Shift+V".into(), Action::Paste),
        (
            "Select all".into(),
            "Ctrl+Shift+A".into(),
            Action::SelectAll,
        ),
        ("Search".into(), "Ctrl+Shift+F".into(), Action::OpenSearch),
        (
            "Previous prompt".into(),
            "Ctrl+Shift+PageUp".into(),
            Action::JumpPrompt(-1),
        ),
        (
            "Next prompt".into(),
            "Ctrl+Shift+PageDown".into(),
            Action::JumpPrompt(1),
        ),
        (
            "Settings".into(),
            "Ctrl+Shift+,".into(),
            Action::OpenSettings,
        ),
        (
            "Reload config".into(),
            "Ctrl+Shift+R".into(),
            Action::ReloadConfig,
        ),
        ("Fullscreen".into(), "F11".into(), Action::ToggleFullscreen),
        ("About".into(), String::new(), Action::OpenAbout),
        ("Quit".into(), "Ctrl+Shift+Q".into(), Action::Quit),
    ];
    for name in Theme::names() {
        commands.push((
            format!("Theme: {name}"),
            String::new(),
            Action::SetTheme(name.to_owned()),
        ));
    }
    commands
}

#[allow(clippy::too_many_arguments)]
fn render_tab(
    ui: &mut Ui,
    tab: &mut Tab,
    theme: &Theme,
    fonts: &TerminalFonts,
    config: &Config,
    input_blocked: bool,
    now: f64,
    actions: &mut Vec<Action>,
) {
    let rect = ui.available_rect_before_wrap();
    let focused = tab.focused.clone();
    // Taking the tree out keeps borrows of `tab` and `ui` independent.
    let mut root = std::mem::replace(&mut tab.root, PaneNode::Empty);

    if tab.zoomed {
        if let Some(pane) = root.by_path_mut(&focused) {
            render_leaf(
                ui,
                pane,
                &focused,
                rect,
                true,
                theme,
                fonts,
                config,
                input_blocked,
                now,
                actions,
            );
        } else {
            tab.zoomed = false;
        }
    }

    if !tab.zoomed {
        let mut path = Vec::new();
        let effective_focus = if root.by_path_ref(&focused).is_some() {
            focused.clone()
        } else {
            tab.focused = root.first_leaf_path();
            tab.focused.clone()
        };
        render_node(
            ui,
            &mut root,
            &mut path,
            rect,
            &effective_focus,
            theme,
            fonts,
            config,
            input_blocked,
            now,
            actions,
        );
    }

    tab.root = root;
}

#[allow(clippy::too_many_arguments)]
fn render_node(
    ui: &mut Ui,
    node: &mut PaneNode,
    path: &mut Vec<bool>,
    rect: Rect,
    focused: &[bool],
    theme: &Theme,
    fonts: &TerminalFonts,
    config: &Config,
    input_blocked: bool,
    now: f64,
    actions: &mut Vec<Action>,
) {
    match node {
        PaneNode::Leaf(pane) => {
            let is_focused = path.as_slice() == focused;
            render_leaf(
                ui,
                pane,
                path,
                rect,
                is_focused,
                theme,
                fonts,
                config,
                input_blocked,
                now,
                actions,
            );
        }
        PaneNode::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let divider = 6.0_f32;
            let (first_rect, second_rect, divider_rect) = match axis {
                SplitAxis::Horizontal => {
                    let x = rect.left() + rect.width() * *ratio;
                    (
                        Rect::from_min_max(rect.min, egui::pos2(x - divider / 2.0, rect.bottom())),
                        Rect::from_min_max(egui::pos2(x + divider / 2.0, rect.top()), rect.max),
                        Rect::from_min_max(
                            egui::pos2(x - divider / 2.0, rect.top()),
                            egui::pos2(x + divider / 2.0, rect.bottom()),
                        ),
                    )
                }
                SplitAxis::Vertical => {
                    let y = rect.top() + rect.height() * *ratio;
                    (
                        Rect::from_min_max(rect.min, egui::pos2(rect.right(), y - divider / 2.0)),
                        Rect::from_min_max(egui::pos2(rect.left(), y + divider / 2.0), rect.max),
                        Rect::from_min_max(
                            egui::pos2(rect.left(), y - divider / 2.0),
                            egui::pos2(rect.right(), y + divider / 2.0),
                        ),
                    )
                }
            };

            ui.painter_at(rect)
                .rect_filled(divider_rect, CornerRadius::ZERO, theme.ui_panel);

            let divider_id = ui.id().with(("rustty-divider", path.clone()));
            let divider_response = ui.interact(divider_rect, divider_id, Sense::drag());
            if divider_response.hovered() || divider_response.dragged() {
                ui.ctx().set_cursor_icon(match axis {
                    SplitAxis::Horizontal => egui::CursorIcon::ResizeHorizontal,
                    SplitAxis::Vertical => egui::CursorIcon::ResizeVertical,
                });
            }
            if divider_response.dragged() {
                let delta = ui.input(|input| input.pointer.delta());
                let amount = match axis {
                    SplitAxis::Horizontal => delta.x / rect.width().max(1.0),
                    SplitAxis::Vertical => delta.y / rect.height().max(1.0),
                };
                *ratio = (*ratio + amount).clamp(0.08, 0.92);
            }

            path.push(false);
            render_node(
                ui,
                first,
                path,
                first_rect,
                focused,
                theme,
                fonts,
                config,
                input_blocked,
                now,
                actions,
            );
            *path.last_mut().unwrap() = true;
            render_node(
                ui,
                second,
                path,
                second_rect,
                focused,
                theme,
                fonts,
                config,
                input_blocked,
                now,
                actions,
            );
            path.pop();
        }
        PaneNode::Empty => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn render_leaf(
    ui: &mut Ui,
    pane: &mut Pane,
    path: &[bool],
    rect: Rect,
    focused: bool,
    theme: &Theme,
    fonts: &TerminalFonts,
    config: &Config,
    input_blocked: bool,
    now: f64,
    actions: &mut Vec<Action>,
) {
    let context = ViewContext {
        theme,
        fonts,
        config,
        focused,
        modal: input_blocked,
        now,
    };
    let (response, view_actions) =
        show_terminal(ui, &mut pane.session, &mut pane.view, rect, &context);

    for action in view_actions {
        match action {
            ViewAction::Focus => actions.push(Action::FocusPane(path.to_vec())),
            ViewAction::ClosePane => actions.push(Action::ClosePane(Some(path.to_vec()))),
            ViewAction::Copy(text) => actions.push(Action::Copy(text)),
            ViewAction::Paste => actions.push(Action::Paste),
            ViewAction::OpenSearch => actions.push(Action::OpenSearch),
            ViewAction::OpenUrl(uri) => actions.push(Action::OpenUrl(uri)),
        }
    }

    let painter = ui.painter_at(rect);
    if focused {
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::ZERO,
            Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    90,
                ),
            ),
            egui::StrokeKind::Inside,
        );
    }
    let elapsed = now - pane.bell_at;
    if (0.0..0.7).contains(&elapsed) {
        let alpha = ((0.7 - elapsed) / 0.7 * 180.0) as u8;
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::ZERO,
            Stroke::new(
                2.0_f32,
                egui::Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    alpha,
                ),
            ),
            egui::StrokeKind::Inside,
        );
        ui.ctx().request_repaint();
    }

    let _ = response;
}
