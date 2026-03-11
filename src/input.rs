use crate::renderer::{NetRenderer, RenderFlow};

use bool_utils::BoolUtils;
use femtovg::{Renderer, renderer::WGPURenderer};
use ga2::Vector;
use gapp_winit::{Present, WindowData, WindowInput, Windows};
use inner_space::distance;
use pn_editor_core::{
    ActionButton, CursorBoundary, Editor, FireDirection, LineDirection, LineScope, ViewMode,
};
use text_editing::Direction;
use winit::{
    event::{ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent},
    event_loop::EventLoopWindowTarget,
    keyboard::{Key, NamedKey},
    window::WindowId,
};

#[derive(Default)]
struct TouchInfo {
    main: Option<u64>,
    zoomer: Option<u64>,
    distance: f32,
}

#[derive(Default)]
struct Modifiers(u8);

impl Modifiers {
    fn new(shift: bool, ctrl: bool, alt: bool) -> Self {
        let mut inner = 0;

        if shift {
            inner |= Self::SHIFT;
        }
        if ctrl {
            inner |= Self::CTRL;
        }
        if alt {
            inner |= Self::ALT;
        }

        Self(inner)
    }

    const SHIFT: u8 = 0b001;
    const CTRL: u8 = 0b010;
    const ALT: u8 = 0b100;

    fn shift(&self) -> bool {
        self.0 & Self::SHIFT > 0
    }

    fn ctrl(&self) -> bool {
        self.0 & Self::CTRL > 0
    }

    fn alt(&self) -> bool {
        self.0 & Self::ALT > 0
    }
}

pub struct Context {
    modifiers: Modifiers,
    touch: TouchInfo,
    cursor: Vector<f32>,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            modifiers: Modifiers::default(),
            touch: TouchInfo::default(),
            cursor: Vector::new(0.0, 0.0),
        }
    }
}

impl Present<NetRenderer<WGPURenderer>> for Editor {
    fn present(&self, renderer: &mut NetRenderer<WGPURenderer>, window_data: &WindowData) {
        let Ok(frame) = window_data.surface.get_current_texture() else {
            eprintln!("Unable to get next texture from swapchain");
            return;
        };

        let commands = renderer.canvas.flush_to_surface(&frame.texture);

        window_data.queue.submit(Some(commands));

        frame.present();
    }
}

impl<R: Renderer> WindowInput<Context, NetRenderer<R>> for Editor {
    fn input<T>(
        &mut self,
        _window_id: WindowId,
        event: &WindowEvent,
        event_loop: &EventLoopWindowTarget<T>,
        context: &mut Context,
        windows: &mut Windows<NetRenderer<R>>,
    ) {
        let Some((_, (_, renderer))) = windows.iter_mut().next() else {
            return;
        };

        match event {
            &WindowEvent::ModifiersChanged(modifiers) => {
                let shift = modifiers.state().shift_key();
                let ctrl = modifiers.state().control_key();
                let alt = modifiers.state().alt_key();
                context.modifiers = Modifiers::new(shift, ctrl, alt);
            }

            WindowEvent::Resized(physical_size) => {
                let [w, h] = [physical_size.width, physical_size.height];
                renderer.canvas.set_size(w, h, 1.0);
                self.resize(w, h);
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.set_cursor(position.x as f32, position.y as f32);
            }

            &WindowEvent::MouseWheel {
                delta: winit::event::MouseScrollDelta::LineDelta(x, y),
                ..
            } => {
                if context.modifiers.ctrl() {
                    self.zoom((y / -0x10 as f32).exp2())
                } else {
                    self.offset(if context.modifiers.shift() {
                        [-y * 0x40 as f32, x * 0x40 as f32]
                    } else {
                        [x * 0x40 as f32, y * 0x40 as f32]
                    })
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                use MouseButton::*;
                let primary = match button {
                    Left => true,
                    Right => false,
                    _ => return,
                };
                use ElementState::*;
                match state {
                    Pressed => {
                        let ctrl = context.modifiers.ctrl();
                        let alt = context.modifiers.alt();
                        if alt && !ctrl {
                            let dir =
                                primary.select(FireDirection::Forward, FireDirection::Backward);
                            self.fire_node(dir);
                        } else {
                            let button = primary.select(ActionButton::Move, ActionButton::Special);
                            self.grab(button, !context.modifiers.shift(), ctrl, alt);
                        }
                    }
                    Released => self.release(
                        primary.select(ActionButton::Move, ActionButton::Special),
                        context.modifiers.ctrl(),
                        !context.modifiers.shift(),
                        !context.modifiers.alt(),
                    ),
                }
            }
            &WindowEvent::Touch(Touch {
                phase,
                location,
                id,
                ..
            }) => {
                let location = Vector::new(location.x as f32, location.y as f32);
                if let Some(current) = context.touch.main {
                    if current == id {
                        context.cursor = location;
                        self.set_cursor(location.x, location.y);

                        if phase == TouchPhase::Ended {
                            self.release(
                                ActionButton::Move,
                                context.modifiers.ctrl(),
                                !context.modifiers.shift(),
                                !context.modifiers.alt(),
                            );
                            context.touch.main = None;
                        }
                    }
                } else if phase == TouchPhase::Started {
                    let ctrl = context.modifiers.ctrl();
                    let alt = context.modifiers.alt();
                    if alt && !ctrl {
                        self.fire_node(FireDirection::Forward);
                    } else {
                        self.grab(ActionButton::Move, !context.modifiers.shift(), ctrl, alt);
                    }
                    context.cursor = location;
                    self.set_cursor(location.x, location.y);
                    context.touch.main = Some(id);
                }

                let dis = distance(location, context.cursor);

                if dis == 0.0 {
                    return;
                }

                let Some(zoomer) = context.touch.zoomer else {
                    if phase == TouchPhase::Started {
                        context.touch.distance = dis;
                        context.touch.zoomer = Some(id);
                    }

                    return;
                };

                if zoomer == id {
                    self.zoom(context.touch.distance / dis);
                    context.touch.distance = dis;

                    if phase == TouchPhase::Ended {
                        context.touch.zoomer = None;
                    }
                }
            }

            WindowEvent::KeyboardInput {
                event: KeyEvent {
                    logical_key, state, ..
                },
                ..
            } => {
                if *state != ElementState::Pressed {
                    return;
                }

                if !context.modifiers.ctrl()
                    && !context.modifiers.alt()
                    && let Key::Character(key) = logical_key
                {
                    for c in key.chars() {
                        self.text_input(c, false);
                    }

                    return;
                }

                if let Key::Named(named_key) = logical_key {
                    use NamedKey::*;
                    match named_key {
                        Escape => self.escape(),
                        Enter => self.finish(!context.modifiers.shift(), context.modifiers.ctrl()),
                        ArrowLeft => {
                            self.move_text_cursor(Direction::Backward, context.modifiers.ctrl())
                        }
                        ArrowRight => {
                            self.move_text_cursor(Direction::Forward, context.modifiers.ctrl())
                        }
                        ArrowUp => self.move_line(LineDirection::Up),
                        ArrowDown => self.move_line(LineDirection::Down),
                        PageUp => self.move_page(LineDirection::Up),
                        PageDown => self.move_page(LineDirection::Down),
                        Home => self.move_text_cursor_border(
                            CursorBoundary::Start,
                            context
                                .modifiers
                                .ctrl()
                                .select(LineScope::AllLines, LineScope::CurrentLine),
                        ),
                        End => self.move_text_cursor_border(
                            CursorBoundary::End,
                            context
                                .modifiers
                                .ctrl()
                                .select(LineScope::AllLines, LineScope::CurrentLine),
                        ),
                        Tab => self.cycle(context.modifiers.ctrl()),
                        Delete if context.modifiers.alt() => self.remove_nodes(),
                        Backspace => self.text_input('\x08', context.modifiers.ctrl()),
                        Delete => self.text_input('\x7F', context.modifiers.ctrl()),
                        Space => self.text_input(' ', false),
                        _ => (),
                    }
                }

                if let Key::Character(key) = logical_key {
                    let key = key.to_ascii_uppercase();

                    if context.modifiers.ctrl() {
                        match key.as_ref() {
                            "+" => self.start_nodes(),
                            "S" => self.save(context.modifiers.shift()),
                            "O" => self.load(!context.modifiers.shift(), context.modifiers.alt()),
                            "E" => self.export_multilinear(context.modifiers.shift()),
                            "B" => self.toggle_snapping(),
                            "W" => self.toggle_editor(),
                            "F" => self.start_search_mode(),
                            "N" => self.load_new(context.modifiers.alt()),
                            "P" => self.switch_mode(context.modifiers.alt()),
                            "A" => self.add_state(),
                            "C" => self.copy_selected(),
                            "X" => self.cut_selected(),
                            "V" => self.paste(!context.modifiers.shift()),
                            "G" => self.group_nodes(!context.modifiers.shift()),
                            "D" => self.add_aspect(context.modifiers.shift()),
                            "L" => self
                                .refresh_layout(context.modifiers.shift(), context.modifiers.alt()),
                            "K" => self.swap_place_positions(),
                            "Q" => {
                                if context.modifiers.alt() || self.ensure_saved(false) {
                                    event_loop.exit();
                                }
                            }
                            "1" => self.set_view_mode(ViewMode::Default),
                            "2" => self.set_view_mode(ViewMode::State),
                            "3" => self.set_view_mode(ViewMode::Actions),
                            "H" => renderer.toggle_help(),
                            _ => (),
                        }

                        return;
                    }

                    if context.modifiers.alt() {
                        match key.as_ref() {
                            "S" => self.save_progress(context.modifiers.shift()),
                            "O" => self.load_progress(),
                            "G" => self.ungroup_nodes(context.modifiers.shift()),
                            "D" => self.remove_aspect(),
                            "1" => renderer.set_flow(RenderFlow::OmniDirectional),
                            "2" => renderer.set_flow(RenderFlow::Horizontal),
                            "3" => renderer.set_flow(RenderFlow::Vertical),
                            _ => (),
                        }
                    }
                }
            }
            WindowEvent::CloseRequested => {
                if self.ensure_saved(false) {
                    event_loop.exit();
                }
            }
            _ => (),
        }
    }
}
