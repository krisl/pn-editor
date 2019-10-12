use glutin::{GlContext, GlWindow};
pub use nanovg::{Font, Frame};

static mut NANOVG: Option<nanovg::Context> = None;

pub struct RenderEvent {
    pub frame: Frame<'static>,
    pub default_font: Font<'static>,
}

pub struct Render {
    default_font: Font<'static>,
    gl_window: GlWindow,
}

impl Render {
    pub fn new(gl_window: GlWindow) -> Render {
        let context = unsafe {
            NANOVG = Some(
                nanovg::ContextBuilder::new()
                    .stencil_strokes()
                    .build()
                    .expect("Initialization of NanoVG failed!"),
            );
            NANOVG.as_ref().unwrap()
        };

        let default_font = Font::from_file(
            context,
            "Default",
            concat!(env!("CARGO_MANIFEST_DIR"), "/resources/FreeMono.ttf"),
        )
        .expect("Failed to load font 'FreeMono.ttf'");
        Self {
            default_font,
            gl_window,
        }
    }
}

use crate::engine::{Handler, System};

impl<H: Handler> System<H> for Render
where
    H::Event: From<RenderEvent>,
{
    fn process(&mut self, handler: &mut H) {
        let context = unsafe { NANOVG.as_ref().unwrap() };
        let Self {
            gl_window,
            default_font,
        } = self;
        let (width, height) = gl_window.get_inner_size().expect("Oh no");
        let (width, height) = (width as i32, height as i32);

        unsafe {
            gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
            gl::Viewport(0, 0, width, height);
        }

        let (width, height) = (width as f32, height as f32);

        context.frame((width, height), gl_window.hidpi_factor(), |frame| {
            handler.handle(
                RenderEvent {
                    frame,
                    default_font: *default_font,
                }
                .into(),
            )
        });
        gl_window.swap_buffers().unwrap();
    }
}
