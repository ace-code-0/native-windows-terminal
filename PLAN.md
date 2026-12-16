# Development Plan

## Completed Milestones

- [x] Native window and title bar.
- [x] Tab management and drag reordering.
- [x] Per-monitor DPI support.
- [x] Interactive PowerShell sessions via ConPTY.
- [x] VT parsing and ANSI color rendering.
- [x] Text selection and clipboard.
- [x] Initial IME integration.
- [x] Navigator window dragging.

## Preview Release Gate

- [ ] Verify compact tab closing and overflow.
- [ ] Verify stable new-tab button geometry.
- [ ] Verify navigator frame padding.
- [ ] Build and smoke-test release executable.

## Next Slices

- [ ] Scrollback and mouse wheel.
- [ ] Session lifecycle and concurrent startup reliability.
- [ ] Terminal keyboard and mouse protocol support.
- [ ] TUI compatibility.
- [ ] Unicode rendering and selection improvements.
- [ ] Bracketed paste and terminal protocol responses.
- [ ] Review unsafe Win32 state access.
- [ ] Configuration and shell profiles.
- [ ] Notifications and multiple windows.

## Workflow

Small slices, short feedback loops and human acceptance.
Refactor only when necessary.

## Post-preview Improvements

- [x] Inline close buttons in the navigator list.
- [x] Stable tab identifiers in the navigator.
- [x] Keep navigator open during consecutive tab closing.
- [x] Remove unused layout assignment warning.


## 2026-12-17 — Interaction and TUI Milestone

### Accepted

- [x] Minimize and restore without losing the terminal viewport.
- [x] Preserve valid terminal dimensions during window transitions.
- [x] Navigator inline close buttons.
- [x] Stable tab identifiers.
- [x] Consecutive closing with preferred-width limits.
- [x] Restore natural layout when one tab remains.
- [x] Close the window by closing the final tab.
- [x] Reverse-color terminal selection.
- [x] DPI-aware IME composition font and cursor positioning.
- [x] TUI mouse reporting.
- [x] Codex TUI mouse interaction.
- [x] Shift-drag selection override.

### Next Slice: Scrollback

- [ ] Per-session scrollback buffer.
- [ ] Mouse-wheel history navigation.
- [ ] Preserve history during vertical resizing.
- [ ] Reflow wrapped lines during horizontal resizing.
- [ ] Separate normal and alternate screens.
- [ ] Return to live viewport on keyboard input.
- [ ] Configurable history capacity (initial default: 10000 lines).

### Next Release

v0.1.0-preview.2 after scrollback acceptance and release regression.
