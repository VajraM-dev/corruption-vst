# Sprint Contract — Template & Negotiation Guide

## Purpose

The sprint contract bridges the gap between high-level product specs and testable implementation. Before any code is written, the Generator and Evaluator negotiate what "done" looks like for a chunk of work. This prevents the Generator from building the wrong thing and gives the Evaluator concrete criteria to test against.

## Contract Template

```markdown
# Sprint Contract: Sprint [N] — [Sprint Name]

## Spec Reference
[Which features/user stories from spec.md this sprint covers]

## Scope

### What We're Building
[Clear description of what the sprint delivers. Be specific about functionality, not just UI.]

### What We're NOT Building
[Explicit exclusions to prevent scope creep and set clear boundaries for evaluation.]

## Implementation Approach
[High-level technical approach. Not a detailed design doc — just enough for the Evaluator
to understand the shape of what's being built.]

- Frontend: [key components, pages, interactions]
- Backend: [key endpoints, services]
- Data: [key models, migrations]
- Integration: [how new code connects to existing code from prior sprints]

## Testable Criteria

Each criterion must be:
- **Specific:** describes a concrete user action and expected result
- **Verifiable:** an evaluator can unambiguously determine PASS/FAIL
- **Complete:** covers the full feature, not just the happy path

### Core Functionality
1. [User action] → [Expected result]
2. [User action] → [Expected result]
3. ...

### Edge Cases & Error Handling
1. When [condition], [expected behavior]
2. When [condition], [expected behavior]
3. ...

### Integration with Previous Sprints
1. [Previously built feature] still works after this sprint's changes
2. [New feature] correctly interacts with [existing feature]
3. ...

### Visual / UX Requirements
1. [Component] follows the design direction in spec.md
2. [Layout] uses viewport effectively (no wasted space)
3. [Interaction] provides appropriate feedback (loading states, errors, success)
4. ...

## Success Threshold
- All core functionality criteria must PASS
- At most [N] edge case criteria may be deferred
- No regressions in previously passing features
- Scoring criteria (Product Depth, Functionality, Visual Design, Code Quality) must all meet minimum thresholds
```

## Negotiation Protocol

### Round 1: Generator Proposes
The Generator writes the initial sprint contract based on the spec. It should:
- Pull the right features from the spec for this sprint
- Define testable criteria that are ambitious but achievable
- Be honest about what it plans to build and what it'll skip

### Round 2: Evaluator Reviews
The Evaluator reads the contract and responds with:

```markdown
## Contract Review

### Verdict: APPROVED / NEEDS REVISION

### Scope Issues
- [Is the sprint covering the right features from the spec?]
- [Is anything missing that the spec calls for?]
- [Is anything included that should be in a later sprint?]

### Criteria Issues
- [Are any criteria vague or untestable?]
- [Are important user flows missing?]
- [Are edge cases covered?]

### Suggested Additions
- [Additional criteria the Generator should add]

### Suggested Removals
- [Criteria that are out of scope or should be deferred]
```

### Round 3+: Iterate
If NEEDS REVISION, the Generator updates the contract and resubmits. This typically takes 1-2 rounds. If after 3 rounds you can't agree, escalate to the Orchestrator.

## Writing Good Criteria

### Good Criteria (Specific, Testable)

```
1. User clicks "New Project" button → modal appears with fields
   for project name (text input) and description (textarea)

2. User submits new project form with name "My Game" →
   project appears in dashboard grid, card shows "My Game"
   title and "just now" timestamp

3. User clicks delete icon on project card → confirmation dialog
   appears. Clicking "Delete" removes the project from the grid
   and from the database. Clicking "Cancel" dismisses the dialog
   with no change.

4. When project name field is empty and user clicks submit →
   validation error appears below the field, form is not submitted

5. API endpoint GET /api/projects returns JSON array of all projects
   with fields: id, name, description, created_at, updated_at
```

### Bad Criteria (Vague, Untestable)

```
1. The project dashboard works properly
   → What does "properly" mean? Not testable.

2. Users can manage their projects
   → Too broad. What specific actions? What results?

3. The UI looks good
   → Subjective without criteria. Good how?

4. Error handling is implemented
   → Which errors? What behavior?

5. The API is RESTful
   → Not a testable behavior from a user's perspective.
```

## Criteria Coverage Guide

For each feature, ensure criteria cover:

| Category | What to Test | Example |
|---|---|---|
| **Happy path** | Primary user flow works end to end | "User creates project and it appears in dashboard" |
| **Input validation** | Invalid inputs are handled gracefully | "Empty name shows validation error" |
| **Error states** | Network/server errors surface clearly | "If API is down, user sees error message not blank screen" |
| **Empty states** | UI handles no data | "Dashboard with no projects shows 'Create your first project' prompt" |
| **Loading states** | Async operations show progress | "While projects load, skeleton cards are displayed" |
| **Persistence** | Data survives page reload | "After creating project and refreshing, project still appears" |
| **Deletion / Undo** | Destructive actions are guarded | "Delete requires confirmation dialog" |
| **Regression** | Previous features still work | "Navigating to sprite editor from sprint 2 still works" |

## Example: Full Sprint Contract

```markdown
# Sprint Contract: Sprint 3 — Level Editor

## Spec Reference
Feature 5: Level Editor (from spec.md)

## Scope

### What We're Building
A tile-based level editor where users can paint tiles onto a grid canvas,
manage multiple layers, and place entity spawn points. The editor should
use the full viewport with resizable panels.

### What We're NOT Building
- Tile animation (Sprint 6)
- Level testing / play mode (Sprint 7)
- AI-assisted level generation (Sprint 9)

## Implementation Approach
- Frontend: LevelEditor component with Canvas-based tile grid,
  LayerPanel sidebar, TilePalette panel, EntityPlacer tool
- Backend: Level CRUD endpoints, layer management, entity placement
- Data: Level model (grid dimensions, tile data per layer, entity positions)

## Testable Criteria

### Core Functionality
1. User can create a new level with configurable grid dimensions (8x8 to 64x64)
2. User can select a tile from the palette and paint it onto the grid by clicking
3. User can click-drag to paint multiple tiles in a continuous stroke
4. Rectangle fill tool allows click-drag to fill a rectangular area with selected tile
5. Eraser tool removes tiles from the grid
6. User can add/remove/rename layers in the layer panel
7. User can toggle layer visibility
8. User can reorder layers via drag-and-drop
9. User can select and place entity spawn points on an entity layer
10. User can select and delete placed entity spawn points
11. User can save the level (persists to database)
12. User can load a previously saved level

### Edge Cases & Error Handling
13. Painting outside the grid boundary has no effect
14. Creating a level with dimensions outside allowed range shows validation error
15. Attempting to delete the last remaining layer shows warning dialog
16. Saving a level with no tiles placed still succeeds (empty level is valid)

### Integration with Previous Sprints
17. Tile palette displays sprites created in the Sprite Editor (Sprint 2)
18. Entity placement uses entity definitions from Sprint 4
19. Project dashboard correctly shows the level count for each project
20. Navigating between Level Editor and Sprite Editor preserves state

### Visual / UX Requirements
21. Editor canvas uses full available viewport (no fixed-height panels wasting space)
22. Panels are resizable via drag handles
23. Current tool is visually highlighted in the toolbar
24. Grid lines are visible but subtle — they don't dominate the canvas
25. Selected tile in palette has clear visual indicator
26. Layer panel shows layer name, visibility toggle, and reorder handle
27. Zoom controls (in/out/fit) work smoothly on the canvas

## Success Threshold
- All 27 criteria must PASS
- No regressions in Sprint 1 (Dashboard) or Sprint 2 (Sprite Editor)
- All scoring dimensions ≥ 7/10
```
