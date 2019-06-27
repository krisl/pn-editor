pub use ggez::{
    event::EventHandler,
    graphics::{self, Align, Color, DrawMode, DrawParam, Mesh, Rect, Text, BLACK, WHITE},
    input::{
        keyboard::{KeyCode, KeyMods},
        mouse::{self, MouseButton},
    },
    Context, GameResult,
};

use ggez::{conf::WindowMode, event::{self, EventsLoop}, ContextBuilder};

use std::{env, path};

pub fn context(
    width: f32,
    height: f32,
    app_name: &'static str,
    user_name: &'static str,
) -> (Context, EventsLoop) {
    let resource_dir = if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        let mut path = path::PathBuf::from(manifest_dir);
        path.push("resources");
        path
    } else {
        path::PathBuf::from("./resources")
    };

    ContextBuilder::new(app_name, user_name)
        .window_mode(
            WindowMode::default()
                .dimensions(width, height)
                .resizable(true),
        )
        .add_resource_path(resource_dir)
        .build()
        .expect("Build")
}

pub fn start<H: EventHandler>(mut handler: H, mut ctx: Context, mut event_loop: EventsLoop) {
    event::run(&mut ctx, &mut event_loop, &mut handler).expect("Execution");
}
