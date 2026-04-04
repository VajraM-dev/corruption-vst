# CORRUPT VST — Implementation Design

**Date:** 2026-04-04  
**Status:** Approved  
**Framework:** JUCE 7+ (C++), targeting VST3 (Windows/Mac) and AU (Mac)  
**Primary test environment:** Ableton Live (Windows, VS2022)

---

## 1. What We're Building

CORRUPT is a MIDI effect plugin — no audio engine, no synthesis. It generates and mutates MIDI note data using a dual shift-register sequencer with a probabilistic corruption engine. The user routes its MIDI output to any external synth.

The core interaction: a single CORRUPT knob controls how much the looping pattern mutates per cycle. At 0% the pattern locks. At 100% it's pure chaos. Two independent sequencers (A and B) run at different lengths, phasing in and out of sync to create emergent longer structures.

For full details, refer to the original reference documents in `ai_reference_docs/`:

| File | Contents |
|---|---|
| `CORRUPT-PRD.md` | Complete feature specification — sequencer, corruption engine, buffer system, MIDI output, clock, all controls |
| `CORRUPT-DESIGN.md` | Visual design principles — color system, typography, knob design, step display, motion, interaction states |
| `corrupt-mockup.html` | Interactive HTML mockup — open in a browser for the pixel-level UI reference |

This design doc captures architectural decisions made on top of those specs. When implementation details are ambiguous, the PRD and design doc are the source of truth.

---

## 2. Architecture

### 2.1 Layer Separation

The codebase is split into two explicit layers:

**Engine layer** — pure standard C++, zero JUCE dependencies. Can be extracted and reused with any plugin framework (iPlug2, DPF, CLAP, etc.) in the future.

**JUCE layer** — owns the engine, bridges to JUCE's callback model, handles MIDI output, UI rendering, and state serialization.

### 2.2 File Structure

```
corrupt/Source/
├── engine/
│   ├── Sequencer.h/.cpp          — step data, playhead, length, mutation dispatch
│   └── CorruptionEngine.h/.cpp   — mutation math, PRNG, sub-knob rate calculation
│
├── PluginProcessor.h/.cpp        — JUCE bridge: owns engine, drives MIDI output
├── PluginEditor.h/.cpp           — layout, component wiring, resize
└── CorruptLookAndFeel.h/.cpp     — all visual styling: fonts, colors, knob painting
```

### 2.3 State Management

**APVTS** (AudioProcessorValueTreeState) for all continuous knob parameters:
- `corrupt_master` — 0.0–1.0
- `corrupt_pitch`, `corrupt_gate`, `corrupt_vel`, `corrupt_swing` — 0.0–1.0 each

**Manual ValueTree serialization** for structured non-parameter state:
- Sequencer step data (pitch, gate, velocity, swing offset) × 2 sequencers × 8 steps
- Sequence lengths (A and B)
- Buffer slot contents (8 snapshots, each storing full step data + lengths + scale/key)
- Active scale index, key index, octave range, clock division, MIDI channel

All state persists via `getStateInformation` / `setStateInformation` for full DAW project recall.

---

## 3. Engine Layer

### 3.1 Sequencer (`engine/Sequencer.h`)

```cpp
struct Step {
    uint8_t pitch;       // MIDI note number (0–127)
    bool    gate;        // on/off
    uint8_t velocity;    // 0–127
    float   swingOffset; // timing offset in beats (-0.5 to +0.5 of a subdivision)
};

class Sequencer {
public:
    static constexpr int MAX_STEPS = 8;

    void randomise(std::mt19937& rng, int scaleIndex, int keyIndex, int octaveRange);
    void advance();                          // move playhead to next step
    void reset();                            // set playhead to step 0
    void setLength(int length);              // 1–8
    void toggleGate(int stepIndex);          // Bit Flip
    const Step& currentStep() const;
    int  currentStepIndex() const;
    int  getLength() const;

    std::array<Step, MAX_STEPS> steps;

private:
    int length_  = 8;
    int current_ = 0;
};
```

Responsibilities: stores step data, advances playhead, exposes current step. Has no knowledge of JUCE, MIDI, or audio callbacks.

### 3.2 CorruptionEngine (`engine/CorruptionEngine.h`)

```cpp
class CorruptionEngine {
public:
    void mutate(Sequencer& seq,
                float masterRate,
                float pitchRate,
                float gateRate,
                float velRate,
                float swingRate,
                int scaleIndex,
                int keyIndex,
                int octaveRange);

private:
    std::mt19937 rng_;

    uint8_t randomPitch(int scaleIndex, int keyIndex, int octaveRange);
    float   randomSwing();
};
```

On each call to `mutate()`, for each step, for each enabled parameter:
```
effective_rate = masterRate * subRate
if uniform_real(0, 1) < effective_rate:
    mutate that parameter for that step
```

Pitch mutation always produces a note within the current scale, key, and octave range. It never produces out-of-scale notes. The engine is seeded from `std::random_device` on construction.

---

## 4. JUCE Layer

### 4.1 PluginProcessor

Owns both `Sequencer` instances (A and B) and the `CorruptionEngine`.

**`processBlock` responsibilities:**
1. Read playhead position from `AudioPlayHead::getPosition()`
2. Calculate beat position and determine if a step boundary has been crossed (sample-accurate)
3. On step advance: send note-off for previous step, send note-on for current step (velocity from step data, timing adjusted by swing offset)
4. On cycle completion (playhead wraps): call `corruptionEngine_.mutate()` on both sequencers
5. Clear audio buffer (MIDI effect — no audio output)

**Clock divisions:** `1/4`, `1/8`, `1/16`, `1/32`, `1/8T` (triplet). Steps advance on the selected subdivision boundary.

**MIDI output:** Note-on at step start. Note-off before next step (one sample before). No overlapping notes — always send note-off for previous pitch before sending note-on for new pitch even if pitch hasn't changed.

**MIDI channel:** Configurable 1–16. Both sequencers output on the same channel (merged).

**Thread safety:** Step data is written by the corruption engine on the audio thread (end of cycle). The UI reads step data for display. Use a double-buffer: the audio thread writes to a `displayState` struct (playhead positions + gate states), the editor reads a copy atomically snapped at each 30fps timer tick. No locks on the audio thread.

### 4.2 PluginEditor

Responsible only for layout and wiring. Does not contain rendering logic — all painting is delegated to custom components or `CorruptLookAndFeel`.

**Sections (top to bottom, matching PRD §5):**
1. Header — plugin name, subtitle, format badge
2. Sequencer Display — two `SequencerDisplayComponent` rows
3. Corruption Zone — master knob + 4 sub-knobs + octave selector
4. Controls Row — QTZ + scale buttons + key buttons + clock division
5. Buffer Bar — 8 slot buttons + Save/Clr/Rst
6. Footer — VST3/AU badge, MIDI channel, version

Editor polls a timer (30fps) to repaint the sequencer display with current playhead position. The sequencer step grid (`SequencerDisplayComponent`) is a self-contained `juce::Component` subclass defined inside `PluginEditor.h` — not a separate file, as it has no reuse outside the editor.

### 4.3 CorruptLookAndFeel

Subclasses `juce::LookAndFeel_V4`. Overrides:
- `drawRotarySlider` — renders the dot indicator + SVG-style arc ring (painted via `juce::Path`)
- `drawButtonBackground` — flat rectangular buttons, white fill when active
- `drawToggleButton` — same as button, toggles fill

Fonts: Martian Mono and DM Mono embedded as BinaryData resources (TTF files added to Projucer). Loaded once in the LookAndFeel constructor.

Color tokens match the design spec exactly:
```cpp
static constexpr juce::uint32 BG           = 0xFF0A0A0A;
static constexpr juce::uint32 FG           = 0xFFE0E0E0;
static constexpr juce::uint32 DIM          = 0xFF4A4A4A;
static constexpr juce::uint32 ACCENT       = 0xFFFFFFFF;
static constexpr juce::uint32 STEP_OFF     = 0xFF141414;
static constexpr juce::uint32 STEP_BORDER  = 0xFF2A2A2A;
static constexpr juce::uint32 DANGER       = 0xFFE83030;
```

---

## 5. Visual Corruption Feedback

Three visual effects driven by the master CORRUPT knob value (0.0–1.0):

**Noise overlay on steps:** A fractal noise texture painted over step cells, alpha = `masterValue`. Implemented as a pre-generated noise bitmap, tiled and composited with `juce::Graphics::setOpacity`.

**Header glitch:** Above 0.6, the "CORRUPT" title gets an RGB-split shadow animation. Implemented as a `juce::Timer`-driven repaint with randomised `drawText` offsets in red and cyan at low opacity.

**Grain overlay:** A subtle static noise texture at fixed low opacity covers the entire plugin surface at all times. Pre-generated once, drawn as the first layer in `PluginEditor::paint`.

---

## 6. Sprint Plan

### Sprint 1 — Single Sequencer + MIDI Output
**Goal:** Load in Ableton, route MIDI to a synth, press play → hear a sequence.

Deliverables:
- `Sequencer` engine class (randomise, advance, reset, toggleGate, setLength)
- `PluginProcessor` with sample-accurate step advancement from host playhead
- MIDI note-on/note-off output via `MidiBuffer`
- Minimal `PluginEditor`: Seq A step display (gate on/off visible, active step highlighted), LEN +/- buttons, Reset button
- Step click-to-toggle (Bit Flip)
- Basic unstyled UI (functional, not yet branded)

### Sprint 2 — Corruption Engine
**Goal:** Turn CORRUPT to 100% → sequence evolves. Turn to 0% → locks.

Deliverables:
- `CorruptionEngine` class with `mutate()` implementing `effective_rate = master × sub`
- APVTS parameters: `corrupt_master`, `corrupt_pitch`, `corrupt_gate`, `corrupt_vel`, `corrupt_swing`
- Master CORRUPT knob + 4 sub-knobs wired to APVTS
- Corruption fires independently per sequencer: each sequencer mutates at the end of its own cycle (when its playhead wraps from step `length-1` back to 0). This means A and B corrupt at different rates when their lengths differ, adding to the polyrhythmic character.
- PRNG seeded from `std::random_device`

### Sprint 3 — Seq B + Quantization + Clock
**Goal:** Two sequencers at different lengths create phasing. Mutations stay in key.

Deliverables:
- Second `Sequencer` instance (Seq B), independent length, independent playhead
- Both sequencers advance independently, output merged to same MIDI channel
- QTZ toggle button
- 11 scale buttons, 12 key buttons, 4 octave-range buttons
- Pitch mutation constrained to active scale/key/octave when QTZ is on
- Clock division selector (1/4, 1/8, 1/16, 1/32, 1/8T)
- MIDI channel selector (1–16)

### Sprint 4 — Buffer System + State Persistence
**Goal:** Save Ableton project, reopen → full plugin state restored including buffer slots.

Deliverables:
- 8 buffer slot buttons (Select / Save / Clear / Recall)
- Buffer state: stores full step data + lengths + scale/key for both sequencers
- `getStateInformation` serialises all state (APVTS + step data + buffers + settings) to XML via ValueTree
- `setStateInformation` restores full state on project load
- Buffer slot visual state (filled vs empty)

### Sprint 5 — Visual Design + Polish
**Goal:** Plugin looks exactly like the HTML mockup. Brutalist, monochrome, alive.

Deliverables:
- `CorruptLookAndFeel` fully implemented (knob arcs, button styles, all color tokens)
- Martian Mono + DM Mono font TTFs embedded via BinaryData
- Noise texture on step cells (alpha proportional to corrupt master value)
- Header "CORRUPT" glitch animation above 60% corrupt
- Static grain overlay on plugin surface
- Velocity bars on step cells
- Steps-beyond-length dimmed to 20% opacity
- Staggered section fade-in on plugin load (40ms delay between sections, <300ms total)
- All hover/active states per design spec (80–120ms transitions)

---

## 7. Technical Prerequisites

Before the generator starts Sprint 1, the following must be true:
- JUCE 7+ is installed and the path is set in Projucer
- The `.jucer` file opens in Projucer and exports a valid VS2022 solution
- VS2022 can build the project (even the empty boilerplate) to a `.vst3` file
- Ableton Live is available to load and test the `.vst3`
- Martian Mono and DM Mono TTF files are available for Sprint 5 (downloadable from Google Fonts — both are OFL licensed, safe to embed)

---

## 8. Out of Scope

Per PRD §6:
- No audio engine / synthesis
- No Bit Shift (pattern rotation)
- No Chain Seq (16-step combined mode)
- No play direction options (reverse, pendulum, random)
- No per-sequencer MIDI channel routing
- No preset browser
- No undo/redo
- No MIDI input processing
- No standalone mode

---

## 9. Success Criteria

Per PRD §8 — it works if:
1. Open in Ableton, route MIDI to a synth, press play → hear an evolving sequence
2. CORRUPT knob 0%→100% takes you smoothly from locked loop to total chaos
3. Hear something you like, slam CORRUPT to 0%, it locks
4. Save that pattern to a buffer slot and recall it later
5. Two sequencers at different lengths create phasing patterns that feel musical
6. Changing scale/key immediately constrains mutations to sound harmonically coherent
7. UI is responsive and step display accurately reflects what's playing
