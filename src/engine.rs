//! Sequencer, corruption and note scheduling. No plugin or GUI types in here.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const STEPS: usize = 16;
pub const SCALES: [(&str, &[u8]); 11] = [
    ("MIN", &[0, 2, 3, 5, 7, 8, 10]),
    ("MAJ", &[0, 2, 4, 5, 7, 9, 11]),
    ("DOR", &[0, 2, 3, 5, 7, 9, 10]),
    ("PHR", &[0, 1, 3, 5, 7, 8, 10]),
    ("LYD", &[0, 2, 4, 6, 7, 9, 11]),
    ("MIX", &[0, 2, 4, 5, 7, 9, 10]),
    ("PNT", &[0, 2, 4, 7, 9]),
    ("BLU", &[0, 3, 5, 6, 7, 10]),
    ("HRM", &[0, 2, 3, 5, 7, 8, 11]),
    ("WHL", &[0, 2, 4, 6, 8, 10]),
    ("CHR", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
];
pub const KEYS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
/// Name and steps per beat.
pub const CLOCKS: [(&str, f64); 5] = [("1/4", 1.0), ("1/8", 2.0), ("1/16", 4.0), ("1/32", 8.0), ("1/8T", 3.0)];

/// Synced note lengths: name and beats. FREE uses the LENGTH knob instead.
pub const LENGTHS: [(&str, f64); 9] =
    [("FREE", 0.0), ("1/2", 2.0), ("1/4", 1.0), ("1/8", 0.5), ("1/8T", 1.0 / 3.0), ("1/16", 0.25), ("1/16T", 1.0 / 6.0), ("1/32", 0.125), ("1/64", 0.0625)];
/// Genre, name and scale degrees (0 = root), one chord each. Append only: projects store the index.
pub const PROGRESSIONS: [(&str, &str, [u8; CHORDS]); 11] = [
    ("TECHNO", "i - i - i - II", [0, 0, 0, 1]),
    ("TECHNO", "i - i - VI - VII", [0, 0, 5, 6]),
    ("TECHNO", "i - iv - i - v", [0, 3, 0, 4]),
    ("HOUSE", "i - VII - VI - VII", [0, 6, 5, 6]),
    ("HOUSE", "ii - V - I - vi", [1, 4, 0, 5]),
    ("HOUSE", "i - iv - VII - III", [0, 3, 6, 2]),
    ("DNB", "i - VI - III - VII", [0, 5, 2, 6]),
    ("DNB", "i - iv - VI - v", [0, 3, 5, 4]),
    ("DNB", "i - VI - iv - v", [0, 5, 3, 4]),
    ("TRANCE", "VI - VII - i - i", [5, 6, 0, 0]),
    ("TRANCE", "i - VI - III - VII", [0, 5, 2, 6]),
];
/// Chords in a progression.
pub const CHORDS: usize = 4;
/// Notes kept per sequence: 8 bars of 4/4 at 1/32 are 256.
const HISTORY: usize = 1024;
/// Keeps rounding from placing an event one sample late, in beats.
const EPS: f64 = 1e-7;

/// Roman numeral of the chord on a scale degree: upper case major, lower case minor, ° diminished.
pub fn chord_name(scale: usize, degree: u8) -> String {
    let notes = SCALES[scale].1;
    // Scales without seven notes borrow major or minor, as SeqSettings::note does.
    let seven = if notes.len() == 7 { notes } else { SCALES[if notes.contains(&4) && !notes.contains(&3) { 1 } else { 0 }].1 };
    let d = degree as usize % 7;
    let above = |n: usize| (seven[(d + n) % 7] + 12 - seven[d]) % 12;
    let name = ["I", "II", "III", "IV", "V", "VI", "VII"][d];
    match (above(2), above(4)) {
        (3, 6) => format!("{}°", name.to_lowercase()),
        (3, _) => name.to_lowercase(),
        _ => name.to_string(),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub pitch: u8,
    pub vel: u8,
    pub gate: bool,
    /// Protected from corruption and randomise.
    pub lock: bool,
    /// Delay after the grid in 1/256 of a step, 0..=127.
    // shortcut: late-only swing, early hits need lookahead across the previous step.
    pub swing: u8,
}

impl Step {
    fn to_bits(self) -> u32 {
        u32::from_le_bytes([self.pitch, self.vel, self.gate as u8 | (self.lock as u8) << 1, self.swing])
    }

    /// Any bits give a valid step, so saved state needs no further checks.
    fn from_bits(bits: u32) -> Self {
        let [pitch, vel, flags, swing] = bits.to_le_bytes();
        Self { pitch: pitch.min(127), vel: vel.clamp(1, 127), gate: flags & 1 != 0, lock: flags & 2 != 0, swing: swing.min(127) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Vec<Vec<u32>>")]
pub struct PatternData(pub [[u32; STEPS]; 2]);

/// Projects saved before 0.4 hold 8 steps: repeat them, so raising STEPS continues the same pattern.
impl From<Vec<Vec<u32>>> for PatternData {
    fn from(v: Vec<Vec<u32>>) -> Self {
        Self(std::array::from_fn(|q| std::array::from_fn(|i| v.get(q).filter(|s| !s.is_empty()).map_or(0, |s| s[i % s.len()]))))
    }
}

/// Both sequences. One atomic word per step, so GUI and audio thread share it without locks.
#[derive(Default)]
pub struct Pattern([[AtomicU32; STEPS]; 2]);

impl Pattern {
    pub fn get(&self, seq: usize, step: usize) -> Step {
        Step::from_bits(self.0[seq][step].load(Relaxed))
    }

    pub fn set(&self, seq: usize, step: usize, s: Step) {
        self.0[seq][step].store(s.to_bits(), Relaxed);
    }

    /// Changes one step without losing a write made by the other thread meanwhile.
    pub fn update(&self, seq: usize, step: usize, f: impl Fn(&mut Step)) {
        let _ = self.0[seq][step].fetch_update(Relaxed, Relaxed, |bits| {
            let mut s = Step::from_bits(bits);
            f(&mut s);
            Some(s.to_bits())
        });
    }

    /// Swaps in the sequences `previous` holds, except locked ones. Stored steps are never 0, so 0 means no history.
    pub fn undo(&self, previous: &Pattern, locked: [bool; 2]) {
        let (now, old) = (self.load(), previous.load());
        if previous.has_steps() {
            self.store_unlocked(&old, locked);
            previous.store(&now);
        }
    }

    pub fn has_steps(&self) -> bool {
        self.0[0][0].load(Relaxed) != 0
    }

    pub fn clear(&self) {
        self.0.iter().flatten().for_each(|s| s.store(0, Relaxed));
    }

    /// Writes only if the step is still `old`, so a user edit made meanwhile wins.
    fn replace(&self, seq: usize, step: usize, old: Step, new: Step) -> bool {
        self.0[seq][step].compare_exchange(old.to_bits(), new.to_bits(), Relaxed, Relaxed).is_ok()
    }

    pub fn load(&self) -> PatternData {
        PatternData(std::array::from_fn(|q| std::array::from_fn(|i| self.0[q][i].load(Relaxed))))
    }

    pub fn store(&self, data: &PatternData) {
        self.store_unlocked(data, [false; 2]);
    }

    /// Leaves locked (frozen) sequences as they are.
    pub fn store_unlocked(&self, data: &PatternData, locked: [bool; 2]) {
        for (q, seq) in data.0.iter().enumerate().filter(|(q, _)| !locked[*q]) {
            for (i, bits) in seq.iter().enumerate() {
                self.set(q, i, Step::from_bits(*bits));
            }
        }
    }

    pub fn randomise(&self, rng: &mut Rng, s: &Settings) {
        for q in (0..2).filter(|&q| !s.seq[q].frozen) {
            let s = &s.seq[q];
            for i in 0..STEPS {
                if self.get(q, i).lock {
                    continue;
                }
                let step = Step {
                    pitch: rng.pitch(s),
                    vel: 64 + rng.below(64) as u8,
                    gate: rng.chance(0.75),
                    lock: false,
                    // Timing at 0% must give a straight pattern.
                    swing: if rng.chance(s.swing) { rng.below(26) as u8 } else { 0 },
                };
                self.set(q, i, step);
            }
        }
    }
}

/// Xorshift64: allocation-free and good enough for note choice.
pub struct Rng(u64);

impl Default for Rng {
    fn default() -> Self {
        Self(std::collections::hash_map::RandomState::new().build_hasher().finish() | 1)
    }
}

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) * n as u64 >> 32) as u32
    }

    fn chance(&mut self, p: f32) -> bool {
        (self.below(1 << 24) as f32) < p * (1 << 24) as f32
    }

    /// Random note of the scale, from C2 (48) plus the key upwards.
    fn pitch(&mut self, s: &SeqSettings) -> u8 {
        let scale = s.notes();
        let i = self.below(scale.len() as u32 * s.octaves as u32) as usize;
        48 + s.key + 12 * (i / scale.len()) as u8 + scale[i % scale.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Overlap {
    Off,
    /// The winner mutes the other while its note plays.
    Priority,
    /// If both hit together, neither plays.
    Xor,
    /// The sequences take turns winning.
    Alternate,
    /// The other plays only on steps where the winner has no note.
    Fill,
    /// The clashing note moves to the next free step.
    Shift,
}
pub const OVERLAPS: [(&str, Overlap); 6] = [
    ("OFF", Overlap::Off),
    ("PRIORITY", Overlap::Priority),
    ("XOR", Overlap::Xor),
    ("ALTERNATE", Overlap::Alternate),
    ("FILL", Overlap::Fill),
    ("SHIFT", Overlap::Shift),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Articulation {
    Normal,
    Staccato,
    /// Each note lasts until just after the next one starts.
    Legato,
    /// Legato plus portamento controllers.
    Glide,
}
pub const ARTICULATIONS: [(&str, Articulation); 4] =
    [("NORMAL", Articulation::Normal), ("STACCATO", Articulation::Staccato), ("LEGATO", Articulation::Legato), ("GLIDE", Articulation::Glide)];

/// Volume envelope. Times in seconds, sustain 0..1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Env {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl Env {
    /// Level 0..1 at a time after the note start; the release follows after gate seconds.
    pub fn level(&self, since_on: f64, gate: f64) -> f64 {
        let held = |t: f64| {
            if t < self.attack {
                t / self.attack
            } else if t - self.attack < self.decay {
                1.0 - (1.0 - self.sustain) * (t - self.attack) / self.decay
            } else {
                self.sustain
            }
        };
        if since_on <= gate {
            held(since_on)
        } else if since_on - gate < self.release {
            held(gate) * (1.0 - (since_on - gate) / self.release)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Progression {
    /// Scale degree of each chord, 0..=6.
    pub chords: [u8; CHORDS],
    pub bars_per_chord: u8,
    /// Chance that one chord is replaced each time round.
    pub evolve: f32,
}

#[derive(Clone, Copy)]
pub struct SeqSettings {
    pub len: usize,
    /// A muted sequence keeps its position and keeps mutating.
    pub mute: bool,
    /// Plays its frozen clip; nothing about it changes.
    pub frozen: bool,
    pub scale: usize,
    pub key: u8,
    /// Root octave; 2 plays the stored pitches as they are.
    pub octave: i32,
    /// Octaves new random notes are picked from.
    pub octaves: u8,
    pub quantize: bool,
    pub steps_per_beat: f64,
    /// Note length as a fraction of a step.
    pub note_len: f64,
    /// Note length in beats; replaces note_len.
    pub synced: Option<f64>,
    /// Share of the notes that play.
    pub density: f32,
    pub vel_min: u8,
    pub vel_max: u8,
    pub env: Option<Env>,
    pub articulation: Articulation,
    /// Portamento time, 0..=127.
    pub glide: u8,
    pub progression: Option<Progression>,
    /// 0-15.
    pub channel: u8,
    pub corrupt: f32,
    pub pitch: f32,
    pub gate: f32,
    pub vel: f32,
    pub swing: f32,
}

impl SeqSettings {
    fn notes(&self) -> &'static [u8] {
        SCALES[if self.quantize { self.scale } else { SCALES.len() - 1 }].1
    }

    /// Nearest note of the scale (lower one on a tie). The stored pitch is untouched, so scale changes are reversible.
    pub fn snap(&self, pitch: u8) -> u8 {
        let fits = |p: i32| (0..128).contains(&p) && self.notes().contains(&((p - self.key as i32).rem_euclid(12) as u8));
        let p = pitch as i32;
        (0..12).flat_map(|d| [p - d, p + d]).find(|&p| fits(p)).unwrap_or(p) as u8
    }

    /// The pitch that sounds for a stored one: snapped, moved to the chord, then to the root octave.
    pub fn note(&self, stored: u8, degree: u8) -> u8 {
        let mut p = self.snap(stored) as i32;
        // Upper chords go down instead of up, so the line stays in its register.
        let steps = if degree > 3 { degree as i32 - 7 } else { degree as i32 };
        let notes = self.notes();
        if steps != 0 {
            let above_key = p - self.key as i32;
            let at = notes.iter().position(|&n| n as i32 == above_key.rem_euclid(12)).filter(|_| notes.len() == 7);
            if let Some(at) = at {
                let to = at as i32 + steps;
                p += notes[to.rem_euclid(7) as usize] as i32 + 12 * to.div_euclid(7) - notes[at] as i32;
            } else {
                // Scales without seven notes have no degrees: use the major or minor chord root.
                let seven = SCALES[if notes.contains(&4) && !notes.contains(&3) { 1 } else { 0 }].1;
                p += seven[degree as usize % 7] as i32 - if degree > 3 { 12 } else { 0 };
                p = self.snap(p.clamp(0, 127) as u8) as i32;
            }
        }
        p += 12 * (self.octave - 2);
        while p < 0 {
            p += 12;
        }
        while p > 127 {
            p -= 12;
        }
        p as u8
    }

    /// Velocity scaled into the chosen range.
    pub fn velocity(&self, stored: u8) -> u8 {
        let (lo, hi) = (self.vel_min.min(self.vel_max) as f32, self.vel_max.max(self.vel_min) as f32);
        (lo + (stored as f32 - 1.0) * (hi - lo) / 126.0).round().clamp(1.0, 127.0) as u8
    }

    /// Sounding length in beats, without the envelope's release.
    fn gate(&self) -> f64 {
        let step = 1.0 / self.steps_per_beat;
        let len = self.synced.unwrap_or(self.note_len * step);
        match self.articulation {
            Articulation::Normal => len,
            Articulation::Staccato => len * 0.5,
            // Until the next note; a pattern without one lets go after a cycle.
            Articulation::Legato | Articulation::Glide => self.len as f64 * step,
        }
    }

    fn slurred(&self) -> bool {
        matches!(self.articulation, Articulation::Legato | Articulation::Glide)
    }

    /// Lower density drops notes in a fixed order, weak beats first.
    pub fn plays(&self, pattern: &Pattern, q: usize, step: usize) -> bool {
        if !pattern.get(q, step).gate {
            return false;
        }
        let rank = |i: usize| (i as u8).reverse_bits();
        let gated = (0..self.len).filter(|&i| pattern.get(q, i).gate);
        let (total, before) = gated.fold((0, 0), |(t, b), i| (t + 1, b + (rank(i) < rank(step)) as u32));
        // The margin keeps 80% of 10 from rounding up to 9.
        before < (self.density * total as f32 - 1e-3).ceil() as u32
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub seq: [SeqSettings; 2],
    pub overlap: Overlap,
    /// Sequence that wins a clash. A frozen one always wins.
    pub winner: usize,
    pub freeze_bars: u32,
    /// The GUI is swapping the pattern: no mutation in this block.
    pub hold: bool,
}

impl Settings {
    pub fn frozen(&self) -> [bool; 2] {
        [self.seq[0].frozen, self.seq[1].frozen]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Note {
    pub sample: u32,
    pub on: bool,
    pub pitch: u8,
    pub vel: u8,
    pub channel: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out {
    Note(Note),
    Cc { sample: u32, channel: u8, cc: u8, value: u8 },
}

/// A played note. Starts at + late and sounds for len, all in beats.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct ClipNote {
    pub at: f64,
    pub late: f64,
    pub len: f64,
    pub pitch: u8,
    pub vel: u8,
}

/// Some bars of one sequence: at is in 0..beats, sorted. 0 beats = nothing captured.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Clip {
    pub beats: f64,
    pub notes: Vec<ClipNote>,
}

impl Clip {
    /// Saved data is not trusted.
    pub fn sanitise(&mut self) {
        if !(self.beats > 0.0 && self.beats <= 1024.0) {
            *self = Self::default();
        }
        let beats = self.beats;
        self.notes.retain(|n| (0.0..beats).contains(&n.at) && (0.0..=8.0).contains(&n.late) && n.len > 0.0 && n.len <= 1024.0);
        self.notes.truncate(HISTORY);
        for n in &mut self.notes {
            n.pitch = n.pitch.min(127);
            n.vel = n.vel.clamp(1, 127);
        }
        self.notes.sort_by(|a, b| a.at.total_cmp(&b.at));
        // The audio thread copies into this without allocating.
        self.notes.reserve(HISTORY + 1 - self.notes.len());
    }

    /// Copies without allocating once both have been sanitised.
    pub fn copy_from(&mut self, other: &Clip) {
        self.beats = other.beats;
        self.notes.clear();
        self.notes.extend_from_slice(&other.notes);
    }
}

/// The last notes of one sequence on a timeline that runs on through song loops and jumps.
#[derive(Clone, Debug, Default)]
pub struct History {
    pub now: f64,
    /// Where recording began; None before the first note could play.
    start: Option<f64>,
    /// Where a bar of the song begins on this timeline, 0..bar.
    phase: f64,
    notes: VecDeque<ClipNote>,
}

impl History {
    fn push(&mut self, n: ClipNote) {
        if self.notes.len() == HISTORY {
            self.notes.pop_front();
        }
        self.notes.push_back(n);
    }

    /// The last bars played, or as many whole ones (1, 2, 4, 8) as there are. False before one full bar.
    pub fn capture(&self, bars: u32, bar_beats: f64, out: &mut Clip) -> bool {
        let played = self.start.map_or(0.0, |s| self.now - s) + 1e-3;
        let Some(bars) = [8, 4, 2, 1].into_iter().find(|&n| n <= bars && n as f64 * bar_beats <= played) else { return false };
        out.beats = bars as f64 * bar_beats;
        out.notes.clear();
        for n in self.notes.iter().filter(|n| n.at >= self.now - out.beats - EPS && n.at < self.now - EPS) {
            let at = (n.at - self.phase).rem_euclid(out.beats);
            // Rounding just below a bar line belongs to the line.
            out.notes.push(ClipNote { at: if out.beats - at < 1e-6 { 0.0 } else { at }, ..*n });
        }
        out.notes.sort_unstable_by(|a, b| a.at.total_cmp(&b.at));
        true
    }

    pub fn copy_from(&mut self, other: &History) {
        self.now = other.now;
        self.start = other.start;
        self.phase = other.phase;
        self.notes.clear();
        self.notes.extend(&other.notes);
    }

    pub fn clear(&mut self) {
        self.notes.clear();
        (self.now, self.start, self.phase) = (0.0, None, 0.0);
    }

    pub fn with_room() -> Self {
        Self { notes: VecDeque::with_capacity(HISTORY), ..Default::default() }
    }
}

pub struct Block {
    pub playing: bool,
    /// Song position in beats at the first sample.
    pub beats: f64,
    pub beats_per_sample: f64,
    pub beats_per_sec: f64,
    /// Length of a bar in beats.
    pub bar: f64,
    pub samples: u32,
    /// Active song loop in beats; it may wrap in the middle of the block.
    pub loop_range: Option<(f64, f64)>,
}

/// A note about to play. Times are on the history timeline.
#[derive(Clone, Copy)]
struct Cand {
    note: ClipNote,
    /// Pitch and velocity are final: it comes from a frozen clip.
    fixed: bool,
}

/// A sounding note.
#[derive(Clone, Copy)]
struct Held {
    pitch: u8,
    channel: u8,
    start: f64,
    /// End of the note itself; the release may keep it sounding until off.
    gate_end: f64,
    off: f64,
}

#[derive(Default, Clone, Copy)]
struct Voice {
    last_step: Option<i64>,
    pending: Option<Cand>,
    held: Option<Held>,
    /// The previous note of a slur, overlapping for a moment.
    tail: Option<Held>,
    env_on: f64,
    /// Until here the current step counts as having a note (FILL).
    busy: f64,
    chord_at: Option<i64>,
    chord: u8,
    cursor: usize,
    clip_pos: Option<f64>,
}

#[derive(Default, Clone, Copy)]
struct Sent {
    volume: Option<u8>,
    glide: Option<bool>,
    time: Option<u8>,
}

pub struct Player {
    voices: [Voice; 2],
    rng: Rng,
    /// Beat that counts as step 1; moved by reset.
    origin: f64,
    /// Where the next block starts if the song just keeps playing.
    expected: Option<f64>,
    steps_per_beat: [f64; 2],
    /// Added to the song position to get the history timeline.
    offset: f64,
    /// Settings each frozen sequence was frozen with: neither automation nor the other sequence may change them.
    locked: [Option<SeqSettings>; 2],
    /// Just unfrozen: the pattern plays once more before it mutates.
    thawed: [bool; 2],
    /// Where the bars of each clip begin on the history timeline.
    clip_start: [f64; 2],
    /// History time of the current sample.
    now: f64,
    pub history: [History; 2],
    /// What the frozen sequences play.
    pub clips: [Clip; 2],
    /// The frozen state the clips belong to.
    captured: [bool; 2],
    /// Working copy of each progression, which evolves, and the chosen chords it came from.
    chords: [[[u8; CHORDS]; 2]; 2],
    shifted: [Vec<Cand>; 2],
    /// ALTERNATE: the chosen winner loses the next clash.
    turn: bool,
    sent: [Sent; 16],
}

impl Default for Player {
    fn default() -> Self {
        let clip = || {
            let mut c = Clip::default();
            c.sanitise();
            c
        };
        Self {
            voices: Default::default(),
            rng: Rng::default(),
            origin: 0.0,
            expected: None,
            steps_per_beat: [0.0; 2],
            offset: 0.0,
            locked: [None; 2],
            thawed: [false; 2],
            clip_start: [0.0; 2],
            now: 0.0,
            history: [History::with_room(), History::with_room()],
            clips: [clip(), clip()],
            captured: [false; 2],
            chords: Default::default(),
            shifted: [Vec::with_capacity(STEPS), Vec::with_capacity(STEPS)],
            turn: false,
            sent: Default::default(),
        }
    }
}

impl Player {
    /// The host interrupted processing: forget the position, but keep sounding notes so the next block ends them.
    pub fn reset(&mut self) {
        for v in &mut self.voices {
            *v = Voice { held: v.held, tail: v.tail, ..Default::default() };
        }
        self.shifted.iter_mut().for_each(Vec::clear);
        self.expected = None;
        self.origin = 0.0;
    }

    /// Takes over the clips of a loaded project and forgets what the previous one played. Not for the audio thread.
    pub fn load_clips(&mut self, clips: &[Clip; 2], frozen: [bool; 2]) {
        self.reset();
        self.history.iter_mut().for_each(History::clear);
        self.chords = Default::default();
        (self.offset, self.turn) = (0.0, false);
        (self.locked, self.thawed, self.clip_start) = ([None; 2], [false; 2], [0.0; 2]);
        for q in 0..2 {
            self.clips[q].copy_from(&clips[q]);
            self.captured[q] = frozen[q] && clips[q].beats > 0.0;
        }
    }

    /// True while the sequence plays its clip instead of the pattern.
    fn looping(&self, q: usize, s: &Settings) -> bool {
        s.seq[q].frozen && self.captured[q]
    }

    /// Continues the history timeline after a jump; a new start begins a new one.
    /// Unless the song looped, frozen clips line up with its bars again.
    // shortcut: assumes bars count from beat 0, so a time signature change mid-song shifts the clip's bar lines.
    fn retime(&mut self, beat: f64, bar: f64, started: bool, looped: bool) {
        if started {
            self.history.iter_mut().for_each(History::clear);
            self.offset = 0.0;
        } else {
            self.offset = self.history[0].now - beat;
        }
        let phase = self.offset.rem_euclid(bar);
        let phase = if bar - phase < 1e-6 { 0.0 } else { phase };
        self.history.iter_mut().for_each(|h| h.phase = phase);
        if !looped {
            self.clip_start = [phase; 2];
        }
        self.now = beat + self.offset + EPS;
    }

    /// Swaps in the settings a frozen sequence was frozen with, and notices when one is frozen or unfrozen.
    fn lock_frozen(&mut self, s: &Settings) -> Settings {
        let mut s = *s;
        for q in 0..2 {
            if s.seq[q].frozen {
                s.seq[q] = *self.locked[q].get_or_insert(s.seq[q]);
            } else if self.locked[q].take().is_some() {
                self.captured[q] = false;
                self.thawed[q] = true;
                self.voices[q].clip_pos = None;
                self.voices[q].pending.take_if(|c| c.fixed);
            }
        }
        s
    }

    /// Plays one block. previous receives both sequences as they were before the last mutation.
    /// Returns true when a clip was captured and should be saved.
    pub fn process(&mut self, b: &Block, s: &Settings, reset: bool, pattern: &Pattern, previous: &Pattern, mut out: impl FnMut(Out)) -> bool {
        let out = &mut out;
        let s = &self.lock_frozen(s);
        if !b.playing {
            self.silence(0, out);
            self.volume_up(0, out);
            self.reset();
            return self.freeze(b, s);
        }
        let spb = [s.seq[0].steps_per_beat, s.seq[1].steps_per_beat];
        // Loop or seek: old positions mean nothing any more.
        let started = self.expected.is_none();
        let jumped = self.expected.is_some_and(|e| (e - b.beats).abs() > 0.005);
        // Back to the loop start: a new cycle. Any other jump is a seek and must not mutate.
        // shortcut: a host that reports no loop range gets the benefit of the doubt on every backward jump.
        let looped = jumped && self.expected.is_some_and(|e| b.beats < e) && b.loop_range.is_none_or(|(start, end)| {
            (b.beats - start).abs() < 0.005 && self.expected.is_some_and(|e| e + b.samples as f64 * b.beats_per_sample >= end)
        });
        if jumped || started {
            self.silence(0, out);
            self.forget_position(!jumped);
            self.retime(b.beats, b.bar, started, looped);
        }
        for q in 0..2 {
            if spb[q] != self.steps_per_beat[q] && !self.looping(q, s) {
                self.release(q, 0, out);
                self.voices[q].pending = None;
                self.voices[q].last_step = None;
                self.shifted[q].clear();
            }
        }
        self.steps_per_beat = spb;
        let captured = self.freeze(b, s);
        // Restarts land on a step of the slower clock.
        let grid = spb[0].min(spb[1]);
        // A restart still waiting beyond the loop end happens at the loop start instead.
        let origin_after_jump = |origin: f64, beat: f64| match b.loop_range {
            Some((_, end)) if origin >= end => (beat * grid - 1e-6).ceil() / grid,
            _ => 0.0,
        };
        if jumped && b.beats < self.origin {
            self.origin = origin_after_jump(self.origin, b.beats);
        }
        if reset {
            for q in (0..2).filter(|&q| !s.seq[q].frozen) {
                self.release(q, 0, out);
                self.voices[q] = Voice::default();
                self.shifted[q].clear();
            }
            self.turn = false;
            self.origin = (b.beats * grid).ceil() / grid;
        }
        // Song position at a sample, and how often the loop has wrapped by then.
        let beat_at = |sample: u32| {
            let beat = b.beats + sample as f64 * b.beats_per_sample;
            match b.loop_range {
                Some((start, end)) if start < end && b.beats < end && beat >= end => (start + (beat - end) % (end - start), 1 + ((beat - end) / (end - start)) as u32),
                _ => (beat, 0),
            }
        };
        // From the last sample: a wrap exactly at the block end must show up as a jump in the next block.
        self.expected = Some(beat_at(b.samples.saturating_sub(1)).0 + b.beats_per_sample);
        let mut wraps = 0;
        // At most 128 envelope updates per block: the host wrapper queues 512 events without allocating.
        let cc_every = 64.max(b.samples / 128);

        for sample in 0..b.samples {
            let (beat, wrap) = beat_at(sample);
            let looped = (looped && sample == 0) || wrap != wraps;
            let jumped = (jumped && sample == 0) || wrap != wraps;
            if wrap != wraps {
                wraps = wrap;
                self.silence(sample, out);
                self.forget_position(false);
                self.retime(beat, b.bar, false, true);
                if beat < self.origin {
                    self.origin = origin_after_jump(self.origin, beat);
                }
            }
            self.now = beat + self.offset + EPS;
            for h in &mut self.history {
                h.start.get_or_insert(self.now - EPS);
                h.now = self.now - EPS + b.beats_per_sample;
            }
            let rel = beat - self.origin + EPS;
            // Before the restart point of a reset (or in a count-in) only frozen clips play.
            let waiting = rel < 0.0;
            let step = spb.map(|spb| (rel * spb).floor() as i64);

            if !waiting {
                let mutating = [0, 1].map(|q| {
                    let len = s.seq[q].len as i64;
                    !s.seq[q].frozen && !self.thawed[q] && self.voices[q].last_step.is_some_and(|l| if jumped { looped } else { step[q] > l && step[q].div_euclid(len) != l.div_euclid(len) })
                });
                self.thawed = [false; 2];
                if mutating != [false; 2] {
                    self.mutate(mutating, s, pattern, previous);
                }
                for q in 0..2 {
                    self.follow_chords(q, &s.seq[q], rel / b.bar, looped);
                }
            }

            let mut cands = [None; 2];
            for q in 0..2 {
                // Rounding can put a block start just before the last step: only a real jump may go back.
                let new_step = !waiting && self.voices[q].last_step.is_none_or(|l| step[q] > l || jumped);
                if new_step {
                    self.voices[q].last_step = Some(step[q]);
                }
                if self.looping(q, s) {
                    cands[q] = self.next_from_clip(q);
                    if let Some(c) = &cands[q] {
                        self.voices[q].busy = c.note.at + 1.0 / spb[q];
                    }
                } else if new_step {
                    cands[q] = self.next_from_pattern(q, &s.seq[q], step[q], pattern);
                    let end = (step[q] + 1) as f64 / spb[q] + self.origin + self.offset;
                    self.voices[q].busy = if cands[q].is_some() { end } else { 0.0 };
                }
                if s.seq[q].mute {
                    cands[q] = None;
                    self.voices[q].busy = 0.0;
                }
                if new_step && step[q].rem_euclid(s.seq[q].len as i64) == 0 {
                    self.shifted[q].clear();
                }
                let v = &self.voices[q];
                if v.tail.is_some_and(|h| s.seq[q].mute || self.now >= h.off) {
                    self.release_tail(q, sample, out);
                }
                if self.voices[q].held.is_some_and(|h| s.seq[q].mute || self.now >= h.off) {
                    self.release(q, sample, out);
                }
                if new_step && !self.shifted[q].is_empty() && cands[q].is_none() && s.overlap == Overlap::Shift {
                    cands[q] = self.unshift(q, s, step[q]);
                }
            }
            self.resolve(&mut cands, s);
            for q in 0..2 {
                if cands[q].is_some() {
                    self.voices[q].pending = cands[q];
                }
            }

            let now = self.now;
            let mut due = [0, 1].map(|q| self.voices[q].pending.take_if(|c| now >= c.note.at + c.note.late).filter(|_| !s.seq[q].mute));
            if due[0].is_some() || due[1].is_some() {
                self.mute_loser(&mut due, s, sample, out);
                self.start(due, s, sample, b.beats_per_sec, out);
            } else if sample % cc_every == 0 {
                self.controllers(s, sample, b.beats_per_sec, out);
            }
        }
        captured
    }

    /// Captures the last bars when a sequence has just been frozen. Until a full bar has played, the pattern plays on unchanged.
    fn freeze(&mut self, b: &Block, s: &Settings) -> bool {
        let mut any = false;
        for q in 0..2 {
            if s.seq[q].frozen && !self.captured[q] && self.history[q].capture(s.freeze_bars, b.bar, &mut self.clips[q]) {
                // A delayed note is still waiting: it belongs to the bars just played.
                if let Some(c) = self.voices[q].pending {
                    let mut note = self.finish(q, &s.seq[q], c);
                    let clip = &mut self.clips[q];
                    note.at = (note.at - self.history[q].phase).rem_euclid(clip.beats);
                    clip.notes.push(note);
                    clip.notes.sort_unstable_by(|a, b| a.at.total_cmp(&b.at));
                }
                self.shifted[q].clear();
                self.captured[q] = true;
                self.clip_start[q] = self.history[q].phase;
                self.voices[q].clip_pos = None;
                any = true;
            }
        }
        any
    }

    fn forget_position(&mut self, steps_too: bool) {
        for v in &mut self.voices {
            v.pending = None;
            v.clip_pos = None;
            v.busy = 0.0;
            if steps_too {
                v.last_step = None;
            }
        }
        self.shifted.iter_mut().for_each(Vec::clear);
    }

    fn next_from_pattern(&self, q: usize, s: &SeqSettings, step: i64, pattern: &Pattern) -> Option<Cand> {
        let i = step.rem_euclid(s.len as i64) as usize;
        let st = pattern.get(q, i);
        let note = ClipNote {
            at: step as f64 / s.steps_per_beat + self.origin + self.offset,
            late: st.swing as f64 / 256.0 / s.steps_per_beat,
            len: s.gate(),
            pitch: st.pitch,
            vel: st.vel,
        };
        // Landing late in a step (seek, clock change) must not start a note that is already over.
        let len = if s.slurred() { 1.0 / s.steps_per_beat } else { note.len };
        (self.now < note.at + note.late + len && s.plays(pattern, q, i)).then_some(Cand { note, fixed: false })
    }

    /// The clip note whose place comes up at this sample.
    fn next_from_clip(&mut self, q: usize) -> Option<Cand> {
        let (clip, v) = (&self.clips[q], &mut self.voices[q]);
        let pos = (self.now - self.clip_start[q]).rem_euclid(clip.beats);
        match v.clip_pos {
            Some(last) if last <= pos => {}
            // The host corrected its position by a hair: nothing plays twice.
            Some(last) if last - pos < clip.beats / 2.0 => return None,
            Some(_) => v.cursor = 0,
            // Joining: skip what is already over, but not a note right here.
            None => v.cursor = clip.notes.partition_point(|n| n.at < pos - 1e-4),
        }
        v.clip_pos = Some(pos);
        let mut found = None;
        while let Some(n) = clip.notes.get(v.cursor).filter(|n| n.at <= pos) {
            found = Some(Cand { note: ClipNote { at: self.now - EPS - (pos - n.at).max(0.0), ..*n }, fixed: true });
            v.cursor += 1;
        }
        found
    }

    /// Who wins a clash, and whether there can be one. A frozen sequence is never changed by the other.
    fn winner(&self, s: &Settings) -> Option<usize> {
        match (s.overlap, s.frozen()) {
            (Overlap::Off, _) | (_, [true, true]) => None,
            (_, [true, false]) => Some(0),
            (_, [false, true]) => Some(1),
            _ => Some(s.winner),
        }
    }

    /// Applies the overlap mode to notes that start on the same grid position.
    fn resolve(&mut self, cands: &mut [Option<Cand>; 2], s: &Settings) {
        let Some(w) = self.winner(s) else { return };
        let l = 1 - w;
        let one_frozen = s.seq[w].frozen;
        if s.overlap == Overlap::Fill && self.now < self.voices[w].busy {
            cands[l] = None;
        }
        if cands[w].is_none() || cands[l].is_none() {
            return;
        }
        match s.overlap {
            Overlap::Off | Overlap::Fill => {}
            Overlap::Priority => cands[l] = None,
            Overlap::Xor => {
                cands[l] = None;
                if !one_frozen {
                    cands[w] = None;
                }
            }
            Overlap::Alternate => {
                let loser = if self.turn && !one_frozen { w } else { l };
                cands[loser] = None;
                self.turn = !self.turn;
            }
            Overlap::Shift => {
                let c = cands[l].take();
                if self.shifted[l].len() < STEPS {
                    self.shifted[l].extend(c);
                }
            }
        }
    }

    /// SHIFT: a waiting note takes this empty step, unless the winner plays here too.
    fn unshift(&mut self, q: usize, s: &Settings, step: i64) -> Option<Cand> {
        let mut c = self.shifted[q].remove(0);
        c.note.at = step as f64 / s.seq[q].steps_per_beat + self.origin + self.offset;
        Some(c)
    }

    /// PRIORITY and FILL: the winner's note silences the other sequence for as long as it plays.
    fn mute_loser(&mut self, due: &mut [Option<Cand>; 2], s: &Settings, sample: u32, out: &mut impl FnMut(Out)) {
        if !matches!(s.overlap, Overlap::Priority | Overlap::Fill) {
            return;
        }
        let Some(w) = self.winner(s) else { return };
        let l = 1 - w;
        if due[w].is_some() {
            due[l] = None;
            self.voices[l].pending = None;
            self.release(l, sample, out);
        } else if self.voices[w].held.is_some_and(|h| self.now < if s.overlap == Overlap::Priority { h.off } else { h.gate_end }) {
            due[l] = None;
        }
    }

    /// Final pitch and velocity. Only now: scale, key or chord may have changed while the note waited.
    fn finish(&self, q: usize, s: &SeqSettings, c: Cand) -> ClipNote {
        if c.fixed {
            return c.note;
        }
        ClipNote { pitch: s.note(c.note.pitch, self.voices[q].chord), vel: s.velocity(c.note.vel), ..c.note }
    }

    fn start(&mut self, due: [Option<Cand>; 2], s: &Settings, sample: u32, beats_per_sec: f64, out: &mut impl FnMut(Out)) {
        let mut notes = [0, 1].map(|q| due[q].map(|c| self.finish(q, &s.seq[q], c)));
        // A frozen sequence owns the keys it plays: the other one must not cut or change them.
        for q in (0..2).filter(|&q| s.seq[q].frozen && !s.seq[1 - q].frozen && s.seq[0].channel == s.seq[1].channel) {
            let v = &self.voices[q];
            let taken = |pitch: u8| notes[q].is_some_and(|n| n.pitch == pitch) || [v.held, v.tail].iter().flatten().any(|h| h.pitch == pitch);
            if notes[1 - q].is_some_and(|n| taken(n.pitch)) {
                notes[1 - q] = None;
            }
        }
        // Both sequences start the same note together: play it once, at the louder velocity, and let both hold it.
        let mut shared = false;
        if let [Some(a), Some(b)] = &mut notes {
            shared = a.pitch == b.pitch && s.seq[0].channel == s.seq[1].channel;
            if shared {
                a.vel = a.vel.max(b.vel);
                b.vel = a.vel;
            }
        }
        for q in 0..2 {
            let Some(n) = notes[q] else { continue };
            let (seq, begin) = (&s.seq[q], n.at + n.late);
            self.release_tail(q, sample, out);
            let slur = seq.slurred() && self.voices[q].held.is_some_and(|h| h.pitch != n.pitch && h.channel == seq.channel && self.now < h.gate_end);
            if slur {
                let end = self.now + 0.01 * beats_per_sec;
                self.shorten(q, end);
                self.voices[q].tail = self.voices[q].held.take().map(|h| Held { off: end, ..h });
            } else {
                self.release(q, sample, out);
                self.voices[q].env_on = begin;
            }
        }
        for q in 0..2 {
            let Some(n) = notes[q] else { continue };
            let (seq, begin) = (&s.seq[q], n.at + n.late);
            let repeat = shared && q == 1;
            if !repeat {
                // Another voice holds this key: hand it over, or its note-off would cut this one.
                self.release_key(n.pitch, seq.channel, sample, out);
            }
            let gate_end = begin + n.len;
            let release = seq.env.map_or(0.0, |e| e.release * beats_per_sec);
            self.voices[q].held = Some(Held { pitch: n.pitch, channel: seq.channel, start: begin, gate_end, off: gate_end + release });
            self.history[q].push(n);
        }
        // The volume must be right before the note starts.
        self.controllers(s, sample, beats_per_sec, out);
        for q in 0..2 {
            if let Some(n) = notes[q].filter(|_| !(shared && q == 1)) {
                out(Out::Note(Note { sample, on: true, pitch: n.pitch, vel: n.vel, channel: s.seq[q].channel }));
            }
        }
    }

    /// Sends volume (CC11) and portamento (CC65, CC5) where they changed.
    fn controllers(&mut self, s: &Settings, sample: u32, beats_per_sec: f64, out: &mut impl FnMut(Out)) {
        // On a shared channel a frozen sequence leads while it sounds, else the winner.
        let first = match s.frozen() {
            [true, false] => 0,
            [false, true] => 1,
            _ => s.winner,
        };
        let order = [first, 1 - first];
        for channel in 0..16u8 {
            let on = || order.into_iter().filter(|&q| s.seq[q].channel == channel);
            let sent = self.sent[channel as usize];
            let mut volume = sent.volume.map(|_| 127);
            if on().any(|q| s.seq[q].env.is_some()) {
                volume = on().find_map(|q| {
                    let (v, h) = (&self.voices[q], self.voices[q].held?);
                    let Some(env) = s.seq[q].env else { return Some(127) };
                    let level = env.level((self.now - v.env_on).max(0.0) / beats_per_sec, (h.gate_end - v.env_on) / beats_per_sec);
                    Some((level * 127.0).round() as u8)
                });
            }
            // Glide would change how a frozen sequence sounds: only its own setting counts.
            let owner = on().next().filter(|&q| s.seq[q].frozen);
            let glide = owner.or_else(|| on().find(|&q| s.seq[q].articulation == Articulation::Glide));
            let glide = glide.filter(|&q| s.seq[q].articulation == Articulation::Glide).map(|q| s.seq[q].glide);
            let mut cc = |cc, value| out(Out::Cc { sample, channel, cc, value });
            let next = &mut self.sent[channel as usize];
            if volume.is_some() && volume != sent.volume {
                cc(11, volume.unwrap());
                next.volume = volume;
            }
            if glide.is_some() && glide != sent.time {
                cc(5, glide.unwrap());
                next.time = glide;
            }
            if glide.is_some() != sent.glide.unwrap_or(false) {
                cc(65, if glide.is_some() { 127 } else { 0 });
                next.glide = Some(glide.is_some());
            }
        }
    }

    /// Stopped: leave every channel at full volume, and send portamento again on the next start.
    fn volume_up(&mut self, sample: u32, out: &mut impl FnMut(Out)) {
        for (channel, sent) in self.sent.iter_mut().enumerate() {
            let channel = channel as u8;
            if sent.volume.is_some_and(|v| v != 127) {
                out(Out::Cc { sample, channel, cc: 11, value: 127 });
            }
            if sent.glide == Some(true) {
                out(Out::Cc { sample, channel, cc: 65, value: 0 });
            }
            *sent = Sent::default();
        }
    }

    /// Step now playing, or None when stopped.
    pub fn playhead(&self, seq: usize, len: usize) -> Option<usize> {
        self.voices[seq].last_step.map(|s| s.rem_euclid(len as i64) as usize)
    }

    fn silence(&mut self, sample: u32, out: &mut impl FnMut(Out)) {
        self.release(0, sample, out);
        self.release(1, sample, out);
    }

    /// The recorded length of the sounding note ends here.
    fn shorten(&mut self, q: usize, end: f64) {
        if let (Some(h), Some(n)) = (self.voices[q].held, self.history[q].notes.back_mut()) {
            n.len = n.len.min(end - h.start).max(0.001);
        }
    }

    /// Ends the notes of one sequence.
    fn release(&mut self, q: usize, sample: u32, out: &mut impl FnMut(Out)) {
        self.release_tail(q, sample, out);
        self.shorten(q, self.now);
        if let Some(h) = self.voices[q].held.take() {
            self.note_off(h, sample, out);
        }
    }

    fn release_tail(&mut self, q: usize, sample: u32, out: &mut impl FnMut(Out)) {
        if let Some(h) = self.voices[q].tail.take() {
            self.note_off(h, sample, out);
        }
    }

    /// Unless another voice still holds the same key.
    fn note_off(&self, h: Held, sample: u32, out: &mut impl FnMut(Out)) {
        let same = |o: &Option<Held>| o.is_some_and(|o| o.pitch == h.pitch && o.channel == h.channel);
        if !self.voices.iter().any(|v| same(&v.held) || same(&v.tail)) {
            out(Out::Note(Note { sample, on: false, pitch: h.pitch, vel: 0, channel: h.channel }));
        }
    }

    fn release_key(&mut self, pitch: u8, channel: u8, sample: u32, out: &mut impl FnMut(Out)) {
        for q in 0..2 {
            if self.voices[q].tail.is_some_and(|h| h.pitch == pitch && h.channel == channel) {
                self.release_tail(q, sample, out);
            }
            if self.voices[q].held.is_some_and(|h| h.pitch == pitch && h.channel == channel) {
                self.shorten(q, self.now);
                let h = self.voices[q].held.take();
                h.into_iter().for_each(|h| self.note_off(h, sample, out));
            }
        }
    }

    /// Keeps the chord of a sequence up to date; bars counts from the start point.
    fn follow_chords(&mut self, q: usize, s: &SeqSettings, bars: f64, looped: bool) {
        let v = &mut self.voices[q];
        let Some(p) = s.progression else {
            (v.chord, v.chord_at) = (0, None);
            return;
        };
        let [chords, from] = &mut self.chords[q];
        if *from != p.chords {
            (*from, *chords) = (p.chords, p.chords);
        }
        let n = CHORDS as i64;
        let at = (bars / p.bars_per_chord as f64 + EPS).floor() as i64;
        if v.chord_at != Some(at) || looped {
            let again = v.chord_at.is_some_and(|l| looped || at.div_euclid(n) > l.div_euclid(n));
            if again && !s.frozen && self.rng.chance(p.evolve) {
                // The first chord stays; another becomes a related one or returns to the chosen one.
                let i = 1 + self.rng.below(CHORDS as u32 - 1) as usize;
                chords[i] = (p.chords[i] + [0, 2, 5][self.rng.below(3) as usize]) % 7;
            }
            v.chord_at = Some(at);
        }
        v.chord = chords[at.rem_euclid(n) as usize];
    }

    fn mutate(&mut self, seqs: [bool; 2], s: &Settings, pattern: &Pattern, previous: &Pattern) {
        // On hold while the GUI swaps the whole pattern, so history never mixes two patterns.
        if s.hold {
            return;
        }
        let r = &mut self.rng;
        let old = pattern.load();
        let mut changed = false;
        for q in (0..2).filter(|&q| seqs[q] && s.seq[q].corrupt > 0.0) {
            let s = &s.seq[q];
            for i in 0..STEPS {
                let before = Step::from_bits(old.0[q][i]);
                if before.lock {
                    continue;
                }
                let mut st = before;
                if r.chance(s.corrupt * s.pitch) {
                    st.pitch = r.pitch(s);
                }
                if r.chance(s.corrupt * s.gate) {
                    st.gate = !st.gate;
                }
                if r.chance(s.corrupt * s.vel) {
                    st.vel = (st.vel as i32 + r.below(41) as i32 - 20).clamp(1, 127) as u8;
                }
                if r.chance(s.corrupt * s.swing) {
                    st.swing = (st.swing as i32 + r.below(77) as i32 - 38).clamp(0, 127) as u8;
                }
                if st != before {
                    changed |= pattern.replace(q, i, before, st);
                }
            }
        }
        if changed {
            previous.store(&old);
        }
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
