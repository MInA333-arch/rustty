<!-- SPDX-License-Identifier: GPL-3.0-only -->

# Ghostty → Rustty

Rustty не читает `~/.config/ghostty/config` напрямую. Свой конфиг лежит в
`~/.config/rustty/config.toml`. Ниже — соответствие параметров, которые
реально используются в этом окружении. Готовый пресет —
[`config.ghostty.toml`](../../config.ghostty.toml).

## Цвета

Цвета взяты из `~/.config/hyprstack/theme/ghostty.conf`, который подключается
в Ghostty через `config-file`:

| Ghostty | Rustty |
| --- | --- |
| `background = #0d1117` | `[appearance] theme = "ghostty-hyprstack"` или `[colors] background` |
| `foreground = #c9d1d9` | `[colors] foreground` |
| `cursor-color = #58a6ff` | `[colors] cursor` |
| `selection-background = #58a6ff` | `[colors] selection_background` |
| `selection-foreground = #101018` | `[colors] selection_foreground` |
| `palette = 0=…` … `palette = 15=…` | `[colors] black` … `bright_white` |

Кроме точной темы `ghostty-hyprstack`, добавлена `ghostty-night`: тёмно-синий
вариант с лавандовым текстом и синим акцентом, близкий к присланному
скриншоту. Переключение: `theme = "ghostty-night"`.

## Шрифт и геометрия

| Ghostty | Rustty | Примечание |
| --- | --- | --- |
| `font-family = IntoneMono Nerd Font Propo` | `font.family = "JetBrainsMono Nerd Font Propo"` | IntoneMono не установлен, поэтому Ghostty фактически использует Noto Sans Mono. |
| `font-size = 11` | `font.size = 14.0` | Более комфортный размер; меньший экономит память атласа. |
| `window-padding-x = 10` | `appearance.padding = 10` | Один общий параметр отступов. |
| `window-padding-y = 10` | `appearance.padding = 10` | То же значение в Rustty. |
| `background-opacity = 0.78` | `appearance.opacity = 0.78` | Нужен композитор (Wayland/Hyprland или X11 с compositing). |
| `tab-bar = never` | `appearance.tab_bar = "never"` | `"auto"` показывает строку только при 2+ вкладках, `"always"` — всегда. |
| `command = /usr/bin/fish` | `[shell] program = "/usr/bin/fish"` | Пустое значение означает `$SHELL`. |

## Клавиши

Привязки Ghostty (`keybind = …`) не импортируются автоматически. В Rustty
используются свои комбинации с `Ctrl+Shift`, перечисленные в корневом
`README.ru.md`. Ближайшие соответствия:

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

## Интеграция с оболочкой

Fish 4+ сам отправляет метки приглашений OSC 133, поэтому интеграция как в
Ghostty работает без скрипта на стороне оболочки:

- курсор становится вертикальной линией во время ввода команды;
- `jump_to_prompt` перемещается между сохранёнными приглашениями;
- новые панели наследуют рабочую директорию активной панели (путь читается из
  `/proc`, поэтому отдельная обработка OSC 7 не нужна).

Опция `shell-integration` и синтаксис `keybind` из Ghostty не импортируются;
используется таблица клавиш Rustty выше. Для старых версий fish нужен скрипт
OSC 133 или обновление.

## Отличия

- Формат Ghostty `palette = N=#RRGGBB` не парсится напрямую — цвета нужно один
  раз перенести в `[colors]`.
- `theme = 0x96f` не воспроизводится как идентификатор; используются фактические
  цвета из подключённого `ghostty.conf`.
- Изменения конфига применяются через `Ctrl+Shift+R`, а не слежением за файлом.
- При скрытой строке вкладок меню доступно из палитры команд и горячих клавиш.
