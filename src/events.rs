use crate::layers::graph::{EditorEvent, IntoEditorEvent};
use crate::systems::{input::InputEvent, render::RenderEvent, update::UpdateEvent};

pub enum SystemEvent {
    Input(InputEvent),
    Render(RenderEvent),
    Update,
}

impl From<InputEvent> for SystemEvent {
    fn from(event: InputEvent) -> Self {
        Self::Input(event)
    }
}

impl From<RenderEvent> for SystemEvent {
    fn from(event: RenderEvent) -> Self {
        Self::Render(event)
    }
}

impl From<UpdateEvent> for SystemEvent {
    fn from(_event: UpdateEvent) -> Self {
        Self::Update
    }
}

impl IntoEditorEvent<RenderEvent> for SystemEvent {
    fn into<'e>(&'e self) -> EditorEvent<'e, RenderEvent> {
        match self {
            SystemEvent::Input(event) => EditorEvent::Input(event),
            SystemEvent::Render(event) => EditorEvent::Render(event),
            SystemEvent::Update => EditorEvent::Update,
        }
    }
}
