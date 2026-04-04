# CORRUPT — Design Principles

Reference mockup: `corrupt-mockup.html`

---

## 1. Aesthetic Direction

**Brutalist minimal.** The plugin looks like a tool, not a toy. Every element earns its pixel. No decoration, no gradients, no rounded corners, no color. The visual language communicates: this is a machine that does one thing well.

The aesthetic draws from hardware synth panels (Moog, Buchla, Make Noise) but rejects skeuomorphism entirely. No fake metal, no fake screws, no simulated lighting. Flat, sharp, digital.

---

## 2. Color System

Monochrome only. Three tiers of contrast.

| Token | Value | Usage |
|---|---|---|
| `--bg` | `#0a0a0a` | Plugin background |
| `--fg` | `#e0e0e0` | Primary text, active elements, filled steps |
| `--dim` | `#4a4a4a` | Labels, inactive text, secondary info |
| `--accent` | `#ffffff` | Playhead highlight, active states |
| `--step-off` | `#141414` | Empty steps, inactive controls |
| `--step-border` | `#2a2a2a` | Default borders |
| `--section-border` | `#1e1e1e` | Section dividers |
| `--danger` | `#e83030` | Clear/destructive actions (hover only, not at rest) |

No color accents in the default state. The only color that ever appears is red on the Clear button hover. This is intentional. The plugin should feel like a black-and-white photograph.

---

## 3. Typography

Two fonts, strict hierarchy.

**Martian Mono** (display/labels)
- Plugin title: 24px, weight 800, letter-spacing 10px
- Section labels (CORRUPT, Seq A, Oct, Buffer): 7-9px, weight 700, letter-spacing 3-4px
- Numeric values (step count, MIDI channel): 10-12px, weight 700

**DM Mono** (body/values)
- Knob value readouts: 9px, weight 400
- Control labels (Pitch, Gate, Vel, Swing): 8px, weight 300-500
- Button text: 9px, weight 500
- Footer info: 8px

Everything uppercase with letter-spacing for labels. Tabular numerals (`font-variant-numeric: tabular-nums`) on all value displays so numbers don't jump around.

---

## 4. Layout Principles

**Horizontal sections, top to bottom.** The plugin reads like a document: header, sequencer, corruption, settings, buffer, footer. Each section is separated by a 1px border.

**Information hierarchy matches workflow:**
1. You look at the steps (what's playing)
2. You look at the corruption zone (how much it's changing)
3. You look at the settings (what key, scale, clock)
4. You look at the buffer (where you're saving)

**No scrolling.** Everything visible at once. The plugin is approximately 720x460px. Every control is one click or one drag away.

**Density is intentional.** Controls are tightly packed but never cramped. Minimum touch target is 20px for buttons, 42px for knobs. Gaps between interactive elements are 3-4px minimum.

---

## 5. Knob Design

Knobs use a **dot indicator** (not a line). A small filled circle sits near the knob's edge and rotates 270 degrees (from 7 o'clock to 5 o'clock). This reads more cleanly at small sizes than a line indicator.

Each knob has an **SVG arc ring** around it:
- A dark track ring shows the full sweep range (270 degrees)
- A light fill ring shows the current value
- The arc updates in real time as the user drags

This gives instant visual feedback on the knob's position without needing to read the numeric value below it.

**Knob sizes:**
- Master Corrupt: 72px (large). This is the most important control. It gets visual priority.
- Sub-knobs (Pitch, Gate, Vel, Swing): 42px (small). Secondary controls, tightly grouped.

**Interaction:** Click and drag vertically. Up = increase, down = decrease. Sensitivity: 0.5% per pixel of mouse movement.

---

## 6. Step Display

Each step is a rectangular cell in a horizontal row. Two rows (Seq A, Seq B).

**Step states:**
- **Off**: Dark fill (`#141414`), border visible
- **On**: Light fill (`#d8d8d8`), inverted text
- **Active (playhead)**: White border with subtle glow (`box-shadow: 0 0 8px rgba(255,255,255,0.15)`)
- **Outside length**: 20% opacity, non-interactive. Visually communicates "this step exists but isn't playing."

**Velocity bar:** A translucent bar at the bottom of each step shows relative velocity. This is secondary information — visible if you look for it, not distracting if you don't.

**Click to toggle:** Clicking a step toggles its gate on/off (Bit Flip). This is the user's only direct intervention in the sequence. Everything else is generative.

---

## 7. Visual Corruption Feedback

The UI should **feel** the corruption, not just display it.

**Noise texture on steps:** As the master Corrupt knob increases, a fractal noise overlay fades in across all step cells. At 0%, invisible. At 100%, clearly visible. This gives a visceral sense of instability.

**Header glitch:** Above 60% corruption, the plugin title "CORRUPT" gets a subtle RGB split / text-shadow glitch animation. This is the "unforgettable thing" — the plugin's identity literally corrupts as you push it harder.

**Grain overlay:** A very subtle static noise texture covers the entire plugin surface at all times. This is barely perceptible but adds depth and texture that separates the plugin from a flat, sterile UI. It makes the surface feel like hardware — like you could reach out and touch brushed metal.

---

## 8. Control Taxonomy

Three types of controls, each with a distinct visual pattern:

**Knobs** — for continuous values (0-100%). Corruption parameters.
- Round, with dot indicator and arc ring
- Numeric readout below
- Label below the readout

**Toggle buttons** — for on/off states. QTZ toggle.
- Rectangular, same style as select buttons
- Filled when active, outline when inactive

**Select buttons** — for discrete choices. Scale, Key, Clock, Octave.
- Small rectangular buttons in a row (or column for Octave)
- One active at a time within its group
- Active state: white fill, black text
- Inactive state: dark fill, gray text

This consistency means the user never has to think about how a control works. Shape tells you the interaction model.

---

## 9. Interaction Feedback

Every interactive element has three states:

| State | Visual |
|---|---|
| Rest | Default colors, default border |
| Hover | Border brightens to `#444`, subtle cursor change |
| Active/Pressed | Full white fill (buttons) or grabbing cursor (knobs) |

Transitions are fast (80-120ms). Nothing should feel sluggish, but nothing should snap so hard it feels brittle.

---

## 10. Motion

**Restrained.** This is a tool, not a demo reel.

**On load:** Staggered fade-up. Each horizontal section animates in with 40ms delay between them. Total load animation under 300ms. The plugin should feel like it powers on, not like it fades in.

**During playback:** The active step gets a subtle glow pulse. Steps that get corrupted (gate toggled, velocity changed) update instantly — no slow transitions on corrupted values. Corruption should feel sudden, like something actually broke.

**Knob arcs:** 100ms transition on the arc fill. Smooth but not floaty.

---

## 11. Accessibility Notes

- All interactive elements have minimum 20px hit targets
- Contrast ratio between `--fg` and `--bg` exceeds 15:1 (WCAG AAA)
- Knob values are displayed as numeric text (not just visual position)
- No information conveyed by color alone (monochrome palette makes this automatic)
- Step states distinguishable by fill (not just border or color shift)

---

## 12. What This Design Is Not

- **Not skeuomorphic.** No fake hardware textures.
- **Not colorful.** If you want to add an accent color later, it should be a single hue used extremely sparingly.
- **Not cute.** No rounded corners, no soft shadows, no playful animations.
- **Not cluttered.** If a control doesn't affect the sound or the pattern, it doesn't belong on the panel.
- **Not generic.** The grain texture, glitch effect, and Martian Mono typography are specific choices. Don't swap them for defaults.
