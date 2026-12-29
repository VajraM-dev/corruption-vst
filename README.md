![Corruption](assets/cover.png)

# Corruption

Corruption is a VST3 plugin with two step sequencers, SEQ A and SEQ B, whose patterns mutate while they play. Each sequence has up to 16 steps and its own MIDI channel. It generates MIDI and makes no sound of its own, so route it into any synth. DAWs list it as an instrument.

## Download and installation

Each release includes three archives: `Corruption-VERSION-windows-x64.zip`, `Corruption-VERSION-macos-universal.zip`, and `Corruption-VERSION-linux-x64.zip`. Each contains `Corruption.vst3`, `LICENSE.md`, and `THIRD-PARTY-NOTICES.txt`.

The builds are unsigned.

- **Windows:** unzip the archive and copy `Corruption.vst3` to `%LOCALAPPDATA%\Programs\Common\VST3` (or your DAW's VST3 folder). Windows SmartScreen may warn about an unsigned app; choose More info, then Run anyway.
- **macOS:** unzip and copy `Corruption.vst3` to `~/Library/Audio/Plug-Ins/VST3`. Because the build is not notarized, macOS may block it. Remove the quarantine flag in Terminal: `xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/Corruption.vst3`, then rescan plugins.
- **Linux:** unzip and copy `Corruption.vst3` to `~/.vst3` (or `/usr/lib/vst3` system-wide). The build is x86_64.

## Routing in Ableton Live

![Setup in Ableton Live](assets/setup.png)

1. Load Corruption on a MIDI track.
2. Add a second MIDI track with a synth instrument.
3. On the synth track, set MIDI From to the Corruption track and the second dropdown to Corruption.
4. Set Monitor to In (or leave it on Auto and arm the synth track), then press Play and turn up CORRUPT. Corruption sends notes from its two sequencers to the synth.

Each sequence has its own MIDI channel. Ableton Live merges a plugin's MIDI channels into one, so in Live both sequences reach the same synth. In other DAWs, set each receiving synth to the matching channel. To put the sequences on separate tracks, drag out a MIDI clip on Windows or macOS, or use EXPORT on Linux.

## Controls

| Control | Function |
| --- | --- |
| SEQ A / SEQ B tabs | Choose which sequence the panels edit. |
| LINK (per panel) | On: both sequences use the same values for that panel. Off: each sequence keeps its own. |
| LINK ALL | Links everything, FREEZE included: A and B change and freeze together. Press again to separate them. |
| CORRUPT | How much the sequence's patterns mutate. Scales every mutation chance. |
| PITCH, GATE, VELOCITY, TIMING | Chance that a step's pitch, gate, velocity, or timing changes per cycle, scaled by CORRUPT. |
| DENSITY | How many notes play. 100% plays the pattern as drawn. |
| VEL MIN, VEL MAX | Lowest and highest velocity used by the sequence. |
| LENGTH | Note length. FREE uses percent of a step. Synced modes run from 1/2 to 1/64. |
| ENVELOPE | ADSR volume envelope sent as CC11. The synth must respond to CC11. |
| ARTICULATION | NORMAL, STACCATO, LEGATO, or GLIDE. Glide sends CC65 and CC5 portamento. |
| SNAP, SCALE, ROOT | Pitch snapping to the chosen scale and root. |
| ROOT OCTAVE | Shifts the whole sequence by octaves. |
| RANDOM RANGE | Octaves used for newly generated notes. |
| CLOCK | Step clock: 1/4, 1/8, 1/16, 1/32, 1/8T. |
| STEPS | Loop length per sequence, 1-16 steps. |
| MUTE | Silences a sequence. |
| PROGRESSION | Moves the pattern through four chords of the scale. Pick a genre (techno, house, drum and bass, trance) and a preset, or choose each chord yourself. BARS sets the bars per chord; EVOLVE is the chance that a chord changes each time round. |
| OVERLAP | How the sequences share notes: OFF, PRIORITY, XOR, ALTERNATE, FILL, or SHIFT. WINNER picks which sequence wins a clash. |
| FREEZE | Loops the last 1/2/4/8 bars of a sequence. Everything in a frozen sequence is locked until unfrozen. Freezing one sequence turns links off. |
| MIDI CHANNEL | Output MIDI channel per sequence, 1-16. BOTH gives one clip with both sequences combined. |
| DRAG MIDI / EXPORT | Drag a MIDI clip out on Windows and macOS. On Linux use EXPORT to save a MIDI file. |
| PATTERNS 1-8 | Click to select and recall a slot; Shift+click to store the current pattern and settings. |
| SAVE | Stores the current pattern and settings in the selected slot. |
| CLEAR | Empties the selected slot; press again to restore it. |
| RANDOM | Generates a new random pattern. |
| UNDO | Restores the pattern from before the last change. |
| RESTART | Restarts both sequences on the next step. |

### Step gestures

- Click a step to toggle its gate on or off.
- Drag vertically to change pitch.
- Shift+drag vertically to change velocity.
- Alt+drag left or right to change timing.
- Alt+click clears a step's timing offset.
- Right-click a step to lock it against corruption and randomisation.

## Building

Requires a stable Rust toolchain. On Windows, build from Git Bash; on macOS, install both `aarch64-apple-darwin` and `x86_64-apple-darwin` targets.

```bash
cargo test --lib
bash bundle.sh
bash bundle.sh --install
```

`bundle.sh` writes the VST3 bundle and a zip archive to `target/bundled/`. `--install` copies the bundle to the standard per-user VST3 folder, or to `$VST3_DIR` if set. `python3 scripts/notices.py` regenerates `THIRD-PARTY-NOTICES.txt`.

## Releasing

Push a tag `vX.Y.Z` that matches the version in `Cargo.toml`. The workflow builds the archives, publishes the release with generated notes, and attaches `SHA256SUMS.txt`.

## Licence

Corruption is source-available, not open source. It is free for noncommercial use under the PolyForm Noncommercial License 1.0.0. Music made with it is yours, including commercial releases, recordings, and performances. Commercial use of the plugin or its code needs permission; ask via GitHub issues at https://github.com/VajraM-dev/corruption-vst/issues. Third-party components and their licences are listed in `THIRD-PARTY-NOTICES.txt`.

Developer and owner: Prathamesh Kulkarni. Idea and design: Indrajeet Kulkarni. Label: Bonk Records.
