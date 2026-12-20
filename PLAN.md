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

- [x] Scrollback and mouse wheel.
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

- [x] Per-session scrollback buffer.
- [x] Mouse-wheel history navigation.
- [x] Preserve history during vertical resizing.
- [x] Reflow wrapped lines during horizontal resizing.
- [x] Separate normal and alternate screens.
- [ ] Return to live viewport on keyboard input.
- [ ] Configurable history capacity (initial default: 10000 lines).

### Next Release

v0.1.0 after session lifecycle, safety review and final acceptance.

## Release 1 — Visual Identity

- [ ] Design an NWT engineering-style wordmark.
- [ ] Generate favicon and multi-resolution Windows ICO.
- [ ] Embed the icon into the executable.
- [ ] Verify taskbar, Alt+Tab and Explorer appearance.


## Release 1 — Terminal Core Milestone

- [x] Scrollback navigation and draggable scrollbar.
- [x] Vertical resize history preservation.
- [x] Normal-screen horizontal reflow.
- [x] Baseline VT keyboard and mouse input.
- [x] Bracketed paste.
- [x] Basic terminal query responses.
- [x] Adaptive new-tab button positioning.
- [x] Symmetric DPI-aware new-tab icon.

### Remaining Release Tasks

- [ ] Session lifecycle and concurrent startup reliability.
- [ ] Process, thread and ConPTY resource cleanup.
- [ ] Win32 safety review.
- [ ] Final PowerShell and Codex regression.
- [ ] App icon integration.
- [ ] Final documentation audit.
- [ ] Build and publish v0.1.0.
