mod application;
mod renderer;

use pn_editor_core::Editor;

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
    application::run(editor, w, h, 60, "Petri Netidor", InputContext::new());
}
