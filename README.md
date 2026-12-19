# Ricepaper

A small, lightweight text editor for the [RiceBowl](https://github.com/CopyPasteUser/Ricebowl)
desktop, in the same family as Taskotto and Ricefield. Written in Rust with egui/eframe.
Its look follows the active rice.

## Features

- Tabs, open / save / save as (built-in file dialog), files from the command line,
  "Save changes?" prompt on closing a tab or quitting, recent files (10).
- Find, find next/previous, replace, replace all (optional case matching), go to line.
- Word wrap, zoom (Ctrl +/-/0), monospace or proportional font.
- Status bar with line/column, line endings (LF/CRLF are detected and kept) and encoding
  (UTF-8, UTF-8 BOM, UTF-16, with a Latin-1 fallback for files that are not valid UTF-8).
- Files over 50 MB are refused; files that look binary ask for confirmation first.
- English and German UI (follows `LANG`, or choose under View > Language).
- Skins: **Windows 10**, **Luna**, **Mac**, or **System**, which follows the active RiceBowl rice
  (`RICEBOWL_RICE`, the DE recipe id, or the generated Ricefield profile; falls back to Windows 10).

Shortcuts: Ctrl+N/O/S/Shift+S/W/Q, Ctrl+F/H/G, F3 / Shift+F3, Ctrl +/-/0, F1 for the list.

## Skins are approximations

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
Window title bars and buttons come from the window manager (the rice), not from Ricepaper.

## Build and install

```
./install.sh        # cargo install to ~/.cargo/bin, desktop entry and icon in ~/.local/share
cargo test
```

Settings live in `~/.config/ricepaper/config.toml`.

## Not done yet

No syntax highlighting, no encoding picker, no printing, no undo history across tabs beyond
what the text widget provides, and no native (portal) file dialog: the dialog is drawn by Ricepaper.

MIT licensed.
