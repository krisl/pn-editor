extern crate sylasteven as engine;

mod events;
mod helpers;
mod layers;
mod state;
mod systems;

use events::SystemEvent;
use helpers::graph_renderer::GraphRenderer;
use layers::graph::GraphEditor;
use state::GlobalState;

type Layer = dyn engine::Layer<GlobalState, SystemEvent>;

const W: u32 = 16 * 80;
const H: u32 = 9 * 80;

fn main() {
    let state = GlobalState::new(W, H);
    let mut graph_editor = GraphEditor::new(GraphRenderer::new(), W as usize, H as usize);
    let mut args = std::env::args();
    args.next();
    if let Some(arg) = args.next() {
        graph_editor.load_net(arg);
    }
    let layers: Vec<Box<Layer>> = vec![Box::new(graph_editor)];

    engine::run(state, layers);
}
