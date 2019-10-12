extern crate sylasteven as engine;

mod events;
mod helpers;
mod layers;
mod state;
mod systems;

use crate::helpers::ending_less_path;

use events::SystemEvent;
use layers::editor::Editor;
use state::GlobalState;

type Layer = dyn engine::Layer<GlobalState, SystemEvent>;

const W: u32 = 16 * 80;
const H: u32 = 9 * 80;

fn main() {
    let state = GlobalState::new(W, H);
    let mut editor = Editor::new();
    let mut args = std::env::args();
    editor.simulated_color();
    args.next();
    if let Some(arg) = args.next() {
        editor.net_path = ending_less_path(arg);
        editor.save_path = true;
        editor.load_net();
    }

    let layers: Vec<Box<Layer>> = vec![Box::new(editor)];

    engine::run(state, layers);
}
