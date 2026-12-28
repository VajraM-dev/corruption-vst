use crate::engine::{Rng, Step, CLOCKS, KEYS, SCALES, STEPS};
use crate::{CorruptParams, Shared, Slot, SLOTS};
use nih_plug::prelude::{BoolParam, Editor, FloatParam, IntParam, Param};
use nih_plug_vizia::assets;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use nih_plug_vizia::widgets::param_base::ParamWidgetBase;
use nih_plug_vizia::widgets::ParamEvent;
use nih_plug_vizia::{create_vizia_editor, ViziaState, ViziaTheming};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, MutexGuard};

// Font sizes are multiples of 0.8 so line boxes stay on whole pixels.
const STYLE: &str = r#"
:root { background-color: #0a0a0a; color: #e6e6e6; font-size: 12.8; font-weight: normal; }
label { color: #e6e6e6; }
.divider { background-color: #242424; }
.header { width: 1s; height: 52px; child-left: 14px; child-right: 14px; col-between: 12px; }
.title { font-size: 25.6; font-weight: bold; color: #ffffff; width: auto; height: auto; top: 1s; bottom: 1s; }
.seq { width: 1s; height: 154px; child-left: 14px; child-right: 14px; child-top: 10px; child-bottom: 10px; row-between: 12px; }
.seqrow { width: 1s; height: 61px; col-between: 8px; }
.seqid { width: 92px; height: 26px; col-between: 4px; }
.rowlabel { font-size: 11.2; font-weight: bold; color: #c8c8c8; width: 44px; height: 26px; child-space: 1s; child-left: 0px; text-align: left; }
.steps { height: 1s; col-between: 2px; }
.step-slot { height: 1s; }
.step-cell { width: 1s; height: 1s; }
.step-note { width: 1s; height: 1s; child-space: 1s; text-align: center; font-size: 11.2; font-weight: bold; color: #d8d8d8; }
.step-note.lit { color: #0a0a0a; }
.step-note.gone { color: #808080; }
.lencol { width: 84px; height: 41px; row-between: 2px; }
.lenlabel { width: 1s; height: 13px; font-size: 10.4; font-weight: bold; color: #a8a8a8; child-space: 1s; text-align: center; }
.lenctl { width: 84px; height: 26px; col-between: 4px; }
.lenval { width: 28px; height: 26px; child-space: 1s; text-align: center; font-size: 12.0; font-weight: bold; color: #f2f2f2; }
button { background-color: #141414; border-color: #333333; border-width: 1px; border-radius: 0px; child-left: 1s; child-right: 1s; child-top: 1s; child-bottom: 1s; height: 26px; width: auto; }
button:hover { background-color: #242424; border-color: #666666; }
button label { color: #b8b8b8; font-size: 10.4; font-weight: bold; width: auto; child-space: 0px; }
button > .inner { min-left: 0px; min-right: 0px; }
button.on { background-color: #e8e8e8; border-color: #ffffff; }
button.on label { color: #0a0a0a; }
button.dim label { color: #5c5c5c; }
.slot { background-color: #111111; border-color: #333333; }
.slot label { color: #a0a0a0; font-size: 11.2; }
.slot.filled { background-color: #383838; border-color: #c8c8c8; }
.slot.filled label { color: #ffffff; }
.slot.sel { border-color: #ffffff; border-width: 2px; }
.slot.sel label { color: #f0f0f0; }
.slot.filled.sel { background-color: #e8e8e8; border-color: #ffffff; border-width: 2px; }
.slot.filled.sel label { color: #0a0a0a; }
.panels { width: 1s; height: 166px; child-left: 14px; child-right: 14px; child-top: 8px; child-bottom: 8px; col-between: 8px; }
.panel { height: 1s; border-color: #383838; border-width: 1px; child-left: 12px; child-right: 12px; child-top: 8px; child-bottom: 8px; row-between: 2px; }
.paneltitle { font-size: 11.2; font-weight: bold; color: #ffffff; height: 16px; width: auto; }
.panelcap { font-size: 10.4; font-weight: bold; color: #a8a8a8; height: 16px; width: 1s; child-space: 1s; text-align: center; }
.panelbody { width: 1s; height: 1s; col-between: 8px; }
.knob-col { height: auto; row-between: 2px; }
.knob { width: 1s; }
.knob-value { width: 1s; height: 15px; font-size: 12.0; font-weight: bold; color: #f0f0f0; child-space: 1s; text-align: center; }
.big-value { height: 17px; font-size: 13.6; }
.knob-label { width: 1s; height: 13px; font-size: 10.4; color: #a8a8a8; child-space: 1s; text-align: center; }
.big-label { height: 14px; font-size: 11.2; font-weight: bold; color: #c8c8c8; }
.controls { width: 1s; height: 60px; child-left: 14px; child-right: 14px; child-top: 8px; child-bottom: 8px; col-between: 16px; }
.group { height: 44px; row-between: 2px; }
.grouplabel { width: auto; height: 13px; font-size: 10.4; font-weight: bold; color: #a8a8a8; child-space: 1s; text-align: left; }
.segrow { height: 26px; col-between: 2px; }
.buffers { width: 1s; height: 46px; child-left: 14px; child-right: 14px; child-top: 10px; child-bottom: 10px; col-between: 4px; }
.buflabel { width: 62px; height: 26px; font-size: 10.4; font-weight: bold; color: #a8a8a8; child-space: 1s; child-left: 0px; text-align: left; }
.footer { width: 1s; height: 36px; child-left: 14px; child-right: 14px; child-top: 8px; child-bottom: 8px; row-between: 4px; }
.status { width: 1s; height: 18px; font-size: 12.0; color: #e0e0e0; }
.version { width: auto; height: 26px; font-size: 11.2; color: #a8a8a8; child-top: 1s; child-bottom: 1s; }
.midi { height: 26px; col-between: 4px; }
.midilabel { width: auto; height: 26px; font-size: 10.4; font-weight: bold; color: #a8a8a8; child-space: 1s; text-align: center; }
.midival { width: 28px; height: 26px; font-size: 12.0; font-weight: bold; color: #f2f2f2; child-space: 1s; text-align: center; }
"#;

pub fn default_state() -> Arc<ViziaState> {
    ViziaState::new(|| (820, 521))
}

#[derive(Lens)]
struct Ui {
    params: Arc<CorruptParams>,
    shared: Arc<Shared>,
    active_slot: usize,
    /// Bottom line: help for the control under the mouse, or the result of the last action.
    status: String,
    /// Step under the mouse; its values replace the status.
    hover: Option<(usize, usize)>,
    /// Slot contents removed by CLEAR; pressing it again brings them back.
    cleared: Option<(usize, Slot)>,
}

const WELCOME: &str = "Turn up CORRUPT and the pattern rewrites itself. Back to 0% freezes it.";

enum UiEvent {
    Hint(&'static str),
    HoverStep(usize, usize),
    LeaveStep,
    SelectSlot(usize),
    StoreSlot(usize),
    Save,
    Clear,
    Random,
    Undo,
    Reset,
}

/// Sets a parameter through the host's automation path.
fn set_param<T: Param>(cx: &mut EventContext, p: &T, v: T::Plain) {
    cx.emit(ParamEvent::BeginSetParameter(p).upcast());
    cx.emit(ParamEvent::SetParameter(p, v).upcast());
    cx.emit(ParamEvent::EndSetParameter(p).upcast());
}

impl Ui {
    /// Blocks mutation while the whole pattern is read or swapped.
    fn bulk(&self) -> MutexGuard<'_, Option<(Slot, u8)>> {
        self.shared.bulk.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn say(&mut self, text: String) {
        self.status = text;
        self.hover = None;
    }

    fn store(&mut self, i: usize) {
        let snapshot = {
            let _bulk = self.bulk();
            self.params.snapshot()
        };
        self.params.slots.lock().unwrap()[i] = Some(snapshot);
        self.active_slot = i;
        self.say(format!("Pattern saved to {}.", i + 1));
    }

    fn status_text(&self) -> String {
        let Some((seq, idx)) = self.hover else { return self.status.clone() };
        let st = self.params.pattern.get(seq, idx);
        format!(
            "Seq {} step {}: {}, velocity {}, {}% late{}{}   |   click on/off, drag pitch, Shift+drag velocity, Alt+drag timing, right-click lock",
            ["A", "B"][seq],
            idx + 1,
            note_name(&self.params, seq, idx),
            st.vel,
            (st.swing as f32 / 2.56).round(),
            if st.gate { "" } else { ", off" },
            if st.lock { ", locked" } else { "" },
        )
    }
}

impl Model for Ui {
    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, _| match e {
            UiEvent::Hint(text) => self.say(text.to_string()),
            UiEvent::HoverStep(seq, idx) => self.hover = Some((*seq, *idx)),
            UiEvent::LeaveStep => self.hover = None,
            UiEvent::SelectSlot(i) => {
                self.active_slot = *i;
                // Copy out and drop the lock before touching parameters or emitting events.
                let slot: Option<Slot> = { self.params.slots.lock().unwrap()[*i] };
                let Some(s) = slot else {
                    self.say(format!("Slot {} is empty. SAVE stores the current pattern here.", i + 1));
                    return;
                };
                {
                    let mut bulk = self.bulk();
                    self.shared.previous.store(&self.params.pattern.load());
                    self.params.pattern.store(&s.pattern);
                    *bulk = Some((s, 3));
                }
                let p = &self.params;
                set_param(cx, &p.len_a, s.len[0]);
                set_param(cx, &p.len_b, s.len[1]);
                set_param(cx, &p.scale, s.scale);
                set_param(cx, &p.key, s.key);
                set_param(cx, &p.octaves, s.octaves);
                set_param(cx, &p.quantize, s.quantize);
                set_param(cx, &p.clock, s.clock);
                set_param(cx, &p.note_len, s.note_len);
                self.say(format!("Pattern {} recalled. UNDO brings back the steps you had.", i + 1));
            }
            UiEvent::StoreSlot(i) => self.store(*i),
            UiEvent::Save => self.store(self.active_slot),
            UiEvent::Clear => {
                let i = self.active_slot;
                let old = self.params.slots.lock().unwrap()[i].take();
                match (old, self.cleared) {
                    (Some(slot), _) => {
                        self.cleared = Some((i, slot));
                        self.say(format!("Slot {} cleared. Press CLEAR again to restore it.", i + 1));
                    }
                    (None, Some((j, slot))) if i == j => {
                        self.params.slots.lock().unwrap()[i] = Some(slot);
                        self.cleared = None;
                        self.say(format!("Slot {} restored.", i + 1));
                    }
                    _ => self.say(format!("Slot {} is already empty.", i + 1)),
                }
            }
            UiEvent::Random => {
                {
                    let _bulk = self.bulk();
                    let old = self.params.pattern.load();
                    self.params.pattern.randomise(&mut Rng::default(), &self.params.settings());
                    if self.params.pattern.load() != old {
                        self.shared.previous.store(&old);
                    }
                }
                self.say("New random pattern. Locked steps stayed.".to_string());
            }
            UiEvent::Undo => {
                let done = {
                    let _bulk = self.bulk();
                    self.params.pattern.undo(&self.shared.previous);
                    self.shared.previous.has_steps()
                };
                self.say(if done { "Last change undone. UNDO again to redo it." } else { "Nothing to undo yet." }.to_string());
            }
            UiEvent::Reset => {
                self.shared.reset.store(true, Relaxed);
                self.say("Both sequences restart on the next step, or when playback starts.".to_string());
            }
        });
    }
}

pub fn create(params: Arc<CorruptParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    create_vizia_editor(params.editor_state.clone(), ViziaTheming::Custom, move |cx, _| {
        assets::register_noto_sans_light(cx);
        assets::register_noto_sans_regular(cx);
        assets::register_noto_sans_bold(cx);
        let _ = cx.add_stylesheet(STYLE);

        // VIZIA stops tracking the mouse once a drag leaves the window, and on Windows baseview never reports it coming back:
        // every later click would go to the old control. Report it on each move.
        cx.add_global_listener(|cx, event| {
            event.map(|e, _| {
                if let WindowEvent::MouseMove(..) = e {
                    cx.emit(WindowEvent::MouseEnter);
                }
            });
        });

        Ui { params: params.clone(), shared: shared.clone(), active_slot: 0, status: WELCOME.to_string(), hover: None, cleared: None }.build(cx);

        VStack::new(cx, |cx| {
            header(cx);
            divider(cx);
            sequencer(cx);
            divider(cx);
            panels(cx);
            divider(cx);
            controls(cx);
            divider(cx);
            buffers(cx);
            divider(cx);
            footer(cx);
        })
        .width(Stretch(1.0))
        .height(Stretch(1.0));
    })
}

/// Shows help for a control on the bottom line.
fn hint(text: &'static str) -> impl Fn(&mut EventContext) + Send + Sync + 'static {
    move |cx| cx.emit(UiEvent::Hint(text))
}

fn divider(cx: &mut Context) {
    Element::new(cx).class("divider").width(Stretch(1.0)).height(Pixels(1.0));
}

fn header(cx: &mut Context) {
    HStack::new(cx, |cx| {
        Label::new(cx, "CORRUPTION").class("title");
        Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
        Label::new(cx, concat!("v", env!("CARGO_PKG_VERSION"))).class("version").top(Stretch(1.0)).bottom(Stretch(1.0));
        HStack::new(cx, |cx| {
            Label::new(cx, "MIDI CH").class("midilabel");
            midi_button(cx, -1);
            Label::new(cx, Ui::params.map(|p| p.channel.value().to_string())).class("midival");
            midi_button(cx, 1);
        })
        .class("midi")
        .width(Auto)
        .top(Stretch(1.0))
        .bottom(Stretch(1.0))
        .on_over(hint("MIDI channel the notes are sent on."));
    })
    .class("header");
}

fn sequencer(cx: &mut Context) {
    VStack::new(cx, |cx| {
        step_row(cx, 0);
        step_row(cx, 1);
    })
    .class("seq");
}

fn mute_a(p: &CorruptParams) -> &BoolParam {
    &p.mute_a
}

fn mute_b(p: &CorruptParams) -> &BoolParam {
    &p.mute_b
}

fn len_a(p: &CorruptParams) -> &IntParam {
    &p.len_a
}

fn len_b(p: &CorruptParams) -> &IntParam {
    &p.len_b
}

fn mute_button(cx: &mut Context, get: fn(&CorruptParams) -> &BoolParam) {
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            let p = get(&params);
            let v = !p.value();
            set_param(cx, p, v);
        },
        |cx| Label::new(cx, "MUTE"),
    )
    .class("btn")
    .width(Pixels(44.0))
    .height(Pixels(26.0))
    .toggle_class("on", Ui::params.map(move |p| get(p).value()))
    .on_over(hint("Silences this sequence. It keeps its place and keeps mutating."));
}

fn step_row(cx: &mut Context, seq: usize) {
    let get = if seq == 0 { len_a } else { len_b };
    let mute = if seq == 0 { mute_a } else { mute_b };
    HStack::new(cx, |cx| {
        HStack::new(cx, |cx| {
            Label::new(cx, if seq == 0 { "SEQ A" } else { "SEQ B" }).class("rowlabel");
            mute_button(cx, mute);
        })
        .class("seqid")
        .height(Pixels(26.0))
        .top(Stretch(1.0))
        .bottom(Stretch(1.0));

        HStack::new(cx, |cx| {
            for idx in 0..STEPS {
                step_slot(cx, seq, idx);
            }
        })
        .class("steps")
        .width(Stretch(1.0))
        .height(Stretch(1.0))
        .col_between(Pixels(2.0));

        VStack::new(cx, |cx| {
            Label::new(cx, "STEPS").class("lenlabel");
            HStack::new(cx, |cx| {
            len_button(cx, get, seq, -1);
            Label::new(
                cx,
                Ui::params.map(move |p| (if seq == 0 { p.len_a.value() } else { p.len_b.value() }).to_string()),
            )
            .class("lenval");
            len_button(cx, get, seq, 1);
            })
            .class("lenctl")
            .height(Pixels(26.0));
        })
        .class("lencol")
        .top(Stretch(1.0))
        .bottom(Stretch(1.0))
        .on_over(hint("How many steps play before this sequence repeats. Different lengths for A and B drift apart."));
    })
    .class("seqrow")
    .width(Stretch(1.0))
    .height(Pixels(61.0));
}

fn len_button(cx: &mut Context, get: fn(&CorruptParams) -> &IntParam, seq: usize, delta: i32) {
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            let p = get(&params);
            let cur = if seq == 0 { params.len_a.value() } else { params.len_b.value() };
            let v = (cur + delta).clamp(1, STEPS as i32);
            if v != cur {
                set_param(cx, p, v);
            }
        },
        move |cx| Label::new(cx, if delta < 0 { "-" } else { "+" }),
    )
    .class("btn")
    .width(Pixels(24.0))
    .height(Pixels(26.0));
}

fn step_slot(cx: &mut Context, seq: usize, idx: usize) {
    let params = Ui::params.get(cx);
    let shared = Ui::shared.get(cx);
    ZStack::new(cx, |cx| {
        let lens_shared = shared.clone();
        StepCell { params: params.clone(), shared, seq, idx, drag: None }
            .build(cx, |_| {})
            .class("step-cell")
            .width(Stretch(1.0))
            .height(Stretch(1.0))
            .bind(Ui::params.map(move |p| cell_snap(p, &lens_shared, seq, idx)), |mut h, _| h.needs_redraw());

        Label::new(cx, Ui::params.map(move |p| note_name(p, seq, idx)))
            .class("step-note")
            .toggle_class("lit", Ui::params.map(move |p| p.pattern.get(seq, idx).gate))
            .toggle_class("gone", Ui::params.map(move |p| {
                let gate = p.pattern.get(seq, idx).gate;
                let len = if seq == 0 { p.len_a.value() } else { p.len_b.value() } as usize;
                !gate && idx >= len
            }))
            .hoverable(false);
    })
    .class("step-slot")
    .width(Stretch(1.0))
    .height(Stretch(1.0));
}

fn panels(cx: &mut Context) {
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "MUTATION").class("paneltitle").width(Pixels(118.0));
                Label::new(cx, "CHANCE TO CHANGE, EACH CYCLE").class("panelcap");
            })
            .height(Pixels(16.0))
            .col_between(Pixels(8.0));
            HStack::new(cx, |cx| {
                knob(cx, |p| &p.corrupt, "CORRUPT", 78.0, 118.0, true, "Master amount: scales the four chances on the right. 0% freezes the pattern.");
                let chances: [(fn(&CorruptParams) -> &FloatParam, &'static str, &'static str); 4] = [
                    (|p| &p.pitch, "PITCH", "Chance that a step gets a new random note each cycle, scaled by CORRUPT."),
                    (|p| &p.gate, "GATE", "Chance that a step switches on or off each cycle, scaled by CORRUPT."),
                    (|p| &p.vel, "VELOCITY", "Chance that a step gets up to 20 louder or softer each cycle, scaled by CORRUPT."),
                    (|p| &p.swing, "TIMING", "Chance that a step moves earlier or later (never before the beat) each cycle, scaled by CORRUPT."),
                ];
                for (get, name, help) in chances {
                    Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
                    knob(cx, get, name, 62.0, 90.0, false, help);
                }
                Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
            })
            .class("panelbody")
            .col_between(Pixels(0.0));
        })
        .class("panel")
        .width(Stretch(1.0));

        VStack::new(cx, |cx| {
            Label::new(cx, "NOTES").class("paneltitle");
            HStack::new(cx, |cx| {
                knob(cx, |p| &p.note_len, "LENGTH", 62.0, 90.0, false, "Note length as a share of one step.");
                VStack::new(cx, |cx| {
                    Label::new(cx, "RANDOM RANGE").class("panelcap");
                    HStack::new(cx, |cx| {
                        for (i, name) in ["1", "2", "3", "4"].iter().enumerate() {
                            int_choice_button(cx, |p| &p.octaves, (i + 1) as i32, name, 28.0, "Octaves that new random notes are picked from. Notes already in the pattern stay.");
                        }
                    })
                    .class("segrow")
                    .width(Pixels(118.0))
                    .left(Stretch(1.0))
                    .right(Stretch(1.0))
                    .col_between(Pixels(2.0));
                    Label::new(cx, "OCTAVES").class("panelcap");
                })
                .width(Stretch(1.0))
                .height(Auto)
                .row_between(Pixels(2.0))
                .top(Stretch(1.0))
                .bottom(Stretch(1.0));
            })
            .class("panelbody");
        })
        .class("panel")
        .width(Pixels(260.0));
    })
    .class("panels");
}

fn knob(cx: &mut Context, get: fn(&CorruptParams) -> &FloatParam, name: &str, dial: f32, col_w: f32, big: bool, help: &'static str) {
    let base = ParamWidgetBase::new(cx, Ui::params, move |p| get(p));
    let value = ParamWidgetBase::make_lens(Ui::params, move |p| get(p), |param: &FloatParam| param.unmodulated_normalized_value());
    let text = ParamWidgetBase::make_lens(Ui::params, move |p| get(p), |param: &FloatParam| {
        param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
    });
    VStack::new(cx, |cx| {
        KnobDial { param_base: base, drag: None, scrolled: 0.0 }
            .build(cx, |_| {})
            .class("knob")
            .width(Stretch(1.0))
            .height(Pixels(dial))
            .bind(value, |mut h: Handle<KnobDial>, _| h.needs_redraw());
        Label::new(cx, text).class("knob-value").class(if big { "big-value" } else { "kv" });
        Label::new(cx, name).class("knob-label").class(if big { "big-label" } else { "kl" });
    })
    .class("knob-col")
    .width(Pixels(col_w))
    .top(Stretch(1.0))
    .bottom(Stretch(1.0))
    .on_over(hint(help));
}

fn controls(cx: &mut Context) {
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            Label::new(cx, "SCALE").class("grouplabel");
            HStack::new(cx, |cx| {
                snap_button(cx);
                for (i, (name, _)) in SCALES.iter().enumerate() {
                    int_choice_button(cx, |p| &p.scale, i as i32, name, 26.0, SCALE_HELP[i]);
                }
            })
            .class("segrow")
            .col_between(Pixels(2.0));
        })
        .class("group")
        .width(Pixels(342.0));

        VStack::new(cx, |cx| {
            Label::new(cx, "ROOT").class("grouplabel");
            HStack::new(cx, |cx| {
                for (i, name) in KEYS.iter().enumerate() {
                    int_choice_button(cx, |p| &p.key, i as i32, name, 20.0, "Root note of the scale.");
                }
            })
            .class("segrow")
            .col_between(Pixels(2.0));
        })
        .class("group")
        .width(Pixels(262.0));

        VStack::new(cx, |cx| {
            Label::new(cx, "CLOCK").class("grouplabel");
            HStack::new(cx, |cx| {
                for (i, (name, _)) in CLOCKS.iter().enumerate() {
                    int_choice_button(cx, |p| &p.clock, i as i32, name, 28.0, "Length of one step. 1/8T is an eighth-note triplet.");
                }
            })
            .class("segrow")
            .col_between(Pixels(2.0));
        })
        .class("group")
        .width(Pixels(148.0));
    })
    .class("controls");
}

const SCALE_HELP: [&str; SCALES.len()] = [
    "Natural minor", "Major", "Dorian", "Phrygian", "Lydian", "Mixolydian", "Major pentatonic", "Blues", "Harmonic minor", "Whole tone", "Chromatic: every note",
];

fn snap_button(cx: &mut Context) {
    Button::new(
        cx,
        |cx| {
            let params = Ui::params.get(cx);
            let p = &params.quantize;
            let v = !p.value();
            set_param(cx, p, v);
        },
        |cx| Label::new(cx, "SNAP"),
    )
    .class("btn")
    .width(Pixels(34.0))
    .height(Pixels(26.0))
    .toggle_class("on", Ui::params.map(|p| p.quantize.value()))
    .on_over(hint("Moves every note to the nearest note of the scale as it plays. The stored pattern is not changed."));
}

fn int_choice_button(cx: &mut Context, get: fn(&CorruptParams) -> &IntParam, value: i32, label: &str, width: f32, help: &'static str) {
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            let p = get(&params);
            if p.value() != value {
                set_param(cx, p, value);
            }
        },
        move |cx| Label::new(cx, label),
    )
    .class("btn")
    .width(Pixels(width))
    .height(Pixels(26.0))
    .toggle_class("on", Ui::params.map(move |p| get(p).value() == value))
    .on_over(hint(help));
}

fn buffers(cx: &mut Context) {
    HStack::new(cx, |cx| {
        Label::new(cx, "PATTERNS").class("buflabel");
        for i in 0..SLOTS {
            let label = ["1", "2", "3", "4", "5", "6", "7", "8"][i];
            let press = move |cx: &mut EventContext| {
                let store = cx.modifiers().contains(Modifiers::SHIFT);
                cx.emit(if store { UiEvent::StoreSlot(i) } else { UiEvent::SelectSlot(i) });
            };
            Button::new(cx, press, move |cx| Label::new(cx, label))
                .class("slot")
                .width(Pixels(38.0))
                .height(Pixels(26.0))
                .toggle_class("filled", Ui::params.map(move |p| p.slots.lock().unwrap()[i].is_some()))
                .toggle_class("sel", Ui::active_slot.map(move |a| *a == i))
                .on_over(hint("Click recalls this slot. Shift+click saves the current pattern into it."));
        }
        action(cx, "SAVE", 44.0, || UiEvent::Save, "Saves steps, lengths, scale, root, range, clock and note length to the selected slot.");
        action(cx, "CLEAR", 48.0, || UiEvent::Clear, "Empties the selected slot. Press again to restore it.");
        Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
        action(cx, "RANDOM", 58.0, || UiEvent::Random, "Rolls a new pattern. Locked steps stay.");
        action(cx, "UNDO", 46.0, || UiEvent::Undo, "Brings back the steps from before the last mutation, RANDOM or recall.")
            .toggle_class("dim", Ui::shared.map(|s| !s.previous.has_steps()));
        action(cx, "RESTART", 62.0, || UiEvent::Reset, "Starts both sequences again from step 1.")
            .toggle_class("on", Ui::shared.map(|s| s.reset.load(Relaxed)));
    })
    .class("buffers");
}

fn action<'a>(cx: &'a mut Context, name: &'static str, width: f32, event: fn() -> UiEvent, help: &'static str) -> Handle<'a, Button> {
    Button::new(cx, move |cx| cx.emit(event()), move |cx| Label::new(cx, name))
        .class("btn")
        .width(Pixels(width))
        .height(Pixels(26.0))
        .on_over(hint(help))
}

fn footer(cx: &mut Context) {
    VStack::new(cx, |cx| {
        Label::new(cx, Ui::root.map(Ui::status_text)).class("status");
    })
    .class("footer");
}

fn midi_button(cx: &mut Context, delta: i32) {
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            let p = &params.channel;
            let cur = p.value();
            let v = (cur + delta).clamp(1, 16);
            if v != cur {
                set_param(cx, p, v);
            }
        },
        move |cx| Label::new(cx, if delta < 0 { "-" } else { "+" }),
    )
    .class("btn")
    .width(Pixels(24.0))
    .height(Pixels(26.0));
}

/// Note name using Ableton's convention where MIDI 60 is C3.
fn note_name(params: &CorruptParams, seq: usize, idx: usize) -> String {
    let pitch = params.settings().snap(params.pattern.get(seq, idx).pitch);
    format!("{}{}", KEYS[(pitch % 12) as usize], pitch as i32 / 12 - 2)
}

#[derive(Clone, PartialEq)]
struct CellSnap {
    step: Step,
    in_range: bool,
    playing: bool,
}

impl Data for CellSnap {
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

fn cell_snap(params: &CorruptParams, shared: &Shared, seq: usize, idx: usize) -> CellSnap {
    let len = if seq == 0 { params.len_a.value() } else { params.len_b.value() } as usize;
    CellSnap {
        step: params.pattern.get(seq, idx),
        in_range: idx < len,
        playing: shared.playhead[seq].load(Relaxed) == idx as i32,
    }
}

fn shift_pitch(start: u8, delta: i32, key: u8, scale: &[u8]) -> u8 {
    let fits = |p: i32| (0..=127).contains(&p) && scale.contains(&((p - key as i32).rem_euclid(12) as u8));
    let mut p = start as i32;
    let dir = delta.signum();
    for _ in 0..delta.abs() {
        let mut next = p + dir;
        while (0..=127).contains(&next) && !fits(next) {
            next += dir;
        }
        if !(0..=127).contains(&next) {
            break;
        }
        p = next;
    }
    p as u8
}

struct CellDrag {
    start_x: f32,
    start_y: f32,
    start: Step,
    moved: bool,
    edit: Edit,
}

#[derive(Clone, Copy, PartialEq)]
enum Edit {
    Pitch,
    Velocity,
    Timing,
}

struct StepCell {
    params: Arc<CorruptParams>,
    shared: Arc<Shared>,
    seq: usize,
    idx: usize,
    drag: Option<CellDrag>,
}

impl View for StepCell {
    fn element(&self) -> Option<&'static str> {
        Some("step-cell")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, meta| match *e {
            WindowEvent::MouseDown(MouseButton::Left) => {
                let cur = self.params.pattern.get(self.seq, self.idx);
                self.drag = Some(CellDrag {
                    start_x: cx.mouse().cursorx,
                    start_y: cx.mouse().cursory,
                    start: cur,
                    moved: false,
                    edit: if cx.modifiers().contains(Modifiers::SHIFT) {
                        Edit::Velocity
                    } else if cx.modifiers().contains(Modifiers::ALT) {
                        Edit::Timing
                    } else {
                        Edit::Pitch
                    },
                });
                cx.capture();
                meta.consume();
            }
            WindowEvent::MouseEnter => cx.emit(UiEvent::HoverStep(self.seq, self.idx)),
            WindowEvent::MouseLeave if self.drag.is_none() => cx.emit(UiEvent::LeaveStep),
            WindowEvent::MouseMove(x, y) => {
                let Some(d) = self.drag.as_mut() else { return };
                if !d.moved && ((x - d.start_x).abs() > 4.0 || (y - d.start_y).abs() > 4.0) {
                    d.moved = true;
                }
                if !d.moved {
                    return;
                }
                if d.edit == Edit::Timing {
                    let late = (d.start.swing as i32 + (x - d.start_x).round() as i32).clamp(0, 127) as u8;
                    self.params.pattern.update(self.seq, self.idx, |st| st.swing = late);
                } else if d.edit == Edit::Velocity {
                    let dv = (d.start_y - y).round() as i32;
                    let vel = (d.start.vel as i32 + dv).clamp(1, 127) as u8;
                    self.params.pattern.update(self.seq, self.idx, |st| st.vel = vel);
                } else {
                    let delta = ((d.start_y - y) / 8.0).round() as i32;
                    let s = self.params.settings();
                    let scale = if s.quantize { SCALES[s.scale].1 } else { SCALES[SCALES.len() - 1].1 };
                    let pitch = if delta == 0 { d.start.pitch } else { shift_pitch(s.snap(d.start.pitch), delta, s.key, scale) };
                    self.params.pattern.update(self.seq, self.idx, |st| st.pitch = pitch);
                }
            }
            WindowEvent::MouseUp(MouseButton::Left) if self.drag.is_some() => {
                let d = self.drag.take().unwrap();
                cx.release();
                if !d.moved {
                    self.params.pattern.update(self.seq, self.idx, |st| match d.edit {
                        Edit::Timing => st.swing = 0,
                        _ => st.gate = !st.gate,
                    });
                }
                meta.consume();
            }
            WindowEvent::MouseDown(MouseButton::Right) => {
                self.params.pattern.update(self.seq, self.idx, |st| st.lock = !st.lock);
                meta.consume();
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        let in_range = self.idx < self.params.settings().len[self.seq];
        let st = self.params.pattern.get(self.seq, self.idx);
        let playing = self.shared.playhead[self.seq].load(Relaxed) == self.idx as i32;

        let (fr, fg, fb) = match (in_range, st.gate) {
            (true, true) => (0xd8, 0xd8, 0xd8),
            (true, false) => (0x14, 0x14, 0x14),
            (false, true) => (0x8a, 0x8a, 0x8a),
            (false, false) => (0x0d, 0x0d, 0x0d),
        };
        let mut fill = vg::Path::new();
        fill.rect(b.x, b.y, b.w, b.h);
        canvas.fill_path(&fill, &vg::Paint::color(vg::Color::rgb(fr, fg, fb)));

        // Velocity bar along the bottom.
        let bar_h = b.h * 0.25 * (st.vel as f32 / 127.0);
        if bar_h > 0.0 {
            let mut bar = vg::Path::new();
            bar.rect(b.x, b.y + b.h - bar_h, b.w, bar_h);
            let c = if st.gate { vg::Color::rgba(0, 0, 0, 100) } else { vg::Color::rgba(235, 235, 235, 80) };
            canvas.fill_path(&bar, &vg::Paint::color(c));
        }

        // Playhead outline or default hairline border.
        let mut border = vg::Path::new();
        if playing {
            border.rect(b.x + 1.0, b.y + 1.0, (b.w - 2.0).max(0.0), (b.h - 2.0).max(0.0));
            let mut paint = vg::Paint::color(vg::Color::rgb(0xff, 0xff, 0xff));
            paint.set_line_width(2.0);
            canvas.stroke_path(&border, &paint);
            // Dark inner line: white alone disappears on a lit cell.
            let mut inner = vg::Path::new();
            inner.rect(b.x + 3.0, b.y + 3.0, (b.w - 6.0).max(0.0), (b.h - 6.0).max(0.0));
            let mut paint = vg::Paint::color(vg::Color::rgb(0x0a, 0x0a, 0x0a));
            paint.set_line_width(2.0);
            canvas.stroke_path(&inner, &paint);
        } else {
            border.rect(b.x + 0.5, b.y + 0.5, (b.w - 1.0).max(0.0), (b.h - 1.0).max(0.0));
            let (br, bg, bb) = if in_range { (0x38, 0x38, 0x38) } else { (0x22, 0x22, 0x22) };
            let mut paint = vg::Paint::color(vg::Color::rgb(br, bg, bb));
            paint.set_line_width(1.0);
            canvas.stroke_path(&border, &paint);
        }

        // Timing mark: a line as far into the cell as the note is late.
        if st.swing > 0 {
            let mut mark = vg::Path::new();
            mark.rect((b.x + b.w * st.swing as f32 / 256.0).round(), b.y + 4.0, 2.0, 12.0);
            let c = if st.gate { vg::Color::rgb(0x50, 0x50, 0x50) } else { vg::Color::rgb(0xa0, 0xa0, 0xa0) };
            canvas.fill_path(&mark, &vg::Paint::color(c));
        }

        // Lock mark: filled square in the top-right corner.
        if st.lock {
            let s = 8.0;
            let mut mark = vg::Path::new();
            mark.rect(b.x + b.w - s - 4.0, b.y + 4.0, s, s);
            let c = if st.gate { vg::Color::rgb(0x0a, 0x0a, 0x0a) } else { vg::Color::rgb(0xf0, 0xf0, 0xf0) };
            canvas.fill_path(&mark, &vg::Paint::color(c));
        }
    }
}

struct KnobDial {
    param_base: ParamWidgetBase,
    drag: Option<(f32, f32)>,
    scrolled: f32,
}

fn arc_path(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> vg::Path {
    let mut p = vg::Path::new();
    let segs = (((a1 - a0).abs() / (std::f32::consts::PI / 36.0)).ceil() as usize).max(2);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = a0 + (a1 - a0) * t;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            p.move_to(x, y);
        } else {
            p.line_to(x, y);
        }
    }
    p
}

impl View for KnobDial {
    fn element(&self) -> Option<&'static str> {
        Some("knob")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, meta| match *e {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.param_base.begin_set_parameter(cx);
                self.drag = Some((cx.mouse().cursory, self.param_base.unmodulated_normalized_value()));
                cx.capture();
                meta.consume();
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                // The press already opened a drag; restart it from the default or the next move would undo this.
                let default = self.param_base.default_normalized_value();
                self.param_base.set_normalized_value(cx, default);
                self.drag = self.drag.map(|_| (cx.mouse().cursory, default));
                cx.needs_redraw();
                meta.consume();
            }
            WindowEvent::MouseMove(_, y) => {
                let Some((last_y, last)) = self.drag else { return };
                let sens = if cx.modifiers().contains(Modifiers::SHIFT) { 0.001 } else { 0.005 };
                let v = (last + (last_y - y) * sens).clamp(0.0, 1.0);
                self.drag = Some((y, v));
                self.param_base.set_normalized_value(cx, v);
                cx.needs_redraw();
            }
            WindowEvent::MouseUp(MouseButton::Left) if self.drag.is_some() => {
                self.drag = None;
                self.param_base.end_set_parameter(cx);
                cx.release();
                meta.consume();
            }
            WindowEvent::MouseScroll(_, y) if self.drag.is_none() => {
                self.scrolled += y;
                let step = if cx.modifiers().contains(Modifiers::SHIFT) { 0.01 } else { 0.05 };
                if self.scrolled.abs() >= 1.0 {
                    self.param_base.begin_set_parameter(cx);
                    let mut cur = self.param_base.unmodulated_normalized_value();
                    while self.scrolled >= 1.0 {
                        cur = (cur + step).min(1.0);
                        self.param_base.set_normalized_value(cx, cur);
                        self.scrolled -= 1.0;
                    }
                    while self.scrolled <= -1.0 {
                        cur = (cur - step).max(0.0);
                        self.param_base.set_normalized_value(cx, cur);
                        self.scrolled += 1.0;
                    }
                    self.param_base.end_set_parameter(cx);
                    cx.needs_redraw();
                }
                meta.consume();
            }
            _ => {}
        });
    }

    fn draw(&self, _cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = _cx.bounds();
        let (mx, my) = (b.x + b.w * 0.5, b.y + b.h * 0.5);
        let size = b.w.min(b.h);
        let outer = (size * 0.5 - 4.0).max(6.0);
        let ring_r = (outer - 1.5).max(2.0);
        let val = self.param_base.unmodulated_normalized_value().clamp(0.0, 1.0);
        let start = 3.0 * std::f32::consts::FRAC_PI_4;
        let sweep = 1.5 * std::f32::consts::PI;

        let mut disc = vg::Path::new();
        disc.circle(mx, my, (outer - 2.5).max(2.0));
        canvas.fill_path(&disc, &vg::Paint::color(vg::Color::rgb(0x11, 0x11, 0x11)));

        let mut track_paint = vg::Paint::color(vg::Color::rgb(0x55, 0x55, 0x55));
        track_paint.set_line_width(3.0);
        canvas.stroke_path(&arc_path(mx, my, ring_r, start, start + sweep), &track_paint);

        if val > 0.002 {
            let mut fill_paint = vg::Paint::color(vg::Color::rgb(0xe8, 0xe8, 0xe8));
            fill_paint.set_line_width(3.0);
            canvas.stroke_path(&arc_path(mx, my, ring_r, start, start + sweep * val), &fill_paint);
        }

        let a = start + sweep * val;
        let dot_r = (outer * 0.60).max(3.0);
        let mut dot = vg::Path::new();
        dot.circle(mx + dot_r * a.cos(), my + dot_r * a.sin(), 3.5);
        canvas.fill_path(&dot, &vg::Paint::color(vg::Color::rgb(0xf6, 0xf6, 0xf6)));
    }
}
