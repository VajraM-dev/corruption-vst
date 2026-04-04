# Design Evaluation Criteria

## Purpose

These four criteria turn the subjective question "is this design good?" into concrete, gradable terms. Both the Generator and Evaluator agents should internalize these criteria. The Generator uses them to guide its design decisions. The Evaluator uses them to grade output.

Design Quality and Originality are weighted more heavily than Craft and Functionality. Claude already scores well on Craft and Functionality by default. Design and Originality are where most AI-generated output falls flat.

---

## 1. Design Quality (Weight: High)

**Core question:** Does the design feel like a coherent whole rather than a collection of parts?

Strong work means the colors, typography, layout, imagery, and details combine to create a distinct mood and identity. The design should look like a single designer made every decision with intention.

### What to Look For
- **Color harmony:** Do the colors work together to create atmosphere? Is there a clear primary/secondary/accent system?
- **Typography:** Is there a hierarchy? Do headings, body text, and labels feel like they belong to the same family?
- **Layout:** Does the spatial organization communicate importance and relationships?
- **Details:** Do micro-interactions, shadows, borders, and spacing feel considered?
- **Mood:** Can you describe the design's personality in 2-3 adjectives? If not, it lacks identity.

### Scoring
| Score | Description |
|---|---|
| 9-10 | Museum quality. Every element contributes to a cohesive vision. The design has a clear identity that a human designer would recognize as distinctive. |
| 7-8 | Cohesive and intentional. A few elements could be more tightly integrated, but the overall impression is of a designed product. |
| 5-6 | Functional but forgettable. Components work but don't create a mood. Feels assembled, not designed. |
| 3-4 | Visually fragmented. Mixed visual languages. No clear identity. |
| 1-2 | Looks broken or like a default framework template. |

---

## 2. Originality (Weight: High)

**Core question:** Is there evidence of custom decisions, or is this template layouts, library defaults, and AI-generated patterns?

A human designer should recognize deliberate creative choices. Unmodified stock components — or telltale signs of AI generation — fail here.

### AI Slop Indicators (Automatic Penalties)
These patterns are strong signals of generic AI-generated output. Their presence should trigger significant score penalties:

- **Purple/blue gradients** over white cards
- **Rounded corners on everything** with no variation
- **Generic dashboard layouts** (sidebar + header + grid of cards)
- **Stock icons** used without customization
- **Gradient text** used as decoration rather than for a specific reason
- **Hero sections** with centered text and a single gradient-filled CTA button
- **Card grids** with identical formatting and no visual hierarchy
- **Excessive use of shadows** to create "depth" without purpose

### What Good Originality Looks Like
- A layout choice you haven't seen before (or haven't seen often)
- A color palette that creates a specific atmosphere rather than just "looking clean"
- Custom component designs that reflect the product's identity
- Unexpected but effective use of space, typography, or interaction
- Evidence the designer thought "what if...?" rather than "what's safe?"

### Scoring
| Score | Description |
|---|---|
| 9-10 | Genuinely surprising. Makes creative choices a designer would admire. Could appear in a design showcase. |
| 7-8 | Clearly custom decisions. Not a template. Shows creative thinking even if not groundbreaking. |
| 5-6 | Some custom elements mixed with defaults. Generic in places but has moments of intention. |
| 3-4 | Mostly template or library defaults. A few superficial customizations. |
| 1-2 | Pure AI slop. Indistinguishable from a default ChatGPT UI generation. |

---

## 3. Craft (Weight: Standard)

**Core question:** Is the technical execution of the design competent?

This is a competence check, not a creativity check. Most reasonable implementations do fine here by default. Failing means broken fundamentals.

### What to Check
- **Typography hierarchy:** Is there clear differentiation between H1, H2, body, captions, labels?
- **Spacing consistency:** Are margins and paddings consistent? Does the spacing system follow a scale (4px, 8px, 16px, 24px)?
- **Color contrast:** Do text colors meet WCAG AA contrast ratios against their backgrounds?
- **Alignment:** Are elements properly aligned to a grid? Are there stray misalignments?
- **Responsiveness:** Does the layout adapt gracefully if the viewport changes?
- **Hover/focus states:** Do interactive elements have visible state changes?
- **Transitions:** Are state changes smooth or jarring?

### Scoring
| Score | Description |
|---|---|
| 9-10 | Pixel-perfect. Consistent spacing, proper type scale, flawless alignment. |
| 7-8 | Clean and consistent. Minor imperfections that don't affect usability. |
| 5-6 | Mostly okay. A few spacing inconsistencies or contrast issues. |
| 3-4 | Sloppy. Noticeable misalignment, inconsistent spacing, poor contrast. |
| 1-2 | Broken fundamentals. Unreadable text, overlapping elements, no spacing system. |

---

## 4. Functionality (Weight: Standard)

**Core question:** Can users understand what the interface does, find primary actions, and complete tasks without guessing?

Usability independent of aesthetics. This measures whether the interface communicates its purpose and enables productive interaction.

### What to Check
- **Affordance:** Do buttons look clickable? Do inputs look editable? Do drag handles look draggable?
- **Information hierarchy:** Is the most important information the most visible?
- **Navigation:** Can users find their way around? Is the current location clear?
- **Workflow clarity:** Does the interface guide users toward the right sequence of actions?
- **Feedback:** Do actions produce visible results? Are loading states, success states, and error states clear?
- **Learnability:** Could a new user figure out the core workflow without a tutorial?

### Scoring
| Score | Description |
|---|---|
| 9-10 | Intuitive and discoverable. Users can figure out every feature without instruction. Workflows feel natural. |
| 7-8 | Clear and usable. Primary actions are obvious. Some secondary features might need exploration. |
| 5-6 | Workable but not intuitive. Users have to guess at some interactions. Workflow sequence isn't obvious. |
| 3-4 | Confusing. Important features are hidden or unclear. Users make frequent errors. |
| 1-2 | Unusable. Cannot complete basic tasks without reading the code. |

---

## Using These Criteria

### For the Generator
Read these criteria before starting any frontend work. They are your design brief. When making design decisions, ask:

1. Am I creating a coherent whole or assembling parts? (Design Quality)
2. Am I making a custom choice or reaching for a default? (Originality)
3. Is my spacing/type/color technically correct? (Craft)
4. Would a user know what to do here? (Functionality)

### For the Evaluator
Use these criteria to score every sprint that includes frontend work. Navigate the live application before scoring — don't just read the code. For each criterion, provide:

- A numeric score (1-10)
- A one-paragraph justification
- Specific examples from the implementation that support the score
- Specific, actionable improvements to raise the score

### Calibration
The evaluator should calibrate using few-shot examples with detailed score breakdowns. Periodically review the evaluator's scores against your own judgment and adjust prompting if scores drift (usually toward leniency).

---

## Important Notes

- The wording of these criteria directly shapes output. Phrases like "museum quality" push the Generator toward specific aesthetics. Choose your language intentionally.
- Scores generally improve over iterations before plateauing. Later implementations tend to be better overall, but specific middle iterations sometimes look better than the final — trust your eyes over the scores.
- Implementation complexity increases with evaluation rounds. The Generator reaches for more ambitious solutions in response to feedback. This is usually good but can overshoot.
