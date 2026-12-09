# Development Plan

Status: Pre-implementation

The project uses two development machines.

## Workflow

### Work Computer

- Research and documentation.
- Architecture decisions.
- README and PLAN maintenance.
- Issue and milestone management.
- Commit and push.

### Home Computer

- Rust implementation.
- Native Windows API experiments.
- MSVC builds.
- Debugging and profiling.
- Manual interaction tests.

Both machines use the same GitHub repository.

Do not develop simultaneously on the same branch.

---

# Phase 0 - Project Foundation

Each task is a 15-minute timebox.

- [x] Create GitHub repository.
- [ ] Establish product scope.
- [ ] Document UX requirements.
- [ ] Document architecture candidates.
- [ ] Establish acceptance criteria.
- [ ] Review and commit initial documentation.

Exit criteria: the project has a clear scope and unresolved
technical questions are explicitly recorded.

# Phase 1 - Research

## Windowing

- [ ] R1. Read Microsoft's DWM custom frame documentation.
- [ ] R2. Identify the minimum Win32 APIs needed for a native window.
- [ ] R3. Investigate system caption button integration.
- [ ] R4. Compare direct Win32 and winit.
- [ ] R5. Inspect DPI and window resize behavior.

## Tabs

- [ ] R6. Define tab state and identity.
- [ ] R7. Define preferred, minimum and maximum widths.
- [ ] R8. Investigate title-bar hit testing.
- [ ] R9. Investigate drag-and-drop and tab reordering.
- [ ] R10. Define single-tab behavior.

## Terminal Backend

- [ ] R11. Investigate ConPTY process lifecycle.
- [ ] R12. Investigate ConPTY resize and input behavior.
- [ ] R13. Evaluate Rust ConPTY libraries and bindings.
- [ ] R14. Inspect libghostty-vt integration requirements.
- [ ] R15. Compare renderer candidates.

Exit criteria: a documented implementation path with no
unexamined critical dependencies.

# Phase 2 - Native Window Prototype

Home computer only.

Each item is a 15-minute task.

- [ ] P1. Initialize a minimal Rust project.
- [ ] P2. Create a native Win32 window.
- [ ] P3. Implement the message loop.
- [ ] P4. Verify minimize, maximize and close.
- [ ] P5. Verify window resizing and movement.
- [ ] P6. Investigate DWM custom frame.
- [ ] P7. Extend the client area into the title bar.
- [ ] P8. Preserve system caption buttons.

Exit criteria: a working native window without a terminal.

# Phase 3 - Tab Prototype

- [ ] P9. Define stable Tab IDs and state.
- [ ] P10. Render a minimal tab strip.
- [ ] P11. Implement content-based preferred widths.
- [ ] P12. Implement maximum-width constraints.
- [ ] P13. Implement constrained shrinking.
- [ ] P14. Implement tab selection.
- [ ] P15. Implement tab creation and closing.
- [ ] P16. Implement tab reordering.
- [ ] P17. Test single-tab behavior.
- [ ] P18. Test caption button hit testing.

Exit criteria: browser-style tabs work independently of
terminal emulation.

# Phase 4 - PTY Prototype

- [ ] P19. Create a ConPTY session.
- [ ] P20. Spawn PowerShell 7.
- [ ] P21. Implement input transport.
- [ ] P22. Implement output transport.
- [ ] P23. Implement session termination.
- [ ] P24. Implement resize propagation.

Exit criteria: a shell can run in a terminal session.

# Phase 5 - VT and Rendering

- [ ] P25. Select the VT engine.
- [ ] P26. Integrate the parser.
- [ ] P27. Render basic text.
- [ ] P28. Implement cursor positioning.
- [ ] P29. Implement scrolling.
- [ ] P30. Implement selection.
- [ ] P31. Implement clipboard.
- [ ] P32. Verify CJK and IME.
- [ ] P33. Verify bracketed paste.
- [ ] P34. Verify TUI mouse interaction.

Exit criteria: interactive TUI applications work correctly.

# Phase 6 - Integration and Validation

- [ ] V1. Test PowerShell 7.
- [ ] V2. Test Windows PowerShell.
- [ ] V3. Test CMD and WSL.
- [ ] V4. Test Codex TUI.
- [ ] V5. Test Vim.
- [ ] V6. Test window resizing during TUI operation.
- [ ] V7. Test clipboard interaction.
- [ ] V8. Test CJK and IME.
- [ ] V9. Measure startup time and memory.
- [ ] V10. Test long-running sessions.

Exit criteria: documented results and reproducible test cases.

---

## Working Agreement

- Every implementation task should have a clear acceptance criterion.
- Prefer small, independently testable changes.
- Do not introduce a framework without a demonstrated need.
- Do not claim a feature is implemented before testing it.
- Record architectural changes in docs.
- Keep research and implementation commits separate.
