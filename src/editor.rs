use crate::{CorruptParams, Shared};
use nih_plug::prelude::Editor;
use nih_plug_vizia::{create_vizia_editor, ViziaState, ViziaTheming};
use std::sync::Arc;

pub fn default_state() -> Arc<ViziaState> {
    ViziaState::new(|| (820, 530))
}

pub fn create(params: Arc<CorruptParams>, _shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    create_vizia_editor(params.editor_state.clone(), ViziaTheming::Custom, move |_cx, _| {})
}
