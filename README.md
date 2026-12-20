<div align="center">

<img src="assets/icons/ricepaper-128.png" alt="Ricepaper application icon" width="88">

# Ricepaper

**A small Rust text editor with three desktop personalities.**

A lightweight Linux text editor (Rust + egui) that looks like Notepad, XP Notepad or
TextEdit, and follows the rice of [RiceBowl](https://github.com/CopyPasteUser/Ricebowl).
Part of the Riceware suite, next to [RiceField](https://github.com/CopyPasteUser/Ricefield)
and [Taskotto](https://github.com/CopyPasteUser/Taskotto).

[Features](#features) - [Skins](#skins) - [Install](#install) - [Configuration](#configuration)

**Linux** - **X11 and Wayland** - **MIT licensed**

</div>

| Windows 10 | XP Luna | macOS |
| :---: | :---: | :---: |
| [![Windows 10 skin](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![XP Luna skin](docs/screenshots/luna.png)](docs/screenshots/luna.png) | [![macOS skin](docs/screenshots/macos.png)](docs/screenshots/macos.png) |

Every picture is an unedited capture of the running app.

## Features

- Tabs (the tab strip appears once a second document is open), open / save / save as
  (built-in file dialog), files from the command line, "Save changes?" prompt on closing a
  tab or quitting, recent files (10).
- **Edit**: Undo, Redo, Cut, Copy, Paste, Delete, Select All, Time/Date (F5, Notepad format:
  `14:05 19.12.2026` in German, `2:05 PM 12/19/2026` in English).
- Find, find next/previous, replace, replace all (optional case matching), go to line.
- **Format**: word wrap, Font... dialog (monospace or proportional, 8-48 pt), light
  **syntax highlighting** for Markdown, JSON, TOML, shell, Python and Rust (can be switched
  off; never for plain `.txt`; skipped above 1 MB so large files stay fast).
- **View**: zoom (Ctrl +/-/0), status bar on/off, skin, light/dark appearance, language.
- **Dark mode**: follows the desktop (`RICEBOWL_COLOR_SCHEME=prefer-dark`, `GTK_THEME=...:dark`,
  then the toolkit's system theme) or can be forced light/dark. Luna stays light, like XP.
- **Encodings**: UTF-8, UTF-8 with BOM, UTF-16 LE/BE and Latin-1 are detected on open; Save As
  has an encoding picker (UTF-8, UTF-8 BOM, UTF-16 LE, Latin-1). Text that Latin-1 cannot
  store is saved as UTF-8 with a notice instead of losing characters. LF/CRLF are kept.
- **Printing** through CUPS `lp` (printer and copies, sent as plain text). Without `lp` the
  menu entry is disabled and says why.
- Drag files onto the window to open them (each in a tab; they replace a blank untitled tab).
- Files over 50 MB are refused; files that look binary ask for confirmation first.
- English and German UI (follows `LANG`, or choose under View > Language); German shortcut
  labels use Strg/Umschalt/Entf.
- Own app icon (`assets/icons/`, SVG plus 16-256 px PNGs), in the blue Riceware style, also the window icon;
  the Wayland app id is `ricepaper`, matching `ricepaper.desktop`.

Shortcuts: Ctrl+N/O/S/Shift+S/P/W/Q, Ctrl+Z/Y, Ctrl+F/H/G, F3 / Shift+F3, F5, Ctrl +/-/0,
F1 for the list.

## Skins

- **Windows 10**: Notepad layout. White page, File / Edit / Format / View / Help menu bar with
  Notepad's wording, flat light-blue menu highlight, status bar with right-aligned cells
  `Ln x, Col y | 100% | Windows (CRLF) | UTF-8`.
- **Luna**: XP Notepad. Beige menu bar with the blue XP selection highlight, white menus,
  sunken edit field, beige status bar with sunken panels and a size grip, XP-style tabs.
- **Mac**: TextEdit in plain-text mode (no formatting toolbar, as in TextEdit's plain text
  documents). Mac menu naming: Ricepaper / File / Edit / Format / View / Window / Help,
  "Name — Edited" window title, Format > Wrap to Page for a centred page column, a Window
  menu listing the open documents, rounded menus with the blue highlight.
- **System** follows the active RiceBowl rice (`RICEBOWL_RICE`, the DE recipe id, or the
  generated Ricefield profile; falls back to Windows 10).

Each skin has its own fonts where installed (Segoe UI / Consolas, Tahoma / Lucida Console,
SF Pro or Inter / Menlo); otherwise fontconfig's closest match is used.

### What is approximate

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
Window title bars and buttons come from the window manager (the rice), not from Ricepaper.
On the Mac skin the menu bar sits inside the window, because Linux has no global menu bar
for this app. Shortcuts are shown as Ctrl (not Cmd). Wrap to Page draws a page-width column;
it is not a print preview. Dialogs (open/save, font, print) are drawn by Ricepaper in the skin's
colours, not by the imitated system, and there is no native (portal) file dialog. Printing
sends plain text to `lp`; there is no page setup or print preview. Highlighting is a simple
scanner, not a parser, so unusual syntax can be coloured wrongly.

## Install

Needs a current [Rust toolchain](https://rustup.rs/) and an X11 or Wayland session.

```bash
git clone https://github.com/CopyPasteUser/Ricepaper.git
cd Ricepaper
./install.sh     # cargo install to ~/.cargo/bin, desktop entry and icons in ~/.local/share
ricepaper [file...]
```

Develop with `cargo test` and `cargo clippy --all-targets -- -D warnings`.

## Configuration

Settings live in `~/.config/ricepaper/config.toml` (0.1.0 files are migrated automatically).
Environment: `RICEBOWL_RICE=<windows10|luna|macos>` picks a skin,
`RICEBOWL_COLOR_SCHEME=prefer-dark` requests dark mode.

## Not done yet

No page setup or print preview, no native (portal) file dialog, no per-document undo history
beyond what the text widget keeps, and no rich text.

Ricepaper is independent of Microsoft and Apple. All bundled graphics are original.
MIT licensed.
