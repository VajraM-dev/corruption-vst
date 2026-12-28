![Corruption](assets/cover.png)

# Corruption

Corruption is a VST3 plugin with two independent step sequencers whose patterns mutate while they play. It generates MIDI and makes no sound of its own, so route it into any synth. DAWs list it as an instrument.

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

## Controls

| Control | Function |
| --- | --- |
| CORRUPT (master) | How much the patterns mutate. Scales every mutation chance. |
| PITCH, GATE, VELOCITY, TIMING | Chance that a step's pitch, gate, velocity, or timing changes per cycle, scaled by CORRUPT. |
| LENGTH | Note length in percent of a step. |
| SNAP, SCALE, ROOT | Pitch snapping to the chosen scale and root. |
| RANDOM RANGE | Octaves used for newly generated notes. |
| CLOCK | Step clock: 1/4, 1/8, 1/16, 1/32, 1/8T. |
| STEPS | Loop length per row, 1-8 steps. |
| MUTE | Silences a sequence. |
| PATTERNS 1-8 | Click to select and recall a slot; Shift+click to store the current pattern and settings. |
| SAVE | Stores the current pattern and settings in the selected slot. |
| CLEAR | Empties the selected slot; press again to restore it. |
| RANDOM | Generates a new random pattern. |
| UNDO | Restores the pattern from before the last change. |
| RESTART | Restarts both sequences on the next step. |
| MIDI CHANNEL | Output MIDI channel, 1-16. |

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

## Licence

Corruption is source-available, not open source. It is free for noncommercial use under the PolyForm Noncommercial License 1.0.0. Music made with it is yours, including commercial releases, recordings, and performances. Commercial use of the plugin or its code needs permission; ask via GitHub issues at https://github.com/VajraM-dev/corruption-vst/issues. Third-party components and their licences are listed in `THIRD-PARTY-NOTICES.txt`.

Developer and owner: Prathamesh Kulkarni. Idea and design: Indrajeet Kulkarni. Label: Bonk Records.
