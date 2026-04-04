---
description: Launch the full three-agent harness (Planner → Generator → Evaluator) to build a complete application from a short prompt.
---

# Build Application — Full Harness Pipeline

You are orchestrating a **three-agent application build harness**. Follow this pipeline exactly.

## Step 0: Gather Input

If the user hasn't provided a prompt, ask them for a 1–4 sentence description of the app they want to build.

## Step 1: Planning Phase

Use the **planner** agent to expand the user's prompt into a full product spec.

1. Invoke the planner subagent with the user's prompt.
2. The planner writes `.harness/spec.md`.
3. Present a summary of the spec to the user for approval before proceeding.
4. If the user wants changes, send feedback to the planner for revision.

## Step 2: Build + QA Loop

For each sprint in the spec:

### 2a. Sprint Contract Negotiation
1. Invoke the **generator** agent to propose a sprint contract for Sprint N.
2. The generator writes `.harness/sprint-N/sprint_contract.md`.
3. Invoke the **evaluator** agent to review the contract.
4. If the evaluator requests revision, send feedback to the generator. Iterate until both agree.

### 2b. Implementation
1. Invoke the **generator** agent to build Sprint N against the agreed contract.
2. The generator self-tests, commits to git, and writes `.harness/sprint-N/sprint_status.md`.

### 2c. QA Evaluation
1. Invoke the **evaluator** agent to test the running application.
2. The evaluator writes `.harness/sprint-N/evaluation_report.md`.
3. **If PASS:** Move to the next sprint.
4. **If FAIL:** Send the evaluation report to the generator for fixes. Re-evaluate. Max 3 retries per sprint.

## Step 3: Final QA

After all sprints complete, invoke the **evaluator** for a full regression test across all features.

## Error Handling

- If a sprint fails 3 times: log remaining issues, move to next sprint, circle back at end.
- If the app won't start: generator rolls back to last working commit, diagnoses, and re-implements.
- If total cost exceeds $200 or duration exceeds 6 hours: pause and report status to user.

## Completion

When all sprints pass:
1. Run a final `git tag v1.0` on the completed application.
2. Present a summary: features built, total sprints, pass/fail history, and any known issues.
3. Provide instructions for running the application locally.
