# fish_novel

English | [中文](README_zh.md)

A transparent overlay novel reader built with Rust. Currently implemented as a native macOS window.

## Status

- macOS only (`src/macos_ui.rs`)
- Transparent, borderless floating window with single-line text display
- Global hotkeys for paging, toggle-always-on-top, and hide/show
- Automatically saves reading progress and restores it on next launch

## Features

### Reading

- Reads from a local `.txt` file on demand — never loads the whole file at once
- Reads line by line, then splits each line into chunks of `chars_per_line` for display
- Next/prev navigation is based on a chunk history (not chapter-based paging)
- Shows hints at boundaries: `[ 已到达开头 ]`, `[ 已到达末尾 ]`

### Window

- Borderless transparent window, draggable
- Toggle always-on-top
- Hide/show window
- Hover tooltip shows: page number, percentage progress, always-on-top state

### Progress

- Progress file: `progress.json`
- Saved fields: `novel_path`, `byte_offset`, `line_number`
- Updated and persisted only when paging
- Progress resets automatically when `novel_path` changes

## Quick Start

### Requirements

- Rust stable (edition 2021)
- macOS (requires Cocoa/ObjC dependencies to compile)

### Run

1. Place `config.json` in the project root (auto-generated with defaults if missing)
2. Set `novel_path` in `config.json` to your novel file path
3. Launch:

```bash
cargo run --release
```

## Configuration

Config file path: `./config.json`

| Field | Type | Description |
|-------|------|-------------|
| `novel_path` | string | Path to the novel file |
| `opacity` | float | Background opacity (`0.0 ~ 1.0`) |
| `font_size` | u32 | Font size in px |
| `chars_per_line` | usize | Characters shown per screen (sliced by char) |
| `font_color` | string | Font color (`#RRGGBB`) |
| `window_x` | i32 | Initial window X coordinate |
| `window_y` | i32 | Initial window Y coordinate |
| `hotkey_next` | string | Next page hotkey |
| `hotkey_prev` | string | Previous page hotkey |
| `hotkey_toggle_top` | string | Toggle always-on-top hotkey |
| `hotkey_hide` | string | Hide/show hotkey |

Default hotkeys:

- `Alt+Right`: next page
- `Alt+Left`: previous page
- `Alt+T`: toggle always-on-top
- `Alt+H`: hide/show

Supported modifiers: `Alt`, `Ctrl`, `Shift`, `Meta`.
Supported main keys: `A-Z`, arrow keys, `Space`, `Enter`, `Esc`, `Tab`, `F1-F12`.

## Project Structure

```text
fish_novel/
├── Cargo.toml
├── config.json          # runtime config (auto-generated if missing)
├── progress.json        # reading progress (generated at runtime)
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── reader.rs
│   ├── progress.rs
│   ├── hotkey.rs
│   └── macos_ui.rs
└── README.md
```

## Known Limitations

- Non-macOS platforms currently only print a message; no UI is launched
- Text is read as UTF-8; GBK-encoded files should be converted first
- `progress.json` is always saved in the current working directory
