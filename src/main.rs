use std::{process::ExitCode, sync::Arc};

use femtovg::{Canvas, renderer::WGPURenderer};
use gapp_winit::{WindowData, Windows};
use pn_editor_core::{Editor, NodeSettings};
use resource::resource;
use wgpu::{
    BackendOptions, Backends, DeviceDescriptor, Dx12BackendOptions, Dx12Compiler,
    Dx12SwapchainKind, Dx12UseFrameLatencyWaitableObject, ExperimentalFeatures, Features,
    GlBackendOptions, GlFenceBehavior, Gles3MinorVersion, InstanceDescriptor, InstanceFlags,
    Limits, MemoryBudgetThresholds, MemoryHints, NoopBackendOptions, Trace,
    util::initialize_adapter_from_env_or_default, util::new_instance_with_webgpu_detection,
};
use winit::{event_loop::EventLoop, window::WindowBuilder};

mod input;
mod renderer;

use input::Context;
use renderer::NetRenderer;

fn main() -> ExitCode {
    spin_on::spin_on(start())
}

async fn start() -> ExitCode {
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

    let window_builder = WindowBuilder::new()
        .with_inner_size(winit::dpi::PhysicalSize::new(w, h))
        .with_title("Petri Netidor");

    let window = Arc::new(window_builder.build(&event_loop).unwrap());

    let backends = Backends::from_env().unwrap_or_default();
    let dx12_shader_compiler = Dx12Compiler::from_env().unwrap_or_default();
    let dx12_presentation_system = Dx12SwapchainKind::from_env().unwrap_or_default();
    let dx12_latency_waitable_object =
        Dx12UseFrameLatencyWaitableObject::from_env().unwrap_or_default();
    let gles_minor_version = Gles3MinorVersion::from_env().unwrap_or_default();

    let instance = new_instance_with_webgpu_detection(&InstanceDescriptor {
        backends,
        flags: InstanceFlags::from_build_config().with_env(),
        backend_options: BackendOptions {
            dx12: Dx12BackendOptions {
                shader_compiler: dx12_shader_compiler,
                presentation_system: dx12_presentation_system,
                latency_waitable_object: dx12_latency_waitable_object,
            },
            gl: GlBackendOptions {
                gles_minor_version,
                fence_behavior: GlFenceBehavior::default(),
            },
            noop: NoopBackendOptions::default(),
        },
        memory_budget_thresholds: MemoryBudgetThresholds::default(),
    })
    .await;

    let Some(surface) = instance.create_surface(window.clone()).ok() else {
        eprintln!("Failed to create surface");
        return ExitCode::FAILURE;
    };

    let Ok(adapter) = initialize_adapter_from_env_or_default(&instance, Some(&surface)).await
    else {
        eprintln!("Failed to find an appropriate adapter");
        return ExitCode::FAILURE;
    };

    let Ok((device, queue)): Result<(wgpu::Device, _), _> = adapter
        .request_device(&DeviceDescriptor {
            label: None,
            required_features: Features::empty(),
            required_limits: Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            experimental_features: ExperimentalFeatures::disabled(),
            memory_hints: MemoryHints::MemoryUsage,
            trace: Trace::default(),
        })
        .await
    else {
        eprintln!("Failed to create device");
        return ExitCode::FAILURE;
    };

    let Some(mut surface_config) = surface.get_default_config(&adapter, w, h) else {
        eprintln!("Failed to get surface config");
        return ExitCode::FAILURE;
    };

    let swapchain_capabilities = surface.get_capabilities(&adapter);
    let swapchain_format = swapchain_capabilities
        .formats
        .iter()
        .find(|format| !format.is_srgb())
        .copied()
        .unwrap_or(swapchain_capabilities.formats[0]);
    surface_config.format = swapchain_format;
    surface.configure(&device, &surface_config);

    let window_data = WindowData {
        device: device.clone(),
        queue: queue.clone(),
        surface_config,
        surface,
        window,
    };

    let renderer = WGPURenderer::new(device, queue);

    let Ok(mut canvas) = Canvas::new(renderer) else {
        eprintln!("Failed to create canvas");
        return ExitCode::FAILURE;
    };

    canvas.set_size(w, h, 1.0);

    let Ok(font) = canvas.add_font_mem(&resource!("resources/DejaVuSansMono.ttf")) else {
        eprintln!("Failed to load font");
        return ExitCode::FAILURE;
    };

    let mut windows = Windows::new();
    windows.insert(window_data, NetRenderer::new(canvas, font));

    gapp_winit::run(editor, event_loop, 60, windows, Context::default());

    ExitCode::SUCCESS
}
