# CORRUPT

**Dual shift-register MIDI sequencer with probabilistic corruption engine.**

CORRUPT is a VST3 MIDI sequencer plugin written in Rust. It generates and mutates MIDI note sequences using two independent sequencers and a corruption engine. Route its output to any synth — CORRUPT doesn't make sound, it makes patterns.

## Core Concept

A single **CORRUPT** knob controls how much a looping MIDI pattern mutates each cycle. At 0%, the pattern locks and repeats perfectly. At 100%, every cycle is completely rewritten. The sweet spot is in between — patterns that drift, surprise you, and can be captured the moment they sound right.

Two sequencers (A and B) run independently with different lengths (1-8 steps), creating phasing patterns that evolve over time.

## Features

### Dual Sequencer
- Two independent 8-step sequencers (Seq A, Seq B), length 1-8 each, with a mute per sequencer
- Click a step to toggle its gate, drag for pitch, Shift+drag for velocity, right-click to lock it against corruption
- Playback follows the song position, so loops and seeks always land on the same step

### Corruption Engine
- **CORRUPT** (0-100%) scales all mutation rates; mutations fire at the end of each sequencer cycle
- **Pitch**, **Gate**, **Velocity**, **Swing** set how likely each step property is to change; swing delays a step by up to half a step
- **UNDO** brings back the pattern from before the last mutation, RANDOM or recall; **RANDOM** rolls a new pattern

### Scale, Clock, Output
- 11 scales, 12 keys, 1-4 octaves. **QTZ** snaps notes at play time, so changing scale or key is reversible
- Clock 1/4, 1/8, 1/16, 1/32, triplet; note length 5-100% of a step; MIDI channel 1-16
- Every setting is a host parameter: automatable and saved with the project

### Buffers
- 8 slots store pattern, lengths, scale, key, octaves, quantize, clock and note length. **RST** restarts both sequencers on the next step

## Tech Stack

Rust, nih-plug (CLAP), clap-wrapper-rs (VST3 entry point), VIZIA GUI. No JUCE. All dependencies are permissive except five unmodified MPL-2.0 crates used by VIZIA (listed in `deny.toml`): credit them and include the licence notices when distributing.

## Building

```bash
cargo test --lib                     # engine tests
./bundle.sh                          # target/bundled/CORRUPT 2.vst3
./bundle.sh --install                # also copies it to VST3_DIR; close the DAW first
cargo deny check licenses sources    # licence gate
```

Copy the whole `CORRUPT 2.vst3` folder to share it. Windows x64 only, unsigned.

GUI preview without a DAW: `cargo run --release --features standalone -- -b dummy`.

Never enable nih-plug's `vst3` feature (GPLv3) and never change `CLAP_ID` (it breaks saved sets).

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
src/engine.rs   sequencer, corruption, note scheduling, tests
src/lib.rs      parameters, saved state, plugin entry points
src/editor.rs   GUI
corrupt/        old JUCE version, to be removed after the port is accepted
```

## License

All rights reserved.
