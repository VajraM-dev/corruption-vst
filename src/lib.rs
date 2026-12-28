mod editor;
pub mod engine;

use engine::{Block, Pattern, PatternData, Player, Rng, Settings, CLOCKS, KEYS, SCALES, STEPS};
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use nih_plug_vizia::ViziaState;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const SLOTS: usize = 8;

/// A saved pattern with the settings that shape it.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Slot {
    pub pattern: PatternData,
    pub len: [i32; 2],
    pub scale: i32,
    pub key: i32,
    pub octaves: i32,
    pub quantize: bool,
    pub clock: i32,
    pub note_len: f32,
}

impl Slot {
    /// Saved data is not trusted: every value is clamped.
    fn apply(&self, s: &mut Settings) {
        s.len = self.len.map(|l| l.clamp(1, STEPS as i32) as usize);
        s.scale = self.scale.clamp(0, SCALES.len() as i32 - 1) as usize;
        s.key = self.key.clamp(0, KEYS.len() as i32 - 1) as u8;
        s.octaves = self.octaves.clamp(1, 4) as u8;
        s.quantize = self.quantize;
        s.steps_per_beat = CLOCKS[self.clock.clamp(0, CLOCKS.len() as i32 - 1) as usize].1;
        // max/min, not clamp: they also turn NaN into a number.
        s.note_len = self.note_len.max(0.05).min(1.0) as f64;
    }
}

/// Runtime state shared by the audio thread and the GUI. Not saved.
pub struct Shared {
    /// Both sequences before the last mutation, randomise or recall; UNDO swaps them back. All 0 = no history yet.
    pub previous: Pattern,
    /// Step now playing, -1 when stopped.
    pub playhead: [AtomicI32; 2],
    /// Set by the GUI; the audio thread restarts both sequences on the next step.
    pub reset: AtomicBool,
    /// Held while the whole pattern is swapped or saved. The audio thread only tries it, never waits.
    /// Holds a slot just recalled and for how many blocks it overrides the parameters, which the host applies later.
    pub bulk: Mutex<Option<(Slot, u8)>>,
}

impl PersistentField<'_, PatternData> for Pattern {
    fn set(&self, data: PatternData) {
        self.store(&data);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&PatternData) -> R,
    {
        f(&self.load())
    }
}

#[derive(Params)]
pub struct CorruptParams {
    /// Not saved: the window has a fixed size.
    pub editor_state: Arc<ViziaState>,
    #[persist = "pattern"]
    pub pattern: Pattern,
    /// GUI and state saving only; the audio thread never locks this.
    #[persist = "slots"]
    pub slots: Arc<Mutex<[Option<Slot>; SLOTS]>>,

    #[id = "corrupt"]
    pub corrupt: FloatParam,
    #[id = "pitch"]
    pub pitch: FloatParam,
    #[id = "gate"]
    pub gate: FloatParam,
    #[id = "vel"]
    pub vel: FloatParam,
    #[id = "swing"]
    pub swing: FloatParam,
    #[id = "notelen"]
    pub note_len: FloatParam,

    #[id = "lena"]
    pub len_a: IntParam,
    #[id = "lenb"]
    pub len_b: IntParam,
    #[id = "mutea"]
    pub mute_a: BoolParam,
    #[id = "muteb"]
    pub mute_b: BoolParam,
    #[id = "scale"]
    pub scale: IntParam,
    #[id = "key"]
    pub key: IntParam,
    #[id = "octaves"]
    pub octaves: IntParam,
    #[id = "quantize"]
    pub quantize: BoolParam,
    #[id = "clock"]
    pub clock: IntParam,
    #[id = "channel"]
    pub channel: IntParam,
}

fn percent_text(v: f32) -> String {
    // A tiny value must not read as 0: it still mutates.
    if v > 0.0 && v < 0.01 { format!("{:.1}", (v * 100.0).max(0.1)) } else { format!("{:.0}", v * 100.0) }
}

fn percent(name: &str, default: f32, min: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max: 1.0 })
        .with_unit("%")
        .with_value_to_string(Arc::new(percent_text))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

fn int(name: &str, default: i32, min: i32, max: i32) -> IntParam {
    IntParam::new(name, default, IntRange::Linear { min, max })
}

/// Integer parameter shown by name, such as a scale.
fn choice(name: &str, default: i32, names: Vec<&'static str>) -> IntParam {
    let lookup = names.clone();
    int(name, default, 0, names.len() as i32 - 1)
        .with_value_to_string(Arc::new(move |v| names.get(v as usize).unwrap_or(&"?").to_string()))
        .with_string_to_value(Arc::new(move |s| lookup.iter().position(|n| n.eq_ignore_ascii_case(s.trim())).map(|i| i as i32)))
}

impl Default for CorruptParams {
    fn default() -> Self {
        let params = Self {
            editor_state: editor::default_state(),
            pattern: Pattern::default(),
            slots: Arc::default(),
            corrupt: percent("Corrupt", 0.0, 0.0),
            pitch: percent("Pitch Chance", 0.5, 0.0),
            gate: percent("Gate Chance", 0.3, 0.0),
            vel: percent("Velocity Chance", 0.5, 0.0),
            swing: percent("Timing Chance", 0.2, 0.0),
            note_len: percent("Note Length", 0.8, 0.05),
            len_a: int("Length A", STEPS as i32, 1, STEPS as i32),
            len_b: int("Length B", 5, 1, STEPS as i32),
            mute_a: BoolParam::new("Mute A", false),
            mute_b: BoolParam::new("Mute B", false),
            scale: choice("Scale", 0, SCALES.iter().map(|s| s.0).collect()),
            key: choice("Root", 0, KEYS.to_vec()),
            octaves: int("Random Range", 2, 1, 4),
            quantize: BoolParam::new("Snap to Scale", true),
            clock: choice("Clock", 2, CLOCKS.iter().map(|c| c.0).collect()),
            channel: int("MIDI Channel", 1, 1, 16),
        };
        params.pattern.randomise(&mut Rng::default(), &params.settings());
        params
    }
}

impl CorruptParams {
    /// Saved projects are not trusted and nih-plug loads values unclamped, so every value used as an index passes through `Slot::apply`.
    pub fn settings(&self) -> Settings {
        let mut settings = Settings {
            len: [STEPS; 2],
            mute: [self.mute_a.value(), self.mute_b.value()],
            scale: 0,
            key: 0,
            octaves: 1,
            quantize: true,
            steps_per_beat: 1.0,
            note_len: 1.0,
            channel: self.channel.value().clamp(1, 16) as u8 - 1,
            corrupt: self.corrupt.value(),
            pitch: self.pitch.value(),
            gate: self.gate.value(),
            vel: self.vel.value(),
            swing: self.swing.value(),
            frozen: false,
        };
        self.snapshot().apply(&mut settings);
        settings
    }

    /// Current pattern and settings, ready to store in a slot.
    pub fn snapshot(&self) -> Slot {
        Slot {
            pattern: self.pattern.load(),
            len: [self.len_a.value(), self.len_b.value()],
            scale: self.scale.value(),
            key: self.key.value(),
            octaves: self.octaves.value(),
            quantize: self.quantize.value(),
            clock: self.clock.value(),
            note_len: self.note_len.value(),
        }
    }
}

pub struct Corrupt {
    params: Arc<CorruptParams>,
    shared: Arc<Shared>,
    player: Player,
    sample_rate: f64,
}

impl Default for Corrupt {
    fn default() -> Self {
        let params = Arc::new(CorruptParams::default());
        let shared = Shared { previous: Pattern::default(), playhead: [AtomicI32::new(-1), AtomicI32::new(-1)], reset: AtomicBool::new(false), bulk: Mutex::new(None) };
        Self { params, shared: Arc::new(shared), player: Player::default(), sample_rate: 44100.0 }
    }
}

impl Plugin for Corrupt {
    const NAME: &'static str = "Corruption";
    const VENDOR: &'static str = "Prathamesh Kulkarni";
    const URL: &'static str = "https://github.com/VajraM-dev/corruption-vst";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Silent stereo output: Live only loads a MIDI generator as an instrument.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] =
        &[AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::Basic;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.shared.clone())
    }

    fn initialize(&mut self, _: &AudioIOLayout, config: &BufferConfig, _: &mut impl InitContext<Self>) -> bool {
        self.sample_rate = config.sample_rate as f64;
        // Also runs after the host loads a state: UNDO must not bring back the pattern from before it.
        self.shared.previous.clear();
        self.shared.reset.store(false, Relaxed);
        *self.shared.bulk.lock().unwrap_or_else(|e| e.into_inner()) = None;
        true
    }

    fn reset(&mut self) {
        self.player.reset();
        self.shared.playhead.iter().for_each(|p| p.store(-1, Relaxed));
    }

    fn process(&mut self, buffer: &mut Buffer, _: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        for channel in buffer.as_slice() {
            channel.fill(0.0);
        }
        let mut settings = self.params.settings();
        let mut bulk = self.shared.bulk.try_lock();
        match &mut bulk {
            Ok(recalled) => {
                if let Some((slot, blocks)) = recalled.as_mut() {
                    slot.apply(&mut settings);
                    *blocks -= 1;
                    if *blocks == 0 {
                        **recalled = None;
                    }
                }
            }
            Err(_) => settings.frozen = true,
        }
        let t = context.transport();
        let beats = t.pos_beats();
        let block = Block {
            playing: t.playing && beats.is_some(),
            beats: beats.unwrap_or(0.0),
            beats_per_sample: t.tempo.unwrap_or(120.0) / 60.0 / self.sample_rate,
            samples: buffer.samples() as u32,
            loop_range: t.loop_range_beats(),
        };
        // Stopped: keep the request for the next start.
        let reset = block.playing && self.shared.reset.swap(false, Relaxed);
        self.player.process(&block, &settings, reset, &self.params.pattern, &self.shared.previous, |n| {
            let (timing, channel, note) = (n.sample, n.channel, n.pitch);
            context.send_event(if n.on {
                NoteEvent::NoteOn { timing, voice_id: None, channel, note, velocity: n.vel as f32 / 127.0 }
            } else {
                NoteEvent::NoteOff { timing, voice_id: None, channel, note, velocity: 0.0 }
            });
        });
        for q in 0..2 {
            let step = self.player.playhead(q, settings.len[q]).map_or(-1, |s| s as i32);
            self.shared.playhead[q].store(step, Relaxed);
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for Corrupt {
    // The VST3 class ID is derived from this string: changing it breaks saved sets.
    const CLAP_ID: &'static str = "com.prathameshkulkarni.corruption";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Dual MIDI sequencer with probabilistic corruption");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::Stereo];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_saved_values_are_clamped() {
        let slot = |v: i32, f: f32| Slot { pattern: Default::default(), len: [v; 2], scale: v, key: v, octaves: v, quantize: true, clock: v, note_len: f };
        for bad in [slot(i32::MIN, f32::NEG_INFINITY), slot(i32::MAX, f32::INFINITY), slot(0, f32::NAN)] {
            let mut s = CorruptParams::default().settings();
            bad.apply(&mut s);
            assert!(s.len.iter().all(|l| (1..=STEPS).contains(l)) && s.scale < SCALES.len() && (0.05..=1.0).contains(&s.note_len));
            s.snap(60);
        }
    }

    #[test]
    fn small_percentages_do_not_read_as_zero() {
        assert_eq!([0.0, 0.0001, 0.004, 0.01, 1.0].map(percent_text), ["0", "0.1", "0.4", "1", "100"]);
    }
}

nih_export_clap!(Corrupt);
clap_wrapper::export_vst3!();
