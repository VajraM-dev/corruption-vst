mod drag;
mod editor;
pub mod engine;
mod midi_file;

use engine::{
    Articulation, Block, Clip, Env, History, Out, Pattern, PatternData, Player, Progression, Rng, SeqSettings, Settings, ARTICULATIONS, CHORDS, CLOCKS, KEYS, LENGTHS, OVERLAPS,
    PROGRESSIONS, SCALES, STEPS,
};
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use nih_plug::wrapper::state::ParamValue;
use nih_plug_vizia::ViziaState;
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const SLOTS: usize = 8;

/// A saved pattern with the settings that shape it: parameter ID and normalised value.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "SavedSlot")]
pub struct Slot {
    pub pattern: PatternData,
    pub values: BTreeMap<String, f32>,
}

/// Also reads slots from before 0.4, which had one set of settings for both sequences.
#[derive(Deserialize)]
struct SavedSlot {
    pattern: PatternData,
    values: Option<BTreeMap<String, f32>>,
    #[serde(default)]
    len: [i32; 2],
    #[serde(default)]
    scale: i32,
    #[serde(default)]
    key: i32,
    #[serde(default)]
    octaves: i32,
    #[serde(default)]
    quantize: bool,
    #[serde(default)]
    clock: i32,
    #[serde(default)]
    note_len: f32,
}

impl From<SavedSlot> for Slot {
    fn from(s: SavedSlot) -> Self {
        let of = |v: i32, min: i32, max: i32| (v.clamp(min, max) - min) as f32 / (max - min) as f32;
        let values = s.values.unwrap_or_else(|| {
            [
                ("lena", of(s.len[0], 1, STEPS as i32)),
                ("lenb", of(s.len[1], 1, STEPS as i32)),
                ("scale", of(s.scale, 0, SCALES.len() as i32 - 1)),
                ("key", of(s.key, 0, KEYS.len() as i32 - 1)),
                ("octaves", of(s.octaves, 1, 4)),
                ("quantize", s.quantize as i32 as f32),
                ("clock", of(s.clock, 0, CLOCKS.len() as i32 - 1)),
                ("notelen", (s.note_len.max(0.05).min(1.0) - 0.05) / 0.95),
                ("lensync", 0.0),
                ("linknotes", 1.0),
                ("linkpitch", 1.0),
            ]
            .into_iter()
            // One setting for both sequences: also for B, in case it is recalled alone.
            .flat_map(|(id, v)| [(id.to_string(), v), (format!("b_{id}"), v)])
            .collect()
        });
        // NaN and out-of-range values do not survive max/min.
        Self { pattern: s.pattern, values: values.into_iter().map(|(id, v)| (id, v.max(0.0).min(1.0))).collect() }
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
    /// Holds the settings of a slot just recalled and for how many blocks they override the parameters, which the host applies later.
    pub bulk: Mutex<Option<(Settings, u8)>>,
    /// Copy of what was played last, for clips of sequences that are not frozen.
    pub history: Mutex<[History; 2]>,
    /// Bar length in beats and beats per second, as f64 bits.
    pub bar: AtomicU64,
    pub beats_per_sec: AtomicU64,
    /// Native window the editor sits in, for dragging out of it. 0 = none.
    pub parent: AtomicUsize,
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

/// Settings each sequence has for itself.
#[derive(Params)]
pub struct SeqParams {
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

    #[id = "density"]
    pub density: FloatParam,
    #[id = "velmin"]
    pub vel_min: IntParam,
    #[id = "velmax"]
    pub vel_max: IntParam,
    /// Index into LENGTHS; 0 = FREE, which uses note_len.
    #[id = "lensync"]
    pub len_sync: IntParam,
    #[id = "notelen"]
    pub note_len: FloatParam,
    #[id = "octaves"]
    pub octaves: IntParam,

    #[id = "env"]
    pub env: BoolParam,
    #[id = "attack"]
    pub attack: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "sustain"]
    pub sustain: FloatParam,
    #[id = "release"]
    pub release: FloatParam,

    /// Index into ARTICULATIONS.
    #[id = "art"]
    pub articulation: IntParam,
    #[id = "glide"]
    pub glide: IntParam,

    #[id = "scale"]
    pub scale: IntParam,
    #[id = "key"]
    pub key: IntParam,
    #[id = "octave"]
    pub octave: IntParam,
    #[id = "quantize"]
    pub quantize: BoolParam,
    #[id = "clock"]
    pub clock: IntParam,

    #[id = "prog"]
    pub progression: BoolParam,
    /// Index into PROGRESSIONS: only what the menu shows. The chords below are what plays.
    #[id = "preset"]
    pub preset: IntParam,
    /// Scale degrees, 0..=6.
    #[id = "chord1"]
    pub chord1: IntParam,
    #[id = "chord2"]
    pub chord2: IntParam,
    #[id = "chord3"]
    pub chord3: IntParam,
    #[id = "chord4"]
    pub chord4: IntParam,
    /// Bars per chord: 0, 1, 2 = 1, 2, 4 bars.
    #[id = "chordbars"]
    pub chord_bars: IntParam,
    #[id = "evolve"]
    pub evolve: FloatParam,

    #[id = "channel"]
    pub channel: IntParam,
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
    /// Frozen bars. The audio thread only tries this lock.
    #[persist = "clips"]
    pub clips: Arc<Mutex<[Clip; 2]>>,

    /// Sequence A keeps the IDs from before 0.4, when both sequences shared them.
    #[nested(group = "Sequence A")]
    pub a: SeqParams,
    #[nested(id_prefix = "b", group = "Sequence B")]
    pub b: SeqParams,

    #[id = "lena"]
    pub len_a: IntParam,
    #[id = "lenb"]
    pub len_b: IntParam,
    #[id = "mutea"]
    pub mute_a: BoolParam,
    #[id = "muteb"]
    pub mute_b: BoolParam,
    #[id = "freezea"]
    pub freeze_a: BoolParam,
    #[id = "freezeb"]
    pub freeze_b: BoolParam,
    /// 0..=3 = 1, 2, 4, 8 bars.
    #[id = "freezebars"]
    pub freeze_bars: IntParam,

    /// Linked: both sequences use the values of A.
    #[id = "linkcorrupt"]
    pub link_corrupt: BoolParam,
    #[id = "linknotes"]
    pub link_notes: BoolParam,
    #[id = "linkenv"]
    pub link_env: BoolParam,
    #[id = "linkart"]
    pub link_art: BoolParam,
    #[id = "linkpitch"]
    pub link_pitch: BoolParam,
    #[id = "linkprog"]
    pub link_prog: BoolParam,
    #[id = "linklen"]
    pub link_len: BoolParam,
    #[id = "linkchannel"]
    pub link_channel: BoolParam,
    /// The GUI freezes and unfreezes both together.
    #[id = "linkfreeze"]
    pub link_freeze: BoolParam,

    /// Index into OVERLAPS.
    #[id = "overlap"]
    pub overlap: IntParam,
    /// 0 = A, 1 = B.
    #[id = "winner"]
    pub winner: IntParam,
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

/// Chord of the first preset, shown as 1 to 7.
fn degree(name: &str, i: usize) -> IntParam {
    choice(name, PROGRESSIONS[0].2[i] as i32, vec!["1", "2", "3", "4", "5", "6", "7"])
}

fn time(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min: 0.0, max: 2000.0, factor: FloatRange::skew_factor(-1.5) })
        .with_unit(" ms")
        .with_value_to_string(formatters::v2s_f32_rounded(0))
}

/// Links that make both sequences use the values of A.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Link {
    Corrupt,
    Notes,
    Env,
    Art,
    Pitch,
    Prog,
    Len,
    Channel,
}
pub const LINKS: [Link; 8] = [Link::Corrupt, Link::Notes, Link::Env, Link::Art, Link::Pitch, Link::Prog, Link::Len, Link::Channel];

impl SeqParams {
    pub fn chords(&self) -> [&IntParam; CHORDS] {
        [&self.chord1, &self.chord2, &self.chord3, &self.chord4]
    }

    fn new(seq: &str) -> Self {
        let n = |name: &str| format!("{name} {seq}");
        Self {
            corrupt: percent(&n("Corrupt"), 0.0, 0.0),
            pitch: percent(&n("Pitch Chance"), 0.5, 0.0),
            gate: percent(&n("Gate Chance"), 0.3, 0.0),
            vel: percent(&n("Velocity Chance"), 0.5, 0.0),
            swing: percent(&n("Timing Chance"), 0.2, 0.0),
            density: percent(&n("Density"), 1.0, 0.0),
            vel_min: int(&n("Velocity Min"), 1, 1, 127),
            vel_max: int(&n("Velocity Max"), 127, 1, 127),
            len_sync: choice(&n("Synced Length"), 0, LENGTHS.iter().map(|l| l.0).collect()),
            note_len: percent(&n("Note Length"), 0.8, 0.05),
            octaves: int(&n("Random Range"), 2, 1, 4),
            env: BoolParam::new(n("Envelope"), false),
            attack: time(&n("Attack"), 5.0),
            decay: time(&n("Decay"), 150.0),
            sustain: percent(&n("Sustain"), 0.6, 0.0),
            release: time(&n("Release"), 100.0),
            articulation: choice(&n("Articulation"), 0, ARTICULATIONS.iter().map(|a| a.0).collect()),
            glide: int(&n("Glide Time"), 64, 0, 127),
            scale: choice(&n("Scale"), 0, SCALES.iter().map(|s| s.0).collect()),
            key: choice(&n("Root"), 0, KEYS.to_vec()),
            octave: int(&n("Root Octave"), 2, 0, 5),
            quantize: BoolParam::new(n("Snap to Scale"), true),
            clock: choice(&n("Clock"), 2, CLOCKS.iter().map(|c| c.0).collect()),
            progression: BoolParam::new(n("Progression"), false),
            preset: choice(&n("Progression Preset"), 0, PROGRESSIONS.iter().map(|p| p.1).collect()),
            chord1: degree(&n("Chord 1"), 0),
            chord2: degree(&n("Chord 2"), 1),
            chord3: degree(&n("Chord 3"), 2),
            chord4: degree(&n("Chord 4"), 3),
            chord_bars: choice(&n("Bars per Chord"), 0, vec!["1", "2", "4"]),
            evolve: percent(&n("Evolve"), 0.0, 0.0),
            channel: int(&n("MIDI Channel"), 1, 1, 16),
        }
    }
}

impl Default for CorruptParams {
    fn default() -> Self {
        let link = |name: &str, on: bool| BoolParam::new(format!("Link {name}"), on);
        let params = Self {
            editor_state: editor::default_state(),
            pattern: Pattern::default(),
            slots: Arc::default(),
            clips: Arc::default(),
            a: SeqParams::new("A"),
            b: SeqParams::new("B"),
            len_a: int("Length A", STEPS as i32, 1, STEPS as i32),
            len_b: int("Length B", 12, 1, STEPS as i32),
            mute_a: BoolParam::new("Mute A", false),
            mute_b: BoolParam::new("Mute B", false),
            freeze_a: BoolParam::new("Freeze A", false),
            freeze_b: BoolParam::new("Freeze B", false),
            freeze_bars: choice("Freeze Bars", 2, vec!["1", "2", "4", "8"]),
            // Projects from before 0.4 have no links saved: these defaults make them sound as they did.
            link_corrupt: link("Corruption", true),
            link_notes: link("Notes", true),
            link_env: link("Envelope", true),
            link_art: link("Articulation", true),
            link_pitch: link("Pitch", true),
            link_prog: link("Progression", true),
            link_len: link("Steps", false),
            link_channel: link("MIDI Channel", true),
            link_freeze: link("Freeze", false),
            overlap: choice("Overlap", 0, OVERLAPS.iter().map(|o| o.0).collect()),
            winner: choice("Overlap Winner", 0, vec!["A", "B"]),
        };
        params.pattern.randomise(&mut Rng::default(), &params.settings());
        params
    }
}

/// Never recalled from a slot: live controls and routing.
const NOT_IN_SLOTS: [&str; 9] = ["mutea", "muteb", "freezea", "freezeb", "freezebars", "linkfreeze", "linkchannel", "channel", "b_channel"];

impl CorruptParams {
    pub fn link(&self, l: Link) -> &BoolParam {
        match l {
            Link::Corrupt => &self.link_corrupt,
            Link::Notes => &self.link_notes,
            Link::Env => &self.link_env,
            Link::Art => &self.link_art,
            Link::Pitch => &self.link_pitch,
            Link::Prog => &self.link_prog,
            Link::Len => &self.link_len,
            Link::Channel => &self.link_channel,
        }
    }

    pub fn seq(&self, q: usize) -> &SeqParams {
        if q == 0 { &self.a } else { &self.b }
    }

    /// Where sequence q takes its values from: linked sequences both use A.
    pub fn source(&self, q: usize, l: Link) -> &SeqParams {
        if self.link(l).value() { &self.a } else { self.seq(q) }
    }

    pub fn len_param(&self, q: usize) -> &IntParam {
        if q == 0 || self.link_len.value() { &self.len_a } else { &self.len_b }
    }

    pub fn mute_param(&self, q: usize) -> &BoolParam {
        if q == 0 { &self.mute_a } else { &self.mute_b }
    }

    pub fn freeze_param(&self, q: usize) -> &BoolParam {
        if q == 0 { &self.freeze_a } else { &self.freeze_b }
    }

    /// A frozen sequence is locked: the GUI must not change anything about it.
    pub fn frozen(&self) -> [bool; 2] {
        [self.freeze_a.value(), self.freeze_b.value()]
    }

    /// Parameters of sequence q that a link covers, as (A, B) pairs. Used to copy values when a link changes.
    pub fn linked_params(&self, l: Link) -> Vec<(ParamPtr, ParamPtr)> {
        let (a, b) = (&self.a, &self.b);
        macro_rules! pairs {
            ($($f:ident),*) => { vec![$((a.$f.as_ptr(), b.$f.as_ptr())),*] };
        }
        match l {
            Link::Corrupt => pairs!(corrupt, pitch, gate, vel, swing),
            Link::Notes => pairs!(density, vel_min, vel_max, len_sync, note_len, octaves),
            Link::Env => pairs!(env, attack, decay, sustain, release),
            Link::Art => pairs!(articulation, glide),
            Link::Pitch => pairs!(scale, key, octave, quantize, clock),
            Link::Prog => pairs!(progression, preset, chord1, chord2, chord3, chord4, chord_bars, evolve),
            Link::Len => vec![(self.len_a.as_ptr(), self.len_b.as_ptr())],
            Link::Channel => pairs!(channel),
        }
    }

    /// Saved projects are not trusted and nih-plug loads values unclamped, so every value used as an index is clamped here.
    fn seq_settings(&self, q: usize, get: &dyn Fn(ParamPtr) -> f32) -> SeqSettings {
        let on = |p: &BoolParam| get(p.as_ptr()) >= 0.5;
        let int = |p: &IntParam, min: i32, max: i32| (get(p.as_ptr()) as i32).clamp(min, max);
        let index = |p: &IntParam, n: usize| int(p, 0, n as i32 - 1) as usize;
        // max/min, not clamp: they also turn NaN into a number.
        let float = |p: &FloatParam, min: f32, max: f32| get(p.as_ptr()).max(min).min(max);
        let source = |l: Link| if q == 0 || on(self.link(l)) { &self.a } else { &self.b };
        let (c, n, e, a, p, g) = (
            source(Link::Corrupt),
            source(Link::Notes),
            source(Link::Env),
            source(Link::Art),
            source(Link::Pitch),
            source(Link::Prog),
        );
        let seconds = |p: &FloatParam| float(p, 0.0, 2000.0) as f64 / 1000.0;
        let sync = index(&n.len_sync, LENGTHS.len());
        SeqSettings {
            len: int(if q == 0 || on(&self.link_len) { &self.len_a } else { &self.len_b }, 1, STEPS as i32) as usize,
            mute: on(self.mute_param(q)),
            frozen: on(self.freeze_param(q)),
            scale: index(&p.scale, SCALES.len()),
            key: index(&p.key, KEYS.len()) as u8,
            octave: int(&p.octave, 0, 5),
            octaves: int(&n.octaves, 1, 4) as u8,
            quantize: on(&p.quantize),
            steps_per_beat: CLOCKS[index(&p.clock, CLOCKS.len())].1,
            note_len: float(&n.note_len, 0.05, 1.0) as f64,
            synced: (sync > 0).then(|| LENGTHS[sync].1),
            density: float(&n.density, 0.0, 1.0),
            vel_min: int(&n.vel_min, 1, 127) as u8,
            vel_max: int(&n.vel_max, 1, 127) as u8,
            env: on(&e.env).then(|| Env {
                attack: seconds(&e.attack),
                decay: seconds(&e.decay),
                sustain: float(&e.sustain, 0.0, 1.0) as f64,
                release: seconds(&e.release),
            }),
            articulation: ARTICULATIONS[index(&a.articulation, ARTICULATIONS.len())].1,
            glide: int(&a.glide, 0, 127) as u8,
            progression: on(&g.progression).then(|| Progression {
                chords: g.chords().map(|c| index(c, 7) as u8),
                bars_per_chord: 1 << index(&g.chord_bars, 3),
                evolve: float(&g.evolve, 0.0, 1.0),
            }),
            channel: int(&source(Link::Channel).channel, 1, 16) as u8 - 1,
            corrupt: float(&c.corrupt, 0.0, 1.0),
            pitch: float(&c.pitch, 0.0, 1.0),
            gate: float(&c.gate, 0.0, 1.0),
            vel: float(&c.vel, 0.0, 1.0),
            swing: float(&c.swing, 0.0, 1.0),
        }
    }

    pub fn settings(&self) -> Settings {
        // SAFETY: only called with pointers into self.
        self.settings_from(&|p| unsafe { p.modulated_plain_value() })
    }

    /// Builds the settings from any source of plain parameter values.
    fn settings_from(&self, get: &dyn Fn(ParamPtr) -> f32) -> Settings {
        let index = |p: &IntParam, max: i32| (get(p.as_ptr()) as i32).clamp(0, max);
        Settings {
            seq: [self.seq_settings(0, get), self.seq_settings(1, get)],
            overlap: OVERLAPS[index(&self.overlap, OVERLAPS.len() as i32 - 1) as usize].1,
            winner: index(&self.winner, 1) as usize,
            freeze_bars: 1 << index(&self.freeze_bars, 3),
            hold: false,
        }
    }

    /// Current pattern and settings, ready to store in a slot.
    pub fn snapshot(&self) -> Slot {
        // A linked B is saved with the values it plays, so it can be recalled alone.
        let linked: Vec<_> = LINKS.into_iter().filter(|l| self.link(*l).value()).flat_map(|l| self.linked_params(l)).collect();
        let source = |p: ParamPtr| linked.iter().find(|(_, b)| *b == p).map_or(p, |(a, _)| *a);
        let values = self.param_map().into_iter().filter(|(id, ..)| !NOT_IN_SLOTS.contains(&id.as_str()));
        // SAFETY: the pointers point into self.
        Slot { pattern: self.pattern.load(), values: values.map(|(id, p, _)| (id, unsafe { source(p).unmodulated_normalized_value() })).collect() }
    }

    /// The parameter changes that recall a slot. Skips what belongs to a frozen sequence, and what both share while one is frozen.
    pub fn recall(&self, slot: &Slot) -> Vec<(ParamPtr, f32)> {
        let frozen = self.frozen();
        let allowed = |id: &str| {
            if NOT_IN_SLOTS.contains(&id) {
                false
            } else if id.starts_with("b_") || id == "lenb" {
                !frozen[1]
            } else if id.starts_with("link") || id == "overlap" || id == "winner" {
                frozen == [false; 2]
            } else {
                !frozen[0]
            }
        };
        // Host automation can freeze a sequence that is still linked: then neither side of the link may change.
        let any = frozen != [false; 2];
        let shared: Vec<_> = LINKS.into_iter().filter(|l| any && self.link(*l).value()).flat_map(|l| self.linked_params(l)).collect();
        let free = |p: ParamPtr| !shared.iter().any(|(a, b)| *a == p || *b == p);
        self.param_map().into_iter().filter(|(id, p, _)| allowed(id) && free(*p)).filter_map(|(id, p, _)| slot.values.get(&id).map(|v| (p, *v))).collect()
    }

    /// Settings as they will be once the host has applied these changes.
    pub fn settings_after(&self, changes: &[(ParamPtr, f32)]) -> Settings {
        // SAFETY: only called with pointers into self.
        self.settings_from(&|p| unsafe {
            changes.iter().find(|(c, _)| *c == p).map_or_else(|| p.unmodulated_plain_value(), |(_, v)| p.preview_plain(*v))
        })
    }
}

/// Writes the frozen bars, or the last ones played, of the chosen sequences to a MIDI file and returns its path.
pub fn export_clip(params: &CorruptParams, shared: &Shared, seqs: [bool; 2], with_cc: bool) -> Result<PathBuf, String> {
    let s = params.settings();
    let bar = f64::from_bits(shared.bar.load(Relaxed));
    let mut clips = [Clip::default(), Clip::default()];
    for q in (0..2).filter(|&q| seqs[q]) {
        if s.seq[q].frozen {
            clips[q] = params.clips.lock().unwrap_or_else(|e| e.into_inner())[q].clone();
        }
        if clips[q].beats == 0.0 {
            shared.history.lock().unwrap_or_else(|e| e.into_inner())[q].capture(s.freeze_bars, bar, &mut clips[q]);
        }
    }
    let mut tracks: Vec<_> = (0..2)
        .filter(|&q| clips[q].beats > 0.0)
        .map(|q| midi_file::Track {
            clip: &clips[q],
            channel: s.seq[q].channel,
            // An empty track must not turn the other one's volume down.
            env: s.seq[q].env.filter(|_| with_cc && !clips[q].notes.is_empty()),
            slur: matches!(s.seq[q].articulation, Articulation::Legato | Articulation::Glide),
            glide: (with_cc && s.seq[q].articulation == Articulation::Glide).then_some(s.seq[q].glide),
        })
        .collect();
    if tracks.is_empty() {
        return Err("Nothing to export yet. Play at least one full bar first.".to_string());
    }
    // One clip, also for both sequences. The winner leads the shared envelope, as it does live.
    if seqs == [true, true] && s.winner == 1 {
        tracks.reverse();
    }
    let bytes = midi_file::write(&tracks, f64::from_bits(shared.beats_per_sec.load(Relaxed)));

    let base = if drag::SUPPORTED { std::env::temp_dir() } else { std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from) };
    let dir = base.join("Corruption MIDI");
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = match seqs { [true, true] => "Both", [true, false] => "Seq A", _ => "Seq B" };
    let path = dir.join(format!("Corruption {name} {secs}.mid"));
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, bytes)).map_err(|e| format!("Could not write the MIDI file: {e}"))?;
    Ok(path)
}

/// Remembers the native window the editor is opened in: VIZIA does not expose it, and a drag needs it.
struct HostedEditor {
    inner: Box<dyn Editor>,
    shared: Arc<Shared>,
}

impl Editor for HostedEditor {
    fn spawn(&self, parent: ParentWindowHandle, context: Arc<dyn GuiContext>) -> Box<dyn Any + Send> {
        let handle = match parent {
            ParentWindowHandle::X11Window(id) => id as usize,
            ParentWindowHandle::AppKitNsView(p) => p as usize,
            ParentWindowHandle::Win32Hwnd(p) => p as usize,
        };
        self.shared.parent.store(handle, Relaxed);
        self.inner.spawn(parent, context)
    }
    fn size(&self) -> (u32, u32) {
        self.inner.size()
    }
    fn set_scale_factor(&self, factor: f32) -> bool {
        self.inner.set_scale_factor(factor)
    }
    fn param_value_changed(&self, id: &str, value: f32) {
        self.inner.param_value_changed(id, value)
    }
    fn param_modulation_changed(&self, id: &str, offset: f32) {
        self.inner.param_modulation_changed(id, offset)
    }
    fn param_values_changed(&self) {
        self.inner.param_values_changed()
    }
}

pub struct Corrupt {
    params: Arc<CorruptParams>,
    shared: Arc<Shared>,
    player: Player,
    sample_rate: f64,
    /// Captured clips still have to be copied to the saved parameters.
    unsaved_clips: bool,
}

impl Default for Corrupt {
    fn default() -> Self {
        let params = Arc::new(CorruptParams::default());
        let shared = Shared {
            previous: Pattern::default(),
            playhead: [AtomicI32::new(-1), AtomicI32::new(-1)],
            reset: AtomicBool::new(false),
            bulk: Mutex::new(None),
            history: Mutex::new([History::with_room(), History::with_room()]),
            bar: AtomicU64::new(4f64.to_bits()),
            beats_per_sec: AtomicU64::new(2f64.to_bits()),
            parent: AtomicUsize::new(0),
        };
        Self { params, shared: Arc::new(shared), player: Player::default(), sample_rate: 44100.0, unsaved_clips: false }
    }
}

impl Plugin for Corrupt {
    const NAME: &'static str = "Corruption";
    const VENDOR: &'static str = "Bonk Records";
    const URL: &'static str = "https://github.com/VajraM-dev/corruption-vst";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Silent stereo output: Live only loads a MIDI generator as an instrument.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] =
        &[AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::MidiCCs;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    /// Projects from before 0.4 lack the newer settings. Loaded into a used instance they would keep its values, so fill in the defaults.
    fn filter_state(state: &mut PluginState) {
        let defaults = CorruptParams::default();
        for (id, p, _) in defaults.param_map() {
            // SAFETY: the pointers point into defaults, which outlives the loop.
            let value = unsafe { p.default_plain_value() };
            state.params.entry(id).or_insert(match p {
                ParamPtr::BoolParam(_) => ParamValue::Bool(value > 0.5),
                ParamPtr::IntParam(_) => ParamValue::I32(value as i32),
                _ => ParamValue::F32(value),
            });
        }
        state.fields.entry("clips".to_string()).or_insert_with(|| r#"[{"beats":0.0,"notes":[]},{"beats":0.0,"notes":[]}]"#.to_string());
    }

    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let inner = editor::create(self.params.clone(), self.shared.clone())?;
        Some(Box::new(HostedEditor { inner, shared: self.shared.clone() }))
    }

    fn initialize(&mut self, _: &AudioIOLayout, config: &BufferConfig, _: &mut impl InitContext<Self>) -> bool {
        self.sample_rate = config.sample_rate as f64;
        // Also runs after the host loads a state: UNDO must not bring back the pattern from before it.
        self.shared.previous.clear();
        self.shared.reset.store(false, Relaxed);
        *self.shared.bulk.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let mut clips = self.params.clips.lock().unwrap_or_else(|e| e.into_inner());
        clips.iter_mut().for_each(Clip::sanitise);
        self.player.load_clips(&clips, self.params.frozen());
        self.unsaved_clips = false;
        self.shared.history.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().for_each(History::clear);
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
                    // Live controls are not part of a slot.
                    let live = settings;
                    settings = *slot;
                    settings.freeze_bars = live.freeze_bars;
                    for (new, live) in settings.seq.iter_mut().zip(&live.seq) {
                        (new.mute, new.frozen, new.channel) = (live.mute, live.frozen, live.channel);
                    }
                    *blocks -= 1;
                    if *blocks == 0 {
                        **recalled = None;
                    }
                }
            }
            Err(_) => settings.hold = true,
        }
        let t = context.transport();
        let beats = t.pos_beats();
        let beats_per_sec = t.tempo.unwrap_or(120.0) / 60.0;
        let bar = match (t.time_sig_numerator, t.time_sig_denominator) {
            (Some(n), Some(d)) if n > 0 && d > 0 => n as f64 * 4.0 / d as f64,
            _ => 4.0,
        };
        self.shared.bar.store(bar.to_bits(), Relaxed);
        self.shared.beats_per_sec.store(beats_per_sec.to_bits(), Relaxed);
        let block = Block {
            playing: t.playing && beats.is_some(),
            beats: beats.unwrap_or(0.0),
            beats_per_sample: beats_per_sec / self.sample_rate,
            beats_per_sec,
            bar,
            samples: buffer.samples() as u32,
            loop_range: t.loop_range_beats(),
        };
        // Stopped: keep the request for the next start.
        let reset = block.playing && self.shared.reset.swap(false, Relaxed);
        let captured = self.player.process(&block, &settings, reset, &self.params.pattern, &self.shared.previous, |event| {
            context.send_event(match event {
                Out::Note(n) if n.on => NoteEvent::NoteOn { timing: n.sample, voice_id: None, channel: n.channel, note: n.pitch, velocity: n.vel as f32 / 127.0 },
                Out::Note(n) => NoteEvent::NoteOff { timing: n.sample, voice_id: None, channel: n.channel, note: n.pitch, velocity: 0.0 },
                Out::Cc { sample, channel, cc, value } => NoteEvent::MidiCC { timing: sample, channel, cc, value: value as f32 / 127.0 },
            });
        });
        self.unsaved_clips |= captured;
        if self.unsaved_clips {
            if let Ok(mut clips) = self.params.clips.try_lock() {
                for q in 0..2 {
                    clips[q].copy_from(&self.player.clips[q]);
                }
                self.unsaved_clips = false;
            }
        }
        if block.playing {
            // The GUI holds this for a moment at most; the next block catches up.
            if let Ok(mut history) = self.shared.history.try_lock() {
                for q in 0..2 {
                    history[q].copy_from(&self.player.history[q]);
                }
            }
        }
        for q in 0..2 {
            let step = self.player.playhead(q, settings.seq[q].len).map_or(-1, |s| s as i32);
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
    fn old_slots_load_with_their_settings() {
        let steps = vec![vec![0x0101_4030u32; 8]; 2];
        let raw = SavedSlot { pattern: steps.into(), values: None, len: [8, 5], scale: 3, key: 99, octaves: 2, quantize: true, clock: 1, note_len: f32::NAN };
        let slot = Slot::from(raw);
        let p = CorruptParams::default();
        let s = p.settings_after(&p.recall(&slot));
        assert_eq!((s.seq[0].len, s.seq[1].len, s.seq[1].scale, s.seq[1].key), (8, 5, 3, 11));
        assert_eq!((s.seq[0].steps_per_beat, s.seq[0].note_len as f32), (2.0, 0.05));
        assert_eq!(slot.pattern.0[1][15], 0x0101_4030);
    }

    #[test]
    fn old_projects_get_the_defaults_for_newer_settings() {
        let mut state = PluginState { version: "0.3.2".into(), params: [("lena".to_string(), ParamValue::I32(8))].into(), fields: Default::default() };
        Corrupt::filter_state(&mut state);
        assert!(matches!(state.params["lena"], ParamValue::I32(8)));
        assert!(matches!(state.params["freezea"], ParamValue::Bool(false)));
        assert!(matches!(state.params["linknotes"], ParamValue::Bool(true)));
        assert!(matches!(state.params["b_velmax"], ParamValue::I32(127)));
        assert!(matches!(state.params["density"], ParamValue::F32(v) if v == 1.0));
    }

    #[test]
    fn recall_leaves_a_frozen_sequence_alone() {
        let p = CorruptParams { freeze_a: BoolParam::new("Freeze A", true), link_notes: BoolParam::new("Link", false), ..Default::default() };
        let mut slot = p.snapshot();
        slot.values.values_mut().for_each(|v| *v = 0.0);
        let (before, after) = (p.settings(), p.settings_after(&p.recall(&slot)));
        assert_eq!((after.seq[0].len, after.seq[0].density), (before.seq[0].len, before.seq[0].density));
        assert_eq!((after.seq[1].len, after.seq[1].density), (1, 0.0));
    }

    #[test]
    fn small_percentages_do_not_read_as_zero() {
        assert_eq!([0.0, 0.0001, 0.004, 0.01, 1.0].map(percent_text), ["0", "0.1", "0.4", "1", "100"]);
    }
}

nih_export_clap!(Corrupt);
clap_wrapper::export_vst3!();
