<!-- SPDX-License-Identifier: GPL-3.0-only -->

# Ghostty → Rustty

Rustty does not read `~/.config/ghostty/config` directly. Its own config lives
at `~/.config/rustty/config.toml`. Below is the mapping for the options actually
used in this environment. The finished preset is
[`config.ghostty.toml`](../../config.ghostty.toml).

## Colors

The colors come from `~/.config/hyprstack/theme/ghostty.conf`, which Ghostty
includes through `config-file`:

| Ghostty | Rustty |
| --- | --- |
| `background = #0d1117` | `[appearance] theme = "ghostty-hyprstack"` or `[colors] background` |
| `foreground = #c9d1d9` | `[colors] foreground` |
| `cursor-color = #58a6ff` | `[colors] cursor` |
| `selection-background = #58a6ff` | `[colors] selection_background` |
| `selection-foreground = #101018` | `[colors] selection_foreground` |
| `palette = 0=…` … `palette = 15=…` | `[colors] black` … `bright_white` |

Besides the exact `ghostty-hyprstack` theme, there is `ghostty-night`: a dark
blue variant with lavender text and a blue accent, close to the supplied
screenshot. Switch to it with `theme = "ghostty-night"`.

## Font and geometry

| Ghostty | Rustty | Note |
| --- | --- | --- |
| `font-family = IntoneMono Nerd Font Propo` | `font.family = "JetBrainsMono Nerd Font Propo"` | IntoneMono is not installed, so Ghostty actually falls back to Noto Sans Mono. |
| `font-size = 11` | `font.size = 14.0` | More comfortable size; smaller text saves atlas memory. |
| `window-padding-x = 10` | `appearance.padding = 10` | One shared padding value. |
| `window-padding-y = 10` | `appearance.padding = 10` | Same value in Rustty. |
| `background-opacity = 0.78` | `appearance.opacity = 0.78` | Requires a compositor (Wayland/Hyprland or X11 with compositing). |
| `tab-bar = never` | `appearance.tab_bar = "never"` | `"auto"` shows it only for 2+ tabs; `"always"` shows it always. |
| `command = /usr/bin/fish` | `[shell] program = "/usr/bin/fish"` | Empty value means `$SHELL`. |

## Keys

Ghostty `keybind = …` entries are not imported automatically. Rustty uses its
own `Ctrl+Shift` combinations, listed in the top-level
[`README.md`](../../README.md). Closest matches:

| Ghostty | Rustty |
| --- | --- |
| `ctrl+shift+enter` (new tab) | `Ctrl+Shift+T` |
| `ctrl+shift+d` (split) | `Ctrl+Shift+D` / `Ctrl+Shift+E` |
| `ctrl+shift+w` (close) | `Ctrl+Shift+W` |
| `ctrl+shift+f` (search) | `Ctrl+Shift+F` |
| `ctrl+shift+c` / `ctrl+shift+v` | `Ctrl+Shift+C` / `Ctrl+Shift+V` |
| `ctrl+shift+p` (palette) | `Ctrl+Shift+P` |
| `jump_to_prompt:-1` / `jump_to_prompt:1` | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` |
| `f11` (fullscreen) | `F11` |

## Shell integration

Fish 4+ emits OSC 133 prompt marks on its own, so Rustty gets Ghostty-like
shell integration without any shell-side script:

- the cursor becomes a bar while a prompt is being edited;
- `jump_to_prompt` moves between recorded prompt lines;
- new panes inherit the working directory of the focused pane (read from
  `/proc`, so OSC 7 handling is not required).

Ghostty's `shell-integration` option and `keybind` syntax are not imported;
Rustty's key table above is used instead. Older fish versions need an OSC 133
script or an upgrade.

## Differences

- The Ghostty form `palette = N=#RRGGBB` is not parsed directly. Copy the colors
  into `[colors]` once.
- `theme = 0x96f` is not reproduced as an identifier; the actual colors from the
  included `ghostty.conf` are used instead.
- Config changes are applied with `Ctrl+Shift+R`, not by watching the file.
- With the tab bar hidden, the menu is available from the command palette and
  keyboard shortcuts.
