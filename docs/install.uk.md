<!-- SPDX-License-Identifier: MIT -->

# Встановлення — повна інструкція з командами

Ця інструкція збирає Rustty з вихідників і встановлює його в `~/.local/bin`.
Команди можна виконувати по черзі. Якщо каталог із вихідниками називається
інакше, змініть `RUSTTY_SRC` у кроці 3.

## 1. Встановіть залежності для збірки

Потрібні Rust **1.80+**, C-лінкер, `pkg-config`, а також файли розробки
Wayland/X11/GL, які використовують `winit` і `glutin`.

### Arch Linux

```sh
sudo pacman -S --needed rust base-devel pkgconf wayland libxkbcommon libx11 mesa
```

### Debian / Ubuntu

```sh
sudo apt update
sudo apt install -y curl build-essential pkg-config \
    libwayland-dev libxkbcommon-dev libx11-dev libgl1-mesa-dev
```

### Fedora

```sh
sudo dnf install -y rust cargo gcc gcc-c++ make pkgconf-pkg-config \
    wayland-devel libxkbcommon-devel libX11-devel mesa-libGL-devel
```

## 2. Встановіть або оновіть Rust

Пропустіть цей блок, якщо `rustc --version` уже показує 1.80 або новішу версію.

```sh
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    . "$HOME/.cargo/env"
fi

if command -v rustup >/dev/null 2>&1; then
    rustup default stable
    rustup update stable
fi

rustc --version
cargo --version
```

## 3. Відкрийте каталог із вихідниками

```sh
RUSTTY_SRC="$HOME/Проекти/Rustty"
cd "$RUSTTY_SRC"
ls -1 Cargo.toml README.md install.sh
```

## 4. Зберіть і перевірте

```sh
cargo build --release --locked
./target/release/rustty --version
```

Додаткові перевірки за наявності кешу Cargo без мережі:

```sh
cargo build --release --locked --offline
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
```

## 5. Встановлення

Локальне встановлення (рекомендоване):

```sh
PREFIX="$HOME/.local" ./install.sh
```

Буде встановлено:

- бінарник: `~/.local/bin/rustty`;
- `.desktop`-файл: `~/.local/share/applications/rustty.desktop`;
- іконку: `~/.local/share/icons/hicolor/scalable/apps/rustty.svg`;
- документацію: `~/.local/share/doc/rustty/`;
- конфіг за замовчуванням: `~/.config/rustty/config.toml` (тільки якщо його ще немає).

Переконайтеся, що `~/.local/bin` є в `PATH`:

```sh
# bash
grep -qF '.local/bin' "$HOME/.bashrc" || \
    printf '\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "$HOME/.bashrc"

# fish (пропустіть, якщо fish не встановлено)
command -v fish >/dev/null 2>&1 && fish_add_path -g "$HOME/.local/bin"
```

Перезапустіть оболонку або відкрийте новий термінал і перевірте:

```sh
command -v rustty
rustty --version
```

Встановлення для всієї системи:

```sh
sudo -E env PREFIX=/usr/local ./install.sh
/usr/local/bin/rustty --version
```

### Gentoo (Portage)

Репозиторій можна використовувати безпосередньо як невеликий оверлей Portage.
Вкажіть Portage шлях до клону репозиторію:

```sh
mkdir -p /etc/portage/repos.conf
cat > /etc/portage/repos.conf/rustty.conf <<'EOF'
[rustty]
location = /path/to/rustty
auto-sync = no
EOF
emerge --sync rustty
emerge -av x11-terms/rustty
```

Для живої гілки `main` використовуйте ebuild `9999`:

```sh
emerge -av "=x11-terms/rustty-9999"
```

Детальніше — у [`GENTOO.md`](../../GENTOO.md).

## 6. Перший запуск і конфігурація

```sh
rustty
```

Якщо ви використовуєте fish 4+, окремий скрипт для OSC 133 не потрібен:
рядок-курсор на промпті та переходи між промптами працюють одразу. Для
старіших версій fish потрібне оновлення або власний скрипт.

Щоб одразу використати готовий конфіг у стилі Ghostty:

```sh
cp "$HOME/.config/rustty/config.toml" \
   "$HOME/.config/rustty/config.toml.bak"
cp "$RUSTTY_SRC/config.ghostty.toml" \
   "$HOME/.config/rustty/config.toml"
rustty -c "$HOME/.config/rustty/config.toml"
```

Корисні приклади запуску:

```sh
rustty -e fish --login
rustty -w "$HOME/Projects"
rustty --theme ghostty-night
rustty -c "$HOME/.config/rustty/config.toml"
```

## 7. Оновлення

```sh
cd "$RUSTTY_SRC"
git pull --ff-only          # тільки якщо це git-репозиторій
cargo build --release --locked
PREFIX="$HOME/.local" ./install.sh
rustty --version
```

Якщо вихідники були скопійовані вручну, замість `git pull` скопіюйте нові файли
до `$RUSTTY_SRC`.

## 8. Видалення

```sh
rm -f "$HOME/.local/bin/rustty" \
      "$HOME/.local/share/applications/rustty.desktop" \
      "$HOME/.local/share/icons/hicolor/scalable/apps/rustty.svg"
rm -rf "$HOME/.local/share/doc/rustty"

# Видаляйте конфіг, тільки якщо він більше не потрібен.
rm -rf "$HOME/.config/rustty"
```

Для системного встановлення:

```sh
sudo rm -f /usr/local/bin/rustty \
           /usr/local/share/applications/rustty.desktop \
           /usr/local/share/icons/hicolor/scalable/apps/rustty.svg
sudo rm -rf /usr/local/share/doc/rustty
```

## 9. Якщо щось не працює

| Симптом | Як перевірити | Що робити |
| --- | --- | --- |
| `pkg-config` не знаходить `wayland-client` | `pkg-config --modversion wayland-client` | Встановіть `wayland-dev`/`wayland-devel`/`wayland`. |
| `linker cc not found` | `cc --version` | Встановіть `build-essential`/`base-devel`/`gcc`. |
| Вікно відкривається, але залишається чорним | `glxinfo -B`, `eglinfo -B` | Встановіть Mesa/GL: `mesa`, `libgl1`, `mesa-libGL`. |
| Після оновлення стара поведінка | `command -v rustty`, `rustty --version` | Перезапустіть застосунок і перевірте порядок `PATH`: `~/.local/bin` має бути раніше старих шляхів. |

Конфігурація читається з `~/.config/rustty/config.toml`. Натисніть
`Ctrl+Shift+R` у застосунку, щоб застосувати зміни без перезапуску.
