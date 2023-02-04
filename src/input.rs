use crate::renderer::{NetRenderer, RenderFlow};

use femtovg::Renderer;
use gapp_winit::WindowInput;
use pn_editor_core::{Editor, ViewMode};
use winit::event::{
    ElementState, KeyboardInput, ModifiersState, MouseButton, VirtualKeyCode, WindowEvent,
};

impl<R: Renderer> WindowInput<ModifiersState, NetRenderer<R>> for Editor {
    fn input<'a>(
        &mut self,
        event: &WindowEvent<'a>,
        modifiers: &mut ModifiersState,
        renderer: &mut NetRenderer<R>,
    ) -> bool {
        match event {
            &WindowEvent::ModifiersChanged(new_modifiers) => *modifiers = new_modifiers,

            WindowEvent::Resized(physical_size) => {
                let (w, h) = (physical_size.width, physical_size.height);
                renderer.canvas.set_size(w, h, 1.0);
                self.resize(w, h);
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.set_cursor(position.x as f32, position.y as f32)
            }

            WindowEvent::MouseWheel {
                delta: winit::event::MouseScrollDelta::LineDelta(_, roll),
                ..
            } => self.zoom(
                2.0f32.powf(roll / -0x10 as f32),
                !modifiers.shift(),
                modifiers.ctrl(),
            ),
            WindowEvent::MouseInput { button, state, .. } => {
                use MouseButton::*;
                let primary = match button {
                    Left => true,
                    Right => false,
                    _ => return false,
                };
                use ElementState::*;
                match state {
                    Pressed => {
                        if modifiers.alt() {
                            self.fire_node(primary)
                        } else {
                            self.grab(primary, !modifiers.shift(), modifiers.ctrl())
                        }
                    }
                    Released => self.release(
                        primary,
                        modifiers.ctrl(),
                        !modifiers.shift(),
                        !modifiers.alt(),
                    ),
                }
            }
            WindowEvent::ReceivedCharacter(c) => {
                if !modifiers.alt() {
                    self.text_input(*c, modifiers.ctrl())
                }
            }
            WindowEvent::KeyboardInput {
                input:
                    KeyboardInput {
                        virtual_keycode: Some(keycode),
                        state,
                        ..
                    },
                ..
            } => {
                use VirtualKeyCode::*;
                if *state == ElementState::Pressed {
                    match keycode {
                        Escape => self.escape(),
                        Return => self.finish(!modifiers.shift(), modifiers.ctrl()),
                        Left => self.move_text_cursor(false, modifiers.ctrl()),
                        Right => self.move_text_cursor(true, modifiers.ctrl()),
                        Up => self.move_line(false),
                        Down => self.move_line(true),
                        PageUp => self.move_page(false),
                        PageDown => self.move_page(true),
                        Home => self.move_text_cursor_border(false, modifiers.ctrl()),
                        End => self.move_text_cursor_border(true, modifiers.ctrl()),
                        Tab => self.cycle(modifiers.ctrl()),
                        Delete if modifiers.alt() => self.remove_nodes(),
                        code if modifiers.alt() => match code {
                            S => self.save_progress(modifiers.shift()),
                            O => self.load_progress(),
                            Key1 => renderer.set_flow(RenderFlow::OmniDirectional),
                            Key2 => renderer.set_flow(RenderFlow::Horizontal),
                            Key3 => renderer.set_flow(RenderFlow::Vertical),
                            _ => (),
                        },
                        code if modifiers.ctrl() => match code {
                            NumpadAdd | Plus => self.start_nodes(),
                            S => self.save(modifiers.shift()),
                            O => self.load(!modifiers.shift()),
                            G => self.toggle_snapping(),
                            E => self.toggle_editor(),
                            F => self.start_search_mode(),
                            N => self.load_new(),
                            P => self.switch_mode(),
                            A => self.add_state(),
                            C => self.copy_selected(),
                            X => self.cut_selected(),
                            V => self.paste(modifiers.shift()),
                            Key1 => self.set_view_mode(ViewMode::Default),
                            Key2 => self.set_view_mode(ViewMode::State),
                            Key3 => self.set_view_mode(ViewMode::Actions),
                            _ => (),
                        },
                        _ => (),
                    }
                }
            }
            WindowEvent::CloseRequested => {
                if self.ensure_saved(false) {
                    return true;
                }
            }
            _ => (),
        }
        false
    }
}
