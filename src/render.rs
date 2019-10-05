pub use ggez::{
    graphics::{DrawMode, Mesh as Shape},
    input::{keyboard::KeyCode, mouse::MouseButton},
};

pub const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

use ggez::{
    conf::WindowMode,
    event::{self, EventHandler, EventsLoop},
    graphics,
    graphics::{Align, DrawParam, Rect, Text as Text0},
    input::keyboard::KeyMods,
    ContextBuilder, GameResult,
};

pub struct Text(Text0);

impl Text {
    pub fn new(text: String) -> Text {
        Text(Text0::new(text))
    }
    pub fn limit_region(&mut self, x: f32, y: f32) {
        self.0.set_bounds([x, y], Align::Center);
    }
    pub fn text(&self) -> &String {
        &self.0.fragments()[0].text
    }
    pub fn text_mut(&mut self) -> &mut String {
        &mut self.0.fragments_mut()[0].text
    }
}

pub struct Context<'a> {
    ggez: &'a mut ggez::Context,
}

impl Context<'_> {
    pub fn clear(&mut self, color: [f32; 4]) {
        graphics::clear(self.ggez, color.into());
    }
    pub fn present(&mut self) {
        graphics::present(self.ggez).unwrap();
    }
    pub fn draw_shape(&mut self, object: &Shape, pos: [f32; 2], color: Option<[f32; 4]>) {
        let mut param = DrawParam::default().dest(pos);
        if let Some(color) = color {
            param = param.color(color.into())
        }
        graphics::draw(self.ggez, object, param).unwrap();
    }
    pub fn draw_text(&mut self, object: &Text, pos: [f32; 2], color: Option<[f32; 4]>) {
        let mut param = DrawParam::default().dest(pos);
        if let Some(color) = color {
            param = param.color(color.into())
        }
        graphics::draw(self.ggez, &object.0, param).unwrap();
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
    ) -> Shape {
        Shape::new_circle(self.ggez, mode, offset, size, 1.0, color.into()).unwrap()
    }

    pub fn new_rectangle(
        &mut self,
        mode: DrawMode,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [f32; 4],
    ) -> Shape {
        Shape::new_rectangle(self.ggez, mode, Rect::new(x, y, w, h), color.into()).unwrap()
    }

    pub fn new_line(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        thickness: f32,
        color: [f32; 4],
    ) -> Shape {
        Shape::new_line(self.ggez, &[from, to], thickness, color.into()).unwrap()
    }
}

pub enum HandlerEvent<'a> {
    Init,
    Resize { width: f32, height: f32 },
    Key { keycode: KeyCode, down: bool },
    TextInput(char),
    MouseClick { button: MouseButton, down: bool },
    MouseMove { x: f32, y: f32 },
    MouseWheel(f32),
    Update,
    Draw,
    Quit(&'a mut bool),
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

    fn mouse_wheel_event(&mut self, ctx: &mut ggez::Context, _x: f32, y: f32) {
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::MouseWheel(y))
    }

    fn mouse_button_down_event(
        &mut self,
        ctx: &mut ggez::Context,
        button: MouseButton,
        _x: f32,
        _y: f32,
    ) {
        let ctx = Context { ggez: ctx };
        self.0
            .handle(ctx, HandlerEvent::MouseClick { button, down: true })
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
    fn quit_event(&mut self, ctx: &mut ggez::Context) -> bool {
        let mut result = true;
        let ctx = Context { ggez: ctx };
        self.0.handle(ctx, HandlerEvent::Quit(&mut result));
        result
    }
}

fn context(
    width: f32,
    height: f32,
    app_name: &'static str,
    user_name: &'static str,
) -> (ggez::Context, EventsLoop) {
    ContextBuilder::new(app_name, user_name)
        .window_mode(
            WindowMode::default()
                .dimensions(width, height)
                .resizable(true),
        )
        .build()
        .expect("Build")
}

pub fn start<H: Handler>(handler: H, w: f32, h: f32) {
    let (mut ctx, mut event_loop) = context(w, h, "Petri netidor", "porky11");
    let ctx0 = Context { ggez: &mut ctx };
    let mut handler = handler;
    handler.handle(ctx0, HandlerEvent::Init);
    event::run(&mut ctx, &mut event_loop, &mut HandlerWrapper(handler)).expect("Execution");
}
