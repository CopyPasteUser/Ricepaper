<div align="center">

<img src="assets/icons/ricepaper-128.png" alt="Ricepaper application icon" width="88">

# Ricepaper

**A small Rust text editor with three desktop personalities.**

Lightweight Linux text editor (`Rust` + `egui`) that follows [RiceBowl](https://github.com/CopyPasteUser/Ricebowl)'s active rice (Cobalt / Windows 10, Luna / XP, Meridian / macOS).

[RiceField](https://github.com/CopyPasteUser/Ricefield) · [Taskotto](https://github.com/CopyPasteUser/Taskotto) · [Ricepaper](https://github.com/CopyPasteUser/Ricepaper) · [RiceView](https://github.com/CopyPasteUser/Riceview) · [RiceCalc](https://github.com/CopyPasteUser/Ricecalc) · [RiceBale](https://github.com/CopyPasteUser/Ricebale) · [RiceSack](https://github.com/CopyPasteUser/Ricesack)

**Linux** · **X11 and Wayland** · **MIT licensed**

</div>

| Cobalt (Windows 10) | Luna (XP) | Meridian (macOS) |
| :---: | :---: | :---: |
| [![Windows 10 skin](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![XP Luna skin](docs/screenshots/luna.png)](docs/screenshots/luna.png) | [![macOS skin](docs/screenshots/macos.png)](docs/screenshots/macos.png) |

*Unedited captures of the running app.*

## Features

- Tabs, drag-and-drop open, open/save/save as (built-in dialog), recent files (10), unsaved-changes prompt.
- Undo/redo, cut/copy/paste/delete, find/replace (case-sensitive optional), go to line, Time/Date (`F5`).
- Word wrap, font picker (8–48 pt), light syntax highlighting for Markdown, JSON, TOML, shell, Python, Rust (skipped > 1 MB).
- Encodings: UTF-8, UTF-8 BOM, UTF-16 LE/BE, Latin-1 (keeps LF/CRLF; refuses > 50 MB).
- CUPS `lp` printing (disabled with tooltip when `lp` is missing).
- Live dark/light mode via XDG portal (Luna stays light), EN/DE UI (`Strg`/`Umschalt`/`Entf`), AccessKit labels.

## Shortcuts

`Ctrl+N/O/S/Shift+S/P/W/Q` · `Ctrl+Z/Y` · `Ctrl+F/H/G` · `F3` / `Shift+F3` · `F5` · `Ctrl +/-/0` · `F1`

## Install

```bash
git clone https://github.com/CopyPasteUser/Ricepaper.git
cd Ricepaper
./install.sh
ricepaper [file...]
```

Develop: `cargo test` and `cargo clippy --all-targets -- -D warnings`.

## Configuration

`~/.config/ricepaper/config.toml` (0.1.0 configs auto-migrate). Env: `RICEBOWL_RICE=<windows10|luna|macos|phantom>`, `RICEBOWL_COLOR_SCHEME=prefer-dark`.

## What is approximate

Original artwork recreating the feel of Notepad, XP Notepad, and TextEdit (no MS/Apple assets, fonts, or logos). Window title bars come from the compositor. Mac menu bar sits inside the window (`Ctrl` labels instead of `Cmd`). File/font/print dialogs are built-in rather than XDG portals. Printing sends plain text via `lp` without print preview. Syntax highlighting is a lightweight scanner, not a full parser.

## License

MIT licensed. Independent of Microsoft and Apple.
