use pn_editor_core::{Editor, Modifiers, ViewMode};

const W: u32 = 16 * 80;
const H: u32 = 9 * 80;

use resource::resource;

use instant::Instant;
use winit::{
    event::{
        ElementState, Event, KeyboardInput, ModifiersState, MouseButton, VirtualKeyCode,
        WindowEvent,
    },
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};

use femtovg::{renderer::OpenGl, Canvas};
use std::{thread, time};

pub fn quantize(a: f32, d: f32) -> f32 {
    (a / d + 0.5).trunc() * d
}

mod renderer;
use renderer::{NetRenderer, RenderContext};

fn main() {
    let event_loop = EventLoop::new();

    let (renderer, windowed_context) = {
        use glutin::ContextBuilder;

        let window_builder = WindowBuilder::new()
            .with_inner_size(winit::dpi::PhysicalSize::new(W, H))
            .with_title("Petri Netidor");

        //let windowed_context = ContextBuilder::new().with_gl(GlRequest::Specific(Api::OpenGlEs, (2, 0))).with_vsync(false).build_windowed(window_builder, &event_loop).unwrap();
        //let windowed_context = ContextBuilder::new().with_vsync(false).with_multisampling(8).build_windowed(window_builder, &event_loop).unwrap();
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

    let context = RenderContext { font };

    let mut editor = Editor::new(NetRenderer::new(canvas), W as usize, H as usize);
    let mut args = std::env::args();
    args.next();
    if let Some(arg) = args.next() {
        editor.load_net(arg);
    }

    let fps = 60;
    let fixed_time = time::Duration::from_nanos(1000000000 / fps);

    let start = Instant::now();
    let mut prev_time = start;

    let mut modifiers = ModifiersState::empty();

    event_loop.run(move |event, _, control_flow| {
        let window = windowed_context.window();

        *control_flow = ControlFlow::Poll;

        match event {
            Event::LoopDestroyed => return,
            Event::WindowEvent { ref event, .. } => match event {
                WindowEvent::Resized(physical_size) => {
                    windowed_context.resize(*physical_size);
                    editor.resize(physical_size.width, physical_size.height);
                }
                WindowEvent::CursorMoved { position, .. } => {
                    editor.set_cursor(position.x as f32, position.y as f32)
                }
                &WindowEvent::ModifiersChanged(new_modifiers) => {
                    modifiers = new_modifiers;
                    editor.refresh_modifiers(Modifiers {
                        ctrl: modifiers.ctrl(),
                        shift: modifiers.shift(),
                        alt: modifiers.alt(),
                    })
                }
                WindowEvent::MouseWheel { delta, .. } => match delta {
                    &winit::event::MouseScrollDelta::LineDelta(_, roll) => {
                        editor.zoom(2.0f32.powf(roll / -0x10 as f32))
                    }
                    _ => (),
                },
                WindowEvent::MouseInput { button, state, .. } => {
                    use MouseButton::*;
                    let primary = match button {
                        Left => true,
                        Right => false,
                        _ => return,
                    };
                    use ElementState::*;
                    match state {
                        Pressed => editor.grab(primary),
                        Released => editor.release(primary),
                    }
                }
                WindowEvent::ReceivedCharacter(c) => editor.text_input(*c),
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
                            Escape => editor.escape(),
                            Left => editor.move_text_cursor(false, modifiers.ctrl()),
                            Right => editor.move_text_cursor(true, modifiers.ctrl()),
                            Up => editor.move_line(false),
                            Down => editor.move_line(true),
                            PageUp => editor.move_page(false),
                            PageDown => editor.move_page(true),
                            Home => editor.move_text_cursor_border(false, modifiers.ctrl()),
                            End => editor.move_text_cursor_border(true, modifiers.ctrl()),
                            Tab => editor.cycle(!modifiers.ctrl()),
                            Delete if modifiers.alt() => editor.remove_nodes(),
                            S if modifiers.ctrl() => editor.save(modifiers.shift()),
                            S if modifiers.alt() => editor.save_progress(modifiers.ctrl()),
                            O if modifiers.ctrl() => editor.load(!modifiers.shift()),
                            O if modifiers.alt() => editor.load_progress(),
                            code if modifiers.ctrl() => match code {
                                NumpadAdd | Plus => editor.start_nodes(),
                                G => editor.toggle_snapping(),
                                E => editor.toggle_editor(),
                                F => editor.start_search_mode(),
                                N => editor.load_new(),
                                P => editor.switch_mode(),
                                A => editor.add_state(),
                                C => editor.copy_selected(),
                                X => editor.cut_selected(),
                                V => editor.paste(),
                                Key1 => editor.set_view_mode(ViewMode::Default),
                                Key2 => editor.set_view_mode(ViewMode::State),
                                Key3 => editor.set_view_mode(ViewMode::Actions),
                                _ => (),
                            },
                            _ => (),
                        }
                    }
                }
                WindowEvent::CloseRequested => {
                    if editor.ensure_saved(false) {
                        *control_flow = ControlFlow::Exit;
                    }
                }
                _ => (),
            },
            Event::RedrawRequested(_) => {
                editor.render(&context);

                let dpi_factor = window.scale_factor();
                let size = window.inner_size();

                editor.renderer.canvas.set_size(
                    size.width as u32,
                    size.height as u32,
                    dpi_factor as f32,
                );

                editor.renderer.canvas.save_with(|canvas| {
                    canvas.reset();
                });

                editor.renderer.canvas.flush();

                windowed_context.swap_buffers().unwrap();
            }
            Event::MainEventsCleared => {
                let frame_duration = prev_time.elapsed();

                editor.update();
                if frame_duration < fixed_time {
                    thread::sleep(fixed_time - frame_duration);
                }

                window.request_redraw();

                prev_time = Instant::now();
            }
            _ => (),
        }
    });
}
