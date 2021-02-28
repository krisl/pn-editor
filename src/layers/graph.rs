use engine::{Change, Layer};

pub use pn_editor_core::{Editor, InputAction, InputEvent, Modifiers, Renderer};
pub struct GraphEditor<R: Renderer>(Editor<R>);

pub enum EditorEvent<'e, R> {
    Input(InputEvent),
    Render(&'e R),
    Update,
    Ignored,
}

pub trait IntoEditorEvent<R> {
    fn into<'e>(&'e self) -> EditorEvent<'e, R>;
}
impl<R: Renderer> GraphEditor<R> {
    pub fn new(renderer: R, width: usize, height: usize) -> Self {
        Self(Editor::new(renderer, width, height))
    }

    pub fn load_net(&mut self, path: String) {
        self.0.load_net(path);
    }
}

impl<R: Renderer, S, E: IntoEditorEvent<R::Context>> Layer<S, E> for GraphEditor<R> {
    fn update(&mut self, _state: &mut S, event: &E) -> Change<S, E> {
        match event.into() {
            EditorEvent::Input(ev) => {
                if self.0.input(ev) {
                    Change::close()
                } else {
                    Change::none()
                }
            }
            _ => Change::pass(),
        }
    }

    fn passive_update(&mut self, _state: &mut S, event: &E) {
        match event.into() {
            EditorEvent::Render(context) => self.0.render(context),
            EditorEvent::Update => self.0.update(),
            _ => (),
        }
    }
}
