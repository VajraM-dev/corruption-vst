//! Sequencer, corruption and note scheduling. No plugin or GUI types in here.
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const STEPS: usize = 8;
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

pub type PatternData = [[u32; STEPS]; 2];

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

    /// Swaps in the sequences `previous` holds. Stored steps are never 0, so 0 means no history.
    pub fn undo(&self, previous: &Pattern) {
        let (now, old) = (self.load(), previous.load());
        if previous.has_steps() {
            self.store(&old);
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
        std::array::from_fn(|q| std::array::from_fn(|i| self.0[q][i].load(Relaxed)))
    }

    pub fn store(&self, data: &PatternData) {
        for (q, seq) in data.iter().enumerate() {
            for (i, bits) in seq.iter().enumerate() {
                self.set(q, i, Step::from_bits(*bits));
            }
        }
    }

    pub fn randomise(&self, rng: &mut Rng, s: &Settings) {
        for q in 0..2 {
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
    fn pitch(&mut self, s: &Settings) -> u8 {
        let scale = s.notes();
        let i = self.below(scale.len() as u32 * s.octaves as u32) as usize;
        48 + s.key + 12 * (i / scale.len()) as u8 + scale[i % scale.len()]
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub len: [usize; 2],
    /// A muted sequence keeps its position and keeps mutating.
    pub mute: [bool; 2],
    pub scale: usize,
    pub key: u8,
    pub octaves: u8,
    pub quantize: bool,
    pub steps_per_beat: f64,
    /// Note length as a fraction of a step.
    pub note_len: f64,
    /// 0-15.
    pub channel: u8,
    pub corrupt: f32,
    pub pitch: f32,
    pub gate: f32,
    pub vel: f32,
    pub swing: f32,
    /// No mutation in this block.
    pub frozen: bool,
}

impl Settings {
    fn notes(&self) -> &'static [u8] {
        SCALES[if self.quantize { self.scale } else { SCALES.len() - 1 }].1
    }

    /// Nearest note of the scale (lower one on a tie). The stored pitch is untouched, so scale changes are reversible.
    pub fn snap(&self, pitch: u8) -> u8 {
        let fits = |p: i32| (0..128).contains(&p) && self.notes().contains(&((p - self.key as i32).rem_euclid(12) as u8));
        let p = pitch as i32;
        (0..12).flat_map(|d| [p - d, p + d]).find(|&p| fits(p)).unwrap_or(p) as u8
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

pub struct Block {
    pub playing: bool,
    /// Song position in beats at the first sample.
    pub beats: f64,
    pub beats_per_sample: f64,
    pub samples: u32,
    /// Active song loop in beats; it may wrap in the middle of the block.
    pub loop_range: Option<(f64, f64)>,
}

#[derive(Default, Clone, Copy)]
struct Voice {
    last_step: Option<i64>,
    /// (step position, stored pitch, velocity) of a note waiting for its delay.
    pending: Option<(f64, u8, u8)>,
    /// (step position of the note-off, pitch, channel) of the sounding note. Both voices can hold the same one.
    held: Option<(f64, u8, u8)>,
}

#[derive(Default)]
pub struct Player {
    voices: [Voice; 2],
    rng: Rng,
    /// Beat that counts as step 1; moved by reset.
    origin: f64,
    /// Where the next block starts if the song just keeps playing.
    expected: Option<f64>,
    steps_per_beat: f64,
}

impl Player {
    /// The host interrupted processing: forget the position, but keep sounding notes so the next block ends them.
    pub fn reset(&mut self) {
        for v in &mut self.voices {
            *v = Voice { held: v.held, ..Default::default() };
        }
        self.expected = None;
        self.origin = 0.0;
    }

    /// Plays one block. `previous` receives both sequences as they were before the last mutation.
    pub fn process(&mut self, b: &Block, s: &Settings, reset: bool, pattern: &Pattern, previous: &Pattern, mut out: impl FnMut(Note)) {
        if !b.playing {
            self.silence(0, &mut out);
            self.reset();
            return;
        }
        let spb = s.steps_per_beat;
        // Loop, seek or new clock: old step positions mean nothing any more.
        let jumped = self.expected.is_some_and(|e| (e - b.beats).abs() > 0.005);
        if jumped || self.expected.is_none() || spb != self.steps_per_beat {
            self.silence(0, &mut out);
            for v in &mut self.voices {
                v.pending = None;
                if !jumped {
                    v.last_step = None;
                }
            }
        }
        self.steps_per_beat = spb;
        // Back to the loop start: a new cycle. Any other jump is a seek and must not mutate.
        // shortcut: a host that reports no loop range gets the benefit of the doubt on every backward jump.
        let looped = jumped && self.expected.is_some_and(|e| b.beats < e) && b.loop_range.is_none_or(|(start, end)| {
            (b.beats - start).abs() < 0.005 && self.expected.is_some_and(|e| e + b.samples as f64 * b.beats_per_sample >= end)
        });
        // A restart still waiting beyond the loop end happens at the loop start instead.
        let origin_after_jump = |origin: f64, beat: f64| match b.loop_range {
            Some((_, end)) if origin >= end => (beat * spb - 1e-6).ceil() / spb,
            _ => 0.0,
        };
        if jumped && b.beats < self.origin {
            self.origin = origin_after_jump(self.origin, b.beats);
        }
        if reset {
            self.silence(0, &mut out);
            self.voices = Default::default();
            self.origin = (b.beats * spb).ceil() / spb;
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

        for sample in 0..b.samples {
            // The epsilon keeps rounding from placing a step one sample late.
            let (beat, wrap) = beat_at(sample);
            let looped = (looped && sample == 0) || wrap != wraps;
            let jumped = (jumped && sample == 0) || wrap != wraps;
            if wrap != wraps {
                wraps = wrap;
                self.silence(sample, &mut out);
                self.voices.iter_mut().for_each(|v| v.pending = None);
                if beat < self.origin {
                    self.origin = origin_after_jump(self.origin, beat);
                }
            }
            let pos = (beat - self.origin) * spb + 1e-6;
            // Before the restart point of a reset (or in a count-in) nothing plays.
            if pos < 0.0 {
                continue;
            }
            let step = pos.floor() as i64;
            let mut mutating = [false; 2];
            for q in 0..2 {
                let len = s.len[q] as i64;
                mutating[q] = self.voices[q].last_step.is_some_and(|l| if jumped { looped } else { step > l && step.div_euclid(len) != l.div_euclid(len) });
            }
            if mutating != [false; 2] {
                self.mutate(mutating, s, pattern, previous);
            }
            for q in 0..2 {
                let len = s.len[q] as i64;
                let last = self.voices[q].last_step;
                // Rounding can put a block start just before the last step: only a real jump may go back.
                let new_step = match last {
                    Some(l) => step > l || jumped,
                    None => true,
                };
                if new_step {
                    self.voices[q].last_step = Some(step);
                    let st = pattern.get(q, step.rem_euclid(len) as usize);
                    let at = step as f64 + st.swing as f64 / 256.0;
                    // Landing late in a step (seek, clock change) must not start a note that is already over.
                    let sounds = st.gate && !s.mute[q] && pos < at + s.note_len;
                    self.voices[q].pending = sounds.then_some((at, st.pitch, st.vel));
                }
                if self.voices[q].held.is_some_and(|h| s.mute[q] || pos >= h.0) {
                    self.release(q, sample, &mut out);
                }
            }
            // Snap only now: scale or key may have changed during the delay.
            let mut due = [0, 1].map(|q| self.voices[q].pending.take_if(|p| pos >= p.0).filter(|_| !s.mute[q]).map(|p| (p.0, s.snap(p.1), p.2)));
            // Both sequences start the same note together: play it once, at the louder velocity, and let both hold it.
            let mut shared = None;
            if let [Some(a), Some(b)] = &mut due {
                if a.1 == b.1 {
                    a.2 = a.2.max(b.2);
                    shared = due[1].take();
                }
            }
            if shared.is_some() {
                self.release(1, sample, &mut out);
            }
            for q in 0..2 {
                let Some((at, pitch, vel)) = due[q] else { continue };
                self.release(q, sample, &mut out);
                // The other sequence holds this note: hand it over, or its note-off would cut this one.
                if self.voices[1 - q].held.is_some_and(|h| h.1 == pitch && h.2 == s.channel) {
                    self.release(1 - q, sample, &mut out);
                }
                out(Note { sample, on: true, pitch, vel, channel: s.channel });
                self.voices[q].held = Some((at + s.note_len, pitch, s.channel));
            }
            if let Some((at, pitch, _)) = shared {
                self.voices[1].held = Some((at + s.note_len, pitch, s.channel));
            }
        }
    }

    /// Step now playing, or None when stopped.
    pub fn playhead(&self, seq: usize, len: usize) -> Option<usize> {
        self.voices[seq].last_step.map(|s| s.rem_euclid(len as i64) as usize)
    }

    fn silence(&mut self, sample: u32, out: &mut impl FnMut(Note)) {
        self.release(0, sample, out);
        self.release(1, sample, out);
    }

    /// Ends the note of one voice, unless the other voice still holds the same note.
    fn release(&mut self, q: usize, sample: u32, out: &mut impl FnMut(Note)) {
        if let Some((_, pitch, channel)) = self.voices[q].held.take() {
            if !self.voices[1 - q].held.is_some_and(|h| h.1 == pitch && h.2 == channel) {
                out(Note { sample, on: false, pitch, vel: 0, channel });
            }
        }
    }

    fn mutate(&mut self, seqs: [bool; 2], s: &Settings, pattern: &Pattern, previous: &Pattern) {
        // Frozen while the GUI swaps the whole pattern, so history never mixes two patterns.
        if s.corrupt <= 0.0 || s.frozen {
            return;
        }
        let r = &mut self.rng;
        let old = pattern.load();
        let mut changed = false;
        for q in (0..2).filter(|&q| seqs[q]) {
            for i in 0..STEPS {
                let before = Step::from_bits(old[q][i]);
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
mod tests {
    use super::*;

    const BPS: f64 = 120.0 / 60.0 / 48000.0;

    fn settings() -> Settings {
        Settings {
            len: [8, 5], mute: [false; 2], scale: 0, key: 0, octaves: 2, quantize: true, steps_per_beat: 4.0, note_len: 0.8,
            channel: 0, corrupt: 0.0, pitch: 1.0, gate: 0.0, vel: 1.0, swing: 0.0, frozen: false,
        }
    }

    fn pattern(gate_b: bool) -> Pattern {
        let p = Pattern::default();
        for i in 0..STEPS {
            p.set(0, i, Step { pitch: 48 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
            p.set(1, i, Step { pitch: 48, vel: 100, gate: gate_b, lock: false, swing: 0 });
        }
        p
    }

    fn block(beats: f64, samples: u32) -> Block {
        Block { playing: true, beats, beats_per_sample: BPS, samples, loop_range: None }
    }

    /// Plays blocks of `size` over [from, to) beats; returns notes with absolute sample times.
    fn run(pl: &mut Player, s: &Settings, p: &Pattern, from: f64, to: f64, size: u32) -> Vec<Note> {
        let (mut notes, total) = (vec![], ((to - from) / BPS).round() as u32);
        let mut at = 0;
        while at < total {
            let n = size.min(total - at);
            pl.process(&block(from + at as f64 * BPS, n), s, false, p, &Pattern::default(), |e| notes.push(Note { sample: at + e.sample, ..e }));
            at += n;
        }
        notes
    }

    fn sounding(notes: &[Note]) -> i32 {
        let mut n = [0i32; 128];
        for e in notes {
            n[e.pitch as usize] += if e.on { 1 } else { -1 };
            assert!((0..=1).contains(&n[e.pitch as usize]), "unbalanced note {e:?}");
        }
        n.iter().sum()
    }

    #[test]
    fn same_notes_for_any_block_size_and_all_released_on_stop() {
        let (p, mut s) = (pattern(true), settings());
        s.quantize = false;
        let want = run(&mut Player::default(), &s, &p, 0.0, 8.0, 384_000);
        // Sequence B always plays 48, so it merges with A on A's step 1.
        assert_eq!(want.iter().filter(|n| n.on).count(), 60);
        for size in [1, 32, 441, 512, 1024] {
            let mut pl = Player::default();
            let mut got = run(&mut pl, &s, &p, 0.0, 8.0, size);
            assert_eq!(got, want, "block size {size}");
            pl.process(&Block { playing: false, ..block(8.0, 64) }, &s, false, &p, &p, |e| got.push(e));
            assert_eq!(sounding(&got), 0);
        }
    }

    #[test]
    fn loop_jump_follows_song_position_and_mutates() {
        let (p, mut s) = (pattern(false), settings());
        s.quantize = false;
        let mut pl = Player::default();
        run(&mut pl, &s, &p, 0.0, 1.9, 512); // stops inside the last note
        // A one-cycle loop only ever wraps by jumping.
        let before = p.load();
        s.corrupt = 1.0;
        let notes = run(&mut pl, &s, &p, 0.0, 0.1, 512);
        assert!(!notes[0].on && notes[1].on && notes[1].sample == 0);
        assert_eq!(pl.playhead(0, 8), Some(0));
        assert_ne!(p.load(), before);
    }

    #[test]
    fn zero_corruption_never_changes_and_length_one_still_mutates() {
        let (p, mut s) = (pattern(false), settings());
        let before = p.load();
        run(&mut Player::default(), &s, &p, 0.0, 16.0, 512);
        assert_eq!(p.load(), before);
        s.len = [1, 1];
        s.corrupt = 1.0;
        run(&mut Player::default(), &s, &p, 0.0, 1.0, 512);
        assert_ne!(p.load()[0], before[0]);
    }

    #[test]
    fn channel_change_releases_on_the_old_channel() {
        let (p, mut s) = (pattern(false), settings());
        let mut pl = Player::default();
        run(&mut pl, &s, &p, 0.0, 0.1, 512);
        s.channel = 5;
        let notes = run(&mut pl, &s, &p, 0.1, 0.3, 480);
        assert_eq!((notes[0].on, notes[0].channel), (false, 0));
        assert_eq!((notes[1].on, notes[1].channel), (true, 5));
    }

    #[test]
    fn swing_delays_and_reset_restarts_on_next_step() {
        let (p, s) = (pattern(false), settings());
        p.set(0, 0, Step { swing: 64, ..p.get(0, 0) });
        let mut pl = Player::default();
        assert_eq!(run(&mut pl, &s, &p, 0.0, 0.25, 64)[0].sample, 1500); // a quarter of a 6000-sample step
        run(&mut pl, &s, &p, 0.25, 0.6, 64);
        pl.process(&block(0.6, 64), &s, true, &p, &p, |_| {});
        let wait = run(&mut pl, &s, &p, 0.6 + 64.0 * BPS, 0.749, 64);
        assert!(wait.is_empty() && pl.playhead(0, 8).is_none(), "nothing plays before the restart");
        run(&mut pl, &s, &p, 0.749, 0.76, 64);
        assert_eq!(pl.playhead(0, 8), Some(0));
    }

    #[test]
    fn loop_wrap_inside_a_block_equals_a_split_block() {
        let (p, s) = (pattern(true), settings());
        let whole = |samples, beats| Block { loop_range: Some((0.0, 1.9)), ..block(beats, samples) };
        let (mut one, mut two) = (vec![], vec![]);
        let mut pl = Player::default();
        pl.process(&whole(60_000, 0.0), &s, false, &p, &p, |e| one.push(e)); // loop ends at sample 45600
        assert_eq!(pl.playhead(0, 8), Some(2));
        let mut pl = Player::default();
        pl.process(&whole(45_600, 0.0), &s, false, &p, &p, |e| two.push(e));
        pl.process(&whole(14_400, 0.0), &s, false, &p, &p, |e| two.push(Note { sample: e.sample + 45_600, ..e }));
        assert_eq!(one, two);
        sounding(&one);
    }

    #[test]
    fn loop_shorter_than_a_block_retriggers_and_mutates_every_time() {
        let (p, mut s) = (pattern(false), settings());
        (s.len, s.corrupt, s.vel, s.pitch) = ([1, 1], 1.0, 0.0, 1.0);
        let before = p.load();
        let mut notes = vec![];
        let b = Block { loop_range: Some((0.0, 0.25)), ..block(0.0, 18_000) }; // three loops
        Player::default().process(&b, &s, false, &p, &Pattern::default(), |e| notes.push(e));
        assert_eq!(notes.iter().filter(|n| n.on).map(|n| n.sample).collect::<Vec<_>>(), [0, 6000, 12000]);
        assert_ne!(p.load()[0], before[0]);
        sounding(&notes);
    }

    #[test]
    fn mute_stops_sounding_and_waiting_notes() {
        let (p, mut s) = (pattern(false), settings());
        p.update(0, 1, |st| st.swing = 100);
        let mut pl = Player::default();
        let mut notes = run(&mut pl, &s, &p, 0.0, 0.1, 64);
        s.mute[0] = true;
        notes.extend(run(&mut pl, &s, &p, 0.1, 0.12, 64));
        assert_eq!((notes.len(), sounding(&notes)), (2, 0));
        s.mute[0] = false;
        run(&mut pl, &s, &p, 0.12, 0.26, 64); // step 2 is now waiting for its swing
        s.mute[0] = true;
        assert!(run(&mut pl, &s, &p, 0.26, 0.45, 64).is_empty());
    }

    #[test]
    fn undo_restores_only_what_has_history() {
        let (p, old) = (pattern(true), Pattern::default());
        let first = p.load();
        p.undo(&old);
        assert_eq!(p.load(), first);
        let s = Settings { corrupt: 1.0, ..settings() };
        Player::default().mutate([true, false], &s, &p, &old);
        assert_ne!(p.load(), first);
        p.undo(&old);
        assert_eq!(p.load(), first);
    }

    #[test]
    fn undo_reverts_only_the_last_event() {
        let (p, old) = (pattern(true), Pattern::default());
        let s = Settings { corrupt: 1.0, gate: 1.0, ..settings() }; // every gate flips: each event changes something
        let mut pl = Player::default();
        pl.mutate([false, true], &s, &p, &old);
        let after_b = p.load();
        pl.mutate([true, false], &s, &p, &old);
        p.undo(&old);
        assert_eq!(p.load(), after_b);
    }

    #[test]
    fn seeking_does_not_mutate_but_looping_does() {
        let s = Settings { corrupt: 1.0, ..settings() };
        let last = 4.0 - 512.0 * BPS;
        for (from, to, looped) in [(1.0, 0.5, false), (1.0, 0.0, false), (1.0, 7.0, false), (last, 0.0, true)] {
            let (p, mut pl) = (pattern(false), Player::default());
            let before = p.load();
            for at in [0.0, from, to] {
                pl.process(&Block { loop_range: Some((0.0, 4.0)), ..block(at, 512) }, &s, false, &p, &Pattern::default(), |_| ());
                if at == from {
                    p.store(&before);
                }
            }
            assert_eq!(p.load() != before, looped, "jump from {from} to {to}");
        }
    }

    #[test]
    fn restart_requested_near_the_loop_end_happens_at_the_loop_start() {
        let (p, s) = (pattern(false), settings());
        let mut pl = Player::default();
        let looping = |at: f64| Block { loop_range: Some((1.0, 4.0)), ..block(at, 512) };
        let last = 4.0 - 512.0 * BPS;
        pl.process(&looping(last), &s, true, &p, &Pattern::default(), |_| ());
        pl.process(&looping(1.0), &s, false, &p, &Pattern::default(), |_| ());
        assert_eq!(pl.playhead(0, 8), Some(0));
    }

    #[test]
    fn muting_one_sequence_keeps_a_note_both_play() {
        let (p, mut s) = (pattern(true), settings());
        let mut pl = Player::default();
        let mut notes = run(&mut pl, &s, &p, 0.0, 0.1, 64);
        s.mute[0] = true;
        notes.extend(run(&mut pl, &s, &p, 0.1, 0.15, 64));
        assert_eq!((notes.len(), sounding(&notes)), (1, 1));
        notes.extend(run(&mut pl, &s, &p, 0.15, 0.24, 64));
        assert_eq!((notes.len(), sounding(&notes)), (2, 0));
    }

    #[test]
    fn random_is_straight_when_timing_is_zero() {
        let p = Pattern::default();
        p.randomise(&mut Rng::default(), &settings());
        assert!((0..STEPS).all(|i| p.get(0, i).swing == 0));
    }

    #[test]
    fn host_reset_still_ends_the_sounding_note() {
        let (p, s) = (pattern(false), settings());
        let mut pl = Player::default();
        let mut notes = run(&mut pl, &s, &p, 0.0, 0.1, 512);
        pl.reset();
        pl.process(&Block { playing: false, ..block(0.0, 64) }, &s, false, &p, &p, |e| notes.push(e));
        assert_eq!((notes.len(), sounding(&notes)), (2, 0));
    }

    #[test]
    fn clock_change_late_in_a_step_starts_no_expired_note() {
        let (p, mut s) = (pattern(false), settings());
        let mut pl = Player::default();
        run(&mut pl, &s, &p, 0.0, 0.45, 64);
        s.steps_per_beat = 2.0;
        assert!(run(&mut pl, &s, &p, 0.45, 0.49, 64).iter().all(|n| !n.on));
    }

    #[test]
    fn locked_steps_survive_and_muted_sequence_is_silent() {
        let (p, mut s) = (pattern(true), settings());
        p.set(0, 3, Step { lock: true, ..p.get(0, 3) });
        let locked = p.get(0, 3);
        s.corrupt = 1.0;
        s.gate = 1.0;
        s.mute = [true, true];
        assert!(run(&mut Player::default(), &s, &p, 0.0, 16.0, 512).is_empty());
        p.randomise(&mut Rng::default(), &s);
        assert_eq!(p.get(0, 3), locked);
    }

    #[test]
    fn pitches_stay_in_scale() {
        let (p, mut r) = (Pattern::default(), Rng::default());
        for scale in 0..SCALES.len() {
            let s = Settings { scale, key: 11, octaves: 4, ..settings() };
            p.randomise(&mut r, &s);
            for i in 0..STEPS {
                assert_eq!(s.snap(p.get(0, i).pitch), p.get(0, i).pitch);
            }
            assert!((0..128).all(|n| SCALES[scale].1.contains(&((s.snap(n) + 1) % 12))));
        }
    }
}
