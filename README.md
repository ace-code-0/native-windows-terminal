# Native Windows Terminal (NWT)

A lightweight, native Windows terminal emulator written in Rust.

![First working PowerShell session](docs/screenshots/first-session.png)

## Status

**Release 1 — v0.1.0**

NWT can run interactive PowerShell 7 sessions through Windows ConPTY.

## Implemented

- Browser-style tabs integrated into the title bar.
- Independent PowerShell sessions.
- Native window dragging and caption interactions.
- Per-monitor DPI scaling.
- Tab reordering, overflow and navigation.
- ANSI 16/256 colors and true color.
- Bold, italic, underline and inverse attributes.
- Text selection and native clipboard integration.
- Chinese input and IME candidate positioning.
- Terminal resizing.

## Known Limitations

- Scrollback navigation and resize history preservation are implemented.
- TUI compatibility is incomplete.
- Unicode rendering and selection require further testing.
- Session startup and shutdown require stability improvements.
- Full terminal protocol responses are incomplete.
- Themes and per-tab profile selection are not yet available.

This is an experimental preview, not a production-ready terminal.

## Technology

- Rust 2024
- Win32 and DWM
- GDI rendering
- Windows ConPTY via portable-pty
- vt100 terminal parser

No WebView, Electron, or XAML TabView.

## Build

Requires Windows 11, Rust MSVC and PowerShell 7.

```powershell
cargo build --release --locked
```

Executable: `target/release/nwt.exe`

## Development

- [Development plan](PLAN.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Engineering rules](AGENTS.md)

## Latest Development Milestone

- Stable navigator identities and inline tab closing.
- Preferred-width limits during consecutive tab closing.
- Native shutdown when closing the final tab.
- Improved minimize and restore behavior.
- Reverse-color text selection.
- DPI-aware IME composition.
- VT mouse reporting and initial Codex TUI compatibility.

Release 1 includes scrollback, shell profiles and configurable history capacity.

## Configuration

Optional configuration file:

`%LOCALAPPDATA%\NWT\config.ini`

Supported settings:

- `profile=powershell7` (default)
- `profile=windows-powershell`
- `profile=cmd`
- `history_capacity=10000` (default)
- `history_capacity=0` disables scrollback.

Restart NWT to apply changes.
