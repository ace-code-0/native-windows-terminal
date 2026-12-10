# Development Plan

## Current Status

- [x] Native window prototype.
- [x] Custom title-bar prototype.
- [x] Tab management prototype.
- [ ] Window and tab acceptance.

## Current Slice: Bug Fixes

- [ ] Fix tab layout overflow.
- [ ] Fix stale layout during drag reordering.
- [ ] Fix caption button press/release behavior.
- [ ] Fix tab button click cancellation.
- [ ] Handle DPI changes.
- [ ] Review unsafe window state access.
- [ ] Verify window and tab behavior.

## Next Slice: Session Service

- [ ] Research existing ConPTY implementations.
- [ ] Define session ownership and lifecycle.
- [ ] Start a PowerShell process through ConPTY.
- [ ] Verify input, output, resize, and shutdown.

## Later

- VT engine and terminal rendering.
- Clipboard, Unicode, and IME.
- Independent tab sessions.
- TUI compatibility.
- Performance and stability.

## Workflow

Small slices, short feedback loops, daily documentation updates.
Refactor when needed. Do not refactor everything in advance.
