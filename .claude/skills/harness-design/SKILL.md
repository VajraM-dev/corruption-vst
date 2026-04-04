---
name: harness-design
description: |
  Multi-agent harness design patterns for long-running application development. Use when building
  complete applications, designing agent architectures, creating evaluation criteria, writing
  sprint contracts, or debugging multi-agent coordination issues. Triggers on: "build an app",
  "harness design", "agent architecture", "sprint contract", "evaluation criteria", "QA grading".
---

# Harness Design Patterns for Long-Running Application Development

## Overview

This skill encodes patterns from Anthropic's engineering work on multi-agent harnesses for
autonomous software engineering. These patterns apply when building rich applications over
multi-hour coding sessions using Planner → Generator → Evaluator architectures.

## Pattern 1: GAN-Inspired Generator + Evaluator Loop

Separate the agent doing work from the agent judging it. Agents tend to praise their own
work even when quality is mediocre. A standalone evaluator tuned for skepticism is far more
tractable than making a generator self-critical.

**Implementation:**
- Generator writes code and self-tests
- Evaluator tests the running app independently (via Playwright or similar)
- Evaluator grades against hard-threshold criteria
- Generator receives detailed feedback and fixes issues
- Loop until all criteria pass (max 3 iterations per sprint)

## Pattern 2: Sprint Decomposition

Break the build into sprints. Each sprint implements one feature. This keeps the generator
focused and prevents context from becoming overwhelming.

**Sprint Contract Negotiation:**
Before coding, Generator and Evaluator agree on testable success criteria. This prevents
building the wrong thing and gives QA concrete items to verify.

A good criterion: "User clicks New Project → modal appears with name and description fields"
A bad criterion: "The project dashboard works properly"

## Pattern 3: Design Criteria That Drive Quality

Four grading dimensions with hard thresholds:

| Criterion | Threshold | Weight |
|---|---|---|
| Product Depth | 7/10 | High — does it feel like a real product? |
| Functionality | 7/10 | High — does everything work end to end? |
| Visual Design | 6/10 | Standard — cohesive identity, no AI slop |
| Code Quality | 6/10 | Standard — clean structure, proper types |

**AI Slop Indicators (auto-penalize):**
- Purple/blue gradients over white cards
- Rounded corners on everything with no variation
- Generic dashboard layouts (sidebar + header + card grid)
- Stock icons without customization
- Gradient text as decoration
- Hero sections with centered text and single gradient CTA

## Pattern 4: File-Based Agent Communication

All inter-agent handoffs happen through files:
- `spec.md` — Planner output
- `sprint_contract.md` — negotiated success criteria
- `sprint_status.md` — Generator self-report
- `evaluation_report.md` — Evaluator assessment

This makes handoffs explicit, debuggable, and resumable.

## Pattern 5: Context Management

**Compaction (preferred for capable models like Opus 4.6):**
- Single continuous session with automatic compaction
- Set `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE=80` for earlier compaction

**Context Resets (for models with context anxiety):**
- Clear context between sprints
- Structured handoff artifact carries state to next session
- Use when the model rushes to finish or quality degrades late

## Pattern 6: Evaluator Calibration

The evaluator needs iterative tuning:
1. Read evaluator logs after each run
2. Find where its judgment diverges from yours
3. Update the evaluator prompt to fix those gaps
4. Repeat across several runs
5. Use few-shot examples with score breakdowns for calibration

## Pattern 7: Harness Simplification

Every component is a bet against the model. With each new model release:
1. Run the harness as-is
2. Remove one component at a time
3. Compare output quality
4. Keep the simplest version that maintains quality

**Opus 4.6 simplifications:**
- Sprint decomposition may be unnecessary (model sustains longer tasks)
- Single end-of-build QA pass may suffice instead of per-sprint
- Context resets likely unnecessary (better long-context handling)

## Common Failure Modes

| Failure | Fix |
|---|---|
| Generator leaves stubs | Criteria explicitly penalize stubs. Evaluator checks live. |
| Evaluator too lenient | Prompt: "If you talk yourself into a PASS, it's a FAIL" |
| Features display-only | Contracts specify interactive behaviors, not just display |
| Broken frontend↔backend wiring | Evaluator tests end-to-end flows |
| Score inflation | Calibrate with few-shot examples |
| Infinite fix loops | Cap at 3 retries per sprint |
