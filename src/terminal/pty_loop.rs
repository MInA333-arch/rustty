// SPDX-License-Identifier: GPL-3.0-only

//! PTY reader with shell-integration tracking.
//!
//! This is a small variant of `alacritty_terminal`'s event loop. It feeds the
//! VTE parser exactly like the upstream loop, but also inspects OSC payloads
//! before they reach the parser. That lets Rustty record OSC 133 prompt marks
//! emitted natively by fish 4+ (and by other shells with shell integration)
//! without adding a shell-side script.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::fmt::{self, Display, Formatter};
use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroUsize;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Instant;

use alacritty_terminal::event::{self, Event, EventListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi;
use log::error;
use polling::{Event as PollingEvent, Events, PollMode, Poller};

/// Smaller than upstream's 1 MiB buffer: output is parsed in bounded batches,
/// so a large burst does not need to be buffered all at once.
const READ_BUFFER_SIZE: usize = 0x1_0000;
const MAX_LOCKED_READ: usize = u16::MAX as usize;
const MAX_PROMPTS: usize = 4096;
/// An unterminated OSC must not be able to grow without bound.
const MAX_OSC_BYTES: usize = 64 * 1024;

// `alacritty_terminal` keeps these `pub(crate)`, but its PTY registers the
// poll keys below (Linux uses 0 for the PTY and 1 for the child watcher).
#[cfg(target_os = "linux")]
const PTY_READ_WRITE_TOKEN: usize = 0;
#[cfg(target_os = "linux")]
const PTY_CHILD_EVENT_TOKEN: usize = 1;
#[cfg(target_os = "windows")]
const PTY_READ_WRITE_TOKEN: usize = 2;
#[cfg(target_os = "windows")]
const PTY_CHILD_EVENT_TOKEN: usize = 1;

/// Messages understood by the PTY thread.
#[derive(Debug)]
pub enum Msg {
    Input(Cow<'static, [u8]>),
    Resize(WindowSize),
    Shutdown,
}

/// Shell state derived from OSC 133 marks.
#[derive(Clone, Debug, Default)]
pub struct ShellState {
    /// Absolute grid lines where a prompt started, oldest first.
    pub prompts: Vec<i32>,
    /// True between prompt start (`A`) and command start (`C`).
    pub at_prompt: bool,
}

impl ShellState {
    fn add_prompt(&mut self, line: i32) {
        if self.prompts.last() == Some(&line) {
            self.at_prompt = true;
            return;
        }
        // Normal scrolling moves prompt lines down (smaller absolute values).
        // A jump back to a larger line means the screen was cleared, so older
        // marks are no longer visible and must be dropped.
        if self.prompts.last().is_some_and(|last| line > *last) {
            self.prompts.clear();
        }
        self.prompts.push(line);
        if self.prompts.len() > MAX_PROMPTS {
            let excess = self.prompts.len() - MAX_PROMPTS;
            self.prompts.drain(..excess);
        }
        self.at_prompt = true;
    }
}

#[derive(Debug)]
pub enum PtySendError {
    Io(io::Error),
    Send(mpsc::SendError<Msg>),
}

impl Display for PtySendError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => err.fmt(f),
            Self::Send(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for PtySendError {}

#[derive(Clone)]
pub struct PtySender {
    sender: Sender<Msg>,
    poller: Arc<Poller>,
}

impl PtySender {
    pub fn send(&self, msg: Msg) -> Result<(), PtySendError> {
        self.sender.send(msg).map_err(PtySendError::Send)?;
        self.poller.notify().map_err(PtySendError::Io)
    }
}

impl event::Notify for PtySender {
    fn notify<B>(&self, bytes: B)
    where
        B: Into<Cow<'static, [u8]>>,
    {
        let bytes = bytes.into();
        if !bytes.is_empty() {
            let _ = self.send(Msg::Input(bytes));
        }
    }
}

impl event::OnResize for PtySender {
    fn on_resize(&mut self, window_size: WindowSize) {
        let _ = self.send(Msg::Resize(window_size));
    }
}

/// PTY reader that feeds the terminal parser and tracks prompt marks.
pub struct PtyLoop<T: tty::EventedPty, U: EventListener> {
    poll: Arc<Poller>,
    pty: T,
    rx: PeekableReceiver<Msg>,
    tx: Sender<Msg>,
    terminal: Arc<FairMutex<Term<U>>>,
    event_proxy: U,
    shell: Arc<Mutex<ShellState>>,
    drain_on_exit: bool,
}

impl<T, U> PtyLoop<T, U>
where
    T: tty::EventedPty + event::OnResize + Send + 'static,
    U: EventListener + Send + 'static,
{
    pub fn new(
        terminal: Arc<FairMutex<Term<U>>>,
        event_proxy: U,
        pty: T,
        shell: Arc<Mutex<ShellState>>,
        drain_on_exit: bool,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        Ok(Self {
            poll: Arc::new(Poller::new()?),
            pty,
            rx: PeekableReceiver::new(rx),
            tx,
            terminal,
            event_proxy,
            shell,
            drain_on_exit,
        })
    }

    pub fn channel(&self) -> PtySender {
        PtySender {
            sender: self.tx.clone(),
            poller: self.poll.clone(),
        }
    }

    fn drain_recv_channel(&mut self, state: &mut State) -> bool {
        while let Some(msg) = self.rx.recv() {
            match msg {
                Msg::Input(input) => state.write_list.push_back(input),
                Msg::Resize(window_size) => self.pty.on_resize(window_size),
                Msg::Shutdown => return false,
            }
        }
        true
    }

    fn pty_read(&mut self, state: &mut State, buf: &mut [u8]) -> io::Result<()> {
        let mut unprocessed = 0;
        let mut processed = 0;

        // Reserve the next terminal lock so UI frames are not starved by a
        // long burst of PTY output.
        let _terminal_lease = Some(self.terminal.lease());
        let mut terminal = None;

        loop {
            match self.pty.reader().read(&mut buf[unprocessed..]) {
                Ok(0) if unprocessed == 0 => break,
                Ok(got) => unprocessed += got,
                Err(err) => match err.kind() {
                    ErrorKind::Interrupted | ErrorKind::WouldBlock => {
                        if unprocessed == 0 {
                            break;
                        }
                    }
                    _ => return Err(err),
                },
            }

            let terminal = match &mut terminal {
                Some(terminal) => terminal,
                None => terminal.insert(match self.terminal.try_lock_unfair() {
                    None if unprocessed >= READ_BUFFER_SIZE => self.terminal.lock_unfair(),
                    None => continue,
                    Some(terminal) => terminal,
                }),
            };

            feed_output(state, terminal, &self.shell, &buf[..unprocessed]);
            processed += unprocessed;
            unprocessed = 0;

            if processed >= MAX_LOCKED_READ {
                break;
            }
        }

        if state.parser.sync_bytes_count() < processed && processed > 0 {
            self.event_proxy.send_event(Event::Wakeup);
        }
        Ok(())
    }

    fn pty_write(&mut self, state: &mut State) -> io::Result<()> {
        state.ensure_next();
        'write_many: while let Some(mut current) = state.take_current() {
            'write_one: loop {
                match self.pty.writer().write(current.remaining_bytes()) {
                    Ok(0) => {
                        state.set_current(Some(current));
                        break 'write_many;
                    }
                    Ok(count) => {
                        current.advance(count);
                        if current.finished() {
                            state.goto_next();
                            break 'write_one;
                        }
                    }
                    Err(err) => {
                        state.set_current(Some(current));
                        match err.kind() {
                            ErrorKind::Interrupted | ErrorKind::WouldBlock => break 'write_many,
                            _ => return Err(err),
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn spawn(mut self) -> JoinHandle<(Self, State)> {
        std::thread::Builder::new()
            .name("PTY reader".to_owned())
            .spawn(move || {
                let mut state = State::default();
                let mut buf = [0u8; READ_BUFFER_SIZE];
                let poll_opts = PollMode::Level;
                let mut interest = PollingEvent::readable(0);

                if let Err(err) = unsafe { self.pty.register(&self.poll, interest, poll_opts) } {
                    error!("PTY registration error: {err}");
                    return (self, state);
                }

                let mut events = Events::with_capacity(NonZeroUsize::new(1024).unwrap());

                'event_loop: loop {
                    let handler = state.parser.sync_timeout();
                    let timeout = handler
                        .sync_timeout()
                        .map(|st| st.saturating_duration_since(Instant::now()));

                    events.clear();
                    if let Err(err) = self.poll.wait(&mut events, timeout) {
                        match err.kind() {
                            ErrorKind::Interrupted => continue,
                            _ => {
                                error!("PTY polling error: {err}");
                                break 'event_loop;
                            }
                        }
                    }

                    if events.is_empty() && self.rx.peek().is_none() {
                        state.parser.stop_sync(&mut *self.terminal.lock());
                        self.event_proxy.send_event(Event::Wakeup);
                        continue;
                    }

                    if !self.drain_recv_channel(&mut state) {
                        break;
                    }

                    for event in events.iter() {
                        match event.key {
                            PTY_CHILD_EVENT_TOKEN => {
                                if let Some(tty::ChildEvent::Exited(status)) =
                                    self.pty.next_child_event()
                                {
                                    if let Some(status) = status {
                                        self.event_proxy.send_event(Event::ChildExit(status));
                                    }
                                    if self.drain_on_exit {
                                        let _ = self.pty_read(&mut state, &mut buf);
                                    }
                                    self.terminal.lock().exit();
                                    self.event_proxy.send_event(Event::Wakeup);
                                    break 'event_loop;
                                }
                            }
                            PTY_READ_WRITE_TOKEN => {
                                if event.is_interrupt() {
                                    continue;
                                }
                                if event.readable {
                                    if let Err(err) = self.pty_read(&mut state, &mut buf) {
                                        #[cfg(target_os = "linux")]
                                        if err.raw_os_error() == Some(libc::EIO) {
                                            continue;
                                        }
                                        error!("PTY read error: {err}");
                                        break 'event_loop;
                                    }
                                }
                                if event.writable {
                                    if let Err(err) = self.pty_write(&mut state) {
                                        error!("PTY write error: {err}");
                                        break 'event_loop;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }

                    let needs_write = state.needs_write();
                    if needs_write != interest.writable {
                        interest.writable = needs_write;
                        if let Err(err) = self.pty.reregister(&self.poll, interest, poll_opts) {
                            error!("PTY re-registration error: {err}");
                            break 'event_loop;
                        }
                    }
                }

                let _ = self.pty.deregister(&self.poll);
                (self, state)
            })
            .expect("spawn PTY reader thread")
    }
}

fn lock_shell(shell: &Arc<Mutex<ShellState>>) -> MutexGuard<'_, ShellState> {
    shell.lock().unwrap_or_else(|err| err.into_inner())
}

fn apply_osc(shell: &Arc<Mutex<ShellState>>, payload: &[u8], line: i32, alt_screen: bool) {
    if alt_screen {
        return;
    }
    let mut fields = payload.split(|byte| *byte == b';');
    if fields.next() != Some(b"133") {
        return;
    }
    let Some(kind) = fields.next().and_then(|field| field.first()).copied() else {
        return;
    };
    let mut shell = lock_shell(shell);
    match kind {
        b'A' => shell.add_prompt(line),
        b'C' | b'D' => shell.at_prompt = false,
        // `B` only marks the end of the prompt text; the cursor stays in bar
        // shape until a command actually starts (`C`).
        _ => {}
    }
}

/// Feed a chunk to the VTE parser, intercepting complete OSC payloads.
///
/// `pending_osc` stores raw bytes of an OSC that were already handed to the
/// parser but whose terminator has not arrived yet. Keeping the raw prefix
/// allows a split `ESC \` terminator to be recognized on the next read.
fn feed_output<U: EventListener>(
    state: &mut State,
    terminal: &mut Term<U>,
    shell: &Arc<Mutex<ShellState>>,
    bytes: &[u8],
) {
    let mut offset = 0;

    while offset < bytes.len() {
        if !state.pending_osc.is_empty() {
            let pending_len = state.pending_osc.len();
            let mut combined = std::mem::take(&mut state.pending_osc);
            combined.extend_from_slice(&bytes[offset..]);

            match find_terminator(&combined[2..]) {
                Some((end, skip)) => {
                    let payload = combined[2..2 + end].to_vec();
                    let line = terminal.grid().cursor.point.line.0;
                    let alt_screen = terminal.mode().contains(TermMode::ALT_SCREEN);
                    apply_osc(shell, &payload, line, alt_screen);

                    let consumed = 2 + end + skip;
                    let new_bytes = consumed
                        .saturating_sub(pending_len)
                        .min(bytes.len() - offset);
                    state
                        .parser
                        .advance(terminal, &bytes[offset..offset + new_bytes]);
                    offset += new_bytes;
                }
                None => {
                    // Keep split escape sequences working, but never let a
                    // malicious unterminated OSC exhaust memory.
                    state.pending_osc = if combined.len() > MAX_OSC_BYTES {
                        Vec::new()
                    } else {
                        combined
                    };
                    state.parser.advance(terminal, &bytes[offset..]);
                    return;
                }
            }
            continue;
        }

        let Some(relative) = find_bytes(&bytes[offset..], b"\x1b]") else {
            state.parser.advance(terminal, &bytes[offset..]);
            return;
        };
        let start = offset + relative;
        if start > offset {
            state.parser.advance(terminal, &bytes[offset..start]);
        }

        match find_terminator(&bytes[start + 2..]) {
            Some((end, skip)) => {
                let line = terminal.grid().cursor.point.line.0;
                let alt_screen = terminal.mode().contains(TermMode::ALT_SCREEN);
                apply_osc(shell, &bytes[start + 2..start + 2 + end], line, alt_screen);
                state
                    .parser
                    .advance(terminal, &bytes[start..start + 2 + end + skip]);
                offset = start + 2 + end + skip;
            }
            None => {
                let tail = &bytes[start..];
                state.pending_osc = if tail.len() > MAX_OSC_BYTES {
                    Vec::new()
                } else {
                    tail.to_vec()
                };
                state.parser.advance(terminal, tail);
                return;
            }
        }
    }
}

#[derive(Default)]
pub struct State {
    write_list: VecDeque<Cow<'static, [u8]>>,
    writing: Option<Writing>,
    parser: ansi::Processor,
    /// Raw bytes of an OSC whose terminator has not been seen yet.
    pending_osc: Vec<u8>,
}

impl State {
    fn ensure_next(&mut self) {
        if self.writing.is_none() {
            self.goto_next();
        }
    }

    fn goto_next(&mut self) {
        self.writing = self.write_list.pop_front().map(Writing::new);
    }

    fn take_current(&mut self) -> Option<Writing> {
        self.writing.take()
    }

    fn needs_write(&self) -> bool {
        self.writing.is_some() || !self.write_list.is_empty()
    }

    fn set_current(&mut self, new: Option<Writing>) {
        self.writing = new;
    }
}

struct Writing {
    source: Cow<'static, [u8]>,
    written: usize,
}

impl Writing {
    fn new(source: Cow<'static, [u8]>) -> Self {
        Self { source, written: 0 }
    }

    fn advance(&mut self, count: usize) {
        self.written += count;
    }

    fn remaining_bytes(&self) -> &[u8] {
        &self.source[self.written..]
    }

    fn finished(&self) -> bool {
        self.written >= self.source.len()
    }
}

struct PeekableReceiver<T> {
    rx: Receiver<T>,
    peeked: Option<T>,
}

impl<T> PeekableReceiver<T> {
    fn new(rx: Receiver<T>) -> Self {
        Self { rx, peeked: None }
    }

    fn peek(&mut self) -> Option<&T> {
        if self.peeked.is_none() {
            self.peeked = self.rx.try_recv().ok();
        }
        self.peeked.as_ref()
    }

    fn recv(&mut self) -> Option<T> {
        if self.peeked.is_some() {
            return self.peeked.take();
        }
        match self.rx.try_recv() {
            Err(TryRecvError::Disconnected) => None,
            result => result.ok(),
        }
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Return `(payload_len, terminator_len)` for BEL or `ESC \`.
fn find_terminator(data: &[u8]) -> Option<(usize, usize)> {
    for (index, byte) in data.iter().enumerate() {
        if *byte == 0x07 {
            return Some((index, 1));
        }
        if *byte == 0x1b && data.get(index + 1) == Some(&b'\\') {
            return Some((index, 2));
        }
    }
    None
}

/// Convert recorded prompt lines to viewport offsets used by `jump_prompt`.
pub(crate) fn prompt_offsets(prompts: &[i32], screen_lines: i32, history: i32) -> Vec<i32> {
    let center = screen_lines / 2;
    prompts
        .iter()
        .map(|line| (center - *line).clamp(0, history))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::Config as TermConfig;
    use alacritty_terminal::vte::ansi::{NamedColor, Rgb};

    struct TestSize;

    impl Dimensions for TestSize {
        fn total_lines(&self) -> usize {
            24
        }

        fn screen_lines(&self) -> usize {
            24
        }

        fn columns(&self) -> usize {
            80
        }
    }

    #[test]
    fn feed_output_records_fish_prompt_marks() {
        let mut state = State::default();
        let mut term = Term::new(TermConfig::default(), &TestSize, VoidListener);
        let shell = Arc::new(Mutex::new(ShellState::default()));

        feed_output(
            &mut state,
            &mut term,
            &shell,
            b"\x1b]133;A;click_events=1\x1b\\echo hi\x1b]133;C\x1b\\",
        );

        let shell = lock_shell(&shell);
        assert_eq!(shell.prompts, vec![0]);
        assert!(!shell.at_prompt);
    }

    #[test]
    fn feed_output_handles_split_terminator() {
        let mut state = State::default();
        let mut term = Term::new(TermConfig::default(), &TestSize, VoidListener);
        let shell = Arc::new(Mutex::new(ShellState::default()));

        feed_output(&mut state, &mut term, &shell, b"\x1b]133;A\x1b");
        feed_output(&mut state, &mut term, &shell, b"\\tail");

        let shell = lock_shell(&shell);
        assert_eq!(shell.prompts, vec![0]);
        assert!(shell.at_prompt);
    }

    #[test]
    fn unterminated_osc_cannot_grow_without_bound() {
        let mut state = State::default();
        let mut term = Term::new(TermConfig::default(), &TestSize, VoidListener);
        let shell = Arc::new(Mutex::new(ShellState::default()));
        let mut bytes = b"\x1b]".to_vec();
        bytes.extend_from_slice(&vec![b'a'; MAX_OSC_BYTES + 1]);

        feed_output(&mut state, &mut term, &shell, &bytes);

        assert!(state.pending_osc.is_empty());
    }

    #[test]
    fn terminator_handles_bel_and_split_st() {
        assert_eq!(find_terminator(b"133;A\x07tail"), Some((5, 1)));
        assert_eq!(find_terminator(b"133;A\x1b\\tail"), Some((5, 2)));
        assert_eq!(find_terminator(b"133;A\x1b"), None);
    }

    #[test]
    fn shell_state_tracks_prompts_and_commands() {
        let mut shell = ShellState::default();
        shell.add_prompt(23);
        shell.add_prompt(23);
        shell.add_prompt(-4);
        assert_eq!(shell.prompts, vec![23, -4]);
        assert!(shell.at_prompt);
        shell.at_prompt = false;
        assert!(!shell.at_prompt);
    }

    #[test]
    fn shell_state_discards_marks_after_clear() {
        let mut shell = ShellState::default();
        shell.add_prompt(-20);
        shell.add_prompt(23);
        assert_eq!(shell.prompts, vec![23]);
    }

    #[test]
    fn prompt_offsets_center_prompts_in_viewport() {
        let offsets = prompt_offsets(&[-20, -4, 23], 24, 1000);
        assert_eq!(offsets, vec![32, 16, 0]);
    }

    #[derive(Clone)]
    struct EventCollector(Arc<Mutex<Vec<Event>>>);

    impl EventListener for EventCollector {
        fn send_event(&self, event: Event) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[test]
    fn osc11_query_uses_named_background_index() {
        let mut state = State::default();
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut term = Term::new(
            TermConfig::default(),
            &TestSize,
            EventCollector(events.clone()),
        );
        let shell = Arc::new(Mutex::new(ShellState::default()));

        feed_output(&mut state, &mut term, &shell, b"\x1b]11;?\x07");

        let events = events.lock().unwrap();
        let (index, formatter) = events
            .iter()
            .find_map(|event| match event {
                Event::ColorRequest(index, formatter) => Some((*index, formatter.clone())),
                _ => None,
            })
            .expect("OSC 11 query emits a color request");
        assert_eq!(index, NamedColor::Background as usize);
        let response = formatter(Rgb {
            r: 0x0b,
            g: 0x0e,
            b: 0x14,
        });
        assert_eq!(response, "\x1b]11;rgb:0b0b/0e0e/1414\x07");
    }
}
