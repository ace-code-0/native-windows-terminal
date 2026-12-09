# Native Windows Terminal (NWT)

A Windows-first native terminal emulator built with Rust.

NWT aims to provide a genuinely native Windows desktop experience,
with browser-style tabs, reliable terminal interaction, and compatibility
with existing developer tools.

## Motivation

Existing Windows terminal applications demonstrate that terminal
emulation and desktop application design are separate engineering problems.

NWT focuses on the desktop experience:

- Browser-style tabs integrated with Windows window controls.
- Predictable tab sizing and reordering.
- Native Windows keyboard and mouse conventions.
- Reliable TUI rendering, resizing, and input.
- Compatibility with PowerShell, CMD, WSL, and developer tools.
- Minimal interference with existing shell configurations.

## Design Goals

### Window and Tabs

- Windows-native window management.
- System caption buttons and Snap integration.
- Custom tab management without XAML TabView.
- Hide the tab strip when only one tab exists, while retaining
  Windows caption buttons.
- Prefer content-based tab widths with a maximum-width constraint.
- Never stretch tabs merely to fill the available window width.
- Support tab creation, closing, selection, and reordering.

### Terminal Interaction

- Ctrl+C copies when text is selected; otherwise it sends Ctrl+C
  to the running process.
- Ctrl+V pastes.
- Right-click copies when a selection exists; otherwise it pastes.
- Correct bracketed paste handling.
- Reliable mouse reporting and terminal resizing.
- CJK text, IME, Unicode, and font fallback support.

### Shell Compatibility

- PowerShell 7, Windows PowerShell, CMD, and WSL.
- Respect the user's existing PowerShell profile and prompt.
- Do not require proprietary shell hooks or agent runtimes.
- Shell integration must be optional and non-invasive.

## Engineering Principles

1. Research before implementation.
2. Prefer interoperability over reinvention.
3. Reuse proven components where appropriate.
4. Prefer native Windows integration.
5. Keep application UI independent from terminal emulation.
6. Avoid unnecessary frameworks and dependencies.
7. Validate real TUI workloads, not just screenshots.

## Technology Status

- Language: Rust.
- Platform: Windows.
- Windowing: under investigation.
- Terminal backend: under investigation.
- VT implementation: under investigation.
- Renderer: undecided.
- PTY: Windows ConPTY is the primary candidate.

See [Architecture](docs/ARCHITECTURE.md) and [Plan](PLAN.md).

## Development Status

Early research and prototype planning.

No production features are implemented yet.
