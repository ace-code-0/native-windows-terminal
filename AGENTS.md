# Engineering Rules

## Principles

- Keep implementation simple and refactoring easy.
- Research before implementation.
- Reuse before reinventing.
- Solve current problems, not hypothetical ones.
- Preserve existing behavior unless explicitly changing it.

## Rust

- Prefer small, cohesive modules.
- Target 200–300 lines per file.
- Review responsibilities when a file exceeds 500 lines.
- Do not split files merely to reduce line count.
- Encapsulate repeated Win32 operations.
- Prefer RAII and minimize unsafe code.
- Avoid speculative abstractions and unnecessary dependencies.

## Workflow

- One focused slice at a time.
- Keep bug fixes, refactoring, and features separate.
- Add regression tests where practical.
- Report actual test results.
- Never confuse implemented with verified.
- Update documentation as problems and decisions emerge.
