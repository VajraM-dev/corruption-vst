//! Standard MIDI file export: 960 ticks per quarter, no tempo or time signature.
use crate::engine::{Clip, Env};

const PPQ: f64 = 960.0;
const DIVISION: u16 = 960;

pub struct Track<'a> {
    pub clip: &'a Clip,
    pub channel: u8,
    pub env: Option<Env>,
    pub glide: Option<u8>,
    /// Legato or glide: notes overlap and share one envelope.
    pub slur: bool,
}

enum EventKind {
    Off { pitch: u8 },
    Cc { cc: u8, value: u8 },
    On { pitch: u8, vel: u8 },
}

impl EventKind {
    // Note-offs first, then controllers, then note-ons.
    fn rank(&self) -> u8 {
        match self {
            Self::Off { .. } => 0,
            Self::Cc { .. } => 1,
            Self::On { .. } => 2,
        }
    }
}

struct Event {
    tick: u64,
    seq: usize,
    kind: EventKind,
}

#[derive(Clone, Copy)]
struct Note {
    start: u64,
    gate_end: u64,
    off: u64,
    pitch: u8,
    vel: u8,
    /// Where the envelope of this note began.
    env_start: u64,
}

impl Note {
    fn moved(&self, by: u64) -> Self {
        Self { start: self.start + by, gate_end: self.gate_end + by, off: self.off + by, env_start: self.env_start + by, ..*self }
    }
}

/// One clip holding all tracks on the channel of the first, so no DAW splits it. The first track leads a shared envelope.
pub fn write(tracks: &[Track], beats_per_sec: f64) -> Vec<u8> {
    let bps = if beats_per_sec.is_finite() && beats_per_sec > 0.0 { beats_per_sec } else { 2.0 };
    let body = body(tracks, bps);
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    for word in [0, 1, DIVISION] {
        out.extend_from_slice(&u16::to_be_bytes(word));
    }
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn body(tracks: &[Track], bps: f64) -> Vec<u8> {
    let length = |t: &Track| if t.clip.beats.is_finite() && t.clip.beats > 0.0 { (t.clip.beats * PPQ).round().max(1.0) as u64 } else { 0 };
    let end_tick = tracks.iter().map(length).max().unwrap_or(0);
    let channel = tracks.first().map_or(0, |t| t.channel.min(15));
    // A shorter clip repeats until the longer one ends.
    let mut parts: Vec<Vec<Note>> = tracks
        .iter()
        .map(|t| {
            let (own, once) = (length(t), prepare_notes(t, length(t), bps));
            let repeats = if own == 0 { 0 } else { end_tick / own };
            (0..repeats).flat_map(|r| once.iter().map(move |n| n.moved(r * own))).collect()
        })
        .collect();
    let mut events = Vec::new();
    let mut seq = 0;

    if let Some(time) = tracks.iter().find_map(|t| t.glide) {
        push_cc(&mut events, &mut seq, 0, 65, 127);
        push_cc(&mut events, &mut seq, 0, 5, time.min(127));
    }
    if end_tick > 0 && tracks.iter().any(|t| t.env.is_some()) {
        let envs: Vec<_> = tracks.iter().map(|t| t.env).collect();
        envelope_cc(&envs, &parts, end_tick, bps, &mut events, &mut seq);
    }
    let mut notes: Vec<Note> = parts.drain(..).flatten().collect();
    one_note_per_key(&mut notes);
    for note in &notes {
        events.push(Event { tick: note.start, seq, kind: EventKind::On { pitch: note.pitch, vel: note.vel } });
        seq += 1;
        events.push(Event { tick: note.off, seq, kind: EventKind::Off { pitch: note.pitch } });
        seq += 1;
    }
    events.sort_by_key(|e| (e.tick, e.kind.rank(), e.seq));

    let mut body = Vec::new();
    let mut last = 0u64;
    for event in events {
        write_vlq(event.tick.saturating_sub(last), &mut body);
        last = event.tick;
        match event.kind {
            EventKind::Off { pitch } => {
                body.push(0x80 | channel);
                body.push(pitch);
                body.push(0);
            }
            EventKind::Cc { cc, value } => {
                body.push(0xB0 | channel);
                body.push(cc);
                body.push(value);
            }
            EventKind::On { pitch, vel } => {
                body.push(0x90 | channel);
                body.push(pitch);
                body.push(vel);
            }
        }
    }
    write_vlq(end_tick.saturating_sub(last), &mut body);
    body.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    body
}

/// Joins equal keys that start together and ends a key before it starts again: either would leave a stuck note.
fn one_note_per_key(notes: &mut Vec<Note>) {
    notes.sort_by_key(|n| (n.start, n.pitch));
    notes.dedup_by(|b, a| {
        let same = a.start == b.start && a.pitch == b.pitch;
        if same {
            a.vel = a.vel.max(b.vel);
            a.gate_end = a.gate_end.max(b.gate_end);
            a.off = a.off.max(b.off);
        }
        same
    });
    for i in 0..notes.len() {
        let pitch = notes[i].pitch;
        if let Some(next) = notes[i + 1..].iter().find(|n| n.pitch == pitch).map(|n| n.start) {
            notes[i].off = notes[i].off.min(next);
        }
    }
}

fn prepare_notes(track: &Track, end_tick: u64, bps: f64) -> Vec<Note> {
    let beats = track.clip.beats;
    let mut notes = Vec::with_capacity(track.clip.notes.len());
    if end_tick == 0 || !(beats.is_finite() && beats > 0.0) {
        return notes;
    }
    let release_ticks = track.env.map_or(0, |env| {
        if env.release.is_finite() && env.release > 0.0 {
            (env.release * bps * PPQ).round() as u64
        } else {
            0
        }
    });
    for n in track.clip.notes.iter() {
        let raw_start = n.at + n.late;
        let start_beat = if raw_start.is_finite() {
            if raw_start < 0.0 || raw_start >= beats {
                raw_start.rem_euclid(beats)
            } else {
                raw_start
            }
        } else {
            0.0
        };
        let mut start_tick = (start_beat * PPQ).round().max(0.0) as u64;
        if start_tick >= end_tick {
            start_tick %= end_tick;
        }
        let len = if n.len.is_finite() && n.len > 0.0 { n.len } else { 0.0 };
        let len_ticks = ((len * PPQ).round() as u64).max(1);
        let gate_end = start_tick.saturating_add(len_ticks).min(end_tick);
        notes.push(Note {
            start: start_tick,
            gate_end,
            off: gate_end,
            pitch: n.pitch.min(127),
            vel: n.vel.clamp(1, 127),
            env_start: start_tick,
        });
    }
    one_note_per_key(&mut notes);
    if track.slur {
        for i in 1..notes.len() {
            if notes[i - 1].gate_end > notes[i].start && notes[i - 1].pitch != notes[i].pitch {
                notes[i].env_start = notes[i - 1].env_start;
            }
        }
    }

    if track.env.is_some() {
        for i in 0..notes.len() {
            let start = notes[i].start;
            let next = notes[i + 1..].iter().find(|n| n.start > start).map(|n| n.start);
            let mut off = notes[i].gate_end.saturating_add(release_ticks);
            if let Some(next) = next {
                // A slurred note is recorded with its overlap.
                off = if track.slur { off.min(next.max(notes[i].gate_end)) } else { off.min(next) };
            }
            notes[i].off = off.min(end_tick);
        }
    }
    one_note_per_key(&mut notes);
    notes
}

/// The first track with a sounding note sets the volume; one without an envelope plays at full level.
fn envelope_cc(envs: &[Option<Env>], parts: &[Vec<Note>], end_tick: u64, bps: f64, events: &mut Vec<Event>, seq: &mut usize) {
    let to_ticks = |secs: f64| (secs * bps * PPQ).round().max(0.0) as u64;
    let steps = ((end_tick as f64 / PPQ / bps / 0.01).ceil() as u64).min(1_000_000);
    let mut ticks: Vec<u64> = (0..=steps).map(|i| to_ticks(i as f64 * 0.01)).collect();
    // Also where an envelope starts or turns, so short notes are not skipped.
    for (env, notes) in envs.iter().zip(parts) {
        let attack = to_ticks(env.map_or(0.0, |e| e.attack));
        ticks.extend(notes.iter().flat_map(|n| [n.start, (n.start + n.gate_end) / 2, n.gate_end, n.env_start + attack, n.off]));
    }
    ticks.retain(|t| *t < end_tick);
    ticks.sort_unstable();
    ticks.dedup();
    let mut previous = None;
    for tick in ticks {
        let sounding = |notes: &Vec<Note>| notes[..notes.partition_point(|n| n.start <= tick)].last().copied().filter(|n| tick < n.off);
        let Some((env, note)) = envs.iter().zip(parts).find_map(|(env, notes)| Some((env, sounding(notes)?))) else { continue };
        let secs = |ticks: u64| ticks as f64 / PPQ / bps;
        let level = env.map_or(1.0, |e| e.level(secs(tick - note.env_start), secs(note.gate_end - note.env_start)));
        let value = (level.clamp(0.0, 1.0) * 127.0).round() as u8;
        if previous != Some(value) {
            push_cc(events, seq, tick, 11, value);
            previous = Some(value);
        }
    }
}

fn push_cc(events: &mut Vec<Event>, seq: &mut usize, tick: u64, cc: u8, value: u8) {
    events.push(Event { tick, seq: *seq, kind: EventKind::Cc { cc, value } });
    *seq += 1;
}

fn write_vlq(mut value: u64, out: &mut Vec<u8>) {
    let mut bytes = [0u8; 10];
    let mut n = 0;
    loop {
        bytes[n] = (value & 0x7F) as u8;
        n += 1;
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        let mut b = bytes[i];
        if i > 0 {
            b |= 0x80;
        }
        out.push(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ClipNote;

    #[derive(Debug, PartialEq)]
    enum Ev {
        Off { ch: u8, pitch: u8, vel: u8 },
        On { ch: u8, pitch: u8, vel: u8 },
        Cc { ch: u8, cc: u8, value: u8 },
        End,
    }

    struct Parsed {
        format: u16,
        ntrks: u16,
        division: u16,
        tracks: Vec<Vec<(u64, Ev)>>,
    }

    fn parse(bytes: &[u8]) -> Parsed {
        assert_eq!(&bytes[0..4], b"MThd");
        assert_eq!(u32::from_be_bytes(bytes[4..8].try_into().unwrap()), 6);
        let format = u16::from_be_bytes([bytes[8], bytes[9]]);
        let ntrks = u16::from_be_bytes([bytes[10], bytes[11]]);
        let division = u16::from_be_bytes([bytes[12], bytes[13]]);
        let mut pos = 14;
        let mut tracks = Vec::new();
        for _ in 0..ntrks {
            assert_eq!(&bytes[pos..pos + 4], b"MTrk");
            let len = u32::from_be_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
            let body = &bytes[pos + 8..pos + 8 + len];
            pos += 8 + len;
            tracks.push(parse_track(body));
        }
        assert_eq!(pos, bytes.len());
        Parsed { format, ntrks, division, tracks }
    }

    fn read_vlq(data: &[u8], pos: &mut usize) -> u64 {
        let mut v = 0u64;
        loop {
            let b = data[*pos];
            *pos += 1;
            v = (v << 7) | (b & 0x7F) as u64;
            if b & 0x80 == 0 {
                return v;
            }
        }
    }

    fn parse_track(data: &[u8]) -> Vec<(u64, Ev)> {
        let mut pos = 0;
        let mut tick = 0;
        let mut out = Vec::new();
        while pos < data.len() {
            tick += read_vlq(data, &mut pos);
            let status = data[pos];
            pos += 1;
            match status {
                0x80..=0x8F => {
                    let ch = status & 0x0F;
                    let pitch = data[pos];
                    let vel = data[pos + 1];
                    pos += 2;
                    out.push((tick, Ev::Off { ch, pitch, vel }));
                }
                0x90..=0x9F => {
                    let ch = status & 0x0F;
                    let pitch = data[pos];
                    let vel = data[pos + 1];
                    pos += 2;
                    out.push((tick, Ev::On { ch, pitch, vel }));
                }
                0xB0..=0xBF => {
                    let ch = status & 0x0F;
                    let cc = data[pos];
                    let value = data[pos + 1];
                    pos += 2;
                    out.push((tick, Ev::Cc { ch, cc, value }));
                }
                0xFF => {
                    let kind = data[pos];
                    pos += 1;
                    let len = read_vlq(data, &mut pos) as usize;
                    pos += len;
                    if kind == 0x2F {
                        out.push((tick, Ev::End));
                        break;
                    }
                }
                _ => panic!("unexpected status {status:#X}"),
            }
        }
        out
    }

    fn clip(beats: f64, notes: Vec<ClipNote>) -> Clip {
        Clip { beats, notes }
    }

    fn note(at: f64, late: f64, len: f64, pitch: u8, vel: u8) -> ClipNote {
        ClipNote { at, late, len, pitch, vel }
    }

    #[test]
    fn header_and_track_lengths() {
        let a = clip(4.0, vec![]);
        let one = parse(&write(&[Track { clip: &a, channel: 0, env: None, glide: None, slur: false }], 2.0));
        assert_eq!((one.format, one.ntrks, one.division), (0, 1, 960));

        let b = clip(2.0, vec![note(0.0, 0.0, 0.5, 60, 100)]);
        let two = parse(&write(
            &[
                Track { clip: &a, channel: 0, env: None, glide: None, slur: false },
                Track { clip: &b, channel: 2, env: None, glide: None, slur: false },
            ],
            2.0,
        ));
        // One clip on one channel; the shorter part repeats to the end.
        assert_eq!((two.format, two.ntrks, two.division), (0, 1, 960));
        let ons: Vec<_> = two.tracks[0].iter().filter(|(_, e)| matches!(e, Ev::On { ch: 0, pitch: 60, .. })).map(|(t, _)| *t).collect();
        assert_eq!(ons, [0, 1920]);
    }

    #[test]
    fn end_of_track_at_clip_end() {
        let a = clip(4.0, vec![]);
        let p = parse(&write(&[Track { clip: &a, channel: 0, env: None, glide: None, slur: false }], 2.0));
        assert_eq!(p.tracks[0].last(), Some(&(3840, Ev::End)));
    }

    #[test]
    fn notes_cut_at_end_wrap_and_zero_length_gets_a_tick() {
        let a = clip(
            4.0,
            vec![
                note(3.5, 0.0, 1.0, 60, 100),
                note(3.9, 0.2, 0.25, 62, 90),
                note(2.0, 0.0, 0.0, 64, 80),
            ],
        );
        let p = parse(&write(&[Track { clip: &a, channel: 0, env: None, glide: None, slur: false }], 2.0));
        let t = &p.tracks[0];
        assert!(t.contains(&(3360, Ev::On { ch: 0, pitch: 60, vel: 100 })));
        assert!(t.contains(&(3840, Ev::Off { ch: 0, pitch: 60, vel: 0 })));
        assert!(t.contains(&(96, Ev::On { ch: 0, pitch: 62, vel: 90 })));
        assert!(t.contains(&(336, Ev::Off { ch: 0, pitch: 62, vel: 0 })));
        assert!(t.contains(&(1920, Ev::On { ch: 0, pitch: 64, vel: 80 })));
        assert!(t.contains(&(1921, Ev::Off { ch: 0, pitch: 64, vel: 0 })));
        assert_eq!(t.last(), Some(&(3840, Ev::End)));
    }

    #[test]
    fn equal_tick_order_and_overlap() {
        let env = Env { attack: 0.0, decay: 0.1, sustain: 0.5, release: 0.0 };
        let a = clip(
            2.0,
            vec![
                note(0.0, 0.0, 1.0, 60, 100),
                note(0.5, 0.0, 0.25, 60, 100),
            ],
        );
        let p = parse(&write(&[Track { clip: &a, channel: 3, env: Some(env), glide: None, slur: false }], 2.0));
        // The first note is ended before the second same-pitch note starts, and CC is between them.
        let evs: Vec<_> = p.tracks[0].iter().filter(|(tick, _)| *tick == 480).map(|(_, e)| e).collect();
        assert_eq!(evs.len(), 3);
        assert!(matches!(evs[0], Ev::Off { pitch: 60, ch: 3, .. }));
        assert!(matches!(evs[1], Ev::Cc { cc: 11, ch: 3, value: 127, .. }));
        assert!(matches!(evs[2], Ev::On { pitch: 60, ch: 3, .. }));
    }

    #[test]
    fn controllers_only_from_env_and_glide() {
        let a = clip(
            4.0,
            vec![
                note(0.0, 0.0, 1.0, 60, 100),
                note(2.0, 0.0, 1.0, 62, 100),
            ],
        );
        let plain = parse(&write(&[Track { clip: &a, channel: 3, env: None, glide: Some(60), slur: false }], 2.0));
        let ccs: Vec<(u64, u8)> = plain.tracks[0]
            .iter()
            .filter_map(|(tick, ev)| match ev {
                Ev::Cc { cc, .. } => Some((*tick, *cc)),
                _ => None,
            })
            .collect();
        assert_eq!(ccs, vec![(0, 65), (0, 5)]);
        let values: Vec<u8> = plain.tracks[0]
            .iter()
            .filter_map(|(_, ev)| match ev {
                Ev::Cc { cc, value, .. } if *cc == 65 => Some(*value),
                Ev::Cc { cc, value, .. } if *cc == 5 => Some(*value),
                _ => None,
            })
            .collect();
        assert_eq!(values, vec![127, 60]);

        let env = Env { attack: 0.05, decay: 0.05, sustain: 0.5, release: 0.05 };
        let with_env = parse(&write(&[Track { clip: &a, channel: 3, env: Some(env), glide: None, slur: false }], 2.0));
        let cc11: Vec<(u64, u8)> = with_env.tracks[0]
            .iter()
            .filter_map(|(tick, ev)| match ev {
                Ev::Cc { cc: 11, value, .. } => Some((*tick, *value)),
                _ => None,
            })
            .collect();
        assert!(cc11.len() > 2);
        assert_eq!(cc11[0], (0, 0));
        assert!(cc11.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1));
    }

    #[test]
    fn release_delays_note_off_within_next_note_and_clip_end() {
        let env = Env { attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.25 };
        let a = clip(
            2.0,
            vec![
                note(0.0, 0.0, 0.5, 60, 100),
                note(0.75, 0.0, 1.0, 62, 100),
            ],
        );
        let p = parse(&write(&[Track { clip: &a, channel: 0, env: Some(env), glide: None, slur: false }], 2.0));
        let t = &p.tracks[0];
        // 0.25 s release at 2 beats/s is 480 ticks: first note reaches the next start (720),
        // second note would end at 2160 and is cut at the clip end (1920).
        assert!(t.contains(&(720, Ev::Off { ch: 0, pitch: 60, vel: 0 })));
        assert!(t.contains(&(1920, Ev::Off { ch: 0, pitch: 62, vel: 0 })));
    }
}
