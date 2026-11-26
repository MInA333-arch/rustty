<!-- SPDX-License-Identifier: GPL-3.0-only -->

# Rustty

[English](README.md) · [Русский](README.ru.md) · [Українська](README.uk.md)

**Rustty** — невеликий емулятор термінала для Linux, натхненний Ghostty.
Написаний на Rust, використовує `alacritty_terminal` для PTY/VTE та
`eframe/egui` для малювання інтерфейсу на GPU.

Мета проєкту — приємний щоденний термінал із вкладками, сплітами, темами,
пошуком і підтримкою сучасних можливостей, але з помірним споживанням
оперативної памʼяті.

## Можливості

- Вкладки та рекурсивні спліти (ліворуч/праворуч, вгору/вниз) із
  перетягуваними розділювачами.
- 256 кольорів, true color, Unicode, жирний/курсивний стиль і обмежений
  резервний набір шрифтів.
- Пошук у scrollback, виділення мишею, копіювання/вставка, OSC 52.
- Гіперпосилання (Ctrl+Click), OSC-заголовки та сповіщення про bell.
- Вбудовані теми, перезавантаження конфігурації, палітра команд і діалог
  налаштувань.
- Інтеграція з оболонкою через OSC 133: рядок-курсор на промпті та переходи
  між промптами (fish 4+ і сумісні оболонки).
- Прозорість вікна (за бажанням), повноекранний режим і CLI
  `-e`/`-w`/`-c`/`-T`/`--theme`.
- Ліцензія **GPL-3.0-only**.

## Встановлення

Повна інструкція з командами: [`docs/install.uk.md`](docs/install.uk.md).

Потрібні Rust 1.80+ і стандартні інструменти збірки.

```sh
./install.sh
```

Скрипт збере збірку `release`, встановить бінарник у `~/.local/bin`, приклад
конфігурації в `~/.config/rustty/config.toml`, `.desktop`-файл, іконку та
документацію в `~/.local/share`. Щоб встановити в інше місце:

```sh
PREFIX=/usr/local sudo -E ./install.sh
```

Ручна збірка:

```sh
cargo build --release
./target/release/rustty
```

## Використання

```sh
rustty                         # звичайна оболонка з $SHELL
rustty -e fish --login         # запустити іншу програму
rustty -w ~/Проекти            # початкова директорія
rustty --theme dracula         # перевизначити тему
rustty -c ~/.config/rustty/config.toml
```

### Гарячі клавіші

| Комбінація | Дія |
| --- | --- |
| `Ctrl+Shift+T` | Нова вкладка |
| `Ctrl+Shift+D` / `Ctrl+Shift+E` | Спліт праворуч / вниз |
| `Ctrl+Shift+W` | Закрити панель (або вкладку, якщо панель одна) |
| `Ctrl+Shift+Q` | Закрити вікно |
| `Ctrl+PageUp` / `Ctrl+PageDown` | Попередня / наступна вкладка |
| `Alt+1` … `Alt+9` | Перейти до вкладки за номером |
| `Ctrl+Shift+←/→/↑/↓` | Фокус на сусідній панелі |
| `Ctrl+Shift+Z` | Масштабувати активну панель |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Копіювати виділення / вставити |
| `Ctrl+Shift+A` | Виділити все |
| `Ctrl+Shift+F` | Пошук |
| `Ctrl+Shift+P` | Палітра команд |
| `Tab` у палітрі | Доповнити вибрану команду; повтор — наступний варіант |
| `Tab` у терміналі | Передається оболонці (автодоповнення fish працює як зазвичай) |
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Попередній / наступний промпт |
| `Ctrl+Shift+,` | Налаштування |
| `Ctrl+Shift+R` | Перезавантажити конфігурацію |
| `Ctrl+Shift++` / `Ctrl+Shift+-` / `Ctrl+Shift+0` | Розмір шрифту |
| `F11` | Повний екран |
| `Shift+PageUp/PageDown/Home/End` | Прокрутка scrollback |
| `Ctrl+Click` по посиланню | Відкрити гіперпосилання |

Подвійний клік по назві вкладки перейменовує її; середня кнопка миші закриває
вкладку. Стрічку вкладок можна сховати через `appearance.tab_bar = "never"`
(або `"auto"` — показувати лише за наявності кількох вкладок). У цьому режимі
меню доступне з палітри команд і гарячих клавіш.

## Інтеграція з оболонкою (як у Ghostty)

Fish 4+ надсилає послідовності OSC 133 сам, без додаткового скрипта в
`config.fish`. Rustty розпізнає їх і показує курсор у вигляді рядка на рядку
запиту, а команди `Previous prompt` / `Next prompt` у палітрі та
`Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` переходять до попереднього або
наступного промпту (аналог `jump_to_prompt` у Ghostty).
Нові вкладки успадковують робочий каталог через `/proc`.

Старіші версії fish потрібно оновити або додати власний скрипт, який надсилає
OSC 133. Докладніше — у [`docs/ghostty-compat.md`](docs/ghostty-compat.md) та
[`docs/install.uk.md`](docs/install.uk.md).

## Конфігурація

Конфігурація лежить у `~/.config/rustty/config.toml`. Повний коментований
приклад — у [`config.example.toml`](config.example.toml). Зміни можна застосувати
без перезапуску через `Ctrl+Shift+R` або меню.

Мінімальний приклад:

```toml
[font]
family = "JetBrainsMono Nerd Font"
size = 11.0
load_styles = false

[appearance]
theme = "ghostty-hyprstack"
tab_bar = "never"
opacity = 0.78

[terminal]
scrollback = 1000
osc52 = true
```

Доступні теми: `rustty`, `rustty-light`, `ghostty`, `ghostty-hyprstack`,
`ghostty-night`, `catppuccin-mocha`, `tokyo-night`, `dracula`, `nord`,
`gruvbox-dark`, `solarized-dark`.

Тема `ghostty-hyprstack` повторює кольори з
`~/.config/hyprstack/theme/ghostty.conf`, а `ghostty-night` — темно-синю палітру
з надісланого скріншота. Обидві працюють із напівпрозорістю `opacity = 0.78`,
як у `ghostty/config.ghostty`. Докладніше — у
[`docs/ghostty-compat.md`](docs/ghostty-compat.md).

## Памʼять

- Scrollback за замовчуванням обмежено 1000 рядками.
- Відкривається лише вибраний системний шрифт; окремі файли bold/italic не
  завантажуються, доки не ввімкнено `font.load_styles = true`. Великі
  CJK-резервні шрифти відкидаються до копіювання даних.
- Атлас egui обмежено 2048 px, попереднє завантаження гліфів вимкнено.
- `accesskit` і вбудовані шрифти вимкнено в `eframe`; збірка `release`
  використовує LTO, `codegen-units = 1` і strip (бінарник ≈ 11 МБ).
- Кожен PTY має власний event loop; події обробляються пакетами до 256 за кадр.
  Буфер читання — 64 КіБ, позначок запитів — не більше 4096.
- Орієнтир на тестовій машині (Hyprland, одна оболонка): близько 100 МБ RSS /
  46 МБ PSS у режимі очікування. До RSS входять спільні сторінки Mesa/LLVM,
  тому для порівняння низького споживання памʼяті краще дивитися на PSS.

Щоб зменшити споживання памʼяті, зменшіть `terminal.scrollback` і
використовуйте легкий моноширинний шрифт без великих колекцій Nerd Font/CJK.

## Розробка

```sh
cargo fmt
cargo check
cargo test
cargo clippy -- -D warnings
cargo build --release
```

Структура:

- `src/app.rs` — вкладки, дерево панелей, меню, модальні вікна та глобальні дії.
- `src/config.rs` — TOML-конфігурація та валідація.
- `src/theme.rs` — теми, ANSI-кольори та кольори інтерфейсу.
- `src/fonts.rs` — пошук і завантаження шрифтів, метрики клітинки.
- `src/terminal/mod.rs` — PTY-сесія, пошук, виділення та OSC-події.
- `src/terminal/input.rs` — кодування клавіш для термінала.
- `src/terminal/pty_loop.rs` — читання PTY та відстеження промптів OSC 133.
- `src/terminal/view.rs` — малювання сітки, миша та гіперпосилання.
- `README.md`, `README.ru.md`, `README.uk.md` — повні посібники трьома мовами.
- `docs/` — документація англійською, російською та українською: відповідність
  Ghostty, палітра й геометрія.
- `config.ghostty.toml` — готовий конфіг у стилі Ghostty.

## Ліцензія

Rustty — вільне програмне забезпечення під ліцензією
[GNU General Public License v3.0 only](LICENSE).

Залежності зберігають свої ліцензії; перелік можна переглянути через
`cargo license` (якщо встановлено).
