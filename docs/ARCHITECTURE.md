# Architecture

## Current

- Rust + Win32 + DWM.
- GDI for window chrome, not necessarily terminal rendering.
- Independent tab identity and ordering.

## Module Boundaries

- window: native window lifecycle and messages.
- tabs: tab state, layout, interaction, and drawing.
- ui: reusable UI primitives when needed.
- terminal: future terminal session state.
- pty: future process transport.
- renderer: future terminal content rendering.

Extract modules only when their responsibilities justify it.
Keep platform-independent logic testable.

## Contracts

- Tabs and caption controls share the same title-bar row.
- The new-tab button remains visible with a single tab.
- Tabs must not overlap caption controls.
- Ctrl+C copies a selection or sends an interrupt.
- Ctrl+V pastes.
- Right-click copies a selection or pastes.
- Preserve existing shell profiles and prompts.

## Open Decisions

- ConPTY integration.
- VT engine, including libghostty-vt.
- Terminal renderer.
- Session lifecycle and ownership.

## Tab UX

- Keep the tab navigator permanently visible at the left.
- Keep the new-tab button accessible regardless of tab count.
- Shrink tabs when space is constrained; never overlap caption controls.
- Preserve close-button positions during consecutive tab closing.
- Restore adaptive widths when the pointer leaves the tab strip
  or interacts with the content area.
- Execute button actions on release, allowing click cancellation.
- Clicking the navigator opens the tab list.
- Dragging the navigator moves the window.
- Detaching tabs into new windows is deferred.
- Keep the original close-button position when closing tabs consecutively in either direction.

## Preview Release

2026-12-16 — Initial interactive terminal preview.

The current terminal uses portable-pty for ConPTY transport,
vt100 for screen state, and GDI for rendering.

Session ownership follows stable TabId values.
Blocking process I/O runs outside the UI thread.

Full terminal protocol compatibility and deterministic
session cleanup remain under development.

## Interaction Architecture — 2026-12-17

### Navigator

The navigator is a custom rendered list with stable TabId-based
selection and inline close actions.

Closing a tab does not renumber other tabs.
The navigator remains open during consecutive closing.

### Tab Layout

Normal and frozen layouts respect each tab's preferred width.
Closing down to one tab terminates the frozen layout.

Closing the final tab initiates native window shutdown.
The internal tab collection remains non-empty until window destruction.

### Mouse Input Routing

The terminal reads the application's mouse reporting mode
and encoding from the VT parser.

- Native chrome retains its own mouse interactions.
- Normal shells use terminal text selection.
- Mouse-aware TUI applications receive VT mouse events.
- Shift-drag overrides application mouse reporting.
- SGR, legacy and UTF-8 mouse encodings are supported.

### Selection and IME

Terminal selection reverses the effective cell foreground
and background colors.

IME composition uses the terminal font and cursor coordinates.

### Resize Safety

Minimized and transient unusable viewports must not resize
the underlying ConPTY session or VT parser.

Normal resize history preservation remains a separate concern
for the upcoming scrollback implementation.
