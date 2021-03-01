use engine::{Change, Layer};

pub use pn_editor_core::{Editor, Modifiers, Renderer, ViewMode};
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
                if input(&mut self.0, ev) {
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

/// A list of input actions, which should be mapped to keys or buttons.
pub enum InputAction {
    /// Escapes from a submenu.
    Escape,
    /// Left input.
    Left(bool),
    /// Right input.
    Right(bool),
    /// Up input.
    Up,
    /// Down input.
    Down,
    /// Page up key or equivalent.
    PageUp,
    /// Page down key or equivalent.
    PageDown,
    /// Home key or equivalent.
    Home(bool),
    /// End key or equivalent.
    End(bool),
    /// Input to cycle through different states.
    Cycle(bool),
    /// Input to add elements.
    Add,
    /// Input to delete elements.
    Delete,
    /// Shortcut for saving the net.
    SaveNet(bool),
    /// Shortcut for opening a net.
    OpenNet(bool),
    /// Shortcut for saving the current state.
    SaveState(bool),
    /// Shortcut for opening a new state.
    OpenState,
    /// Input to toggle snapping.
    ToggleSnapping,
    /// Input to toggle editor.
    ToggleEditor,
    /// Shortcut for searching.
    Search,
    /// Shortcut for starting with new net.
    New,
    /// Input to toggle simulation mode.
    ToggleSimulation,
    /// Shortcut to add new simulation state.
    AddState,
    /// Copy shortcut.
    Copy,
    /// Cut shortcut.
    Cut,
    /// Paste shortcut.
    Paste,
    /// Input to switch to default mode.
    DefaultMode,
    /// Input to switch to state mode.
    StateMode,
    /// Input to switch to action mode.
    ActionMode,
}

fn apply_action<R: Renderer>(editor: &mut Editor<R>, action: InputAction) {
    use InputAction::*;
    match action {
        Escape => editor.escape(),
        Left(multi) => editor.move_text_cursor(false, multi),
        Right(multi) => editor.move_text_cursor(true, multi),
        Up => editor.move_line(false),
        Down => editor.move_line(true),
        PageUp => editor.move_page(false),
        PageDown => editor.move_page(true),
        Home(all_lines) => editor.move_text_cursor_border(false, all_lines),
        End(all_lines) => editor.move_text_cursor_border(true, all_lines),
        Cycle(forward) => editor.cycle(forward),
        Add => editor.start_nodes(),
        Delete => editor.remove_nodes(),
        SaveNet(force_path) => editor.save(force_path),
        OpenNet(force_path) => editor.load(force_path),
        SaveState(force_path) => editor.save_progress(force_path),
        OpenState => editor.load_progress(),
        ToggleSnapping => editor.toggle_snapping(),
        ToggleEditor => editor.toggle_editor(),
        Search => editor.start_search_mode(),
        New => editor.load_new(),
        ToggleSimulation => editor.switch_mode(),
        AddState => editor.add_state(),
        Copy => editor.copy_selected(),
        Cut => editor.cut_selected(),
        Paste => editor.paste(),
        DefaultMode => editor.set_view_mode(ViewMode::Default),
        StateMode => editor.set_view_mode(ViewMode::State),
        ActionMode => editor.set_view_mode(ViewMode::Actions),
    }
}

/// Event for different kinds of input.
pub enum InputEvent {
    /// Modifier updates.
    Modifiers(Modifiers),
    /// Input action.
    Action(InputAction),
    /// Mouse button input.
    Select {
        /// Indicates if the primary mouse button is pressed or released.
        primary: bool,
        /// Indicates if the primary mouse button is pressed down.
        down: bool,
    },
    /// Mouse cursor moved.
    Cursor(f32, f32),
    /// Got char by text input.
    Text(char),
    /// Zoom input.
    Zoom(f32),
    /// Resize input.
    Resize(f32, f32),
    /// Quit input.
    Quit,
}

fn input<R: Renderer>(editor: &mut Editor<R>, event: InputEvent) -> bool {
    use InputEvent::*;
    match event {
        Resize(width, height) => editor.resize(width, height),
        Action(action) => apply_action(editor, action),
        Text(c) => editor.text_input(c),
        Zoom(roll) => editor.zoom(2.0f32.powf(roll / -0x10 as f32)),
        Modifiers(modifiers) => editor.refresh_modifiers(modifiers),
        Select {
            primary,
            down: false,
        } => editor.grab(primary),
        Select {
            primary,
            down: true,
        } => editor.release(primary),
        Cursor(x, y) => editor.set_cursor(x, y),
        Quit => {
            if editor.ensure_saved(false) {
                return true;
            }
        }
    }
    false
}
