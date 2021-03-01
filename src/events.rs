use crate::layers::graph::{
    EditorEvent, InputAction, InputEvent as GraphInput, IntoEditorEvent, Modifiers,
};
use crate::systems::{
    input::{InputEvent, KeyCode, Modifiers as InputModifiers, MouseButton},
    render::RenderEvent,
    update::UpdateEvent,
};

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
            SystemEvent::Input(event) => EditorEvent::Input({
                use InputEvent::*;
                match event {
                    Resize { width, height } => GraphInput::Resize(*width as f32, *height as f32),
                    Key {
                        keycode,
                        down,
                        modifiers,
                    } => {
                        use KeyCode::*;
                        if let Some(action) = if *down {
                            if let Some(action) = match keycode {
                                Escape => Some(InputAction::Escape),
                                Left => Some(InputAction::Left(modifiers.ctrl)),
                                Right => Some(InputAction::Right(modifiers.ctrl)),
                                Up => Some(InputAction::Up),
                                Down => Some(InputAction::Down),
                                PageUp => Some(InputAction::PageUp),
                                PageDown => Some(InputAction::PageDown),
                                Home => Some(InputAction::Home(modifiers.ctrl)),
                                End => Some(InputAction::End(modifiers.ctrl)),
                                Tab => Some(InputAction::Cycle(modifiers.ctrl)),
                                Add => {
                                    if modifiers.ctrl {
                                        Some(InputAction::Add)
                                    } else {
                                        return EditorEvent::Ignored;
                                    }
                                }
                                Delete => {
                                    if modifiers.alt {
                                        Some(InputAction::Delete)
                                    } else {
                                        return EditorEvent::Ignored;
                                    }
                                }
                                _ => None,
                            } {
                                Some(action)
                            } else if let Some(action) = if modifiers.ctrl {
                                match keycode {
                                    S => Some(InputAction::SaveNet(modifiers.shift)),
                                    O => Some(InputAction::OpenNet(!modifiers.shift)),
                                    G => Some(InputAction::ToggleSnapping),
                                    E => Some(InputAction::ToggleEditor),
                                    F => Some(InputAction::Search),
                                    N => Some(InputAction::New),
                                    P => Some(InputAction::ToggleSimulation),
                                    A => Some(InputAction::AddState),
                                    C => Some(InputAction::Copy),
                                    X => Some(InputAction::Cut),
                                    V => Some(InputAction::Paste),
                                    Key1 => Some(InputAction::DefaultMode),
                                    Key2 => Some(InputAction::StateMode),
                                    Key3 => Some(InputAction::ActionMode),
                                    _ => None,
                                }
                            } else {
                                None
                            } {
                                Some(action)
                            } else if let Some(action) = if modifiers.alt {
                                match keycode {
                                    S => Some(InputAction::SaveState(modifiers.shift)),
                                    O => Some(InputAction::OpenState),
                                    _ => None,
                                }
                            } else {
                                None
                            } {
                                Some(action)
                            } else {
                                None
                            }
                        } else {
                            None
                        } {
                            GraphInput::Action(action)
                        } else {
                            let InputModifiers {
                                mut shift,
                                mut ctrl,
                                mut alt,
                                ..
                            } = modifiers;
                            match keycode {
                                LControl | RControl => ctrl = *down,
                                LShift | RShift => shift = *down,
                                LAlt | RAlt => alt = *down,
                                _ => (),
                            }

                            GraphInput::Modifiers(Modifiers { shift, ctrl, alt })
                        }
                    }
                    MouseClick {
                        button,
                        modifiers: _,
                        down,
                    } => {
                        let down = *down;
                        let primary = match button {
                            MouseButton::Left => true,
                            MouseButton::Right => false,
                            _ => return EditorEvent::Ignored,
                        };

                        GraphInput::Select { primary, down }
                    }
                    MouseMove { x, y } => GraphInput::Cursor(*x, *y),
                    MouseWheel(val) => GraphInput::Zoom(*val),
                    TextInput(c) => GraphInput::Text(*c),
                    File { .. } => return EditorEvent::Ignored,
                    Quit => GraphInput::Quit,
                }
            }),
            SystemEvent::Render(event) => EditorEvent::Render(event),
            SystemEvent::Update => EditorEvent::Update,
        }
    }
}
