use engine::{Handler, System};

use crate::systems::{
    input::{Input, InputEvent},
    render::{Render, RenderEvent},
    update::{Update, UpdateEvent},
};

pub struct GlobalState {
    pub window_size: (u32, u32),
    pub input: Input,
    pub render: Render,
    pub update: Update,
}

impl GlobalState {
    pub fn new(w: u32, h: u32) -> GlobalState {
        let (input, gl_window) = Input::new("Petri netidor", w, h);
        let render = Render::new(gl_window);
        let update = Update;

        GlobalState {
            window_size: (w, h),
            input,
            render,
            update,
        }
    }
}

impl<H: Handler> System<H> for GlobalState
where
    H::Event: From<InputEvent> + From<RenderEvent> + From<UpdateEvent>,
{
    fn process(&mut self, handler: &mut H) {
        self.input.process(handler);
        self.render.process(handler);
        self.update.process(handler);
    }
}
