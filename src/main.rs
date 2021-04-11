mod application;
mod renderer;

use pn_editor_core::Editor;
use winit::event_loop::EventLoop;

use application::InputContext;

fn main() {
    let w = 16 * 80;
    let h = 9 * 80;
    let mut args = std::env::args();
    args.next();

    let mut editor = Editor::new(w, h, Default::default());
    if let Some(arg) = args.next() {
        editor.load_net(arg);
    }

    let event_loop = EventLoop::new();

    application::run(
        editor,
        event_loop,
        w,
        h,
        60,
        "Petri Netidor",
        InputContext::new(),
    );
}
