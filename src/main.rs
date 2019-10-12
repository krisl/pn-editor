extern crate sylasteven as engine;

mod events;
mod helpers;
mod layers;
mod state;
mod systems;

use crate::helpers::ending_less_path;

use events::SystemEvent;
use layers::graph::Graph;
use state::GlobalState;

type Layer = dyn engine::Layer<GlobalState, SystemEvent>;

const W: u32 = 16 * 80;
const H: u32 = 9 * 80;

fn main() {
    let state = GlobalState::new(W, H);
    let mut graph_editor = Graph::new();
    let mut args = std::env::args();
    graph_editor.simulated_color();
    args.next();
    if let Some(arg) = args.next() {
        graph_editor.net_path = ending_less_path(arg);
        graph_editor.save_path = true;
        graph_editor.load_net();
    }

    let layers: Vec<Box<Layer>> = vec![Box::new(graph_editor)];

    engine::run(state, layers);
}
