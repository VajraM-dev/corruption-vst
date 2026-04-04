# CORRUPT

**Dual shift-register MIDI sequencer with probabilistic corruption engine.**

CORRUPT is a VST3 MIDI effect plugin built with JUCE. It generates and mutates MIDI note sequences using two independent sequencers and a corruption engine. Route its output to any synth — CORRUPT doesn't make sound, it makes patterns.

## Core Concept

A single **CORRUPT** knob controls how much a looping MIDI pattern mutates each cycle. At 0%, the pattern locks and repeats perfectly. At 100%, every cycle is completely rewritten. The sweet spot is in between — patterns that drift, surprise you, and can be captured the moment they sound right.

Two sequencers (A and B) run independently with different lengths (1-8 steps), creating phasing patterns that evolve over time.

## Features

### Dual Sequencer
- Two independent 8-step sequencers (Seq A, Seq B)
- Per-step pitch, gate, velocity, and swing offset
- Adjustable length (1-8) per sequencer — different lengths create phasing
- Click steps to toggle gates on/off (Bit Flip)
- Playhead tracking with visual feedback

### Corruption Engine
- **Master CORRUPT knob** (0-100%) scales all mutation rates
- **Pitch** — replaces step pitch with a new random value within scale constraints
- **Gate** — probabilistically toggles steps on/off
- **Velocity** — nudges velocity up/down by a random delta
- **Swing** — shifts individual step timing relative to the grid
- Mutations fire at the end of each sequencer cycle

### Scale Quantization
- **QTZ toggle** — on = scale-locked, off = chromatic
- **11 scales**: Minor, Major, Dorian, Phrygian, Lydian, Mixolydian, Pentatonic, Blues, Harmonic Minor, Whole Tone, Chromatic
- **12 keys**: C through B
- **Octave range**: 1-4 octaves

### Clock & Timing
- Syncs to DAW host tempo
- Clock divisions: 1/4, 1/8, 1/16, 1/32, Triplet
- Sample-accurate step advancement

### Buffer System
- 8 snapshot slots to save/recall sequencer states
- Saves both sequencer patterns, lengths, and scale/key settings
- SAVE / CLR / RST actions

### State Persistence
- Full state serialization — all settings survive DAW project save/reload
- Includes sequencer data, knob values, buffer contents, scale/key/clock settings

### Visual Design
- Brutalist monochrome aesthetic (black/white/gray only)
- Custom arc-ring knobs with dot indicators
- Grain texture overlay on plugin surface
- Step noise overlay proportional to corruption amount
- Header glitch animation above 60% corruption
- Staggered fade-in animation on load

## Tech Stack

- **Framework**: JUCE 8.0.12 (C++17)
- **Build**: Visual Studio 2022 Build Tools, MSBuild
- **Format**: VST3
- **Primary test host**: Ableton Live 12

## Building

Run `build.bat` from a terminal, or open `corrupt/Builds/VisualStudio2022/corrupt.sln` in VS2022 and build (Ctrl+Shift+B).

The VST3 output lands at:
```
corrupt/Builds/VisualStudio2022/x64/Debug/VST3/corrupt.vst3
```

Copy the `corrupt.vst3` folder to your DAW's VST3 plugin directory and rescan.

## Usage

1. Add CORRUPT to a MIDI track in your DAW
2. Route the track's MIDI output to a synth instrument
3. Press Play — you'll hear a randomly generated sequence
4. Turn the **CORRUPT** knob to introduce mutations
5. When you hear a pattern you like, slam CORRUPT to 0% to lock it
6. Save it to a buffer slot for later recall
7. Experiment with different scales, keys, and sequencer lengths

## Project Structure

```
corrupt/Source/
  PluginProcessor.h/.cpp       — JUCE bridge: MIDI output, host clock, APVTS, state
  PluginEditor.h/.cpp          — UI layout, step display, 30fps timer
  CorruptLookAndFeel.h/.cpp    — Monochrome visual styling, arc knobs
  engine/
    Sequencer.h/.cpp           — Pure C++ step data, playhead, randomization
    CorruptionEngine.h/.cpp    — Probabilistic mutation with scale constraints
```

## License

All rights reserved.
