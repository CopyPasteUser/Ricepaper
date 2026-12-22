<div align="center">

<img src="assets/icons/ricepaper-128.png" alt="Ricepaper application icon" width="88">

# Ricepaper

**A small text editor with four desktop looks.**

Tabs, find and replace, and light syntax highlighting. Written in Rust (egui); follows the rice of
[RiceBowl](https://github.com/CopyPasteUser/Ricebowl) and works fine without it.

[Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Configuration](#configuration)

**Version 1.0** · **Linux** · **X11 and Wayland** · **MIT licensed**

</div>

| Windows 10 | XP Luna |
| :---: | :---: |
| [![Ricepaper in the Windows 10 look](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![Ricepaper in the XP Luna look](docs/screenshots/luna.png)](docs/screenshots/luna.png) |
| **Meridian (macOS-like)** | **Phantom** |
| [![Ricepaper in the Meridian look](docs/screenshots/macos.png)](docs/screenshots/macos.png) | [![Ricepaper in the Phantom look](docs/screenshots/phantom.png)](docs/screenshots/phantom.png) |

<sub>Captures of the running app under RiceBowl, 22 December 2026, with example files.</sub>

## Features

- Tabs, drag-and-drop open, open/save/save as (built-in dialog), recent files (10), unsaved-changes prompt.
- Undo/redo, cut/copy/paste/delete, find/replace (case-sensitive optional), go to line, Time/Date (`F5`).
- Word wrap, font picker (8–48 pt), light syntax highlighting for Markdown, JSON, TOML, shell, Python, Rust (skipped > 1 MB).
- Encodings: UTF-8, UTF-8 BOM, UTF-16 LE/BE, Latin-1 (keeps LF/CRLF; refuses > 50 MB).
- CUPS `lp` printing (disabled with tooltip when `lp` is missing).
- Live dark/light mode via XDG portal (Luna stays light), EN/DE UI (`Strg`/`Umschalt`/`Entf`), AccessKit labels.

## Install

**Finished program (Linux x86_64):** download the archive from
[Releases](https://github.com/CopyPasteUser/Ricepaper/releases/latest), unpack it and run
`./install.sh`. It installs for your user only; no root rights and no Rust needed.

**From source:** needs a current [Rust toolchain](https://rustup.rs/).

```bash
git clone https://github.com/CopyPasteUser/Ricepaper.git
cd Ricepaper
./install.sh
ricepaper [file...]
```

Develop: `cargo test` and `cargo clippy --all-targets -- -D warnings`.

## Shortcuts

`Ctrl+N/O/S/Shift+S/P/W/Q` · `Ctrl+Z/Y` · `Ctrl+F/H/G` · `F3` / `Shift+F3` · `F5` · `Ctrl +/-/0` · `F1`

## Configuration

`~/.config/ricepaper/config.toml` (0.1.0 configs auto-migrate). Env: `RICEBOWL_RICE=<windows10|luna|macos|phantom>`, `RICEBOWL_COLOR_SCHEME=prefer-dark`.

## Limits

Original artwork recreating the feel of Notepad, XP Notepad, and TextEdit (no MS/Apple assets, fonts, or logos). Window title bars come from the compositor, except in Phantom. Mac menu bar sits inside the window (`Ctrl` labels instead of `Cmd`). File/font/print dialogs are built-in rather than XDG portals. Printing sends plain text via `lp` without print preview. Syntax highlighting is a lightweight scanner, not a full parser.

## Riceware

Ricepaper is part of the Riceware suite for [RiceBowl](https://github.com/CopyPasteUser/Ricebowl):
[RiceField](https://github.com/CopyPasteUser/Ricefield) · [Taskotto](https://github.com/CopyPasteUser/Taskotto) · [RiceView](https://github.com/CopyPasteUser/Riceview) ·
[RiceCalc](https://github.com/CopyPasteUser/Ricecalc) · [RiceBale](https://github.com/CopyPasteUser/Ricebale) · [RiceSack](https://github.com/CopyPasteUser/Ricesack)

## License

MIT licensed. Independent of Microsoft and Apple.
