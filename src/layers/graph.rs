use engine::{Change, Layer};

pub use pn_editor_core::{
    Editor, EditorEvent, InputAction, InputEvent, IntoEditorEvent, Modifiers, Renderer, StateInfo,
};
pub struct GraphEditor<R: Renderer>(Editor<R>);

impl<R: Renderer> GraphEditor<R> {
    pub fn new(renderer: R) -> Self {
        Self(Editor::new(renderer))
    }

    pub fn load_net(&mut self, path: String) {
        self.0.load_net(path);
    }
}

impl<R: Renderer, S, E: IntoEditorEvent<R::Context>> Layer<S, E> for GraphEditor<R> {
    fn update(&mut self, _state: &mut S, event: &E) -> Change<S, E> {
        match self.0.input(event) {
            Some(true) => Change::none(),
            Some(false) => Change::pass(),
            None => Change::close(),
        }
    }

    fn passive_update(&mut self, _state: &mut S, event: &E) {
        self.0.render(event)
    }
}
