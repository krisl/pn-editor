mod input;
mod renderer;

use std::{num::NonZeroU32, process::ExitCode};

use bool_utils::BoolUtils;
use femtovg::{Canvas, renderer::OpenGl};
use gapp_winit::WindowData;
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder},
    display::GetGlDisplay,
    prelude::*,
    surface::{SurfaceAttributesBuilder, WindowSurface},
};
use glutin_winit::DisplayBuilder;
use input::Context;
use pn_editor_core::{Editor, NodeSettings};
use raw_window_handle::HasRawWindowHandle;
use resource::resource;
use winit::{event_loop::EventLoop, window::WindowBuilder};

use renderer::NetRenderer;

fn main() -> ExitCode {
    let w = 16 * 80;
    let h = 9 * 80;
    let mut args = std::env::args();
    args.next();

    let mut editor = Editor::new(w as f32, h as f32, NodeSettings::default());
    if let Some(arg) = args.next() {
        let Ok(path) = std::fs::canonicalize(arg) else {
            eprintln!("Invalid project path");
            return ExitCode::FAILURE;
        };
        let _ = editor.load_net(path);
    }

    let event_loop = EventLoop::new().unwrap();

    let (renderer, window, context, surface) = {
        let window_builder = WindowBuilder::new()
            .with_inner_size(winit::dpi::PhysicalSize::new(w, h))
            .with_title("Petri Netidor");

        let template = ConfigTemplateBuilder::new().with_alpha_size(8);

        let display_builder = DisplayBuilder::new().with_window_builder(Some(window_builder));

        let (window, gl_config) = display_builder
            .build(&event_loop, template, |configs| {
                configs
                    .reduce(|accum, config| {
                        let transparency_check = config.supports_transparency().unwrap_or(false)
                            & !accum.supports_transparency().unwrap_or(false);

                        (transparency_check || config.num_samples() > accum.num_samples())
                            .select(config, accum)
                    })
                    .expect("Display configuragion error")
            })
            .expect("Display build error");

        let window = window.expect("Window configuration error");

        let raw_window_handle = Some(window.raw_window_handle());

        let gl_display = gl_config.display();

        let context_attributes = ContextAttributesBuilder::new().build(raw_window_handle);
        let fallback_context_attributes = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(raw_window_handle);
        let mut not_current_gl_context = Some(unsafe {
            gl_display
                .create_context(&gl_config, &context_attributes)
                .unwrap_or_else(|_| {
                    gl_display
                        .create_context(&gl_config, &fallback_context_attributes)
                        .expect("Failed to create context")
                })
        });

        let (width, height): (u32, u32) = window.inner_size().into();
        let raw_window_handle = window.raw_window_handle();
        let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            raw_window_handle,
            NonZeroU32::new(width).expect("Width shouldn't be zero"),
            NonZeroU32::new(height).expect("Height shouldn't be zero"),
        );

        let surface = unsafe {
            gl_config
                .display()
                .create_window_surface(&gl_config, &attrs)
                .expect("Surface configuration error")
        };

        let gl_context = not_current_gl_context
            .take()
            .expect("No context available")
            .make_current(&surface)
            .expect("Context configuration error");

        let renderer =
            unsafe { OpenGl::new_from_function_cstr(|s| gl_display.get_proc_address(s).cast()) }
                .expect("Cannot create renderer");

        (renderer, window, gl_context, surface)
    };

    let mut canvas = Canvas::new(renderer).expect("Cannot create canvas");

    canvas.set_size(w, h, 1.0);

    let font = canvas
        .add_font_mem(&resource!("resources/DejaVuSansMono.ttf"))
        .expect("Cannot add font");

    gapp_winit::run(
        editor,
        event_loop,
        60,
        WindowData {
            context,
            surface,
            window,
        },
        Context::default(),
        NetRenderer::new(canvas, font),
    );

    ExitCode::SUCCESS
}
