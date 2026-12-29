use crate::engine::{chord_name, Overlap, Rng, Step, ARTICULATIONS, CHORDS, CLOCKS, KEYS, LENGTHS, OVERLAPS, PROGRESSIONS, SCALES, STEPS};
use crate::{CorruptParams, Link, SeqParams, Shared, Slot, LINKS, SLOTS};
use nih_plug::prelude::{BoolParam, Editor, FloatParam, IntParam, Param, ParamPtr};
use nih_plug_vizia::assets;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use nih_plug_vizia::widgets::param_base::ParamWidgetBase;
use nih_plug_vizia::widgets::{ParamEvent, RawParamEvent};
use nih_plug_vizia::{create_vizia_editor, ViziaState, ViziaTheming};
use std::marker::PhantomData;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, MutexGuard};

// Font sizes are multiples of 0.8 so line boxes stay on whole pixels.
const STYLE: &str = r#"
:root { background-color: #0a0a0a; color: #e6e6e6; font-size: 12.8; font-weight: normal; }
label { color: #e6e6e6; }
.divider { background-color: #242424; }
.vdiv { background-color: #383838; }
.off { opacity: 0.4; }
.header { width: 1s; height: 45px; child-left: 14px; child-right: 14px; col-between: 8px; }
.apptitle { font-size: 25.6; font-weight: bold; color: #ffffff; width: auto; height: auto; top: 1s; bottom: 1s; }
.version { width: auto; height: 26px; font-size: 11.2; font-weight: bold; color: #a8a8a8; child-top: 1s; child-bottom: 1s; }
.l { font-size: 11.2; font-weight: bold; color: #a8a8a8; width: auto; height: 26px; child-space: 1s; text-align: left; }
.clabel { font-size: 11.2; font-weight: bold; color: #a8a8a8; width: auto; height: 13px; }
.hlabel { font-size: 11.2; font-weight: bold; color: #a8a8a8; width: auto; height: 18px; child-space: 1s; text-align: left; }
.frozen-tag { font-size: 11.2; font-weight: bold; color: #ffffff; width: auto; height: 26px; child-space: 1s; text-align: left; }
.tabsrow { width: 1s; height: 38px; child-left: 14px; child-right: 14px; child-top: 6px; child-bottom: 6px; col-between: 8px; }
.seq { width: 1s; height: 154px; child-left: 14px; child-right: 14px; child-top: 8px; child-bottom: 8px; row-between: 6px; }
.seqhead { width: 1s; height: 18px; col-between: 8px; }
.seqheadcell { height: 18px; col-between: 4px; }
.seqrow { width: 1s; height: 54px; col-between: 8px; }
.seqname { font-size: 12.8; font-weight: bold; color: #e6e6e6; width: 44px; height: 26px; child-space: 1s; text-align: left; }
.steps { height: 1s; col-between: 2px; }
.step-slot { height: 1s; }
.step-cell { width: 1s; height: 1s; }
.step-note { width: 1s; height: 1s; child-space: 1s; text-align: center; font-size: 11.2; font-weight: bold; color: #d8d8d8; }
.step-note.lit { color: #0a0a0a; }
.step-note.gone { color: #808080; }
.step-note.silent { color: #2a2a2a; }
.pm { height: 26px; col-between: 2px; }
.val { width: 1s; height: 26px; child-space: 1s; text-align: center; font-size: 12.0; font-weight: bold; color: #f2f2f2; }
button { background-color: #141414; border-color: #333333; border-width: 1px; border-radius: 0px; child-left: 1s; child-right: 1s; child-top: 1s; child-bottom: 1s; height: 26px; width: auto; }
button:hover { background-color: #242424; border-color: #666666; }
button label { color: #b8b8b8; font-size: 11.2; font-weight: bold; width: auto; child-space: 0px; }
button > .inner { min-left: 0px; min-right: 0px; }
button.on { background-color: #e8e8e8; border-color: #ffffff; }
button.on label { color: #0a0a0a; }
button:disabled { background-color: #141414; border-color: #333333; }
button:disabled label { color: #5c5c5c; }
button.on:disabled { background-color: #8a8a8a; border-color: #8a8a8a; }
button.on:disabled label { color: #0a0a0a; }
button.dim label { color: #5c5c5c; }
.linkbtn { height: 18px; }
.slot { background-color: #111111; border-color: #333333; }
.slot label { color: #a0a0a0; font-size: 11.2; }
.slot.filled { background-color: #383838; border-color: #c8c8c8; }
.slot.filled label { color: #ffffff; }
.slot.sel { border-color: #ffffff; border-width: 2px; }
.slot.sel label { color: #f0f0f0; }
.slot.filled.sel { background-color: #e8e8e8; border-color: #ffffff; border-width: 2px; }
.slot.filled.sel label { color: #0a0a0a; }
.panelrow { width: 1s; height: 136px; child-top: 4px; child-bottom: 4px; child-left: 14px; child-right: 14px; col-between: 8px; }
.panelrow2 { width: 1s; height: 120px; child-top: 4px; child-bottom: 4px; child-left: 14px; child-right: 14px; col-between: 8px; }
.panel { height: 1s; border-color: #383838; border-width: 1px; child-left: 10px; child-right: 10px; child-top: 6px; child-bottom: 6px; row-between: 4px; }
.panelbody { width: 1s; height: 1s; }
.pt { width: 1s; height: 18px; col-between: 8px; }
.pt2 { width: 1s; height: 26px; col-between: 8px; }
.paneltitle { font-size: 11.2; font-weight: bold; color: #ffffff; height: 18px; width: auto; child-space: 1s; text-align: left; }
.paneltitle2 { font-size: 11.2; font-weight: bold; color: #ffffff; height: 26px; width: auto; child-space: 1s; text-align: left; }
.bothseq { font-size: 11.2; font-weight: bold; color: #a8a8a8; height: 26px; width: auto; child-space: 1s; text-align: left; }
.knob-col { height: auto; row-between: 0px; }
.knob { width: 1s; }
.knob-value { width: 1s; height: 15px; font-size: 12.0; font-weight: bold; color: #f0f0f0; child-space: 1s; text-align: center; }
.big-value { height: 15px; font-size: 12.0; }
.knob-label { width: 1s; height: 13px; font-size: 11.2; color: #a8a8a8; child-space: 1s; text-align: center; }
.big-label { font-weight: bold; color: #c8c8c8; }
.col { height: auto; row-between: 4px; }
.segrow { width: auto; height: 26px; col-between: 2px; }
dropdown { child-space: 0px; background-color: #141414; border-width: 0px; border-radius: 0px; }
dropdown .menubtn { border-radius: 0px; width: 1s; height: 26px; background-color: #141414; border-color: #333333; border-width: 1px; child-left: 6px; child-right: 4px; }
dropdown .menubtn:hover { background-color: #242424; border-color: #666666; }
.menutext { width: 1s; height: 1s; child-top: 1s; child-bottom: 1s; font-size: 11.2; font-weight: bold; color: #f2f2f2; }
.menuarrow { width: 10px; height: 1s; child-top: 1s; child-bottom: 1s; font-size: 11.2; color: #a8a8a8; }
dropdown popup { border-radius: 0px; child-space: 0px; width: auto; min-width: 100%; height: auto; background-color: #141414; border-color: #a0a0a0; border-width: 1px; }
.menuitem { width: 1s; min-width: auto; height: 22px; child-left: 8px; child-right: 8px; child-top: 1s; child-bottom: 1s; font-size: 11.2; font-weight: bold; color: #d8d8d8; background-color: #141414; }
.menuitem:hover { background-color: #e8e8e8; color: #0a0a0a; }
.miditile:hover { background-color: #383838; border-color: #ffffff; }
.selval { width: 1s; height: 26px; child-space: 1s; text-align: center; font-size: 11.2; font-weight: bold; color: #f2f2f2; }
.gridcol { width: 1s; height: 54px; row-between: 2px; }
.row { width: 1s; height: 42px; child-left: 14px; child-right: 14px; child-top: 8px; child-bottom: 8px; col-between: 8px; }
.miditile { background-color: #111111; border-color: #a0a0a0; border-width: 1px; }
.miditile-label { width: 1s; height: 1s; child-space: 1s; text-align: center; font-size: 11.2; font-weight: bold; color: #ffffff; }
.buffers { width: 1s; height: 42px; child-left: 14px; child-right: 14px; child-top: 8px; child-bottom: 8px; col-between: 8px; }
.buflabel { width: auto; height: 26px; font-size: 11.2; font-weight: bold; color: #a8a8a8; child-space: 1s; text-align: left; }
.footer { width: 1s; height: 30px; child-left: 14px; child-right: 14px; child-top: 6px; child-bottom: 6px; }
.status { width: 1s; height: 18px; font-size: 12.0; color: #e0e0e0; }
"#;

pub fn default_state() -> Arc<ViziaState> {
    ViziaState::new(|| (1180, 700))
}

#[derive(Lens)]
struct Ui {
    params: Arc<CorruptParams>,
    shared: Arc<Shared>,
    active_slot: usize,
    /// 0 = SEQ A, 1 = SEQ B.
    edit: usize,
    include_cc: bool,
    /// Bottom line: help for the control under the mouse, or the result of the last action.
    status: String,
    /// Step under the mouse; its values replace the status.
    hover: Option<(usize, usize)>,
    /// Slot contents removed by CLEAR; pressing it again brings them back.
    cleared: Option<(usize, Slot)>,
}

const WELCOME: &str = "Hover a control for help. Drag knobs up or down, click steps, switch between A and B.";

/// Changes that require rebuilding parameter widgets, whose parameter pointers are fixed at build time.
#[derive(Clone, PartialEq)]
struct PanelKey {
    edit: usize,
    frozen: [bool; 2],
    links: [bool; 8],
    link_freeze: bool,
}

impl Data for PanelKey {
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

#[derive(Clone, Copy, Debug, Hash)]
struct PanelKeyLens;

impl Lens for PanelKeyLens {
    type Source = Ui;
    type Target = PanelKey;

    fn view<O, F: FnOnce(Option<&PanelKey>) -> O>(&self, source: &Ui, map: F) -> O {
        let key = PanelKey {
            edit: source.edit,
            frozen: source.params.frozen(),
            links: LINKS.map(|l| source.params.link(l).value()),
            link_freeze: source.params.link_freeze.value(),
        };
        map(Some(&key))
    }
}

#[derive(Clone, Copy)]
enum Scope {
    Seq(usize),
    Panel { edit: usize, link: Link },
    Any,
    Both,
}

/// One gate for every handler: VIZIA's disabled flag does not stop custom views or Button callbacks.
fn is_locked(p: &CorruptParams, scope: Scope) -> bool {
    let frozen = p.frozen();
    match scope {
        Scope::Seq(q) => frozen[q],
        Scope::Panel { edit, link } => {
            if p.link(link).value() {
                frozen[0] || frozen[1]
            } else {
                frozen[edit]
            }
        }
        Scope::Any => frozen[0] || frozen[1],
        Scope::Both => frozen[0] && frozen[1],
    }
}

#[derive(Clone, Copy)]
enum Limit {
    None,
    VelMin,
    VelMax,
}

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
    Edit(usize),
    ToggleCc,
    ToggleFreeze(usize),
    Say(String),
}

/// Sets a parameter through the host's automation path.
fn set_param<T: Param>(cx: &mut EventContext, p: &T, v: T::Plain) {
    cx.emit(ParamEvent::BeginSetParameter(p).upcast());
    cx.emit(ParamEvent::SetParameter(p, v).upcast());
    cx.emit(ParamEvent::EndSetParameter(p).upcast());
}

fn set_raw(cx: &mut EventContext, ptr: ParamPtr, value: f32) {
    cx.emit(RawParamEvent::BeginSetParameter(ptr));
    cx.emit(RawParamEvent::SetParameterNormalized(ptr, value));
    cx.emit(RawParamEvent::EndSetParameter(ptr));
}

/// Copies a link's values between A and B. `from_b` copies B into A; otherwise A into B.
fn copy_link_values(cx: &mut EventContext, params: &CorruptParams, link: Link, from_b: bool) {
    for (a, b) in params.linked_params(link) {
        let (src, dst) = if from_b { (b, a) } else { (a, b) };
        // SAFETY: the pointers belong to params, which outlives this event.
        let value = unsafe { src.unmodulated_normalized_value() };
        set_raw(cx, dst, value);
    }
}

fn toggle_link(cx: &mut EventContext, params: &CorruptParams, link: Link) {
    let on = !params.link(link).value();
    if on {
        if Ui::edit.get(cx) == 1 {
            copy_link_values(cx, params, link, true);
        }
        set_param(cx, params.link(link), true);
    } else {
        copy_link_values(cx, params, link, false);
        set_param(cx, params.link(link), false);
    }
}

impl Ui {
    /// Blocks mutation while the whole pattern is read or swapped.
    fn bulk(&self) -> MutexGuard<'_, Option<(crate::engine::Settings, u8)>> {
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
        self.params.slots.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(snapshot);
        self.active_slot = i;
        self.say(format!("Pattern saved to {}.", i + 1));
    }

    fn toggle_freeze(&mut self, cx: &mut EventContext, q: usize) {
        let target = !self.params.freeze_param(q).value();
        let name = ["A", "B"];
        if target {
            if self.params.link_freeze.value() {
                set_param(cx, &self.params.freeze_a, true);
                set_param(cx, &self.params.freeze_b, true);
                self.say("Both sequences are frozen and locked.".to_string());
            } else {
                let other = 1 - q;
                if !self.params.frozen()[other] {
                    for link in LINKS {
                        if self.params.link(link).value() {
                            copy_link_values(cx, &self.params, link, false);
                            set_param(cx, self.params.link(link), false);
                        }
                    }
                    set_param(cx, self.params.freeze_param(q), true);
                    self.say(format!(
                        "SEQ {} is frozen and locked. Links are off, so SEQ {} can still change.",
                        name[q], name[other]
                    ));
                } else {
                    set_param(cx, self.params.freeze_param(q), true);
                    self.say(format!("SEQ {} is frozen and locked.", name[q]));
                }
            }
        } else if self.params.link_freeze.value() {
            set_param(cx, &self.params.freeze_a, false);
            set_param(cx, &self.params.freeze_b, false);
            self.say("Both sequences are unfrozen.".to_string());
        } else {
            set_param(cx, self.params.freeze_param(q), false);
            self.say(format!("SEQ {} is unfrozen.", name[q]));
        }
    }

    fn status_text(&self) -> String {
        let Some((seq, idx)) = self.hover else { return self.status.clone() };
        let st = self.params.pattern.get(seq, idx);
        format!(
            "Seq {} step {}: {}, velocity {}, {}% late{}{}   |   Click on/off, drag pitch, Shift+drag velocity, Alt+drag timing, right-click lock.",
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
            UiEvent::Edit(q) => self.edit = *q,
            UiEvent::ToggleCc => self.include_cc = !self.include_cc,
            UiEvent::ToggleFreeze(q) => self.toggle_freeze(cx, *q),
            UiEvent::Say(text) => self.say(text.as_str().to_string()),
            UiEvent::SelectSlot(i) => {
                self.active_slot = *i;
                // Copy out and drop the lock before touching parameters or emitting events.
                let slot: Option<Slot> = self.params.slots.lock().unwrap_or_else(|e| e.into_inner())[*i].clone();
                let Some(s) = slot else {
                    self.say(format!("Slot {} is empty. SAVE stores the current pattern here.", i + 1));
                    return;
                };
                if is_locked(&self.params, Scope::Both) {
                    self.say("Both sequences are frozen. The pattern was not recalled.".to_string());
                    return;
                }
                let changes = self.params.recall(&s);
                let settings = self.params.settings_after(&changes);
                {
                    let mut bulk = self.bulk();
                    self.shared.previous.store(&self.params.pattern.load());
                    self.params.pattern.store_unlocked(&s.pattern, self.params.frozen());
                    *bulk = Some((settings, 3));
                }
                for (ptr, value) in changes {
                    set_raw(cx, ptr, value);
                }
                self.say(format!("Pattern {} recalled. UNDO brings back the steps you had.", i + 1));
            }
            UiEvent::StoreSlot(i) => self.store(*i),
            UiEvent::Save => self.store(self.active_slot),
            UiEvent::Clear => {
                let i = self.active_slot;
                let old = self.params.slots.lock().unwrap_or_else(|e| e.into_inner())[i].take();
                match old {
                    Some(slot) => {
                        self.cleared = Some((i, slot));
                        self.say(format!("Slot {} cleared. Press CLEAR again to restore it.", i + 1));
                    }
                    None if self.cleared.as_ref().is_some_and(|p| p.0 == i) => {
                        if let Some((_, slot)) = self.cleared.take() {
                            self.params.slots.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(slot);
                            self.say(format!("Slot {} restored.", i + 1));
                        }
                    }
                    None => self.say(format!("Slot {} is already empty.", i + 1)),
                }
            }
            UiEvent::Random => {
                if is_locked(&self.params, Scope::Both) {
                    self.say("Both sequences are frozen. RANDOM was not applied.".to_string());
                    return;
                }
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
                if is_locked(&self.params, Scope::Both) {
                    self.say("Both sequences are frozen. UNDO was not applied.".to_string());
                    return;
                }
                let done = {
                    let _bulk = self.bulk();
                    self.params.pattern.undo(&self.shared.previous, self.params.frozen());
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

        Ui {
            params: params.clone(),
            shared: shared.clone(),
            active_slot: 0,
            edit: 0,
            include_cc: true,
            status: WELCOME.to_string(),
            hover: None,
            cleared: None,
        }
        .build(cx);

        VStack::new(cx, |cx| {
            header(cx);
            divider(cx);
            sequencer(cx);
            divider(cx);
            Binding::new(cx, PanelKeyLens, |cx, key| {
                let state = key.get(cx);
                tabs_row(cx, state.edit, state.frozen);
                divider(cx);
                panel_corruption_notes(cx, state.edit);
                divider(cx);
                panel_env_art_overlap(cx, state.edit);
                divider(cx);
                pitch_row(cx, state.edit);
                divider(cx);
                progression_row(cx, state.edit);
                divider(cx);
            });
            freeze_row(cx);
            divider(cx);
            buffers(cx);
            divider(cx);
            footer(cx);
        })
        .width(Stretch(1.0))
        .height(Stretch(1.0));
    })
}

/// Lets a closure that returns a parameter reference work for any lifetime.
fn int_getter<F: Fn(&CorruptParams) -> &IntParam + Copy + 'static>(f: F) -> F {
    f
}

/// Shows help for a control on the bottom line.
fn hint(text: &'static str) -> impl Fn(&mut EventContext) + Send + Sync + 'static {
    move |cx| cx.emit(UiEvent::Hint(text))
}

fn divider(cx: &mut Context) {
    Element::new(cx).class("divider").width(Stretch(1.0)).height(Pixels(1.0));
}

fn stretch(cx: &mut Context) {
    Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
}

fn header(cx: &mut Context) {
    HStack::new(cx, |cx| {
        Label::new(cx, "CORRUPTION").class("apptitle");
        stretch(cx);
        Label::new(cx, concat!("v", env!("CARGO_PKG_VERSION"))).class("version").top(Stretch(1.0)).bottom(Stretch(1.0));
    })
    .class("header");
}

fn sequencer(cx: &mut Context) {
    VStack::new(cx, |cx| {
        HStack::new(cx, |cx| {
            Element::new(cx).width(Pixels(44.0)).height(Pixels(1.0));
            Element::new(cx).width(Pixels(46.0)).height(Pixels(1.0));
            Element::new(cx).width(Pixels(54.0)).height(Pixels(1.0));
            stretch(cx);
            HStack::new(cx, |cx| {
                Label::new(cx, "STEPS").class("hlabel").on_over(hint("Steps before this sequence repeats, 1 to 16."));
                link_button(cx, Link::Len).toggle_class("off", Ui::params.map(|p| is_locked(p, Scope::Any)));
            })
            .class("seqheadcell")
            .width(Pixels(84.0));
            HStack::new(cx, |cx| {
                Label::new(cx, "CH").class("hlabel").on_over(hint("MIDI channel of this sequence. Separate envelopes need separate channels."));
                link_button(cx, Link::Channel).toggle_class("off", Ui::params.map(|p| is_locked(p, Scope::Any)));
            })
            .class("seqheadcell")
            .width(Pixels(88.0));
        })
        .class("seqhead");
        step_row(cx, 0);
        step_row(cx, 1);
    })
    .class("seq");
}

fn step_row(cx: &mut Context, seq: usize) {
    HStack::new(cx, |cx| {
        Label::new(cx, if seq == 0 { "SEQ A" } else { "SEQ B" })
            .class("seqname")
            .top(Stretch(1.0))
            .bottom(Stretch(1.0));
        bool_button(
            cx,
            move |p: &CorruptParams| p.mute_param(seq),
            "MUTE",
            Units::Pixels(46.0),
            "Silences this sequence. It keeps its place and keeps mutating.",
            Scope::Seq(seq),
        )
        .top(Stretch(1.0))
        .bottom(Stretch(1.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, Scope::Seq(seq))));
        Button::new(cx, move |cx| cx.emit(UiEvent::ToggleFreeze(seq)), |cx| Label::new(cx, "FREEZE"))
            .class("btn")
            .width(Pixels(54.0))
            .height(Pixels(26.0))
            .top(Stretch(1.0))
            .bottom(Stretch(1.0))
            .toggle_class("on", Ui::params.map(move |p| p.freeze_param(seq).value()))
            .on_over(hint("Loops the last bars this sequence played. Off: corruption carries on from the frozen pattern."));

        HStack::new(cx, |cx| {
            for idx in 0..STEPS {
                step_slot(cx, seq, idx);
            }
        })
        .class("steps")
        .width(Stretch(1.0))
        .height(Stretch(1.0))
        .col_between(Pixels(2.0));

        let len_scope = Scope::Panel { edit: seq, link: Link::Len };
        let len_get = int_getter(move |p: &CorruptParams| p.len_param(seq));
        HStack::new(cx, |cx| {
            int_step_button(cx, len_get, -1, 1, STEPS as i32, 22.0, "Steps before this sequence repeats, 1 to 16.", len_scope);
            Label::new(cx, Ui::params.map(move |p| p.len_param(seq).value().to_string())).class("val");
            int_step_button(cx, len_get, 1, 1, STEPS as i32, 22.0, "Steps before this sequence repeats, 1 to 16.", len_scope);
        })
        .class("pm")
        .width(Pixels(84.0))
        .height(Pixels(26.0))
        .top(Stretch(1.0))
        .bottom(Stretch(1.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, len_scope)))
        .on_over(hint("Steps before this sequence repeats, 1 to 16."));

        let ch_scope = Scope::Panel { edit: seq, link: Link::Channel };
        let ch_get = int_getter(move |p: &CorruptParams| &p.source(seq, Link::Channel).channel);
        HStack::new(cx, |cx| {
            int_step_button(cx, ch_get, -1, 1, 16, 22.0, "MIDI channel of this sequence. Separate envelopes need separate channels.", ch_scope);
            Label::new(cx, Ui::params.map(move |p| p.source(seq, Link::Channel).channel.value().to_string())).class("val");
            int_step_button(cx, ch_get, 1, 1, 16, 22.0, "MIDI channel of this sequence. Separate envelopes need separate channels.", ch_scope);
        })
        .class("pm")
        .width(Pixels(88.0))
        .height(Pixels(26.0))
        .top(Stretch(1.0))
        .bottom(Stretch(1.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, ch_scope)))
        .on_over(hint("MIDI channel of this sequence. Separate envelopes need separate channels."));
    })
    .class("seqrow");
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
            .disabled(Ui::params.map(move |p| is_locked(p, Scope::Seq(seq))))
            .bind(Ui::params.map(move |p| cell_snap(p, &lens_shared, seq, idx)), |mut h, _| h.needs_redraw());

        Label::new(cx, Ui::params.map(move |p| note_name(p, seq, idx)))
            .class("step-note")
            .toggle_class("lit", Ui::params.map(move |p| p.pattern.get(seq, idx).gate))
            .toggle_class("gone", Ui::params.map(move |p| {
                let gate = p.pattern.get(seq, idx).gate;
                let len = p.settings().seq[seq].len;
                !gate && idx >= len
            }))
            .toggle_class("silent", Ui::params.map(move |p| {
                let st = p.pattern.get(seq, idx);
                let s = p.settings();
                st.gate && idx < s.seq[seq].len && !s.seq[seq].plays(&p.pattern, seq, idx)
            }))
            .hoverable(false);
    })
    .class("step-slot")
    .width(Stretch(1.0))
    .height(Stretch(1.0));
}

fn tabs_row(cx: &mut Context, edit: usize, frozen: [bool; 2]) {
    const HELP: &str = "Panels below show this sequence. A panel with LINK on changes both sequences together.";
    HStack::new(cx, |cx| {
        Label::new(cx, "EDITING").class("l").on_over(hint(HELP));
        HStack::new(cx, |cx| {
            for (i, name) in ["SEQ A", "SEQ B"].iter().enumerate() {
                Button::new(cx, move |cx| cx.emit(UiEvent::Edit(i)), move |cx| Label::new(cx, *name))
                    .class("btn")
                    .width(Pixels(58.0))
                    .height(Pixels(26.0))
                    .toggle_class("on", Ui::edit.map(move |e| *e == i))
                    .on_over(hint("Shows the settings of this sequence below."));
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));
        if frozen[edit] {
            Label::new(cx, "FROZEN").class("frozen-tag").on_over(hint(HELP));
        }
        stretch(cx);
        Label::new(
            cx,
            Ui::params.map(|p| {
                let on = LINKS.iter().filter(|l| p.link(**l).value()).count() + p.link_freeze.value() as usize;
                match on {
                    0 => "A AND B ARE SEPARATE".to_string(),
                    n if n == LINKS.len() + 1 => "A AND B CHANGE AND FREEZE TOGETHER".to_string(),
                    _ => format!("PARTLY LINKED, FREEZE {}", if p.link_freeze.value() { "TOGETHER" } else { "SEPARATE" }),
                }
            }),
        )
        .class("l")
        .on_over(hint(HELP));
        link_all_button(cx);
    })
    .class("tabsrow");
}

fn bool_button<'a>(
    cx: &'a mut Context,
    get: impl Fn(&CorruptParams) -> &BoolParam + Copy + 'static,
    label: &'static str,
    width: Units,
    help: &'static str,
    scope: Scope,
) -> Handle<'a, Button> {
    let locked = Ui::params.map(move |p| is_locked(p, scope));
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            if is_locked(&params, scope) {
                return;
            }
            let p = get(&params);
            let v = !p.value();
            set_param(cx, p, v);
        },
        move |cx| Label::new(cx, label),
    )
    .class("btn")
    .width(width)
    .height(Pixels(26.0))
    .toggle_class("on", Ui::params.map(move |p| get(p).value()))
    .disabled(locked)
    .on_over(hint(help))
}

fn int_step_button(
    cx: &mut Context,
    get: impl Fn(&CorruptParams) -> &IntParam + Copy + 'static,
    delta: i32,
    min: i32,
    max: i32,
    width: f32,
    help: &'static str,
    scope: Scope,
) {
    let locked = Ui::params.map(move |p| is_locked(p, scope));
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            if is_locked(&params, scope) {
                return;
            }
            let p = get(&params);
            let cur = p.value();
            let v = (cur + delta).clamp(min, max);
            if v != cur {
                set_param(cx, p, v);
            }
        },
        move |cx| Label::new(cx, if delta < 0 { "-" } else { "+" }),
    )
    .class("btn")
    .width(Pixels(width))
    .height(Pixels(26.0))
    .disabled(locked)
    .on_over(hint(help));
}

fn int_choice_button(
    cx: &mut Context,
    get: impl Fn(&CorruptParams) -> &IntParam + Copy + 'static,
    value: i32,
    label: &'static str,
    width: Units,
    help: &'static str,
    scope: Scope,
) {
    let locked = Ui::params.map(move |p| is_locked(p, scope));
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            if is_locked(&params, scope) {
                return;
            }
            let p = get(&params);
            if p.value() != value {
                set_param(cx, p, value);
            }
        },
        move |cx| Label::new(cx, label),
    )
    .class("btn")
    .width(width)
    .height(Pixels(26.0))
    .toggle_class("on", Ui::params.map(move |p| get(p).value() == value))
    .disabled(locked)
    .on_over(hint(help));
}

fn link_button<'a>(cx: &'a mut Context, link: Link) -> Handle<'a, Button> {
    let locked = Ui::params.map(move |p| is_locked(p, Scope::Any));
    let on = Ui::params.map(move |p| p.link(link).value());
    Button::new(
        cx,
        move |cx| {
            let params = Ui::params.get(cx);
            if is_locked(&params, Scope::Any) {
                return;
            }
            toggle_link(cx, &params, link);
        },
        |cx| Label::new(cx, "LINK"),
    )
    .class("btn")
    .class("linkbtn")
    .width(Pixels(42.0))
    .height(Pixels(18.0))
    .top(Stretch(1.0))
    .bottom(Stretch(1.0))
    .toggle_class("on", on)
    .toggle_class("dim", Ui::params.map(move |p| is_locked(p, Scope::Any)))
    .disabled(locked)
    .on_over(hint("On: A and B change together. Off: each keeps its own settings."))
}

/// A drop-down list. The options are read when it opens.
fn menu(
    cx: &mut Context,
    width: f32,
    text: impl Lens<Target = String>,
    help: &'static str,
    scope: Scope,
    options: impl Fn(&CorruptParams) -> Vec<String> + 'static,
    pick: impl Fn(&mut EventContext, &CorruptParams, usize) + Copy + Send + Sync + 'static,
) {
    Dropdown::new(
        cx,
        move |cx| {
            HStack::new(cx, move |cx| {
                Label::new(cx, text).class("menutext").hoverable(false);
                Label::new(cx, "▾").class("menuarrow").hoverable(false);
            })
            .class("menubtn")
        },
        move |cx| {
            let params = Ui::params.get(cx);
            for (i, name) in options(&params).into_iter().enumerate() {
                Label::new(cx, &name).class("menuitem").on_press(move |cx| {
                    let params = Ui::params.get(cx);
                    if !is_locked(&params, scope) {
                        pick(cx, &params, i);
                    }
                    cx.emit(PopupEvent::Close);
                });
            }
        },
    )
    .width(Pixels(width))
    .height(Pixels(26.0))
    .disabled(Ui::params.map(move |p| is_locked(p, scope)))
    .on_over(hint(help));
}

/// A preset as it sounds in the chosen scale.
fn chord_names(scale: usize, chords: [u8; CHORDS]) -> String {
    chords.map(|d| chord_name(scale, d)).join(" - ")
}

/// Fills in the chords of a preset and switches the progression on.
fn choose_preset(cx: &mut EventContext, p: &SeqParams, i: usize) {
    set_param(cx, &p.preset, i as i32);
    for (chord, degree) in p.chords().into_iter().zip(PROGRESSIONS[i].2) {
        set_param(cx, chord, degree as i32);
    }
    set_param(cx, &p.progression, true);
}

fn all_linked(p: &CorruptParams) -> bool {
    p.link_freeze.value() && LINKS.iter().all(|l| p.link(*l).value())
}

/// One switch for every link, FREEZE included.
fn link_all_button(cx: &mut Context) {
    Button::new(
        cx,
        |cx| {
            let params = Ui::params.get(cx);
            if is_locked(&params, Scope::Any) {
                return;
            }
            let on = !all_linked(&params);
            for link in LINKS.into_iter().filter(|l| params.link(*l).value() != on) {
                toggle_link(cx, &params, link);
            }
            set_param(cx, &params.link_freeze, on);
        },
        |cx| Label::new(cx, "LINK ALL"),
    )
    .class("btn")
    .width(Pixels(76.0))
    .height(Pixels(26.0))
    .toggle_class("on", Ui::params.map(|p| all_linked(p)))
    .disabled(Ui::params.map(|p| is_locked(p, Scope::Any)))
    .on_over(hint("On: A and B share every setting, and FREEZE freezes both. Off: A and B are fully separate."));
}

fn freeze_link_button(cx: &mut Context) {
    let locked = Ui::params.map(|p| is_locked(p, Scope::Any));
    Button::new(
        cx,
        |cx| {
            let params = Ui::params.get(cx);
            if is_locked(&params, Scope::Any) {
                return;
            }
            let on = !params.link_freeze.value();
            set_param(cx, &params.link_freeze, on);
        },
        |cx| Label::new(cx, "LINK FREEZE"),
    )
    .class("btn")
    .class("linkbtn")
    .width(Pixels(86.0))
    .height(Pixels(18.0))
    .top(Stretch(1.0))
    .bottom(Stretch(1.0))
    .toggle_class("on", Ui::params.map(|p| p.link_freeze.value()))
    .toggle_class("off", Ui::params.map(|p| is_locked(p, Scope::Any)))
    .disabled(locked)
    .on_over(hint("On: freezing one sequence freezes the other too. Off: each is frozen alone."));
}

fn knob<P, F>(
    cx: &mut Context,
    get: F,
    name: &str,
    dial: f32,
    col_w: f32,
    big: bool,
    help: &'static str,
    scope: Scope,
    limit: Limit,
) where
    P: Param + 'static,
    F: Fn(&CorruptParams) -> &P + Copy + 'static,
{
    let base = ParamWidgetBase::new(cx, Ui::params, move |p| get(p));
    let value = ParamWidgetBase::make_lens(Ui::params, move |p| get(p), |param: &P| param.unmodulated_normalized_value());
    let text = ParamWidgetBase::make_lens(Ui::params, move |p| get(p), |param: &P| {
        param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
    });
    let params = Ui::params.get(cx);
    let locked = Ui::params.map(move |p| is_locked(p, scope));
    VStack::new(cx, |cx| {
        KnobDial::<P> { param_base: base, params, scope, limit, drag: None, scrolled: 0.0, _p: PhantomData }
            .build(cx, |_| {})
            .class("knob")
            .width(Stretch(1.0))
            .height(Pixels(dial))
            .bind(value, |mut h: Handle<KnobDial<P>>, _| h.needs_redraw());
        Label::new(cx, text).class("knob-value").class(if big { "big-value" } else { "kv" });
        Label::new(cx, name).class("knob-label").class(if big { "big-label" } else { "kl" });
    })
    .class("knob-col")
    .width(Pixels(col_w))
    .top(Stretch(1.0))
    .bottom(Stretch(1.0))
    .disabled(locked)
    .on_over(hint(help));
}

fn panel_corruption_notes(cx: &mut Context, edit: usize) {
    let q = edit;
    let corruption = Scope::Panel { edit, link: Link::Corrupt };
    let notes = Scope::Panel { edit, link: Link::Notes };
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "CORRUPTION").class("paneltitle");
                stretch(cx);
                link_button(cx, Link::Corrupt);
            })
            .class("pt");

            HStack::new(cx, |cx| {
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Corrupt).corrupt,
                    "CORRUPT",
                    66.0,
                    86.0,
                    true,
                    "How much this sequence rewrites itself. Scales the four chances. 0% holds the pattern.",
                    corruption,
                    Limit::None,
                );
                stretch(cx);
                let chances: [(fn(&CorruptParams, usize) -> &FloatParam, &'static str, &'static str); 4] = [
                    (|p, q| &p.source(q, Link::Corrupt).pitch, "PITCH", "Chance that a step gets a new note each cycle."),
                    (|p, q| &p.source(q, Link::Corrupt).gate, "GATE", "Chance that a step switches on or off each cycle."),
                    (|p, q| &p.source(q, Link::Corrupt).vel, "VELOCITY", "Chance that velocity changes each cycle, always within MIN and MAX."),
                    (|p, q| &p.source(q, Link::Corrupt).swing, "TIMING", "Chance that a step moves later or back each cycle."),
                ];
                for (i, (get, name, help)) in chances.into_iter().enumerate() {
                    knob(
                        cx,
                        move |p: &CorruptParams| get(p, q),
                        name,
                        46.0,
                        58.0,
                        false,
                        help,
                        corruption,
                        Limit::None,
                    );
                    if i + 1 < 4 {
                        stretch(cx);
                    }
                }
            })
            .class("panelbody")
            .col_between(Pixels(0.0));
        })
        .class("panel")
        .width(Pixels(528.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, corruption)));

        VStack::new(cx, |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "NOTES").class("paneltitle");
                stretch(cx);
                link_button(cx, Link::Notes);
            })
            .class("pt");

            HStack::new(cx, |cx| {
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Notes).density,
                    "DENSITY",
                    46.0,
                    58.0,
                    false,
                    "How many of the notes play. 100% plays the pattern as drawn.",
                    notes,
                    Limit::None,
                );
                stretch(cx);
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Notes).vel_min,
                    "VEL MIN",
                    46.0,
                    58.0,
                    false,
                    "Softest velocity.",
                    notes,
                    Limit::VelMin,
                );
                stretch(cx);
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Notes).vel_max,
                    "VEL MAX",
                    46.0,
                    58.0,
                    false,
                    "Loudest velocity.",
                    notes,
                    Limit::VelMax,
                );
                stretch(cx);
                notes_length_column(cx, q);
                let is_free = Ui::params.map(move |p| p.source(q, Link::Notes).len_sync.value() == 0);
                Binding::new(cx, is_free, move |cx, free| {
                    if free.get(cx) {
                        stretch(cx);
                        knob(
                            cx,
                            move |p: &CorruptParams| &p.source(q, Link::Notes).note_len,
                            "LENGTH",
                            46.0,
                            58.0,
                            false,
                            "Note length as a share of one step.",
                            notes,
                            Limit::None,
                        );
                    }
                });
                stretch(cx);
                notes_range_column(cx, q);
            })
            .class("panelbody")
            .col_between(Pixels(0.0));
        })
        .class("panel")
        .width(Stretch(1.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, notes)));
    })
    .class("panelrow");
}

fn notes_length_column(cx: &mut Context, q: usize) {
    let scope = Scope::Panel { edit: q, link: Link::Notes };
    let locked = Ui::params.map(move |p| is_locked(p, scope));
    VStack::new(cx, |cx| {
        Label::new(cx, "LENGTH").class("clabel").on_over(hint("FREE: percent of a step. SYNC: locked to tempo."));
        HStack::new(cx, |cx| {
            Button::new(
                cx,
                move |cx| {
                    let params = Ui::params.get(cx);
                    if is_locked(&params, scope) {
                        return;
                    }
                    let p = &params.source(q, Link::Notes).len_sync;
                    if p.value() != 0 {
                        set_param(cx, p, 0);
                    }
                },
                |cx| Label::new(cx, "FREE"),
            )
            .class("btn")
            .width(Pixels(46.0))
            .height(Pixels(26.0))
            .toggle_class("on", Ui::params.map(move |p| p.source(q, Link::Notes).len_sync.value() == 0))
            .disabled(locked)
            .on_over(hint("FREE: percent of a step. SYNC: locked to tempo."));
            Button::new(
                cx,
                move |cx| {
                    let params = Ui::params.get(cx);
                    if is_locked(&params, scope) {
                        return;
                    }
                    let p = &params.source(q, Link::Notes).len_sync;
                    if p.value() == 0 {
                        let sync = LENGTHS.iter().position(|l| l.0 == "1/16").unwrap_or(5) as i32;
                        set_param(cx, p, sync);
                    }
                },
                |cx| Label::new(cx, "SYNC"),
            )
            .class("btn")
            .width(Pixels(46.0))
            .height(Pixels(26.0))
            .toggle_class("on", Ui::params.map(move |p| p.source(q, Link::Notes).len_sync.value() > 0))
            .disabled(locked)
            .on_over(hint("FREE: percent of a step. SYNC: locked to tempo."));
        })
        .class("segrow");
        let is_sync = Ui::params.map(move |p| p.source(q, Link::Notes).len_sync.value() > 0);
        Binding::new(cx, is_sync, move |cx, sync| {
            if sync.get(cx) {
                menu(
                    cx,
                    94.0,
                    Ui::params.map(move |p| LENGTHS[p.source(q, Link::Notes).len_sync.value().clamp(1, LENGTHS.len() as i32 - 1) as usize].0.to_string()),
                    "Note length locked to tempo.",
                    scope,
                    |_| LENGTHS[1..].iter().map(|l| l.0.to_string()).collect(),
                    move |cx, p, i| set_param(cx, &p.source(q, Link::Notes).len_sync, i as i32 + 1),
                );
            }
        });
    })
    .class("col")
    .width(Pixels(94.0))
    .top(Stretch(1.0))
    .bottom(Stretch(1.0));
}

fn notes_range_column(cx: &mut Context, q: usize) {
    let scope = Scope::Panel { edit: q, link: Link::Notes };
    VStack::new(cx, |cx| {
        Label::new(cx, "RANDOM RANGE").class("clabel").on_over(hint("Octaves that new random notes are picked from."));
        HStack::new(cx, |cx| {
            for (i, name) in ["1", "2", "3", "4"].iter().enumerate() {
                int_choice_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Notes).octaves,
                    (i + 1) as i32,
                    name,
                    Units::Pixels(28.0),
                    "Octaves that new random notes are picked from.",
                    scope,
                );
            }
        })
        .class("segrow")
        .width(Pixels(118.0))
        .col_between(Pixels(2.0));
        Label::new(cx, "OCTAVES").class("clabel").on_over(hint("Octaves that new random notes are picked from."));
    })
    .class("col")
    .width(Pixels(118.0))
    .top(Stretch(1.0))
    .bottom(Stretch(1.0));
}

fn panel_env_art_overlap(cx: &mut Context, edit: usize) {
    let q = edit;
    let env = Scope::Panel { edit, link: Link::Env };
    let art = Scope::Panel { edit, link: Link::Art };
    let both = Scope::Both;
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "ENVELOPE").class("paneltitle2");
                bool_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Env).env,
                    "ON",
                    Units::Pixels(34.0),
                    "Sends volume as CC11. The synth must respond to it. Works with FREE and SYNC length.",
                    env,
                );
                stretch(cx);
                link_button(cx, Link::Env);
            })
            .class("pt2");
            HStack::new(cx, |cx| {
                let curve_params = Ui::params.map(move |p| {
                    let s = p.source(q, Link::Env);
                    (
                        s.attack.unmodulated_normalized_value(),
                        s.decay.unmodulated_normalized_value(),
                        s.sustain.value(),
                        s.release.unmodulated_normalized_value(),
                    )
                });
                EnvCurve { params: Ui::params.get(cx), edit: q }
                    .build(cx, |_| {})
                    .class("envcurve")
                    .width(Pixels(150.0))
                    .height(Pixels(56.0))
                    .top(Stretch(1.0))
                    .bottom(Stretch(1.0))
                    .bind(curve_params, |mut h: Handle<EnvCurve>, _| h.needs_redraw());
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Env).attack,
                    "ATTACK",
                    46.0,
                    58.0,
                    false,
                    "Time to full volume.",
                    env,
                    Limit::None,
                );
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Env).decay,
                    "DECAY",
                    46.0,
                    58.0,
                    false,
                    "Time to fall to the sustain level.",
                    env,
                    Limit::None,
                );
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Env).sustain,
                    "SUSTAIN",
                    46.0,
                    58.0,
                    false,
                    "Level while the note is held.",
                    env,
                    Limit::None,
                );
                knob(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Env).release,
                    "RELEASE",
                    46.0,
                    58.0,
                    false,
                    "Fade after the note.",
                    env,
                    Limit::None,
                );
            })
            .class("panelbody")
            .col_between(Pixels(4.0))
            .toggle_class("off", Ui::params.map(move |p| !p.source(q, Link::Env).env.value()));
        })
        .class("panel")
        .width(Pixels(430.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, env)));

        VStack::new(cx, |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "ARTICULATION").class("paneltitle2");
                stretch(cx);
                link_button(cx, Link::Art);
            })
            .class("pt2");
            HStack::new(cx, |cx| {
                VStack::new(cx, |cx| {
                    const HELP: [&str; 4] = [
                        "Notes play at their set length.",
                        "Notes are cut to half length.",
                        "Each note holds until just after the next one starts. Clearest on a mono synth.",
                        "Legato plus portamento (CC65, CC5). Needs a mono synth with glide; many need it switched on there.",
                    ];
                    for pair in [0usize, 2] {
                        HStack::new(cx, |cx| {
                            for i in pair..pair + 2 {
                                int_choice_button(
                                    cx,
                                    move |p: &CorruptParams| &p.source(q, Link::Art).articulation,
                                    i as i32,
                                    ARTICULATIONS[i].0,
                                    Units::Stretch(1.0),
                                    HELP[i],
                                    art,
                                );
                            }
                        })
                        .class("segrow")
                        .width(Stretch(1.0))
                        .col_between(Pixels(2.0));
                    }
                })
                .class("gridcol")
                .width(Stretch(1.0))
                .top(Stretch(1.0))
                .bottom(Stretch(1.0));
                // Only GLIDE has a time: the knob appears with it.
                Binding::new(cx, Ui::params.map(move |p| p.source(q, Link::Art).articulation.value() == 3), move |cx, gliding| {
                if !gliding.get(cx) {
                    return;
                }
                VStack::new(cx, |cx| {
                    knob(
                        cx,
                        move |p: &CorruptParams| &p.source(q, Link::Art).glide,
                        "GLIDE TIME",
                        46.0,
                        58.0,
                        false,
                        "Portamento time, CC5.",
                        art,
                        Limit::None,
                    );
                })
                .width(Pixels(58.0))
                .height(Auto)
                .top(Stretch(1.0))
                .bottom(Stretch(1.0));
                });
            })
            .class("panelbody")
            .col_between(Pixels(8.0));
        })
        .class("panel")
        .width(Pixels(325.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, art)));

        VStack::new(cx, |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "OVERLAP").class("paneltitle2");
                stretch(cx);
                Label::new(cx, "BOTH SEQUENCES").class("bothseq");
            })
            .class("pt2");
            HStack::new(cx, |cx| {
                VStack::new(cx, |cx| {
                    const HELP: [&str; 6] = [
                        "Both sequences play freely.",
                        "The chosen sequence mutes the other while its note plays.",
                        "If both hit together, neither plays.",
                        "The sequences take turns winning each clash.",
                        "The other sequence plays only in the gaps of the chosen one.",
                        "The clashing note moves to the next free step.",
                    ];
                    for pair in [0usize, 3] {
                        HStack::new(cx, |cx| {
                            for i in pair..pair + 3 {
                                int_choice_button(
                                    cx,
                                    |p: &CorruptParams| &p.overlap,
                                    i as i32,
                                    OVERLAPS[i].0,
                                    Units::Stretch(1.0),
                                    HELP[i],
                                    both,
                                );
                            }
                        })
                        .class("segrow")
                        .width(Stretch(1.0))
                        .col_between(Pixels(2.0));
                    }
                })
                .class("gridcol")
                .width(Stretch(1.0))
                .top(Stretch(1.0))
                .bottom(Stretch(1.0));
                let dim = Ui::params.map(|p| {
                    let i = p.overlap.value().clamp(0, OVERLAPS.len() as i32 - 1) as usize;
                    matches!(OVERLAPS[i].1, Overlap::Off | Overlap::Xor)
                });
                VStack::new(cx, |cx| {
                    Label::new(cx, "WINNER").class("clabel").on_over(hint("Which sequence wins a clash."));
                    HStack::new(cx, |cx| {
                        for (i, name) in ["A", "B"].iter().enumerate() {
                            int_choice_button(
                                cx,
                                |p: &CorruptParams| &p.winner,
                                i as i32,
                                name,
                                Units::Pixels(28.0),
                                "Which sequence wins a clash.",
                                both,
                            );
                        }
                    })
                    .class("segrow")
                    .col_between(Pixels(2.0));
                })
                .class("col")
                .width(Pixels(62.0))
                .top(Stretch(1.0))
                .bottom(Stretch(1.0))
                .toggle_class("off", dim);
            })
            .class("panelbody")
            .col_between(Pixels(8.0));
        })
        .class("panel")
        .width(Stretch(1.0))
        .toggle_class("off", Ui::params.map(move |p| is_locked(p, Scope::Both)));
    })
    .class("panelrow2");
}

fn pitch_row(cx: &mut Context, edit: usize) {
    let q = edit;
    let scope = Scope::Panel { edit, link: Link::Pitch };
    HStack::new(cx, |cx| {
        Label::new(cx, "SCALE").class("l").on_over(hint("Scale."));
        bool_button(
            cx,
            move |p: &CorruptParams| &p.source(q, Link::Pitch).quantize,
            "SNAP",
            Units::Pixels(46.0),
            "Moves every note to the nearest note of the scale.",
            scope,
        );
        HStack::new(cx, |cx| {
            for (i, (name, _)) in SCALES.iter().enumerate() {
                int_choice_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Pitch).scale,
                    i as i32,
                    name,
                    Units::Pixels(34.0),
                    "Scale.",
                    scope,
                );
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));
        Label::new(cx, "ROOT").class("l").on_over(hint("Root note."));
        HStack::new(cx, |cx| {
            for (i, name) in KEYS.iter().enumerate() {
                int_choice_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Pitch).key,
                    i as i32,
                    name,
                    Units::Pixels(26.0),
                    "Root note.",
                    scope,
                );
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));
        Label::new(cx, "OCTAVE").class("l").on_over(hint("Root octave. Moves the whole sequence."));
        HStack::new(cx, |cx| {
            for (i, name) in ["0", "1", "2", "3", "4", "5"].iter().enumerate() {
                int_choice_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Pitch).octave,
                    i as i32,
                    name,
                    Units::Pixels(18.0),
                    "Root octave. Moves the whole sequence.",
                    scope,
                );
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));
        stretch(cx);
        link_button(cx, Link::Pitch);
    })
    .class("row")
    .toggle_class("off", Ui::params.map(move |p| is_locked(p, scope)));
}

fn progression_row(cx: &mut Context, edit: usize) {
    let q = edit;
    let pitch = Scope::Panel { edit, link: Link::Pitch };
    let prog = Scope::Panel { edit, link: Link::Prog };
    HStack::new(cx, |cx| {
        Label::new(cx, "CLOCK").class("l").on_over(hint("Length of one step."));
        HStack::new(cx, |cx| {
            for idx in [0usize, 1, 4, 2, 3] {
                int_choice_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Pitch).clock,
                    idx as i32,
                    CLOCKS[idx].0,
                    Units::Pixels(32.0),
                    "Length of one step.",
                    pitch,
                );
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));
        Element::new(cx).class("vdiv").width(Pixels(1.0)).height(Pixels(26.0));
        Label::new(cx, "PROGRESSION").class("l").on_over(hint("Moves the pattern through chords of the scale."));
        bool_button(
            cx,
            move |p: &CorruptParams| &p.source(q, Link::Prog).progression,
            "ON",
            Units::Pixels(28.0),
            "Moves the pattern through chords of the scale.",
            prog,
        );

        const GENRES: [&str; 4] = ["TECHNO", "HOUSE", "DNB", "TRANCE"];
        let preset = move |p: &CorruptParams| p.source(q, Link::Prog).preset.value().clamp(0, PROGRESSIONS.len() as i32 - 1) as usize;
        let of_genre = |genre: &str| -> Vec<usize> { (0..PROGRESSIONS.len()).filter(|&i| PROGRESSIONS[i].0 == genre).collect() };
        menu(
            cx,
            88.0,
            Ui::params.map(move |p| PROGRESSIONS[preset(p)].0.to_string()),
            "Genre of the presets. Choosing one switches the progression on.",
            prog,
            |_| GENRES.map(str::to_string).to_vec(),
            move |cx, p, i| choose_preset(cx, p.source(q, Link::Prog), of_genre(GENRES[i])[0]),
        );
        menu(
            cx,
            148.0,
            Ui::params.map(move |p| {
                let chords = PROGRESSIONS[preset(p)].2;
                let same = p.source(q, Link::Prog).chords().map(|c| c.value() as u8) == chords;
                if same { chord_names(p.settings().seq[q].scale, chords) } else { "CUSTOM".to_string() }
            }),
            "Classic progressions of this genre. Change any chord on the right to make your own.",
            prog,
            move |p| of_genre(PROGRESSIONS[preset(p)].0).into_iter().map(|i| chord_names(p.settings().seq[q].scale, PROGRESSIONS[i].2)).collect(),
            move |cx, p, i| choose_preset(cx, p.source(q, Link::Prog), of_genre(PROGRESSIONS[preset(p)].0)[i]),
        );
        for n in 0..CHORDS {
            menu(
                cx,
                48.0,
                Ui::params.map(move |p| chord_name(p.settings().seq[q].scale, p.source(q, Link::Prog).chords()[n].value() as u8)),
                "This chord of the progression. Upper case is major, lower case minor.",
                prog,
                move |p| (0..7).map(|d| chord_name(p.settings().seq[q].scale, d)).collect(),
                move |cx, p, i| {
                    let source = p.source(q, Link::Prog);
                    set_param(cx, source.chords()[n], i as i32);
                    set_param(cx, &source.progression, true);
                },
            );
        }

        Label::new(cx, "BARS").class("l").on_over(hint("Bars per chord."));
        HStack::new(cx, |cx| {
            for (i, name) in ["1", "2", "4"].iter().enumerate() {
                int_choice_button(
                    cx,
                    move |p: &CorruptParams| &p.source(q, Link::Prog).chord_bars,
                    i as i32,
                    name,
                    Units::Pixels(24.0),
                    "Bars per chord.",
                    prog,
                );
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));

        Label::new(cx, "EVOLVE").class("l").on_over(hint("Chance that a chord is swapped for a related one each time round."));
        let evolve_label = Ui::params.map(move |p| {
            let ev = &p.source(q, Link::Prog).evolve;
            ev.normalized_value_to_string(ev.unmodulated_normalized_value(), true)
        });
        HStack::new(cx, |cx| {
            for delta in [-1, 1] {
                let locked = Ui::params.map(move |p| is_locked(p, prog));
                Button::new(
                    cx,
                    move |cx| {
                        let params = Ui::params.get(cx);
                        if is_locked(&params, prog) {
                            return;
                        }
                        let p = &params.source(q, Link::Prog).evolve;
                        let cur = p.value();
                        let steps = (cur * 20.0).round() as i32;
                        let next = (steps + delta).clamp(0, 20) as f32 / 20.0;
                        if next != cur {
                            set_param(cx, p, next);
                        }
                    },
                    move |cx| Label::new(cx, if delta < 0 { "-" } else { "+" }),
                )
                .class("btn")
                .width(Pixels(20.0))
                .height(Pixels(26.0))
                .disabled(locked)
                .on_over(hint("Chance that a chord is swapped for a related one each time round."));
                if delta < 0 {
                    Label::new(cx, evolve_label).class("val").on_over(hint("Chance that a chord is swapped for a related one each time round."));
                }
            }
        })
        .class("pm")
        .width(Pixels(74.0))
        .height(Pixels(26.0))
        .on_over(hint("Chance that a chord is swapped for a related one each time round."));

        stretch(cx);
        link_button(cx, Link::Prog);
    })
    .class("row")
    .col_between(Pixels(4.0))
    .toggle_class("off", Ui::params.map(move |p| {
        is_locked(p, Scope::Panel { edit: q, link: Link::Pitch }) || is_locked(p, prog)
    }));
}

fn freeze_row(cx: &mut Context) {
    let any_scope = Scope::Any;
    HStack::new(cx, |cx| {
        Label::new(cx, "FREEZE LENGTH").class("l").on_over(hint("Bars to loop, and bars in the dragged clip."));
        let seg_locked = Ui::params.map(move |p| is_locked(p, any_scope));
        HStack::new(cx, |cx| {
            for (i, name) in ["1", "2", "4", "8"].iter().enumerate() {
                int_choice_button(
                    cx,
                    |p: &CorruptParams| &p.freeze_bars,
                    i as i32,
                    name,
                    Units::Pixels(30.0),
                    "Bars to loop, and bars in the dragged clip.",
                    any_scope,
                );
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0))
        .toggle_class("off", seg_locked)
        .on_over(hint("Bars to loop, and bars in the dragged clip."));
        Label::new(cx, "BARS").class("l").on_over(hint("Bars to loop, and bars in the dragged clip."));
        freeze_link_button(cx);
        stretch(cx);
        Label::new(cx, if crate::drag::SUPPORTED { "DRAG MIDI TO DAW" } else { "EXPORT MIDI" })
            .class("l")
            .on_over(hint("Drag into the DAW as a MIDI clip. If nothing is frozen, it takes the last bars played."));
        for (seqs, label, width) in [
            ([true, false], ":: SEQ A", 78.0),
            ([false, true], ":: SEQ B", 78.0),
            ([true, true], ":: BOTH", 68.0),
        ] {
            tile(cx, seqs, label, width);
        }
        Button::new(cx, |cx| cx.emit(UiEvent::ToggleCc), |cx| Label::new(cx, "INCLUDE CC"))
            .class("btn")
            .width(Pixels(92.0))
            .height(Pixels(26.0))
            .toggle_class("on", Ui::include_cc)
            .on_over(hint("Adds envelope and glide data to the clip."));
    })
    .class("row");
}

fn tile(cx: &mut Context, seqs: [bool; 2], label: &'static str, width: f32) {
    ZStack::new(cx, |cx| {
        MidiTile {
            params: Ui::params.get(cx),
            shared: Ui::shared.get(cx),
            seqs,
            armed: None,
            fired: false,
        }
        .build(cx, |_| {})
        .class("miditile")
        .width(Stretch(1.0))
        .height(Stretch(1.0))
        .on_over(hint("Drag into the DAW as a MIDI clip. If nothing is frozen, it takes the last bars played."));
        Label::new(cx, label).class("miditile-label").hoverable(false);
    })
    .class("tile")
    .width(Pixels(width))
    .height(Pixels(26.0))
    .on_over(hint("Drag into the DAW as a MIDI clip. If nothing is frozen, it takes the last bars played."));
}

struct MidiTile {
    params: Arc<CorruptParams>,
    shared: Arc<Shared>,
    seqs: [bool; 2],
    armed: Option<(f32, f32)>,
    fired: bool,
}

impl View for MidiTile {
    fn element(&self) -> Option<&'static str> {
        Some("midi-tile")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, meta| match *e {
            WindowEvent::MouseDown(MouseButton::Left) => {
                if crate::drag::SUPPORTED {
                    self.armed = Some((cx.mouse().cursorx, cx.mouse().cursory));
                    self.fired = false;
                    cx.capture();
                } else {
                    export_now(cx, &self.params, &self.shared, self.seqs);
                }
                meta.consume();
            }
            WindowEvent::MouseMove(x, y) => {
                if !crate::drag::SUPPORTED || self.fired {
                    return;
                }
                let Some((sx, sy)) = self.armed else { return };
                if (x - sx).abs() >= 4.0 || (y - sy).abs() >= 4.0 {
                    self.armed = None;
                    self.fired = true;
                    let with_cc = Ui::include_cc.get(cx);
                    let result = crate::export_clip(&self.params, &self.shared, self.seqs, with_cc);
                    cx.release();
                    match result {
                        Ok(path) => {
                            if let Err(e) = crate::drag::start(&path, self.shared.parent.load(Relaxed)) {
                                cx.emit(UiEvent::Say(e.to_string()));
                            } else {
                                cx.emit(UiEvent::Say("Dragging the MIDI clip. Drop it on a MIDI track.".to_string()));
                            }
                        }
                        Err(e) => cx.emit(UiEvent::Say(e)),
                    }
                    meta.consume();
                }
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if self.armed.take().is_some() {
                    cx.release();
                }
                self.fired = false;
                meta.consume();
            }
            _ => {}
        });
    }
}

fn export_now(cx: &mut EventContext, params: &CorruptParams, shared: &Shared, seqs: [bool; 2]) {
    let with_cc = Ui::include_cc.get(cx);
    match crate::export_clip(params, shared, seqs, with_cc) {
        Ok(path) => cx.emit(UiEvent::Say(format!("Exported MIDI to {}.", path.display()))),
        Err(e) => cx.emit(UiEvent::Say(e)),
    }
}

fn buffers(cx: &mut Context) {
    HStack::new(cx, |cx| {
        Label::new(cx, "PATTERNS").class("buflabel");
        HStack::new(cx, |cx| {
            for i in 0..SLOTS {
                let label = ["1", "2", "3", "4", "5", "6", "7", "8"][i];
                let press = move |cx: &mut EventContext| {
                    let store = cx.modifiers().contains(Modifiers::SHIFT);
                    cx.emit(if store { UiEvent::StoreSlot(i) } else { UiEvent::SelectSlot(i) });
                };
                Button::new(cx, press, move |cx| Label::new(cx, label))
                    .class("slot")
                    .width(Pixels(30.0))
                    .height(Pixels(26.0))
                    .toggle_class("filled", Ui::params.map(move |p| p.slots.lock().unwrap_or_else(|e| e.into_inner())[i].is_some()))
                    .toggle_class("sel", Ui::active_slot.map(move |a| *a == i))
                    .on_over(hint("Click recalls this slot. Shift+click saves into it."));
            }
        })
        .class("segrow")
        .col_between(Pixels(2.0));
        action(cx, "SAVE", 44.0, || UiEvent::Save, "Saves both sequences and all their settings.");
        action(cx, "CLEAR", 48.0, || UiEvent::Clear, "Empties the slot. Press again to restore it.");
        stretch(cx);
        action(cx, "RANDOM", 58.0, || UiEvent::Random, "Rolls a new pattern. Locked steps stay.");
        action(cx, "UNDO", 46.0, || UiEvent::Undo, "Brings back the previous steps.")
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

/// Note name using Ableton's convention where MIDI 60 is C3.
fn note_name(params: &CorruptParams, seq: usize, idx: usize) -> String {
    let s = params.settings().seq[seq];
    let pitch = s.note(params.pattern.get(seq, idx).pitch, 0);
    format!("{}{}", KEYS[(pitch % 12) as usize], pitch as i32 / 12 - 2)
}

#[derive(Clone, PartialEq)]
struct CellSnap {
    step: Step,
    in_range: bool,
    playing: bool,
    plays: bool,
    frozen: bool,
}

impl Data for CellSnap {
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

fn cell_snap(params: &CorruptParams, shared: &Shared, seq: usize, idx: usize) -> CellSnap {
    let s = params.settings();
    let step = params.pattern.get(seq, idx);
    CellSnap {
        step,
        in_range: idx < s.seq[seq].len,
        playing: shared.playhead[seq].load(Relaxed) == idx as i32,
        plays: step.gate && s.seq[seq].plays(&params.pattern, seq, idx),
        frozen: s.seq[seq].frozen,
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
        if is_locked(&self.params, Scope::Seq(self.seq)) {
            if self.drag.take().is_some() {
                cx.release();
            }
            return;
        }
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
                    let s = self.params.settings().seq[self.seq];
                    let scale = if s.quantize { SCALES[s.scale].1 } else { SCALES[SCALES.len() - 1].1 };
                    let pitch = if delta == 0 { d.start.pitch } else { shift_pitch(s.snap(d.start.pitch), delta, s.key, scale) };
                    self.params.pattern.update(self.seq, self.idx, |st| st.pitch = pitch);
                }
            }
            WindowEvent::MouseUp(MouseButton::Left) if self.drag.is_some() => {
                let Some(d) = self.drag.take() else { return };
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
        let s = self.params.settings().seq[self.seq];
        let in_range = self.idx < s.len;
        let st = self.params.pattern.get(self.seq, self.idx);
        let plays = st.gate && s.plays(&self.params.pattern, self.seq, self.idx);
        let playing = self.shared.playhead[self.seq].load(Relaxed) == self.idx as i32;

        let (fr, fg, fb) = if !in_range {
            if st.gate { (0x8a, 0x8a, 0x8a) } else { (0x0d, 0x0d, 0x0d) }
        } else if st.gate {
            if plays { (0xd8, 0xd8, 0xd8) } else { (0x6e, 0x6e, 0x6e) }
        } else {
            (0x14, 0x14, 0x14)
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

        // Playhead outline or default hairline border; frozen cells get a white border.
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
            let (br, bg, bb) = if s.frozen { (0xff, 0xff, 0xff) } else if in_range { (0x38, 0x38, 0x38) } else { (0x22, 0x22, 0x22) };
            let mut paint = vg::Paint::color(vg::Color::rgb(br, bg, bb));
            paint.set_line_width(if s.frozen { 1.5 } else { 1.0 });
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

struct EnvCurve {
    params: Arc<CorruptParams>,
    edit: usize,
}

impl View for EnvCurve {
    fn element(&self) -> Option<&'static str> {
        Some("envcurve")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        let s = self.params.source(self.edit, Link::Env);
        let op = cx.opacity().clamp(0.0, 1.0) as f32;
        let a = s.attack.unmodulated_normalized_value().clamp(0.0, 1.0) as f32;
        let d = s.decay.unmodulated_normalized_value().clamp(0.0, 1.0) as f32;
        let hold = s.sustain.value().clamp(0.0, 1.0) as f32;
        let r = s.release.unmodulated_normalized_value().clamp(0.0, 1.0) as f32;

        let mut bg = vg::Path::new();
        bg.rect(b.x, b.y, b.w, b.h);
        canvas.fill_path(&bg, &vg::Paint::color(vg::Color::rgba(0x11, 0x11, 0x11, (255.0 * op) as u8)));

        let w = b.w;
        let h = b.h;
        let top = b.y + 3.0;
        let bottom = b.y + h - 3.0;
        let avail = ((w - 12.0 - 30.0) / 3.0).max(1.0);
        let x1 = b.x + 4.0 + a * avail;
        let x2 = x1 + 4.0 + d * avail;
        let x3 = x2 + 30.0;
        let x4 = (x3 + 4.0 + r * avail).min(b.x + w - 3.0);
        let y = bottom - (h - 6.0) * hold;

        let mut path = vg::Path::new();
        path.move_to(b.x + 2.0, bottom);
        path.line_to(x1, top);
        path.line_to(x2, y);
        path.line_to(x3, y);
        path.line_to(x4, bottom);
        path.close();
        canvas.fill_path(&path, &vg::Paint::color(vg::Color::rgba(0xff, 0xff, 0xff, (0x22 as f32 * op) as u8)));
        let mut paint = vg::Paint::color(vg::Color::rgba(0xe8, 0xe8, 0xe8, (255.0 * op) as u8));
        paint.set_line_width(2.0);
        canvas.stroke_path(&path, &paint);
    }
}

struct KnobDial<P: Param> {
    param_base: ParamWidgetBase,
    params: Arc<CorruptParams>,
    scope: Scope,
    limit: Limit,
    drag: Option<(f32, f32)>,
    scrolled: f32,
    _p: PhantomData<P>,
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

impl<P: Param + 'static> KnobDial<P> {
    fn clamp_value(&self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        match self.limit {
            Limit::None => v,
            Limit::VelMin | Limit::VelMax => {
                let q = match self.scope {
                    Scope::Panel { edit, .. } => edit,
                    Scope::Seq(q) => q,
                    _ => 0,
                };
                let notes = self.params.source(q, Link::Notes);
                let (other, too_far) = match self.limit {
                    Limit::VelMin => (notes.vel_max.value(), self.param_base.preview_plain(v) > notes.vel_max.value() as f32),
                    Limit::VelMax => (notes.vel_min.value(), self.param_base.preview_plain(v) < notes.vel_min.value() as f32),
                    Limit::None => (0, false),
                };
                if too_far {
                    self.param_base.preview_normalized(other as f32)
                } else {
                    v
                }
            }
        }
    }
}

impl<P: Param + 'static> View for KnobDial<P> {
    fn element(&self) -> Option<&'static str> {
        Some("knob")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        if is_locked(&self.params, self.scope) {
            if self.drag.take().is_some() {
                self.param_base.end_set_parameter(cx);
                cx.release();
            }
            return;
        }
        event.map(|e, meta| match *e {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.param_base.begin_set_parameter(cx);
                self.drag = Some((cx.mouse().cursory, self.param_base.unmodulated_normalized_value()));
                cx.capture();
                meta.consume();
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                // The press already opened a drag; restart it from the default or the next move would undo this.
                let default = self.clamp_value(self.param_base.default_normalized_value());
                let own_gesture = self.drag.is_none();
                if own_gesture {
                    self.param_base.begin_set_parameter(cx);
                }
                self.param_base.set_normalized_value(cx, default);
                if own_gesture {
                    self.param_base.end_set_parameter(cx);
                }
                self.drag = self.drag.map(|_| (cx.mouse().cursory, default));
                cx.needs_redraw();
                meta.consume();
            }
            WindowEvent::MouseMove(_, y) => {
                let Some((last_y, last)) = self.drag else { return };
                let sens = if cx.modifiers().contains(Modifiers::SHIFT) { 0.001 } else { 0.005 };
                let v = self.clamp_value(last + (last_y - y) * sens);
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
                        cur = self.clamp_value((cur + step).min(1.0));
                        self.param_base.set_normalized_value(cx, cur);
                        self.scrolled -= 1.0;
                    }
                    while self.scrolled <= -1.0 {
                        cur = self.clamp_value((cur - step).max(0.0));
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

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        let (mx, my) = (b.x + b.w * 0.5, b.y + b.h * 0.5);
        let size = b.w.min(b.h);
        let outer = (size * 0.5 - 4.0).max(6.0);
        let ring_r = (outer - 1.5).max(2.0);
        let val = self.param_base.unmodulated_normalized_value().clamp(0.0, 1.0);
        let start = 3.0 * std::f32::consts::FRAC_PI_4;
        let sweep = 1.5 * std::f32::consts::PI;
        let op = cx.opacity().clamp(0.0, 1.0);

        let mut disc = vg::Path::new();
        disc.circle(mx, my, (outer - 2.5).max(2.0));
        canvas.fill_path(&disc, &vg::Paint::color(vg::Color::rgba(0x11, 0x11, 0x11, (255.0 * op) as u8)));

        let mut track_paint = vg::Paint::color(vg::Color::rgba(0x55, 0x55, 0x55, (255.0 * op) as u8));
        track_paint.set_line_width(3.0);
        canvas.stroke_path(&arc_path(mx, my, ring_r, start, start + sweep), &track_paint);

        if val > 0.002 {
            let mut fill_paint = vg::Paint::color(vg::Color::rgba(0xe8, 0xe8, 0xe8, (255.0 * op) as u8));
            fill_paint.set_line_width(3.0);
            canvas.stroke_path(&arc_path(mx, my, ring_r, start, start + sweep * val), &fill_paint);
        }

        let a = start + sweep * val;
        let dot_r = (outer * 0.60).max(3.0);
        let mut dot = vg::Path::new();
        dot.circle(mx + dot_r * a.cos(), my + dot_r * a.sin(), 3.5);
        canvas.fill_path(&dot, &vg::Paint::color(vg::Color::rgba(0xf6, 0xf6, 0xf6, (255.0 * op) as u8)));
    }
}
