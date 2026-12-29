use super::*;

const BPS: f64 = 120.0 / 60.0 / 48000.0;

fn seq() -> SeqSettings {
    SeqSettings {
        len: 8,
        mute: false,
        frozen: false,
        scale: 0,
        key: 0,
        octave: 2,
        octaves: 2,
        quantize: true,
        steps_per_beat: 4.0,
        note_len: 0.8,
        synced: None,
        density: 1.0,
        vel_min: 1,
        vel_max: 127,
        env: None,
        articulation: Articulation::Normal,
        glide: 0,
        progression: None,
        channel: 0,
        corrupt: 0.0,
        pitch: 1.0,
        gate: 0.0,
        vel: 1.0,
        swing: 0.0,
    }
}

fn settings() -> Settings {
    Settings {
        seq: [SeqSettings { len: 8, ..seq() }, SeqSettings { len: 5, ..seq() }],
        overlap: Overlap::Off,
        winner: 0,
        freeze_bars: 1,
        hold: false,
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
    Block { playing: true, beats, beats_per_sample: BPS, beats_per_sec: 2.0, bar: 4.0, samples, loop_range: None }
}

/// Plays blocks of `size` over [from, to) beats; returns notes with sample times relative to `from`.
fn run(pl: &mut Player, s: &Settings, p: &Pattern, from: f64, to: f64, size: u32) -> Vec<Note> {
    let (mut notes, total) = (vec![], ((to - from) / BPS).round() as u32);
    let mut at = 0;
    while at < total {
        let n = size.min(total - at);
        pl.process(&block(from + at as f64 * BPS, n), s, false, p, &Pattern::default(), |e| {
            if let Out::Note(note) = e {
                notes.push(Note { sample: at + note.sample, ..note });
            }
        });
        at += n;
    }
    notes
}

fn shift_out(e: Out, by: u32) -> Out {
    match e {
        Out::Note(n) => Out::Note(Note { sample: n.sample + by, ..n }),
        Out::Cc { sample, channel, cc, value } => Out::Cc { sample: sample + by, channel, cc, value },
    }
}

fn notes_of(events: &[Out]) -> Vec<Note> {
    events
        .iter()
        .filter_map(|e| match *e {
            Out::Note(n) => Some(n),
            _ => None,
        })
        .collect()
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
    s.seq[0].quantize = false;
    s.seq[1].quantize = false;
    let want = run(&mut Player::default(), &s, &p, 0.0, 8.0, 384_000);
    // Sequence B always plays 48, so it merges with A on A's step 1.
    assert_eq!(want.iter().filter(|n| n.on).count(), 60);
    for size in [1, 32, 441, 512, 1024] {
        let mut pl = Player::default();
        let mut got = run(&mut pl, &s, &p, 0.0, 8.0, size);
        assert_eq!(got, want, "block size {size}");
        pl.process(&Block { playing: false, ..block(8.0, 64) }, &s, false, &p, &p, |e| {
            if let Out::Note(n) = e {
                got.push(n);
            }
        });
        assert_eq!(sounding(&got), 0);
    }
}

#[test]
fn loop_jump_follows_song_position_and_mutates() {
    let (p, mut s) = (pattern(false), settings());
    s.seq[0].quantize = false;
    s.seq[1].quantize = false;
    let mut pl = Player::default();
    run(&mut pl, &s, &p, 0.0, 1.9, 512); // stops inside the last note
    // A one-cycle loop only ever wraps by jumping.
    let before = p.load();
    s.seq[0].corrupt = 1.0;
    s.seq[1].corrupt = 1.0;
    let notes = run(&mut pl, &s, &p, 0.0, 0.1, 512);
    assert!(!notes[0].on && notes[1].on && notes[1].sample == 0);
    assert_eq!(pl.playhead(0, 8), Some(0));
    assert_ne!(p.load().0[0], before.0[0]);
}

#[test]
fn zero_corruption_never_changes_and_length_one_still_mutates() {
    let (p, mut s) = (pattern(false), settings());
    let before = p.load();
    run(&mut Player::default(), &s, &p, 0.0, 16.0, 512);
    assert_eq!(p.load(), before);
    for q in 0..2 {
        s.seq[q].len = 1;
        s.seq[q].corrupt = 1.0;
    }
    run(&mut Player::default(), &s, &p, 0.0, 1.0, 512);
    assert_ne!(p.load().0[0], before.0[0]);
}

#[test]
fn channel_change_releases_on_the_old_channel() {
    let (p, mut s) = (pattern(false), settings());
    let mut pl = Player::default();
    run(&mut pl, &s, &p, 0.0, 0.1, 512);
    s.seq[0].channel = 5;
    s.seq[1].channel = 5;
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
    pl.process(&whole(14_400, 0.0), &s, false, &p, &p, |e| two.push(shift_out(e, 45_600)));
    assert_eq!(one, two);
    sounding(&notes_of(&one));
}

#[test]
fn loop_shorter_than_a_block_retriggers_and_mutates_every_time() {
    let (p, mut s) = (pattern(false), settings());
    for q in 0..2 {
        s.seq[q].len = 1;
        s.seq[q].corrupt = 1.0;
        s.seq[q].vel = 0.0;
        s.seq[q].pitch = 1.0;
    }
    let before = p.load();
    let mut notes = vec![];
    let b = Block { loop_range: Some((0.0, 0.25)), ..block(0.0, 18_000) }; // three loops
    Player::default().process(&b, &s, false, &p, &Pattern::default(), |e| {
        if let Out::Note(n) = e {
            notes.push(n);
        }
    });
    assert_eq!(notes.iter().filter(|n| n.on).map(|n| n.sample).collect::<Vec<_>>(), vec![0u32, 6000, 12000]);
    assert_ne!(p.load().0[0], before.0[0]);
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn mute_stops_sounding_and_waiting_notes() {
    let (p, mut s) = (pattern(false), settings());
    p.update(0, 1, |st| st.swing = 100);
    let mut pl = Player::default();
    let mut notes = run(&mut pl, &s, &p, 0.0, 0.1, 64);
    s.seq[0].mute = true;
    notes.extend(run(&mut pl, &s, &p, 0.1, 0.12, 64));
    assert_eq!((notes.len(), sounding(&notes)), (2, 0));
    s.seq[0].mute = false;
    run(&mut pl, &s, &p, 0.12, 0.26, 64); // step 2 is now waiting for its swing
    s.seq[0].mute = true;
    assert!(run(&mut pl, &s, &p, 0.26, 0.45, 64).is_empty());
}

#[test]
fn undo_restores_only_what_has_history() {
    let (p, old) = (pattern(true), Pattern::default());
    let first = p.load();
    p.undo(&old, [false, false]);
    assert_eq!(p.load(), first);
    let mut s = settings();
    s.seq[0].corrupt = 1.0;
    Player::default().mutate([true, false], &s, &p, &old);
    assert_ne!(p.load(), first);
    p.undo(&old, [false, false]);
    assert_eq!(p.load(), first);
}

#[test]
fn undo_reverts_only_the_last_event() {
    let (p, old) = (pattern(true), Pattern::default());
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].corrupt = 1.0;
        s.seq[q].gate = 1.0; // every gate flips: each event changes something
    }
    let mut pl = Player::default();
    pl.mutate([false, true], &s, &p, &old);
    let after_b = p.load();
    pl.mutate([true, false], &s, &p, &old);
    p.undo(&old, [false, false]);
    assert_eq!(p.load(), after_b);
}

#[test]
fn seeking_does_not_mutate_but_looping_does() {
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].corrupt = 1.0;
    }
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
    s.seq[0].mute = true;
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
    pl.process(&Block { playing: false, ..block(0.0, 64) }, &s, false, &p, &p, |e| {
        if let Out::Note(n) = e {
            notes.push(n);
        }
    });
    assert_eq!((notes.len(), sounding(&notes)), (2, 0));
}

#[test]
fn clock_change_late_in_a_step_starts_no_expired_note() {
    let (p, mut s) = (pattern(false), settings());
    let mut pl = Player::default();
    run(&mut pl, &s, &p, 0.0, 0.45, 64);
    for q in 0..2 {
        s.seq[q].steps_per_beat = 2.0;
    }
    assert!(run(&mut pl, &s, &p, 0.45, 0.49, 64).iter().all(|n| !n.on));
}

#[test]
fn locked_steps_survive_and_muted_sequence_is_silent() {
    let (p, mut s) = (pattern(true), settings());
    p.set(0, 3, Step { lock: true, ..p.get(0, 3) });
    let locked = p.get(0, 3);
    for q in 0..2 {
        s.seq[q].corrupt = 1.0;
        s.seq[q].gate = 1.0;
        s.seq[q].mute = true;
    }
    assert!(run(&mut Player::default(), &s, &p, 0.0, 16.0, 512).is_empty());
    p.randomise(&mut Rng::default(), &s);
    assert_eq!(p.get(0, 3), locked);
}

#[test]
fn pitches_stay_in_scale() {
    let (p, mut r) = (Pattern::default(), Rng::default());
    for scale in 0..SCALES.len() {
        let mut s = settings();
        for q in 0..2 {
            s.seq[q].scale = scale;
            s.seq[q].key = 11;
            s.seq[q].octaves = 4;
        }
        p.randomise(&mut r, &s);
        for i in 0..STEPS {
            assert_eq!(s.seq[0].snap(p.get(0, i).pitch), p.get(0, i).pitch);
        }
        assert!((0..128).all(|n| SCALES[scale].1.contains(&((s.seq[0].snap(n) + 1) % 12))));
    }
}

#[test]
fn freeze_loops_the_last_bar_while_the_other_sequence_mutates() {
    let p = pattern(false);
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
        s.seq[q].corrupt = 1.0;
    }
    s.freeze_bars = 1;
    let original_a = p.load().0[0];
    let mut pl = Player::default();
    let first: Vec<(u8, f64)> = run(&mut pl, &s, &p, 0.0, 4.0, 512)
        .into_iter()
        .filter(|n| n.on)
        .map(|n| (n.pitch, n.sample as f64 * BPS))
        .collect();
    assert_eq!(first.len(), 16);
    let before_b = p.load().0[1];
    s.seq[0].frozen = true;
    for bar in 1..4 {
        let notes = run(&mut pl, &s, &p, bar as f64 * 4.0, (bar + 1) as f64 * 4.0, 512);
        let ons: Vec<(u8, f64)> =
            notes.into_iter().filter(|n| n.on).map(|n| (n.pitch, n.sample as f64 * BPS)).collect();
        assert_eq!(ons.len(), first.len(), "bar {bar}");
        for (got, want) in ons.iter().zip(&first) {
            assert_eq!(got.0, want.0, "bar {bar}");
            assert!((got.1 - want.1).abs() < 1e-6, "bar {bar}: {} vs {}", got.1, want.1);
        }
    }
    assert!(p.load().0[1] != before_b, "the other sequence keeps mutating");
    assert_eq!(p.load().0[0], original_a, "the frozen sequence does not mutate");
}

#[test]
fn frozen_pattern_is_unchanged_after_unfreeze() {
    let p = pattern(false);
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    let mut pl = Player::default();
    run(&mut pl, &s, &p, 0.0, 4.0, 512);
    let before = p.load();
    s.seq[0].frozen = true;
    s.seq[0].corrupt = 1.0;
    run(&mut pl, &s, &p, 4.0, 12.0, 512);
    assert_eq!(p.load().0[0], before.0[0]);
    // Unfrozen right on a cycle boundary: the pattern plays once more before it changes.
    s.seq[0].frozen = false;
    run(&mut pl, &s, &p, 12.0, 16.0, 512);
    assert_eq!(p.load().0[0], before.0[0]);
    run(&mut pl, &s, &p, 16.0, 16.5, 512);
    assert!(p.load().0[0] != before.0[0]);
}

#[test]
fn nothing_changes_how_a_frozen_sequence_sounds() {
    let p = pattern(true);
    let mut s = settings();
    s.seq[0].len = 16;
    s.seq[1].len = 16;
    s.seq[1].mute = true;
    let mut pl = Player::default();
    let bar = |pl: &mut Player, s: &Settings, n: f64| -> Vec<Note> { run(pl, s, &p, n * 4.0, n * 4.0 + 4.0, 512) };
    let first = bar(&mut pl, &s, 0.0);
    s.seq[0].frozen = true;
    // Automation on the frozen sequence, and a live one playing the same key on the same channel, louder.
    s.seq[0] = SeqSettings { mute: true, channel: 3, articulation: Articulation::Glide, ..s.seq[0] };
    let mut live = s;
    live.seq[0] = SeqSettings { frozen: true, ..seq() };
    live.seq[0].len = 16;
    bar(&mut pl, &live, 1.0);
    s.seq[1].mute = false;
    s.seq[1].octave = 2;
    let notes = bar(&mut pl, &s, 2.0);
    let of = |notes: &[Note]| -> Vec<Note> { notes.iter().filter(|n| n.on && n.pitch != 48).copied().collect() };
    assert_eq!(of(&notes), of(&first));
}

#[test]
fn freezing_before_a_full_bar_does_not_capture_or_mutate() {
    let p = pattern(false);
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 1;
        s.seq[q].quantize = false;
    }
    let before = p.load();
    let mut pl = Player::default();
    run(&mut pl, &s, &p, 0.0, 0.5, 512);
    s.seq[0].frozen = true;
    s.seq[0].corrupt = 1.0;
    let notes = run(&mut pl, &s, &p, 0.5, 0.9, 512);
    assert!(!notes.is_empty(), "the pattern still plays before a bar is captured");
    assert_eq!(pl.clips[0].beats, 0.0, "no clip is captured before one full bar");
    assert_eq!(p.load(), before);
}

#[test]
fn frozen_sequence_ignores_overlap_losses() {
    for &(_, mode) in &OVERLAPS {
        if mode == Overlap::Off {
            continue;
        }
        let p = Pattern::default();
        for i in 0..STEPS {
            p.set(0, i, Step { pitch: 48 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
            p.set(1, i, Step { pitch: 72 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
        }
        let mut s = settings();
        for q in 0..2 {
            s.seq[q].len = 16;
            s.seq[q].quantize = false;
        }
        let mut pl = Player::default();
        run(&mut pl, &s, &p, 0.0, 4.0, 512); // capture the first bar with overlap off
        s.seq[0].frozen = true;
        s.winner = 1; // the frozen sequence would lose if freezing did not force it to win
        s.overlap = mode;
        let notes = run(&mut pl, &s, &p, 4.0, 8.0, 512);
        let pitches: Vec<u8> = notes.iter().filter(|n| n.on && n.pitch < 70).map(|n| n.pitch).collect();
        assert_eq!(pitches, (48u8..64).collect::<Vec<_>>(), "mode {mode:?}");
    }
}

#[test]
fn overlap_priority_cuts_the_loser() {
    let p = Pattern::default();
    p.set(0, 1, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(1, 0, Step { pitch: 72, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    s.seq[0].synced = Some(0.25);
    s.seq[1].synced = Some(0.5);
    s.overlap = Overlap::Priority;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 0.6, 512);
    let on1 = notes.iter().position(|n| n.on && n.pitch == 72).unwrap();
    let off1 = notes.iter().position(|n| !n.on && n.pitch == 72).unwrap();
    let on0 = notes.iter().position(|n| n.on && n.pitch == 60).unwrap();
    assert!(on1 < off1 && off1 < on0);
    assert_eq!(notes[off1].sample, notes[on0].sample);
    assert_eq!(notes.iter().filter(|n| n.on).count(), 2);
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn overlap_priority_blocks_the_loser_while_the_winner_sounds() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(1, 0, Step { pitch: 72, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(1, 1, Step { pitch: 73, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    s.seq[0].synced = Some(0.5);
    s.seq[1].synced = Some(0.25);
    s.overlap = Overlap::Priority;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 0.6, 512);
    let ons: Vec<(u8, u32)> = notes.iter().filter(|n| n.on).map(|n| (n.pitch, n.sample)).collect();
    assert_eq!(ons, vec![(60u8, 0u32)]);
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn overlap_xor_silences_both_on_a_clash() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(0, 1, Step { pitch: 61, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(1, 1, Step { pitch: 72, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(1, 2, Step { pitch: 73, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    s.overlap = Overlap::Xor;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 1.0, 512);
    let ons: Vec<(u32, u8)> = notes.iter().filter(|n| n.on).map(|n| (n.sample, n.pitch)).collect();
    assert_eq!(ons, vec![(0u32, 60u8), (12000, 73)]);
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn overlap_alternate_takes_turns_on_clashes() {
    let p = Pattern::default();
    for i in 0..4 {
        p.set(0, i, Step { pitch: 60 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
        p.set(1, i, Step { pitch: 72 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
    }
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    s.overlap = Overlap::Alternate;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 1.0, 512);
    let ons: Vec<(u32, u8)> = notes.iter().filter(|n| n.on).map(|n| (n.sample, n.pitch)).collect();
    assert_eq!(ons, vec![(0u32, 60u8), (6000, 73), (12000, 62), (18000, 75)]);
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn overlap_fill_lets_the_loser_play_only_in_gaps() {
    let p = Pattern::default();
    for i in (0..8).step_by(2) {
        p.set(0, i, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    }
    for i in 0..8 {
        p.set(1, i, Step { pitch: 72 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
    }
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    s.overlap = Overlap::Fill;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 2.0, 512);
    let ons: Vec<(u32, u8)> = notes.iter().filter(|n| n.on).map(|n| (n.sample, n.pitch)).collect();
    assert_eq!(
        ons,
        vec![
            (0u32, 60u8),
            (6000, 73),
            (12000, 60),
            (18000, 75),
            (24000, 60),
            (30000, 77),
            (36000, 60),
            (42000, 79)
        ]
    );
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn overlap_shift_moves_the_clashing_note_to_the_next_free_step() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(0, 1, Step { pitch: 61, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(1, 0, Step { pitch: 72, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    for q in 0..2 {
        s.seq[q].len = 16;
        s.seq[q].quantize = false;
    }
    s.overlap = Overlap::Shift;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 1.0, 512);
    let ons: Vec<(u32, u8)> = notes.iter().filter(|n| n.on).map(|n| (n.sample, n.pitch)).collect();
    assert_eq!(ons, vec![(0u32, 60u8), (6000, 61), (12000, 72)]);
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn density_controls_how_many_notes_play() {
    let p = pattern(false);
    let mut counts = vec![];
    for density in [0.0, 0.5, 1.0] {
        let mut s = settings();
        s.seq[0].len = 16;
        s.seq[0].quantize = false;
        s.seq[0].density = density;
        let notes = run(&mut Player::default(), &s, &p, 0.0, 4.0, 512);
        counts.push(notes.iter().filter(|n| n.on).count());
    }
    assert_eq!(counts, vec![0usize, 8, 16]);
}

#[test]
fn velocity_range_maps_stored_velocities_into_the_configured_range() {
    let mut s = settings();
    s.seq[0].vel_min = 40;
    s.seq[0].vel_max = 100;
    assert_eq!(s.seq[0].velocity(1), 40);
    assert_eq!(s.seq[0].velocity(64), 70);
    assert_eq!(s.seq[0].velocity(127), 100);
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 1, gate: true, lock: false, swing: 0 });
    p.set(0, 1, Step { pitch: 61, vel: 127, gate: true, lock: false, swing: 0 });
    s.seq[0].len = 16;
    s.seq[0].quantize = false;
    let notes = run(&mut Player::default(), &s, &p, 0.0, 0.5, 512);
    let vels: Vec<u8> = notes.iter().filter(|n| n.on).map(|n| n.vel).collect();
    assert_eq!(vels, vec![40u8, 100]);
    assert!(notes.iter().filter(|n| n.on).all(|n| (40..=100).contains(&n.vel)));
}

#[test]
fn note_uses_minor_chord_degrees_and_octave_shift() {
    let mut s = seq();
    s.scale = 0; // MIN
    s.key = 0;
    s.quantize = true;
    s.octave = 2;
    assert_eq!(s.note(61, 0), 60);
    let degrees: Vec<u8> = (0..7).map(|d| s.note(60, d)).collect();
    assert_eq!(degrees, vec![60u8, 62, 63, 65, 55, 56, 58]);
    s.octave = 1;
    assert_eq!(s.note(60, 0), 48);
    assert_eq!(s.note(60, 1), 50);
    s.octave = 3;
    assert_eq!(s.note(60, 0), 72);
    assert_eq!(s.note(60, 2), 75);
}

#[test]
fn legato_overlaps_notes_and_stop_releases_everything() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    p.set(0, 1, Step { pitch: 64, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    s.seq[0].len = 16;
    s.seq[0].quantize = false;
    s.seq[0].articulation = Articulation::Legato;
    let mut pl = Player::default();
    let mut notes = run(&mut pl, &s, &p, 0.0, 0.5, 512);
    let on_second = notes.iter().find(|n| n.on && n.pitch == 64).unwrap().sample;
    let off_first = notes.iter().find(|n| !n.on && n.pitch == 60).unwrap().sample;
    assert_eq!(on_second, 6000);
    assert!(off_first > on_second, "new note-on must come before the old note-off");
    assert!((480..=481).contains(&(off_first - on_second)));
    pl.process(&Block { playing: false, ..block(0.5, 64) }, &s, false, &p, &p, |e| {
        if let Out::Note(n) = e {
            notes.push(n);
        }
    });
    assert_eq!(sounding(&notes), 0);

    // Stop in the middle of the overlap: both the held note and the tail are released.
    let mut pl = Player::default();
    let mut notes = run(&mut pl, &s, &p, 0.0, 0.26, 512);
    assert_eq!(sounding(&notes), 2);
    pl.process(&Block { playing: false, ..block(0.26, 64) }, &s, false, &p, &p, |e| {
        if let Out::Note(n) = e {
            notes.push(n);
        }
    });
    assert_eq!(sounding(&notes), 0);
}

#[test]
fn envelope_sends_cc11_before_note_on_and_resets_after_stop() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    s.seq[0].len = 16;
    s.seq[0].quantize = false;
    s.seq[0].env = Some(Env { attack: 1.0, decay: 0.5, sustain: 0.5, release: 0.5 });
    let mut events = vec![];
    let mut pl = Player::default();
    pl.process(&block(0.0, 600), &s, false, &p, &Pattern::default(), |e| events.push(e));
    assert!(matches!(events[0], Out::Cc { cc: 11, value: 0, .. }));
    assert!(matches!(events[1], Out::Note(n) if n.on && n.pitch == 60));
    let mut stop = vec![];
    pl.process(&Block { playing: false, ..block(0.025, 64) }, &s, false, &p, &p, |e| stop.push(e));
    assert!(stop.iter().any(|e| matches!(e, Out::Cc { channel: 0, cc: 11, value: 127, .. })));

    let mut s = settings();
    s.seq[0].len = 16;
    s.seq[0].quantize = false;
    let mut events = vec![];
    let mut pl = Player::default();
    pl.process(&block(0.0, 600), &s, false, &p, &Pattern::default(), |e| events.push(e));
    pl.process(&Block { playing: false, ..block(0.025, 64) }, &s, false, &p, &p, |e| events.push(e));
    assert!(events.iter().all(|e| matches!(e, Out::Note(_))));
}

#[test]
fn glide_sends_portamento_controllers() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 60, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    s.seq[0].len = 16;
    s.seq[0].quantize = false;
    s.seq[0].articulation = Articulation::Glide;
    s.seq[0].glide = 64;
    let mut events = vec![];
    let mut pl = Player::default();
    pl.process(&block(0.0, 600), &s, false, &p, &Pattern::default(), |e| events.push(e));
    let on = events.iter().position(|e| matches!(e, Out::Note(n) if n.on)).unwrap();
    let cc5 = events.iter().position(|e| matches!(e, Out::Cc { cc: 5, value: 64, .. })).unwrap();
    let cc65 = events.iter().position(|e| matches!(e, Out::Cc { cc: 65, value: 127, .. })).unwrap();
    assert!(cc5 < on && cc65 < on);
    let mut stop = vec![];
    pl.process(&Block { playing: false, ..block(0.025, 64) }, &s, false, &p, &p, |e| stop.push(e));
    assert!(stop.iter().any(|e| matches!(e, Out::Cc { channel: 0, cc: 65, value: 0, .. })));
}

#[test]
fn pattern_data_from_eight_saved_steps_repeats() {
    let saved: Vec<Vec<u32>> = (0..2usize)
        .map(|q| {
            (0..8usize)
                .map(|i| {
                    (Step {
                        pitch: 48 + q as u8 * 12 + i as u8,
                        vel: 100,
                        gate: i % 2 == 0,
                        lock: false,
                        swing: i as u8 * 3,
                    })
                    .to_bits()
                })
                .collect()
        })
        .collect();
    let data = PatternData::from(saved.clone());
    for q in 0..2 {
        for i in 0..STEPS {
            assert_eq!(data.0[q][i], saved[q][i % 8], "seq {q} step {i}");
        }
    }
}

#[test]
fn every_note_on_has_a_note_off_for_all_articulations_and_overlaps() {
    let p = Pattern::default();
    for i in 0..STEPS {
        p.set(0, i, Step { pitch: 48 + i as u8, vel: 100, gate: true, lock: false, swing: 0 });
        p.set(1, i, Step { pitch: 72 + i as u8, vel: 100, gate: i % 2 == 0, lock: false, swing: 0 });
    }
    // A coarser sample rate keeps 8 bars quick while still stepping whole samples per note.
    let samples = 1600u32;
    let bps = 4.0 / samples as f64;
    let looped_bar = Block {
        playing: true,
        beats: 0.0,
        beats_per_sample: bps,
        beats_per_sec: 2.0,
        bar: 4.0,
        samples,
        loop_range: Some((0.0, 4.0)),
    };
    for &(_, articulation) in &ARTICULATIONS {
        for &(_, overlap) in &OVERLAPS {
            let mut s = settings();
            for q in 0..2 {
                s.seq[q].len = 16;
                s.seq[q].quantize = false;
                s.seq[q].articulation = articulation;
                s.seq[q].glide = 64;
                s.seq[q].note_len = 0.8;
            }
            s.overlap = overlap;
            let mut pl = Player::default();
            let mut notes = vec![];
            for _ in 0..8 {
                pl.process(&looped_bar, &s, false, &p, &Pattern::default(), |e| {
                    if let Out::Note(n) = e {
                        notes.push(n);
                    }
                });
            }
            assert!(notes.iter().any(|n| n.on), "no notes for {articulation:?}/{overlap:?}");
            sounding(&notes);
            pl.process(&Block { playing: false, ..block(4.0, 64) }, &s, false, &p, &p, |e| {
                if let Out::Note(n) = e {
                    notes.push(n);
                }
            });
            let ons = notes.iter().filter(|n| n.on).count();
            let offs = notes.iter().filter(|n| !n.on).count();
            assert_eq!(ons, offs, "unbalanced on/off for {articulation:?}/{overlap:?}");
            assert_eq!(sounding(&notes), 0, "stuck after stop for {articulation:?}/{overlap:?}");
        }
    }
}

#[test]
fn staccato_halves_and_legato_fills_the_gap() {
    let p = pattern(false);
    // The notes of steps 1 and 2: lengths in steps, from note-on to note-off.
    let lengths = |articulation| {
        let mut s = settings();
        s.seq[0] = SeqSettings { articulation, quantize: false, ..s.seq[0] };
        let notes = run(&mut Player::default(), &s, &p, 0.0, 1.0, 512);
        [48, 49].map(|pitch| {
            let at = |on| notes.iter().find(|n| n.pitch == pitch && n.on == on).unwrap().sample as f64 * BPS * 4.0;
            ((at(false) - at(true)) * 100.0).round() / 100.0
        })
    };
    assert_eq!(lengths(Articulation::Normal), [0.8, 0.8]);
    assert_eq!(lengths(Articulation::Staccato), [0.4, 0.4]);
    // A step plus 10 ms of overlap.
    assert_eq!(lengths(Articulation::Legato), [1.08, 1.08]);
    assert_eq!(lengths(Articulation::Glide), [1.08, 1.08]);
}

#[test]
fn chosen_chords_move_the_pattern_bar_by_bar() {
    let p = Pattern::default();
    p.set(0, 0, Step { pitch: 48, vel: 100, gate: true, lock: false, swing: 0 });
    let mut s = settings();
    s.seq[0] = SeqSettings { len: 16, progression: Some(Progression { chords: [0, 3, 5, 6], bars_per_chord: 1, evolve: 0.0 }), ..s.seq[0] };
    let notes = run(&mut Player::default(), &s, &p, 0.0, 16.0, 512);
    let ons: Vec<u8> = notes.iter().filter(|n| n.on).map(|n| n.pitch).collect();
    // C minor: i, iv, then VI and VII below the root.
    assert_eq!(ons, [48, 53, 44, 46]);
    assert_eq!([0, 1, 2, 4].map(|d| chord_name(0, d)), ["i", "ii°", "III", "v"]);
}
