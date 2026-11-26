<!-- SPDX-License-Identifier: GPL-3.0-only -->

# Visual design

The reference is Ghostty's minimalism: a dark canvas, thin borders, a classic
monospace font and nothing extra in the chrome. The UI uses the same colors as
the terminal, so tabs and panes do not feel like a separate application.

## Colors

The main theme is `ghostty-hyprstack`, taken from the Ghostty configuration:

| Role | Color | Source |
| --- | --- | --- |
| background | `#0d1117` | `background` in `ghostty.conf` |
| foreground | `#c9d1d9` | `foreground` |
| cursor / accent | `#58a6ff` | `cursor-color` |
| selection | `#58a6ff` on `#101018` | `selection-*` |
| ANSI blue | `#58a6ff` / `#79c0ff` | `palette = 4/12` |
| ANSI purple | `#bc8cff` / `#d2a8ff` | `palette = 5/13` |
| ANSI cyan | `#39c5cf` / `#56d4dd` | `palette = 6/14` |

A second theme, `ghostty-night`, follows the dark blue palette of the supplied
screenshot: background `#0e1b2e`, text `#ccbee2`, accent `#498cdf`, supported by
`#28599c`, `#40c0e4` and `#7a74e7`. It works well with
`background-opacity = 0.78`.

## Geometry

- The tab strip is disabled by default (`tab_bar = "never"`): the terminal starts
  at the first text row, with no bar above it.
- Terminal padding is 10 logical pixels, matching `window-padding-x/y` in Ghostty.
- Font size is 11, line height 1.22.
- Window corner radius is 8 px, menus 6 px; buttons have almost no shadow.
- Panels, hover and active states are the same background mixed with the text
  color at 4.5 %, 8.5 % and 13 %. Borders use the text color at alpha 28.
- Split dividers and the tab strip do not have their own bright color: the active
  state is marked by the accent, not by font weight or a bright fill.

Transparency is applied both to the terminal background and to the chrome, so
it does not look like a window inside a window.

## Memory

- Bundled fonts are disabled: a system monospace face is used and no extra glyph
  sets are kept in the binary.
- Only the configured font face is opened by default; separate bold/italic files
  are reused unless `font.load_styles = true`.
- Fallback fonts larger than 6 MB are rejected before their data is copied,
  which protects against large CJK collections.
- Scrollback is limited to 1000 lines; PTY events are processed in batches of up
  to 256 per frame.
- The PTY read buffer is 64 KiB (instead of upstream's 1 MiB) and OSC 133 prompt
  marks are capped at 4096 per session.
- The egui atlas is capped at 2048 px, glyph preloading is off, and temporary
  font-lookup allocations are trimmed before the first frame.

Reference point on the test machine: about 100 MB RSS / 46 MB PSS at idle with
one shell. Most of the remaining RSS is shared Mesa/LLVM code used by the GL
renderer; PSS is the better measure of private memory.
