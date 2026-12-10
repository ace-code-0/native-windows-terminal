# Native Windows Terminal (NWT)

A lightweight, native Windows terminal emulator built with Rust.

## Goals

- Browser-style tabs integrated into the native title bar.
- Content-based tab widths with a maximum-width constraint.
- Reliable tab management and drag reordering.
- Native Windows keyboard and mouse interactions.
- Reliable TUI rendering, resizing, clipboard, and mouse input.
- Non-invasive shell integration and tool interoperability.
- No WebView, Electron, or XAML TabView.

## Technology

- Rust 2024
- Win32 API via windows-rs
- DWM custom window frame
- GDI for UI chrome
- ConPTY planned
- VT engine and terminal renderer under investigation

## Status

Window and tab prototypes implemented.
Bug fixes and validation are in progress.
Terminal sessions are not yet implemented.

## Development

- [Plan](PLAN.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Engineering rules](AGENTS.md)

## First Working Session

2026-12-11 — PowerShell 7.6.11 running through ConPTY.

![First working PowerShell session](docs/screenshots/first-session.png)
