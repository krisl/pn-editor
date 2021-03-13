mod application;
mod renderer;

use pn_editor_core::Editor;

fn main() {
    let w = 16 * 80;
    let h = 9 * 80;
    application::run(
        Editor::new(w, h, Default::default()),
        w,
        h,
        60,
        "Petri Netidor",
    );
}
