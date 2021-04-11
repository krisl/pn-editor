use crate::renderer::NetRenderer;
use femtovg::{renderer::OpenGl, Canvas};
use gapp::{Render, Update};
use instant::Instant;
use pn_editor_core::{Editor, ViewMode};
use resource::resource;
use std::{thread, time};
use winit::{
    event::{
        ElementState, Event, KeyboardInput, ModifiersState, MouseButton, VirtualKeyCode,
        WindowEvent,
    },
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};

pub struct InputContext {
    modifiers: ModifiersState,
}

impl InputContext {
    pub fn new() -> Self {
        Self {
            modifiers: ModifiersState::empty(),
        }
    }
}

pub trait WindowInput<C> {
    fn input<'a>(&mut self, event: &WindowEvent<'a>, context: &mut C) -> bool;
}

impl WindowInput<InputContext> for Editor {
    fn input<'a>(&mut self, event: &WindowEvent<'a>, context: &mut InputContext) -> bool {
        match event {
            &WindowEvent::ModifiersChanged(modifiers) => context.modifiers = modifiers,

            WindowEvent::Resized(physical_size) => {
                self.resize(physical_size.width, physical_size.height)
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.set_cursor(position.x as f32, position.y as f32)
            }

            WindowEvent::MouseWheel { delta, .. } => match delta {
                winit::event::MouseScrollDelta::LineDelta(_, roll) => self.zoom(
                    2.0f32.powf(roll / -0x10 as f32),
                    !context.modifiers.shift(),
                    context.modifiers.ctrl(),
                ),
                _ => (),
            },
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
                        if context.modifiers.alt() {
                            self.fire_node(primary)
                        } else {
                            self.grab(
                                primary,
                                !context.modifiers.shift(),
                                context.modifiers.ctrl(),
                            )
                        }
                    }
                    Released => self.release(
                        primary,
                        context.modifiers.ctrl(),
                        !context.modifiers.shift(),
                        !context.modifiers.alt(),
                    ),
                }
            }
            WindowEvent::ReceivedCharacter(c) => self.text_input(*c, context.modifiers.ctrl()),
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
                        Return => self.finish(context.modifiers.shift(), context.modifiers.ctrl()),
                        Left => self.move_text_cursor(false, context.modifiers.ctrl()),
                        Right => self.move_text_cursor(true, context.modifiers.ctrl()),
                        Up => self.move_line(false),
                        Down => self.move_line(true),
                        PageUp => self.move_page(false),
                        PageDown => self.move_page(true),
                        Home => self.move_text_cursor_border(false, context.modifiers.ctrl()),
                        End => self.move_text_cursor_border(true, context.modifiers.ctrl()),
                        Tab => self.cycle(!context.modifiers.ctrl()),
                        Delete if context.modifiers.alt() => self.remove_nodes(),
                        S if context.modifiers.ctrl() => self.save(context.modifiers.shift()),
                        S if context.modifiers.alt() => {
                            self.save_progress(context.modifiers.ctrl())
                        }
                        O if context.modifiers.ctrl() => self.load(!context.modifiers.shift()),
                        O if context.modifiers.alt() => self.load_progress(),
                        code if context.modifiers.ctrl() => match code {
                            NumpadAdd | Plus => self.start_nodes(),
                            G => self.toggle_snapping(),
                            E => self.toggle_editor(),
                            F => self.start_search_mode(),
                            N => self.load_new(),
                            P => self.switch_mode(),
                            A => self.add_state(),
                            C => self.copy_selected(),
                            X => self.cut_selected(),
                            V => self.paste(context.modifiers.shift()),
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

pub fn run<E: WindowInput<InputContext> + Render<NetRenderer<OpenGl>> + Update + 'static>(
    mut editor: E,
    width: u32,
    height: u32,
    fps: u64,
    title: &str,
    mut input_context: InputContext,
) {
    let event_loop = EventLoop::new();

    let (renderer, windowed_context) = {
        use glutin::ContextBuilder;

        let window_builder = WindowBuilder::new()
            .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
            .with_title(title);

        let windowed_context = ContextBuilder::new()
            .with_vsync(false)
            .build_windowed(window_builder, &event_loop)
            .unwrap();
        let windowed_context = unsafe { windowed_context.make_current().unwrap() };

        let renderer = OpenGl::new(|s| windowed_context.get_proc_address(s) as *const _)
            .expect("Cannot create renderer");

        (renderer, windowed_context)
    };

    let mut canvas = Canvas::new(renderer).expect("Cannot create canvas");

    let font = canvas
        .add_font_mem(&resource!("resources/FreeMono.ttf"))
        .expect("Cannot add font");

    let mut renderer = NetRenderer::new(canvas, font);

    let timestep = time::Duration::from_nanos(1000000000 / fps);

    let start = Instant::now();
    let mut prev_time = start;

    event_loop.run(move |event, _, control_flow| {
        let window = windowed_context.window();

        *control_flow = ControlFlow::Poll;

        match event {
            Event::LoopDestroyed => return,
            Event::WindowEvent { ref event, .. } => {
                match event {
                    WindowEvent::Resized(physical_size) => {
                        windowed_context.resize(*physical_size);
                        renderer
                            .canvas
                            .set_size(physical_size.width, physical_size.height, 1.0);
                    }
                    _ => (),
                }
                if editor.input(event, &mut input_context) {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::RedrawRequested(_) => {
                editor.render(&mut renderer);

                let dpi_factor = window.scale_factor();
                let size = window.inner_size();

                renderer
                    .canvas
                    .set_size(size.width as u32, size.height as u32, dpi_factor as f32);

                renderer.canvas.save_with(|canvas| {
                    canvas.reset();
                });

                renderer.canvas.flush();

                windowed_context.swap_buffers().unwrap();
            }
            Event::MainEventsCleared => {
                let frame_duration = prev_time.elapsed();

                editor.update(timestep.as_secs_f32());
                if frame_duration < timestep {
                    thread::sleep(timestep - frame_duration);
                }

                window.request_redraw();

                prev_time = Instant::now();
            }
            _ => (),
        }
    });
}
