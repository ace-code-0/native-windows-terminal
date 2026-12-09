# Architecture and Technical Decisions

Status: Research / Prototype

This document distinguishes confirmed project requirements from
technical choices that still require investigation.

## 1. Application Structure

The application should keep these responsibilities separate:

- Window management
- Tab and pane management
- Terminal session lifecycle
- PTY transport
- VT parsing and terminal state
- Text shaping and rendering
- Clipboard and input handling
- Shell integration

The UI must not own terminal emulation logic.

## 2. Decisions and Candidates

| Area | Current direction | Status |
|---|---|---|
| Language | Rust | Chosen |
| Platform | Windows-first | Chosen |
| Window API | Native Win32 | Prototype candidate |
| Rust bindings | windows-rs | Candidate |
| Window abstraction | Direct Win32 vs winit | Open |
| UI | Custom lightweight UI | Direction |
| Tab implementation | Independently managed | Direction |
| XAML TabView | Avoid in initial prototype | Constraint |
| PTY | ConPTY | Primary candidate |
| VT engine | Investigate libghostty-vt | Open |
| Renderer | Not selected | Open |
| Shell integration | Optional and non-invasive | Requirement |

## 3. Window and Tab Architecture

The application should investigate a custom Windows window frame
using native Windows APIs.

Requirements:

- Preserve system caption buttons.
- Preserve normal window movement, resizing, maximizing and Snap.
- Integrate the tab strip into the title-bar region.
- Avoid dependence on XAML TabView.
- Keep tab state independent of the window implementation.

### Tab Sizing

Preferred width should be based on content.

A tab should have:

- Preferred width derived from its title and controls.
- A maximum width.
- A minimum width used only when space is constrained.
- Truncation for titles that exceed available width.

Unused horizontal space should remain unused.

### Tab Visibility

When there is only one tab, the tab strip may be hidden.
Windows caption buttons must remain visible.

## 4. Terminal Backend

Investigate Windows ConPTY for:

- Process creation and termination.
- Input and output transport.
- Terminal dimensions.
- Resize notifications.
- Child process lifecycle.

Do not implement a custom PTY layer before evaluating existing
Windows-native APIs and Rust bindings.

## 5. VT Engine

libghostty-vt is an important candidate.

Before adoption, investigate:

- Windows compatibility.
- Rust integration and FFI boundaries.
- Build dependencies.
- Licensing.
- VT feature coverage.
- State and rendering interfaces.
- Maintenance and upgrade strategy.

Do not assume the entire Ghostty application must be embedded.

## 6. Renderer

No renderer has been selected.

Evaluate candidates against:

- Text shaping and font fallback.
- CJK and emoji.
- IME composition.
- GPU resource usage.
- Scrollback performance.
- Selection and cursor rendering.
- Windows DPI scaling.
- Maintenance complexity.

Avoid selecting a UI framework simply because it provides widgets.

## 7. Shell Integration

NWT must not take ownership of the user's prompt by default.

Avoid:

- Replacing PowerShell prompt functions.
- Modifying profiles without permission.
- Mandatory hooks.
- Proprietary agent orchestration.

Prefer existing shell protocols and optional integrations.

## 8. Clipboard and Input Contract

Desired Windows interaction:

| Input | Behavior |
|---|---|
| Ctrl+C with selection | Copy |
| Ctrl+C without selection | Send interrupt |
| Ctrl+V | Paste |
| Right-click with selection | Copy |
| Right-click without selection | Paste |
| Shift+Insert | Paste |

Selection and clipboard behavior must not break TUI applications.

## 9. Explicit Non-goals for the Initial Prototype

- WebView / Electron UI.
- WinUI 3 / XAML TabView.
- A proprietary shell or agent runtime.
- Reimplementing a VT parser without justification.
- Building a cross-platform UI framework.
- Replacing existing developer tools.

GPUI and egui are not initial dependencies.

## 10. Open Questions

1. Direct Win32 or winit?
2. How should the custom title bar interact with DWM?
3. Is libghostty-vt suitable for our Windows target?
4. Which rendering backend offers the best balance?
5. How should ConPTY sessions be isolated from tab state?
6. How should selection and right-click behave inside TUI applications?

These questions should be resolved through small prototypes and
documented evidence, not assumptions.
