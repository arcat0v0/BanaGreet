# BanaGreet

A GTK4 + Libadwaita greeter for [greetd](https://sr.ht/~kennylevinsen/greetd/), inspired by macOS Sonoma's login screen.

- wallpaper-first fullscreen layout with blur
- large clock display
- bottom-center user avatars (AccountsService + /etc/passwd fallback)
- session auto-discovery from .desktop files
- power menu (shutdown / reboot / suspend via logind)
- wallpaper support with multiple scaling modes
- demo mode for development
- out-of-box usage like tuigreet — install, edit greetd config, done

## Requirements

```bash
sudo pacman -S --needed rustup gtk4 libadwaita greetd sway accountsservice
rustup default stable
```

`accountsservice` is optional — falls back to `/etc/passwd` if unavailable.

## Install

### AUR (recommended)

```bash
# with yay
yay -S banagreet-git

# or manually
git clone https://aur.archlinux.org/banagreet-git.git
cd banagreet-git
makepkg -si
```

### Build from source

```bash
cargo build --release
sudo install -Dm755 target/release/banagreet /usr/local/bin/banagreet
```

## Run in Demo Mode (recommended first)

```bash
cargo run -- --demo
```

Demo login behavior:

- username: select any avatar
- password: `demo` (success)
- any other password: auth error + shake animation

Auto-exit smoke run:

```bash
cargo run -- --demo --exit-after-ms 3000
```

## Use as a greetd Greeter

BanaGreet uses sway as its Wayland compositor, just like tuigreet. Setup is two files.

### 1) Create a sway config for greetd

Create `/etc/greetd/sway-config`:

```
exec banagreet
```

Or with a wallpaper:

```
exec banagreet --wallpaper /usr/share/backgrounds/wallpaper.jpg --wallpaper-mode fill
```

### 2) Point greetd at sway

Edit `/etc/greetd/config.toml`:

```toml
[default_session]
command = "sway --config /etc/greetd/sway-config"
user = "greeter"
```

### 3) Restart greetd

```bash
sudo systemctl restart greetd
```

That's it. Same workflow as tuigreet.

## Wallpaper

Pass a wallpaper image via CLI:

```
banagreet --wallpaper /path/to/image.jpg --wallpaper-mode fill
```

Supported formats: jpg, png, webp.

Scaling modes:

| Mode | Behavior |
|------|----------|
| `fill` | Scale to cover the screen, crop excess (default) |
| `fit` | Scale to fit within the screen, may letterbox |
| `center` | Display at original size, centered |
| `stretch` | Stretch to fill, may distort aspect ratio |

If `--wallpaper` is omitted, no wallpaper is shown (solid background from CSS theme).

## Runtime Behavior

- In real mode (no `--demo`), BanaGreet connects to greetd through `GREETD_SOCK`.
- Session discovery scans:
  - `/usr/local/share/wayland-sessions`, `/usr/share/wayland-sessions`
  - `/usr/local/share/xsessions`, `/usr/share/xsessions`
  - or paths from `XDG_DATA_DIRS`
- CSS theme is embedded in the binary — no external style files needed.

## Known Limitations

- No config file yet (v1 uses CLI flags only).
- No multi-monitor orchestration in the greeter itself (compositor responsibility).

## Troubleshooting

### `Blocking waiting for file lock on package cache`

This means another Cargo process is holding the global package cache lock, usually `rust-analyzer` background metadata jobs.

Quick checks:

```bash
pgrep -af cargo
lsof ~/.cargo/.package-cache ~/.cargo/.package-cache-mutate
```

Workarounds:

```bash
# temporary isolated cargo cache
CARGO_HOME=/tmp/banagreet-cargo cargo run -- --demo

# or restart rust-analyzer / editor and rerun
```

## Development Commands

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```
