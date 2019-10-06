pub struct Text(String);

impl Text {
    pub fn new(name: String) -> Text {
        Text(name)
    }

    pub fn limit_region(&mut self, _w: f32, _h: f32) {}
    pub fn text(&self) -> &String {
        &self.0
    }
    pub fn text_mut(&mut self) -> &mut String {
        &mut self.0
    }
}

pub enum HandlerEvent<'a> {
    Init,
    Resize {
        width: u32,
        height: u32,
    },
    Key {
        keycode: KeyCode,
        down: bool,
    },
    TextInput(char),
    MouseClick {
        button: MouseButton,
        down: bool,
    },
    MouseMove {
        x: f32,
        y: f32,
    },
    MouseWheel(f32),
    Update,
    Draw {
        frame: &'a nanovg::Frame<'a>,
        default_font: &'a Font<'a>,
    },
    Quit(&'a mut bool),
}

pub trait Handler {
    fn handle(&mut self, event: HandlerEvent);
}

pub use glutin::MouseButton;
pub use glutin::VirtualKeyCode as KeyCode;

use glutin::GlContext;
use nanovg::Font;

pub fn start<T: Handler>(mut handler: T, w: u32, h: u32) {
    let mut events_loop = glutin::EventsLoop::new();
    let window = glutin::WindowBuilder::new()
        .with_title("Glutin NanoVG")
        .with_dimensions(w, h);
    let context = glutin::ContextBuilder::new()
        .with_vsync(true)
        .with_multisampling(4)
        .with_srgb(false);
    let gl_window = glutin::GlWindow::new(window, context, &events_loop).unwrap();

    unsafe {
        gl_window.make_current().unwrap();
        gl::load_with(|symbol| gl_window.get_proc_address(symbol) as *const _);
        gl::ClearColor(0.0, 0.0, 0.0, 1.0);
    }

    let context = nanovg::ContextBuilder::new()
        .stencil_strokes()
        .build()
        .expect("Initialization of NanoVG failed!");

    let default_font = &Font::from_file(
        &context,
        "Default",
        concat!(env!("CARGO_MANIFEST_DIR"), "/resources/FreeMono.ttf"),
    )
    .expect("Failed to load font 'FreeMono.ttf'");

    let mut running = true;

    handler.handle(HandlerEvent::Init);

    while running {
        events_loop.poll_events(|event| {
            if let Some(handler_event) = match event {
                glutin::Event::WindowEvent { event, .. } => match event {
                    glutin::WindowEvent::CloseRequested => Some(HandlerEvent::Quit(&mut running)),
                    glutin::WindowEvent::Resized(width, height) => {
                        gl_window.resize(width, height);
                        Some(HandlerEvent::Resize { width, height })
                    }
                    glutin::WindowEvent::KeyboardInput {
                        input:
                            glutin::KeyboardInput {
                                state,
                                virtual_keycode: Some(keycode),
                                ..
                            },
                        ..
                    } => {
                        use glutin::ElementState::*;
                        let down = match state {
                            Pressed => true,
                            Released => false,
                        };
                        Some(HandlerEvent::Key { keycode, down })
                    }

                    glutin::WindowEvent::ReceivedCharacter(char) => {
                        Some(HandlerEvent::TextInput(char))
                    }

                    glutin::WindowEvent::MouseInput { state, button, .. } => {
                        use glutin::ElementState::*;
                        let down = match state {
                            Pressed => true,
                            Released => false,
                        };
                        Some(HandlerEvent::MouseClick { button, down })
                    }
                    glutin::WindowEvent::MouseWheel { delta, .. } => {
                        use glutin::MouseScrollDelta::*;
                        let delta = match delta {
                            LineDelta(_, delta) => delta,
                            PixelDelta(_, delta) => delta,
                        };
                        Some(HandlerEvent::MouseWheel(delta))
                    }
                    glutin::WindowEvent::CursorMoved { position, .. } => {
                        Some(HandlerEvent::MouseMove {
                            x: position.0 as f32,
                            y: position.1 as f32,
                        })
                    }
                    _ => None,
                },
                _ => None,
            } {
                handler.handle(handler_event)
            }
        });

        let (width, height) = gl_window.get_inner_size().expect("Oh no");
        let (width, height) = (width as i32, height as i32);

        handler.handle(HandlerEvent::Update);
        unsafe {
            gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
            gl::Viewport(0, 0, width, height);
        }

        let (width, height) = (width as f32, height as f32);

        context.frame((width, height), gl_window.hidpi_factor(), |frame| {
            let frame = &frame;
            handler.handle(HandlerEvent::Draw {
                frame,
                default_font,
            });
        });
        gl_window.swap_buffers().unwrap();
    }
}
