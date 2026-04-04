# Lessons Learned & Harness Evolution

## Key Insights from Harness Development

### 1. Self-Evaluation is Unreliable
When asked to evaluate work they've produced, agents confidently praise the output — even when quality is obviously mediocre. This is especially pronounced for subjective tasks like design where there's no binary correctness check.

**Solution:** Separate the agent doing the work from the agent judging it. The separation alone doesn't eliminate leniency, but tuning a standalone evaluator to be skeptical is far more tractable than making a generator critical of its own work.

### 2. Context Anxiety is Real
Some models begin wrapping up work prematurely as they approach what they believe is their context limit. They rush to "finish" rather than working methodically.

**Solutions (choose based on model):**
- **Context resets:** Clear the window entirely and start a fresh agent with a structured handoff artifact. Provides a clean slate but adds orchestration complexity.
- **Compaction:** Summarize earlier conversation parts in place. Preserves continuity but doesn't fully resolve context anxiety.
- **Better models:** Claude Opus 4.6 largely removed this behavior on its own. Always re-test with new models.

### 3. Criteria Wording Directly Shapes Output
The phrasing of evaluation criteria steers the generator in unexpected ways. Including "museum quality" pushed designs toward specific convergence. The language of the criteria is itself a design tool.

**Implication:** Choose evaluation language intentionally. The criteria are not just a grading rubric — they are part of the prompt that shapes what the generator creates.

### 4. Improvement is Non-Linear
Scores generally improve over iterations before plateauing, but the pattern isn't cleanly linear. Middle iterations sometimes look better than the final one. Complexity increases across rounds as the generator reaches for more ambitious solutions.

**Implication:** Don't assume the last iteration is the best. Review intermediate results. Consider saving checkpoints.

### 5. Even First Iterations Improve with Criteria
Before any evaluator feedback, the first generation is noticeably better when the generator has criteria and design language in its prompt. The criteria themselves steer the model away from generic defaults.

**Implication:** Even if you skip the evaluator loop entirely, including grading criteria in the generator's prompt still improves output.

### 6. The Evaluator Needs Iterative Tuning
Out of the box, Claude is a poor QA agent. It identifies legitimate issues, then talks itself into deciding they aren't a big deal and approves the work. It tests superficially rather than probing edge cases.

**Tuning process:**
1. Read the evaluator's logs.
2. Find examples where its judgment diverged from yours.
3. Update the evaluator's prompt to address those gaps.
4. Repeat across several runs.
5. This takes multiple rounds before the evaluator grades reasonably.

### 7. Every Harness Component is a Bet Against the Model
Every component encodes an assumption about what the model can't do on its own. Those assumptions go stale as models improve.

**Process for each new model:**
1. Run the harness as-is. Note quality.
2. Remove one component at a time.
3. Compare output quality at each step.
4. Keep the simplest version that maintains quality.
5. Look for new capabilities that enable new harness components.

---

## Common Failure Modes

### Generator Failures
| Failure | Symptom | Fix |
|---|---|---|
| **Stub implementations** | Buttons that log to console instead of doing things | Criteria explicitly penalize stubs. Evaluator checks with live testing. |
| **Display-only features** | Panels that show data but can't be interacted with | Sprint contracts specify interactive behaviors, not just display. |
| **Broken wiring** | Frontend form exists, backend endpoint exists, but they're not connected | Evaluator tests end-to-end flows, not individual components. |
| **Scope creep** | Generator starts building Sprint 5 features during Sprint 3 | Sprint contracts have explicit "Out of Scope" sections. |
| **Rushing to finish** | Quality drops in later sprints as context fills up | Context resets or compaction. Monitor quality per sprint. |
| **AI slop aesthetics** | Purple gradients, white cards, generic dashboards | Design criteria explicitly penalize these patterns. |

### Evaluator Failures
| Failure | Symptom | Fix |
|---|---|---|
| **Leniency bias** | Passes borderline work with caveats instead of failing | Prompt tuning: "If you have to talk yourself into a PASS, it's a FAIL." |
| **Superficial testing** | Only checks if pages load, doesn't click through workflows | Require Playwright interaction with specific elements. Log what was tested. |
| **Vague feedback** | "The design could be better" | Require file paths, line numbers, specific fixes. |
| **Accepting stubs** | Notes a TODO comment but passes the sprint | Explicitly: any stub implementation is an automatic FAIL. |
| **Score inflation** | All scores 8+ when quality is clearly 6-7 | Calibrate with few-shot examples. Review scores against your own judgment. |
| **Forgetting regression** | Doesn't test previous sprints | Contract criteria include integration tests with prior sprints. |

### Orchestration Failures
| Failure | Symptom | Fix |
|---|---|---|
| **Infinite fix loops** | Generator and Evaluator cycle endlessly | Cap at 3 retries per sprint. Move on and circle back. |
| **Lost context on reset** | Fresh agent doesn't know what was built | Structured handoff artifacts with full state. |
| **Sprint order wrong** | Sprint N needs code from Sprint N+2 | Planner orders sprints: foundations → features → polish. |
| **Cost runaway** | $500+ without completion | Set hard cost and duration caps in orchestrator config. |

---

## Harness Simplification Log

Use this template to track what you've tried removing and the impact:

```markdown
## Simplification: [Component Removed]

**Date:** [date]
**Model:** [model version]

### What was removed
[Description of the component]

### Hypothesis
[Why you thought it could be removed]

### Result
[What happened to output quality]

### Decision
[Keep removed / Restore]

### Notes
[Any other observations]
```

---

## Model-Specific Notes

### Claude Sonnet 4.5
- Exhibits context anxiety — needs context resets between sprints
- Needs sprint decomposition for coherent multi-session coding
- Benefits significantly from the full three-agent harness

### Claude Opus 4.5
- Largely removed context anxiety on its own
- Can run as one continuous session with compaction
- Still benefits from evaluator for edge cases and complex features

### Claude Opus 4.6
- Plans more carefully and sustains agentic tasks longer
- Better at catching its own mistakes
- Improved long-context retrieval
- Can handle builds without sprint decomposition
- Evaluator still valuable for tasks at the edge of model capability
- Re-test: can you remove the sprint construct entirely?
- Re-test: can you move to a single end-of-build QA pass instead of per-sprint?

---

## What Comes Next

The space of useful harness combinations doesn't shrink as models improve — it moves. The interesting work is finding the next novel combination.

**Promising directions:**
- **Deeper AI agent integration:** Build apps where the AI agent drives the app's functionality through tools, not just generates text.
- **Taste calibration:** The evaluator's "taste" is set by criteria wording. Explore how different phrasings produce different aesthetic directions.
- **Multi-model harnesses:** Use different models for different agents based on their strengths.
- **Parallel evaluation:** Run multiple generators with different approaches, use the evaluator to pick the best.
- **User-in-the-loop:** Insert human review at strategic points (after planning, after first sprint) to steer the build.
