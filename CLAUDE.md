# Long-Running Application Builder

## Project Overview

This project uses a **three-agent harness architecture** (Planner → Generator → Evaluator) for building rich full-stack applications through multi-hour autonomous coding sessions. The design is inspired by GAN-style feedback loops where a generator produces work and an evaluator critiques it.

## Architecture

- **Planner Agent** — Expands a 1–4 sentence user prompt into a full product spec
- **Generator Agent** — Builds the application sprint by sprint against the spec
- **Evaluator Agent** — Tests the running app via Playwright, grades against hard criteria, and sends detailed feedback

## Agent Teams

This project supports Claude Code Agent Teams for parallel work. Enable with:

```
CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1
```

Use `/build-app` to launch the full three-agent harness as a coordinated team.
Use `/spawn-team` to spin up a custom agent team for any task.

## Default Tech Stack

- **Frontend:** React + Vite + TypeScript + Tailwind CSS
- **Backend:** FastAPI (Python) with type hints
- **Database:** SQLite (dev) / PostgreSQL (prod)
- **QA Tooling:** Playwright MCP
- **Version Control:** Git (commit after each sprint)

## Key Principles

1. **Separate generation from evaluation.** Never let the builder grade its own work.
2. **Decompose into sprints.** One feature at a time. Each sprint has a negotiated contract.
3. **Use files for handoff.** Specs, contracts, and reports are `.md` files in `.harness/`.
4. **Make quality gradable.** Four criteria: Product Depth, Functionality, Visual Design, Code Quality. Hard thresholds.
5. **Simplify ruthlessly.** Every harness component is a bet against the model. Re-test assumptions with each new model.

## File Structure

```
.harness/
├── spec.md                    # Planner output
├── sprint-N/
│   ├── sprint_contract.md     # Negotiated between Generator + Evaluator
│   ├── sprint_status.md       # Generator self-report
│   └── evaluation_report.md   # Evaluator assessment
```

## Design Standards

- No "AI slop" (purple gradients, white cards, generic dashboards)
- Follow the design direction from the spec
- Full viewport usage — no fixed-height panels wasting space
- Every feature wired end to end — no stubs, no TODOs in production code

## Commands

- `/build-app` — Launch the full Planner → Generator → Evaluator pipeline
- `/spawn-team` — Create a custom agent team for parallel work
