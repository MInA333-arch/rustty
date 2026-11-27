<!-- SPDX-License-Identifier: GPL-3.0-only -->

# Ghostty → Rustty

Rustty не читає `~/.config/ghostty/config` напряму: власний конфіг лежить у
`~/.config/rustty/config.toml`. Нижче — відповідність параметрів, які реально
використовуються у вашому оточенні. Готовий результат лежить у
[`config.ghostty.toml`](../config.ghostty.toml).

## Палітра

Кольори взято з `~/.config/hyprstack/theme/ghostty.conf`, який підключається
у Ghostty через `config-file`:

| Ghostty | Rustty |
| --- | --- |
| `background = #0d1117` | `[appearance] theme = "ghostty-hyprstack"` або `[colors] background` |
| `foreground = #c9d1d9` | `[colors] foreground` |
| `cursor-color = #58a6ff` | `[colors] cursor` |
| `selection-background = #58a6ff` | `[colors] selection_background` |
| `selection-foreground = #101018` | `[colors] selection_foreground` |
| `palette = 0=…` … `palette = 15=…` | `[colors] black` … `bright_white` |

Окрім точної теми `ghostty-hyprstack`, додано `ghostty-night` — темно-синій
варіант із лавандовим текстом і синім акцентом, близький до наведеного
скріншота. Перемикається рядком `theme = "ghostty-night"`.

Rustty відповідає на запити OSC 10/11/12 кольорами активної теми, включно з
`NamedColor` для фону й тексту. Завдяки цьому OpenCode та інші TUI-застосунки
не плутають темну тему зі світлою.

## Шрифт і геометрія

| Ghostty | Rustty | Примітка |
| --- | --- | --- |
| `font-family = IntoneMono Nerd Font Propo` | `font.family = "JetBrainsMono Nerd Font Propo"` | IntoneMono не встановлено, тому Ghostty фактично використовує Noto Sans Mono. |
| `font-size = 11` | `font.size = 14.0` | Комфортніший розмір; менший економить памʼять атласу. |
| `window-padding-x = 10` | `appearance.padding = 10` | Однакові відступи по всіх сторонах. |
| `window-padding-y = 10` | `appearance.padding = 10` | Rustty має один спільний параметр. |
| `background-opacity = 0.78` | `appearance.opacity = 0.78` | Потрібен композитор (Wayland/Hyprland або X11 з compositing). |
| `tab-bar = never` | `appearance.tab_bar = "never"` | `"auto"` показує стрічку лише для 2+ вкладок, `"always"` — завжди. |
| `command = /usr/bin/fish` | `[shell] program = "/usr/bin/fish"` | Порожнє значення означає `$SHELL`. |

## Клавіші

Ghostty-привʼязки (`keybind = …`) не імпортуються автоматично. У Rustty
використовуються власні комбінації з `Ctrl+Shift`, перелічені в
[README.uk.md](../README.uk.md). Найближчі відповідності:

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

## Інтеграція з оболонкою

Fish 4+ надсилає OSC 133 сам, тому додатковий скрипт у `config.fish` не
потрібен. Rustty розпізнає ці послідовності й поводиться подібно до Ghostty:

| Ghostty | Rustty |
| --- | --- |
| курсор у вигляді рядка на промпті | рядок-курсор на рядку запиту |
| `jump_to_prompt` | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` або команди `Previous prompt` / `Next prompt` у палітрі |
| нові вкладки в поточному каталозі | каталог успадковується з `/proc` |
| `Tab` для автодоповнення | `Tab` у терміналі передається оболонці; список варіантів fish працює як у Ghostty |

Привʼязки Ghostty (`keybind = …`), зокрема для переходів між промптами, не
імпортуються: комбінації Rustty задано в самому застосунку. Для старіших версій
fish потрібне оновлення або власний скрипт, який надсилає OSC 133.

## Чого немає

- Формат Ghostty `palette = N=#RRGGBB` не парситься напряму — кольори треба
  перенести в `[colors]` один раз.
- `theme = 0x96f` не відтворюється як ідентифікатор; замість нього використано
  фактичні кольори з підключеного `ghostty.conf`.
- Зміни конфігу застосовуються через `Ctrl+Shift+R`, без автоматичного
  стеження за файлом.
