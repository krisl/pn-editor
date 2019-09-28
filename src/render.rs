pub use ggez::{
    graphics::{Align, Color, DrawMode, DrawParam, Mesh, Rect, Text, BLACK, WHITE},
    input::{keyboard::KeyCode, mouse::MouseButton},
};

use ggez::{
    conf::WindowMode,
    event::{self, EventHandler, EventsLoop},
    graphics,
    input::{keyboard::KeyMods},
    ContextBuilder, GameResult,
};

use std::{env, path};

pub struct Context<'a> {
    pub ggez: &'a mut ggez::Context,
}

impl Context<'_> {
    pub fn clear(&mut self, color: [f32; 4]) {
        graphics::clear(self.ggez, color.into());
    }
    pub fn present(&mut self) {
        graphics::present(self.ggez).unwrap();
    }
    pub fn draw<T: graphics::Drawable>(&mut self, object: &T, params: DrawParam) {
        graphics::draw(self.ggez, object, params).unwrap();
    }
    pub fn resize(&mut self, w: f32, h: f32) {
        let rect = graphics::Rect::new(0.0, 0.0, w, h);
        graphics::set_screen_coordinates(self.ggez, rect).unwrap();
    }

    pub fn new_circle(
        &mut self,
        mode: DrawMode,
        offset: [f32; 2],
        size: f32,
        color: [f32; 4],
    ) -> Mesh {
        Mesh::new_circle(self.ggez, mode, offset, size, 1.0, color.into()).unwrap()
    }

    pub fn new_rectangle(&mut self, mode: DrawMode, rect: Rect, color: [f32; 4]) -> Mesh {
        Mesh::new_rectangle(self.ggez, mode, rect, color.into()).unwrap()
    }

    pub fn new_line<T: Into<[f32; 2]>, U: Into<[f32; 2]>>(
        &mut self,
        from: T,
        to: U,
        thickness: f32,
        color: [f32; 4],
    ) -> Mesh {
        Mesh::new_line(
            self.ggez,
            &[from.into(), to.into()],
            thickness,
            color.into(),
        )
        .unwrap()
    }
}

pub enum HandlerEvent {
    Resize {
        width: f32,
        height: f32,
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
    Update,
    Draw,
}

pub trait Handler {
    fn handle(&mut self, ctx: Context, event: HandlerEvent);
}

struct HandlerWrapper<T>(T);

impl<T: Handler> EventHandler for HandlerWrapper<T> {
    fn resize_event(&mut self, ctx: &mut ggez::Context, width: f32, height: f32) {
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::Resize { width, height })
    }

    fn key_down_event(
        &mut self,
        ctx: &mut ggez::Context,
        keycode: KeyCode,
        _keymods: KeyMods,
        repeat: bool,
    ) {
        if !repeat {
            let ctx = Context { ggez: ctx };
            self.0.handle(
                ctx,
                HandlerEvent::Key {
                    keycode,
                    down: true,
                },
            )
        }
    }

    fn key_up_event(&mut self, ctx: &mut ggez::Context, keycode: KeyCode, _keymods: KeyMods) {
        let ctx = Context { ggez: ctx };
        self.0.handle(
            ctx,
            HandlerEvent::Key {
                keycode,
                down: false,
            },
        )
    }

    fn text_input_event(&mut self, ctx: &mut ggez::Context, character: char) {
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::TextInput(character))
    }

    fn mouse_button_down_event(
        &mut self,
        ctx: &mut ggez::Context,
        button: MouseButton,
        _x: f32,
        _y: f32,
    ) {
        let ctx = Context { ggez: ctx };
        self.0.handle(
            ctx,
            HandlerEvent::MouseClick {
                button,
                down: true,
            },
        )
    }
    fn mouse_button_up_event(
        &mut self,
        ctx: &mut ggez::Context,
        button: MouseButton,
        _x: f32,
        _y: f32,
    ) {
        let ctx = Context { ggez: ctx };
        self.0.handle(
            ctx,
            HandlerEvent::MouseClick {
                button,
                down: false,
            },
        )
    }
    fn mouse_motion_event(&mut self, ctx: &mut ggez::Context, x: f32, y: f32, _dx: f32, _dy: f32) {
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::MouseMove { x, y })
    }

    fn update(&mut self, ctx: &mut ggez::Context) -> GameResult<()> {
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::Update);
        Ok(())
    }
    fn draw(&mut self, ctx: &mut ggez::Context) -> GameResult<()> {
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::Draw);
        Ok(())
    }
}

pub fn context(
    width: f32,
    height: f32,
    app_name: &'static str,
    user_name: &'static str,
) -> (ggez::Context, EventsLoop) {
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

pub fn start<H: Handler>(handler: H, mut ctx: ggez::Context, mut event_loop: EventsLoop) {
    event::run(&mut ctx, &mut event_loop, &mut HandlerWrapper(handler)).expect("Execution");
}
