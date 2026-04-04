---
description: Spawn a Claude Code Agent Team with Planner, Generator, and Evaluator teammates working in parallel on a shared project.
---

# Spawn Agent Team — Parallel Build Harness

You are creating a **Claude Code Agent Team** for building a full-stack application. Agent teams coordinate multiple Claude Code sessions working together with shared tasks and inter-agent messaging.

## Prerequisites Check

Before proceeding, verify:
1. `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` is set to `1` in settings or environment.
2. The user has provided a prompt describing what to build.

If agent teams are not enabled, tell the user:
```
Agent teams are experimental. Enable them by adding this to .claude/settings.json:
{
  "env": {
    "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1"
  }
}
Or set the environment variable: export CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1
```

## Team Structure

Create an agent team with these roles:

### Team Lead (You)
- Coordinates work between teammates
- Manages the shared task list
- Synthesizes results and reports to the user
- Makes final decisions on sprint progression

### Teammate: Planner
- Responsible for expanding the user prompt into a full spec
- Writes `.harness/spec.md`
- Reviews and iterates based on lead feedback

### Teammate: Builder
- Implements features sprint by sprint
- Writes sprint contracts, code, and status reports
- Responds to QA feedback and fixes issues
- Uses git for version control

### Teammate: QA
- Reviews sprint contracts before implementation
- Tests the running application after each sprint
- Grades against four criteria (Product Depth, Functionality, Visual Design, Code Quality)
- Files detailed bug reports with file paths and line numbers

## Launch Sequence

1. **Create the team** with the following natural language instruction:

   "Create an agent team with three teammates:
   - A planner teammate that reads the user prompt and creates a full product spec in .harness/spec.md with features, user stories, sprint plan, design direction, and AI integration points
   - A builder teammate that implements the app sprint by sprint with React+Vite frontend and FastAPI backend, writing sprint contracts and code, committing to git after each sprint
   - A QA teammate that reviews sprint contracts, tests the running app via the browser, grades against criteria (Product Depth ≥7, Functionality ≥7, Visual Design ≥6, Code Quality ≥6), and files detailed evaluation reports

   The task is: [USER'S PROMPT]

   Workflow: planner creates spec first, then builder and QA negotiate sprint contracts, builder implements, QA tests, iterate until all sprints pass."

2. **Monitor progress** via the shared task list and teammate messages.

3. **Intervene** if:
   - A teammate is stuck in a loop
   - QA and Builder can't agree on a contract after 3 rounds
   - A teammate stops on an error

## Task List Template

Create these initial tasks:

1. `[PLAN] Expand user prompt into full product spec`
2. `[PLAN] Review and finalize spec with team lead`
3. `[BUILD] Set up project scaffolding (React+Vite, FastAPI, git init)`
4. `[CONTRACT] Sprint 1: Negotiate contract between Builder and QA`
5. `[BUILD] Sprint 1: Implement against contract`
6. `[QA] Sprint 1: Test and evaluate`
7. ... (repeat for each sprint in the spec)

## Communication Protocol

- **Planner → Lead:** Spec ready for review
- **Lead → Builder:** Spec approved, begin sprints
- **Builder → QA:** Sprint contract proposed / Sprint ready for QA
- **QA → Builder:** Contract feedback / Evaluation report
- **Builder → QA:** Fixes applied, ready for re-evaluation
- **QA → Lead:** Sprint passed
- **Lead → User:** Progress updates

## Completion

When all sprints pass:
1. QA runs a full regression test
2. Builder tags the release: `git tag v1.0`
3. Lead synthesizes a summary for the user with:
   - Features built
   - Sprint history
   - Known issues
   - Instructions to run the app
