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

- [ ] Inline close buttons in the navigator list.
- [ ] Stable tab identifiers in the navigator.
- [ ] Keep navigator open during consecutive tab closing.
- [ ] Remove unused layout assignment warning.
