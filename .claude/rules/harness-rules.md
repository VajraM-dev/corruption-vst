---
paths:
  - ".harness/**"
  - "frontend/**"
  - "backend/**"
---

# Harness Build Rules

## Sprint Discipline
- Never skip sprint contract negotiation. Always write the contract before coding.
- Never mark a sprint as complete without self-testing every criterion.
- Always commit to git after each sprint with message format: `sprint-N: [description]`

## Code Standards
- All TypeScript files must have proper types. No `any` unless unavoidable.
- All Python files must have type hints on function signatures.
- All API endpoints must have error handling that returns meaningful error messages.
- No `console.log` or `print` statements left in production code.
- No `// TODO` or placeholder functions in submitted sprints.

## Design Standards
- Follow the visual design direction from `.harness/spec.md` for all UI work.
- Use the full viewport. No fixed-height panels that waste space.
- Every interactive element needs hover, focus, and active states.
- Loading states for all async operations. Error messages for all failure cases.
- Empty states when there's no data.

## Evaluation Standards
- A feature that "mostly works" is a FAIL.
- A stub implementation is a FAIL.
- A display-only component that should be interactive is a FAIL.
- Any regression in previously passing features is a FAIL.
- All four grading criteria must meet their thresholds.
