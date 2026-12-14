<!-- SPDX-License-Identifier: MIT -->

# Rustty

[English](README.md) · [Русский](README.ru.md) · [Українська](README.uk.md)

**Rustty** is a small Linux terminal emulator inspired by Ghostty. It is written
in Rust, uses `alacritty_terminal` for PTY/VTE logic and `eframe/egui` for GPU
rendering.

The goal is a pleasant daily terminal with tabs, splits, themes, search and
modern terminal features, while keeping memory usage moderate.

## Features

- Tabs and recursive splits (left/right, up/down) with draggable dividers.
- 256 colors, true color, Unicode, bold/italic styles and limited font fallback.
- Scrollback search, mouse selection, copy/paste and OSC 52.
- Hyperlinks (Ctrl+Click) open only http/https/mailto; local schemes are ignored.
- OSC titles and bell notifications.
- OSC 10/11/12 color queries answer with the active theme, so TUI apps pick the
  matching light or dark palette (for example, OpenCode stays dark).
- Shell integration via OSC 133: bar cursor at the prompt and prompt jumping
  (works automatically with fish 4+).
- Built-in themes, config reload, command palette and settings dialog.
- Optional window transparency, fullscreen mode and CLI
  `-e`/`-w`/`-c`/`-T`/`--theme`.
- Licensed under **MIT**.

## Installation

Full command-by-command guide: [`docs/en/install.md`](docs/en/install.md).

Rust 1.80+ and standard build tools are required.

```sh
./install.sh
```

The script builds the `release` target, installs the binary into `~/.local/bin`,
a sample config into `~/.config/rustty/config.toml`, the `.desktop` file, icon
and documentation into `~/.local/share`. To install elsewhere:

```sh
PREFIX=/usr/local sudo -E ./install.sh
```

On Gentoo, this repository can be used directly as a Portage overlay. Stable
and live ebuilds live in `x11-terms/rustty`; see [`GENTOO.md`](GENTOO.md) for the
`repos.conf` setup and `emerge` commands.

Manual build:

```sh
cargo build --release
./target/release/rustty
```

## Usage

```sh
rustty                         # regular shell from $SHELL
rustty -e fish --login         # run another program
rustty -w ~/Projects           # starting directory
rustty --theme dracula         # override the theme
rustty -c ~/.config/rustty/config.toml
```

### Shortcuts

| Combination | Action |
| --- | --- |
| `Ctrl+Shift+T` | New tab |
| `Ctrl+Shift+D` / `Ctrl+Shift+E` | Split right / down |
| `Ctrl+Shift+W` | Close pane (or tab if it is the only pane) |
| `Ctrl+Shift+Q` | Close window |
| `Ctrl+PageUp` / `Ctrl+PageDown` | Previous / next tab |
| `Alt+1` … `Alt+9` | Jump to tab by number |
| `Ctrl+Shift+←/→/↑/↓` | Focus neighboring pane |
| `Ctrl+Shift+Z` | Zoom the active pane |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy selection / paste |
| `Ctrl+Shift+A` | Select all |
| `Ctrl+Shift+F` | Search |
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Previous / next prompt |
| `Ctrl+Shift+P` | Command palette |
| `Tab` in the palette | Complete the selected command; press again for the next match |
| `Tab` in the terminal | Passed to the shell (fish completion works as usual) |
| `Ctrl+Shift+,` | Settings |
| `Ctrl+Shift+R` | Reload configuration |
| `Ctrl+Shift++` / `Ctrl+Shift+-` / `Ctrl+Shift+0` | Font size |
| `F11` | Fullscreen |
| `Shift+PageUp/PageDown/Home/End` | Scroll through scrollback |
| `Ctrl+Click` on a link | Open hyperlink |

Double-click a tab title to rename it; middle-click closes the tab. The tab
strip can be hidden with `appearance.tab_bar = "never"` (or `"auto"` to show it
only when there are multiple tabs). In that mode the menu is available from the
command palette and keyboard shortcuts.

### Shell integration (fish)

Fish 4 and newer mark prompts with OSC 133 by themselves, so no extra shell
script is needed. Rustty uses those marks to show a bar cursor while you edit a
command and to move between prompts with `Ctrl+Shift+PageUp` /
`Ctrl+Shift+PageDown` (the same idea as Ghostty's `jump_to_prompt`). New panes
also start in the working directory of the currently focused pane. Older fish
versions need an OSC 133 integration script or an upgrade.

## Configuration

Configuration lives at `~/.config/rustty/config.toml`. A fully commented
example is in [`config.example.toml`](config.example.toml). Changes can be
applied without a restart via `Ctrl+Shift+R` or the menu.

Minimal example:

```toml
[font]
family = "JetBrainsMono Nerd Font Propo"
size = 14.0
load_styles = false

[appearance]
theme = "ghostty-hyprstack"
tab_bar = "never"
opacity = 0.78

[terminal]
scrollback = 1000
osc52 = true
```

Available themes: `rustty`, `rustty-light`, `ghostty`, `ghostty-hyprstack`,
`ghostty-night`, `catppuccin-mocha`, `tokyo-night`, `dracula`, `nord`,
`gruvbox-dark`, `solarized-dark`.

The `ghostty-hyprstack` theme mirrors the colors from
`~/.config/hyprstack/theme/ghostty.conf`, while `ghostty-night` follows the
dark blue palette from the supplied screenshot. Both work with
`opacity = 0.78`, as in `ghostty/config.ghostty`. See
[`docs/en/ghostty-compat.md`](docs/en/ghostty-compat.md) for details.

## Memory

- Scrollback is limited to 1000 lines by default.
- Only the selected system font face is opened; separate bold/italic files stay
  disabled unless `font.load_styles = true`. Large CJK fallbacks are skipped
  before their data is copied.
- The egui atlas is capped at 2048 px and glyph preloading is off.
- `accesskit` and bundled fonts are disabled in `eframe`; the release build uses
  LTO, `codegen-units = 1` and strip (binary ≈ 11 MB).
- Each PTY has its own event loop; events are processed in batches of up to 256
  per frame. The read buffer is 64 KiB and prompt marks are capped at 4096.
- Reference point on the test machine (Hyprland, one shell): about 100 MB RSS /
  46 MB PSS at idle. RSS includes shared Mesa/LLVM pages, so PSS is the more
  useful figure when comparing low-memory setups.

To reduce memory further, lower `terminal.scrollback` and use a light monospace
font without large Nerd Font/CJK collections.

## Development

```sh
cargo fmt
cargo check
cargo test
cargo clippy -- -D warnings
cargo build --release
```

Structure:

- `src/app.rs` — tabs, pane tree, menu, modals and global actions.
- `src/config.rs` — TOML configuration and validation.
- `src/theme.rs` — themes, ANSI colors and UI colors.
- `src/fonts.rs` — font discovery/loading and cell metrics.
- `src/terminal/mod.rs` — PTY session, search, selection and OSC events.
- `src/terminal/input.rs` — keyboard encoding for the terminal.
- `src/terminal/pty_loop.rs` — PTY reader with OSC 133 prompt tracking.
- `src/terminal/view.rs` — grid rendering, mouse and hyperlinks.
- `README.md`, `README.ru.md`, `README.uk.md` — full guides in three languages.
- `docs/` — documentation in English, Russian and Ukrainian.
- `config.ghostty.toml` — ready-made Ghostty-style config.

## License

Rustty is free software under the
[MIT License](LICENSE).

Dependencies keep their own licenses; use `cargo license` if installed to list
them.
