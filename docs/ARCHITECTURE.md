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
