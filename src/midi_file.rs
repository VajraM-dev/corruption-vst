//! Standard MIDI file export: 960 ticks per quarter, no tempo or time signature.
use crate::engine::Clip;

const PPQ: f64 = 960.0;
const DIVISION: u16 = 960;

pub struct Track<'a> {
    pub clip: &'a Clip,
    pub channel: u8,
    pub glide: Option<u8>,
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
    off: u64,
    pitch: u8,
    vel: u8,
}

impl Note {
    fn moved(&self, by: u64) -> Self {
        Self { start: self.start + by, off: self.off + by, ..*self }
    }
}

/// One clip holding all tracks on the channel of the first, so no DAW splits it.
pub fn write(tracks: &[Track]) -> Vec<u8> {
    let body = body(tracks);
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

fn body(tracks: &[Track]) -> Vec<u8> {
    let length = |t: &Track| if t.clip.beats.is_finite() && t.clip.beats > 0.0 { (t.clip.beats * PPQ).round().max(1.0) as u64 } else { 0 };
    let end_tick = tracks.iter().map(length).max().unwrap_or(0);
    let channel = tracks.first().map_or(0, |t| t.channel.min(15));
    // A shorter clip repeats until the longer one ends.
    let mut parts: Vec<Vec<Note>> = tracks
        .iter()
        .map(|t| {
            let (own, once) = (length(t), prepare_notes(t, length(t)));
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

fn prepare_notes(track: &Track, end_tick: u64) -> Vec<Note> {
    let beats = track.clip.beats;
    let mut notes = Vec::with_capacity(track.clip.notes.len());
    if end_tick == 0 || !(beats.is_finite() && beats > 0.0) {
        return notes;
    }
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
        let off = start_tick.saturating_add(len_ticks).min(end_tick);
        notes.push(Note {
            start: start_tick,
            off,
            pitch: n.pitch.min(127),
            vel: n.vel.clamp(1, 127),
        });
    }
    one_note_per_key(&mut notes);
    notes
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
        let one = parse(&write(&[Track { clip: &a, channel: 0, glide: None }]));
        assert_eq!((one.format, one.ntrks, one.division), (0, 1, 960));

        let b = clip(2.0, vec![note(0.0, 0.0, 0.5, 60, 100)]);
        let two = parse(&write(
            &[
                Track { clip: &a, channel: 0, glide: None },
                Track { clip: &b, channel: 2, glide: None },
            ],
        ));
        // One clip on one channel; the shorter part repeats to the end.
        assert_eq!((two.format, two.ntrks, two.division), (0, 1, 960));
        let ons: Vec<_> = two.tracks[0].iter().filter(|(_, e)| matches!(e, Ev::On { ch: 0, pitch: 60, .. })).map(|(t, _)| *t).collect();
        assert_eq!(ons, [0, 1920]);
    }

    #[test]
    fn end_of_track_at_clip_end() {
        let a = clip(4.0, vec![]);
        let p = parse(&write(&[Track { clip: &a, channel: 0, glide: None }]));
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
        let p = parse(&write(&[Track { clip: &a, channel: 0, glide: None }]));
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
        let a = clip(
            2.0,
            vec![
                note(0.0, 0.0, 1.0, 60, 100),
                note(0.5, 0.0, 0.25, 60, 100),
            ],
        );
        let p = parse(&write(&[Track { clip: &a, channel: 3, glide: Some(60) }]));
        // The first note is ended before the second same-pitch note starts.
        let evs: Vec<_> = p.tracks[0].iter().filter(|(tick, _)| *tick == 480).map(|(_, e)| e).collect();
        assert_eq!(evs.len(), 2);
        assert!(matches!(evs[0], Ev::Off { pitch: 60, ch: 3, .. }));
        assert!(matches!(evs[1], Ev::On { pitch: 60, ch: 3, .. }));
    }

    #[test]
    fn controllers_only_from_glide() {
        let a = clip(
            4.0,
            vec![
                note(0.0, 0.0, 1.0, 60, 100),
                note(2.0, 0.0, 1.0, 62, 100),
            ],
        );
        let plain = parse(&write(&[Track { clip: &a, channel: 3, glide: Some(60) }]));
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

        let none = parse(&write(&[Track { clip: &a, channel: 3, glide: None }]));
        assert!(!none.tracks[0].iter().any(|(_, e)| matches!(e, Ev::Cc { .. })));
    }
}
