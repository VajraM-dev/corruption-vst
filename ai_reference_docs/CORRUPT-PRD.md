# CORRUPT — Product Requirements Document

**Version:** 0.1.0
**Date:** April 3, 2026
**Status:** Draft — pending design validation
**Framework:** JUCE (C++), targeting VST3 / AU

---

## 1. What Is This

CORRUPT is a **MIDI effect plugin**. It does not generate sound. It generates and mutates MIDI note data using a dual shift-register sequencer with a corruption engine. The user routes its MIDI output to any external synth (hardware or software).

The core interaction model is inspired by the Moog Labyrinth's "Corrupt" control and the Music Thing Modular Turing Machine: sequences are generated randomly, evolve probabilistically over time, and can be locked when the user hears something they like. The user steers the music rather than programming it.

---

## 2. Who Is This For

First users are us. Beyond that: electronic music producers, sound designers, and live performers who want generative MIDI sequences they can shape in real time. Works best alongside subtractive, FM, or wavetable synths where evolving note patterns drive interesting timbres.

---

## 3. Core Concept

A single knob — **CORRUPT** — controls how much a looping MIDI pattern mutates on each cycle. Fully counter-clockwise, the pattern locks and repeats perfectly. Fully clockwise, every cycle is completely rewritten. The space in between is where the music lives: patterns that slowly drift, occasionally surprise you, and can be captured the moment they sound right.

Two independent sequencers (A and B) run in parallel with independent lengths (1–8 steps). When set to different lengths, their patterns phase in and out of sync, creating longer emergent structures from short loops.

---

## 4. Feature Specification

### 4.1 Dual Sequencer

| Property | Detail |
|---|---|
| Sequencer count | 2 (Seq A, Seq B) |
| Steps per sequencer | 1–8, adjustable at runtime |
| Initial state | Random pattern generated on play |
| Step data (per step) | Pitch (MIDI note), Gate (on/off), Velocity (0–127), Timing offset (swing) |
| Phasing | Different lengths between Seq A and Seq B cause patterns to go in and out of phase |
| Bit Flip | User can click/toggle individual steps on or off manually |
| Steps beyond length | Inactive, visually dimmed, not played |

### 4.2 Corruption Engine

The corruption engine determines how much the pattern changes per cycle.

**Master Corrupt Knob (0–100%)**
- Scales all four sub-parameter mutation rates proportionally
- 0% = pattern locked, repeats exactly
- 100% = maximum mutation rate across all enabled parameters

**Sub-Parameter Knobs (0–100% each)**
Each sets the maximum mutation rate for its parameter. The master Corrupt knob scales them all.

| Sub-Knob | What It Mutates | Behavior |
|---|---|---|
| Pitch | MIDI note number | Replaces step pitch with a new random value (within scale/key/octave constraints) |
| Gate | Step on/off state | Probabilistically toggles steps on or off |
| Velocity | MIDI velocity value | Nudges velocity up or down by a random delta |
| Swing | Per-step timing offset | Shifts individual step timing forward or backward relative to the grid |

**Mutation Model:**
On each cycle, for each step, for each parameter:
```
effective_rate = master_corrupt * sub_knob_value
if random() < effective_rate:
    mutate this parameter for this step
```

Pitch mutation respects the current scale, key, and octave range settings. It does not produce notes outside those constraints.

### 4.3 Pitch Quantization

| Property | Detail |
|---|---|
| Quantize toggle | QTZ button — on = scale-locked, off = chromatic |
| Scales (11) | Minor, Major, Dorian, Phrygian, Lydian, Mixolydian, Pentatonic, Blues, Harmonic Minor, Whole Tone, Chromatic |
| Key selector | All 12 keys: C, C#, D, Eb, E, F, F#, G, Ab, A, Bb, B |
| Octave range | 1–4 octaves. Controls the pitch range new notes can be generated within. |

### 4.4 Clock / Timing

| Property | Detail |
|---|---|
| Sync source | DAW host tempo only (no internal clock) |
| Clock divisions | 1/4, 1/8, 1/16, 1/32, Triplet |
| Swing | Per-step timing offset, controlled by the Swing sub-knob in the corruption engine |

### 4.5 Buffer System

8 snapshot slots for saving and recalling sequencer states.

| Action | Behavior |
|---|---|
| Select slot | Click a slot (1–8) to make it active |
| Save | Saves current state of both sequencers (all step data, lengths) to the active slot |
| Clear | Clears the active slot |
| Recall | Clicking a saved slot loads its stored pattern into both sequencers |

Saved state per slot includes: all step data (pitch, gate, velocity, swing offset) for both Seq A and Seq B, sequence lengths, and scale/key settings.

Buffer data persists with the DAW project (saved in plugin state).

### 4.6 Transport

| Control | Behavior |
|---|---|
| Reset | Resets both sequencer playheads to step 1 |

The plugin responds to DAW transport (play/stop). Sequencers advance only when the DAW is playing.

### 4.7 MIDI Output

| Property | Detail |
|---|---|
| Output | MIDI notes (note number, velocity, note-on/note-off) |
| Channel | Selectable MIDI channel (1–16) |
| Sequencer routing | Both sequencers output on the same MIDI channel (merged) |
| Note duration | Gate length tied to clock division (note-off sent before next step) |

---

## 5. UI Layout

The plugin window is approximately **720 x 460 pixels**.

**Top to bottom:**

1. **Header** — Plugin name "CORRUPT", subtitle "Shift Register MIDI Seq", format badge
2. **Sequencer Display** — Two rows of 8 step cells. Each cell shows gate state (filled/empty) and a velocity bar. Active playhead step is highlighted. Steps beyond the current length are dimmed. Per-sequencer LEN +/- controls on the right.
3. **Corruption Zone** — Large master CORRUPT knob with arc indicator on the left. Four smaller sub-knobs (Pitch, Gate, Vel, Swing) with arc indicators in the center. Octave range selector stacked vertically on the right.
4. **Controls Row** — Scale selector (QTZ toggle + 11 scale buttons), Key selector (12 keys), Clock division selector.
5. **Buffer Bar** — 8 numbered snapshot slots, Save/Clr/Rst buttons.
6. **Footer** — VST3/AU badge, MIDI channel display, version number.

**Visual Design:**
- Brutalist minimal aesthetic. Monochrome (black/white/gray). No color accents.
- Typography: Martian Mono (display/labels), DM Mono (body/values).
- Flat controls with SVG arc indicators on knobs.
- Subtle grain/noise texture overlay on the plugin surface.
- Visual corruption feedback: noise texture appears on step cells proportional to master Corrupt value. Header text glitches at high corruption levels.
- Steps are clickable to toggle on/off (Bit Flip).
- Staggered fade-in animation on plugin load.

See the attached HTML mockup (`corrupt-mockup.html`) for the interactive reference implementation.

---

## 6. What Is NOT in Scope

These are explicitly out of scope for the weekend build:

- No audio engine / synthesis. This is MIDI only.
- No Bit Shift (pattern rotation). Can be added later.
- No Chain Seq (combining Seq A + B into 16 steps). Can be added later.
- No play direction options (reverse, pendulum, random). Can be added later.
- No per-sequencer MIDI channel routing. Both merge to one channel.
- No preset browser. Buffer slots are the save/recall mechanism.
- No undo/redo.
- No MIDI input (the plugin generates, it does not process incoming MIDI).
- No standalone mode. Plugin only.

---

## 7. Technical Notes

### Framework
JUCE 7+. Build targets: VST3 (Windows/Mac), AU (Mac). JUCE is DAW-agnostic, but **Ableton Live is the primary test environment**. All development and QA will be done in Ableton first. Other DAW compatibility (Logic, FL Studio, Bitwig, Reaper) is expected to work out of the box via JUCE's abstraction layer but is not validated until after the initial build.

### State Management
All plugin parameters must be saved/restored via JUCE's `getStateInformation` / `setStateInformation` for DAW project recall. This includes all knob values, sequencer step data, buffer slot contents, and scale/key/clock settings.

### Randomness
Use a seeded PRNG per sequencer. Seed from system entropy on plugin load. This ensures corruption behavior is smooth and controllable, not chaotic.

### Timing
Step advancement must be sample-accurate, driven by the host's playhead position and tempo. Use `AudioPlayHead::getPosition()` to derive beat position and advance steps on exact beat boundaries based on the selected clock division.

### MIDI Output
Output MIDI via `MidiBuffer` in `processBlock`. Note-on at step start, note-off before next step. Velocity from step data. No overlapping notes.

---

## 8. Success Criteria

It works if:
1. You open it in a DAW, route its MIDI to a synth, press play, and hear an evolving sequence.
2. Turning the Corrupt knob from 0% to 100% takes you smoothly from a locked loop to total chaos.
3. You can hear a pattern you like, slam Corrupt to 0%, and it locks.
4. You can save that pattern to a buffer slot and recall it later.
5. Two sequencers at different lengths create phasing patterns that feel musical, not random.
6. Changing the scale and key immediately constrains new mutations to sound harmonically coherent.
7. The UI is responsive and the step display accurately reflects what's playing.

---

## 9. Future Considerations (Post-Weekend)

If the core build goes well, these are natural extensions:

- **Bit Shift**: Rotate the pattern by N steps. Simple, high-impact.
- **Chain Seq**: Combine Seq A + B into a 16-step sequence. Toggle on/off.
- **Play Direction**: Forward, reverse, pendulum, random per sequencer.
- **Per-Seq MIDI Channel**: Route Seq A and Seq B to different synths.
- **MIDI CC Output**: Output corruption sub-knob values as MIDI CC for modulating external synth parameters.
- **Probability per step**: Individual step probability (chance of playing).
- **Preset system**: Save/load full plugin state as named presets.
- **Drag-and-drop MIDI export**: Drag the current pattern out of the plugin as a MIDI clip.
