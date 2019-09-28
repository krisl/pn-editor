mod render;
use render::*;

use nalgebra::{Point2, Vector2};

use pns::{DynamicNet, Net, SafeNet, SimulatedNet, State};

use std::{
    fs::File,
    io::{BufRead, BufReader, Write},
};

const W: usize = 16 * 60;
const B: usize = 0x40;
const H: usize = 9 * 60;

fn main() {
    let (mut ctx, event_loop) = context(W as f32, H as f32, "Petri netidor", "porky11");
    let editor = Editor::new(Context { ggez: &mut ctx });
    start(editor, ctx, event_loop);
}

struct Node {
    pos: Point2<f32>,
    vel: Vector2<f32>,
    text: Text,
}

#[derive(PartialEq, Copy, Clone)]
enum NodeKind {
    Transition,
    Place,
}

#[derive(PartialEq, Copy, Clone)]
enum GrabKind {
    Move,
    Connect,
}

impl Node {
    fn new(pos: Point2<f32>, text: Text) -> Node {
        Node {
            pos,
            vel: Vector2::new(0.0, 0.0),
            text,
        }
    }
}

#[derive(Debug)]
enum FileAction {
    Save,
    Load,
}

#[derive(Debug, PartialEq, Clone)]
enum NodeEdit {
    Place(usize),
    Transition(usize, String),
}

#[derive(Debug)]
enum Edit {
    Nodes(Vec<NodeEdit>),
    File(FileAction),
}

#[derive(Copy, Clone)]
struct NodeId {
    kind: NodeKind,
    index: usize,
}

struct Grab {
    kind: GrabKind,
    pos: Point2<f32>,
}

#[derive(PartialEq)]
enum ViewMode {
    Default,
    State,
    Actions,
}

struct Editor {
    net: DynamicNet,
    place_nodes: Vec<Node>,
    transition_nodes: Vec<Node>,
    window_size: Vector2<f32>,
    circle: Mesh,
    circle_outline: Mesh,
    circle_marked: Mesh,
    rectangle: Mesh,
    rectangle_outline: Mesh,
    rectangle_marked: Mesh,
    top: Mesh,
    edit: Option<Edit>,
    grab: Option<Grab>,
    pull: bool,
    multi: bool,
    create: bool,
    remove: bool,
    view_mode: ViewMode,
    file_path: String,
    simulation: Option<usize>,
    mouse_pos: Point2<f32>,
    offset: Vector2<f32>,
}

impl Editor {
    fn new(mut ctx: Context<'_>) -> Editor {
        let net = Net::new();

        let place_nodes = Vec::new();

        let transition_nodes = Vec::new();

        let outline_color = [0.0, 0.0, 0.0, 1.0];
        let outline_stroke = 1.5;
        let marked_color = [0.5, 0.0, 0.5, 1.0];
        let marked_stroke = 3.0;

        Editor {
            net: net.dynamic(),
            place_nodes,
            transition_nodes,
            window_size: Vector2::new(W as f32, H as f32),
            circle: ctx.new_circle(
                DrawMode::fill(),
                [0.0, 0.0],
                0x10 as f32,
                [1.0, 1.0, 1.0, 1.0],
            ),
            circle_outline: ctx.new_circle(
                DrawMode::stroke(outline_stroke),
                [0.0, 0.0],
                0x10 as f32,
                outline_color,
            ),
            circle_marked: ctx.new_circle(
                DrawMode::stroke(marked_stroke),
                [0.0, 0.0],
                0x10 as f32,
                marked_color,
            ),
            rectangle: ctx.new_rectangle(
                DrawMode::fill(),
                Rect::new(-0x40 as f32, -0x10 as f32, 0x80 as f32, 0x20 as f32),
                [1.0, 1.0, 1.0, 1.0],
            ),
            rectangle_outline: ctx.new_rectangle(
                DrawMode::stroke(outline_stroke),
                Rect::new(-0x40 as f32, -0x10 as f32, 0x80 as f32, 0x20 as f32),
                outline_color,
            ),
            rectangle_marked: ctx.new_rectangle(
                DrawMode::stroke(marked_stroke),
                Rect::new(-0x40 as f32, -0x10 as f32, 0x80 as f32, 0x20 as f32),
                marked_color,
            ),
            top: ctx.new_rectangle(
                DrawMode::fill(),
                Rect::new(0.0, 0.0, W as f32, 0x20 as f32),
                [0.0, 0.0, 0.0, 1.0],
            ),
            edit: None,
            grab: None,
            pull: false,
            multi: false,
            create: false,
            remove: false,
            view_mode: ViewMode::Default,
            file_path: "examples/example".to_string(),
            simulation: None,
            mouse_pos: Point2::new(0.0, 0.0),
            offset: Vector2::new(0.0, 0.0),
        }
    }

    // helpers

    fn reset<Net: SafeNet, T: IntoIterator<Item = String>>(&mut self, net: Net, names: T) {
        let mut names = names.into_iter();
        let places = net.places();
        let mut place_nodes = Vec::with_capacity(places.len());

        let transitions = net.transitions();
        let mut transition_nodes = Vec::with_capacity(transitions.len());

        let r = self.window_size.x as usize - B;

        for (i, count) in net.initial_token_counts().iter().enumerate() {
            let mut text = Text::new(count.to_string());
            text.set_bounds(Point2::new(0x20 as f32, 0x20 as f32), Align::Center);
            let node = Node {
                pos: Point2::new(
                    (B + i * 0x100 % r) as f32,
                    (B + i * 0x100 / r * 0x40) as f32,
                ),
                vel: Vector2::new(0.0, 0.0),
                text,
            };
            place_nodes.push(node);
        }

        for i in 0..(net.transitions().len() as usize) {
            let name = names.next().unwrap_or(String::new());
            let mut text = Text::new(name);
            text.set_bounds(Point2::new(0x80 as f32, 0x20 as f32), Align::Center);
            let node = Node {
                pos: Point2::new(
                    (B + (0x80 + i * 0x100) % r) as f32,
                    (B + (0x80 + i * 0x100) / r * 0x40) as f32,
                ),
                vel: Vector2::new(0.0, 0.0),
                text,
            };
            transition_nodes.push(node);
        }

        self.net = net.dynamic();

        self.place_nodes = place_nodes;
        self.transition_nodes = transition_nodes;

        self.simulation = None;
    }

    fn add_transition(&mut self, tid: usize, pos: Point2<f32>) -> NodeEdit {
        let name = if tid == 0 {
            "Intro".to_string()
        } else {
            format!("Act {}", tid)
        };
        let mut text = Text::new(name.clone());
        text.set_bounds(Point2::new(0x80 as f32, 0x20 as f32), Align::Center);
        self.transition_nodes.push(Node::new(pos, text));
        NodeEdit::Transition(tid, name)
    }

    fn add_place(&mut self, pid: usize, pos: Point2<f32>) -> NodeEdit {
        let net = &mut self.net;
        let mut text = Text::new(net.safe().initial_token_counts()[pid].to_string());
        text.set_bounds(Point2::new(0x20 as f32, 0x20 as f32), Align::Center);
        self.place_nodes.push(Node::new(pos, text));
        NodeEdit::Place(pid)
    }

    fn click_info(&mut self, pos: Point2<f32>) -> Option<NodeId> {
        if self.view_mode != ViewMode::State {
            for (id, node) in self.transition_nodes.iter().enumerate().rev() {
                if node.pos.x - (0x40 as f32) < pos.x
                    && pos.x < node.pos.x + 0x40 as f32
                    && node.pos.y - (0x10 as f32) < pos.y
                    && pos.y < node.pos.y + 0x10 as f32
                {
                    return Some(NodeId {
                        kind: NodeKind::Transition,
                        index: id,
                    });
                }
            }
        }

        if self.view_mode != ViewMode::Actions {
            for (id, node) in self.place_nodes.iter().enumerate().rev() {
                if (node.pos - pos).norm() < 0x10 as f32 {
                    return Some(NodeId {
                        kind: NodeKind::Place,
                        index: id,
                    });
                }
            }
        }
        None
    }

    fn switch_mode(&mut self) {
        use DynamicNet::*;
        if let Some(index) = &mut self.simulation {
            if let Simulated(net) = &self.net {
                *index += 1;
                if *index == net.len() {
                    *index = 0;
                }
            }
        } else {
            unsafe {
                let mut old_net = std::mem::uninitialized();
                std::mem::swap(&mut self.net, &mut old_net);
                let mut new_net = match old_net {
                    Default(net) => Simulated(SimulatedNet::new(net)),
                    Simulated(net) => Default(net.release()),
                };
                std::mem::swap(&mut self.net, &mut new_net);
                std::mem::forget(new_net);
            }
        }
    }

    fn switch_simulation(&mut self) {
        self.grab = None;
        if let DynamicNet::Default(_) = self.net {
            self.switch_mode();
        }
        if let DynamicNet::Simulated(net) = &mut self.net {
            if let Some(_index) = self.simulation {
                self.simulation = None;
            } else {
                if net.states().is_empty() {
                    net.add_state();
                }
                self.simulation = Some(0);
            }
        }
    }

    fn token_count(&self, index: usize) -> u32 {
        if let (DynamicNet::Simulated(net), Some(state_index)) = (&self.net, self.simulation) {
            net.states()[state_index].token_counts()[index]
        } else {
            self.net.safe().initial_token_counts()[index]
        }
    }

    fn is_simulated(&self) -> bool {
        if let Some(_) = self.net.simulated() {
            true
        } else {
            false
        }
    }

    fn relative_mouse_pos(&self) -> Point2<f32> {
        self.mouse_pos + self.offset
    }

    // edit

    fn start_nodes(&mut self) {
        if let Some(Edit::Nodes(nodes)) = &self.edit {
            for node in nodes {
                if let &NodeEdit::Place(pid) = node {
                    let net = self.net.safe_mut();
                    let new_count = net.start(pid as u32, 1);
                    let mut text = Text::new(new_count.to_string());
                    text.set_bounds(Point2::new(0x20 as f32, 0x20 as f32), Align::Center);
                    self.place_nodes[pid].text = text;
                }
            }
        }
    }

    fn remove_nodes(&mut self) {
        if let Some(Edit::Nodes(nodes)) = &mut self.edit {
            for node in nodes {
                match node {
                    NodeEdit::Place(pid) => {
                        if self.view_mode == ViewMode::Actions {
                            continue;
                        }
                        self.net.safe_mut().remove_place(*pid as u32)
                    }
                    NodeEdit::Transition(tid, name) => {
                        if self.view_mode == ViewMode::State {
                            continue;
                        }
                        if let Some(net) = self.net.default_mut() {
                            net.remove_transition(*tid as u32);
                            name.clear()
                        }
                    }
                }
            }
        }
    }

    fn text_input(&mut self, character: char) {
        let backspace = character == '\x08';

        if character == '\r' || character == '\n' {
            if let Some(Edit::File(action)) = &self.edit {
                use FileAction::*;
                if let Some(index) = self.simulation {
                    let pni = format!("{}.pni", self.file_path);
                    if let DynamicNet::Simulated(net) = &mut self.net {
                        match action {
                            Save => {
                                net.states()[index].save(&pni);
                            }
                            Load => {
                                let mut success = false;
                                net.with(|net, states| {
                                    if let Some(state) = State::load(net, &pni) {
                                        states.push(state);
                                        success = true;
                                    }
                                });
                                if success {
                                    self.simulation = Some(net.states().len() - 1);
                                }
                            }
                        }
                    }
                } else {
                    let pns = format!("{}.pns", self.file_path);
                    let pnk = format!("{}.pnk", self.file_path);
                    let pnl = format!("{}.pnl", self.file_path);

                    match action {
                        Save => {
                            let net = self.net.safe();
                            if let (Ok(mut keys), Ok(mut layout)) =
                                (File::create(pnk), File::create(pnl))
                            {
                                net.save(&pns);
                                for node in self.transition_nodes.iter() {
                                    let line = &node.text.fragments()[0].text;
                                    let _failed = writeln!(keys, "{}", line);
                                    unsafe {
                                        let _failed =
                                            layout.write_all(&std::mem::transmute::<_, [u8; 8]>(
                                                node.pos,
                                            ));
                                    }
                                }
                                for node in self.place_nodes.iter() {
                                    unsafe {
                                        let _failed =
                                            layout.write_all(&std::mem::transmute::<_, [u8; 8]>(
                                                node.pos,
                                            ));
                                    }
                                }
                            }
                        }
                        Load => {
                            let mut names = Vec::new();
                            if let Ok(file) = File::open(pnk) {
                                for line in BufReader::new(file).lines() {
                                    if let Ok(line) = line {
                                        names.push(line)
                                    } else {
                                        return;
                                    }
                                }
                            }
                            if let Some(net) = Net::load(&pns) {
                                self.reset(net, names);
                            }
                            if let Ok(mut layout) = File::open(pnl) {
                                for node in self.transition_nodes.iter_mut() {
                                    use std::io::Read;
                                    unsafe {
                                        let mut buffer: [u8; 8] = std::mem::uninitialized();
                                        let _failed = layout.read(&mut buffer);
                                        node.pos = std::mem::transmute(buffer);
                                    }
                                }
                                for node in self.place_nodes.iter_mut() {
                                    use std::io::Read;
                                    unsafe {
                                        let mut buffer: [u8; 8] = std::mem::uninitialized();
                                        let _failed = layout.read(&mut buffer);
                                        node.pos = std::mem::transmute(buffer);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            self.edit = None;
        } else if backspace || !self.create {
            if let Some(edit) = &mut self.edit {
                use Edit::*;

                match edit {
                    File(_) => {
                        let text = &mut self.file_path;
                        if character.is_alphanumeric() {
                            text.push(character);
                        } else if character.is_whitespace() {
                            text.push(' ');
                        } else if backspace {
                            if self.create {
                                while let Some(c) = text.pop() {
                                    if !c.is_alphanumeric() {
                                        break;
                                    }
                                }
                            } else {
                                text.pop();
                            }
                        } else {
                            if "/\\.-_".contains(character) {
                                text.push(character);
                            }
                        }
                    }
                    Nodes(nodes) => {
                        for node in nodes {
                            if let NodeEdit::Transition(tid, text) = node {
                                if character.is_alphanumeric() {
                                    text.push(character);
                                } else if character.is_whitespace() {
                                    text.push(' ');
                                } else if backspace {
                                    if self.create {
                                        while let Some(c) = text.pop() {
                                            if !c.is_alphanumeric() {
                                                break;
                                            }
                                        }
                                    } else {
                                        text.pop();
                                    }
                                }

                                let mut text = Text::new(text.clone());
                                text.set_bounds(
                                    Point2::new(0x80 as f32, 0x20 as f32),
                                    Align::Center,
                                );
                                self.transition_nodes[*tid].text = text;
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Handler for Editor {
    fn handle(&mut self, mut ctx: Context, event: HandlerEvent) {
        use HandlerEvent::*;
        match event {
            Resize { width, height } => {
                self.window_size = Vector2::new(width, height);
                ctx.resize(width, height);
                self.top = ctx.new_rectangle(
                    DrawMode::fill(),
                    Rect::new(0.0, 0.0, width, 0x20 as f32),
                    [0.0, 0.0, 0.0, 1.0],
                )
            }
            Key {
                keycode,
                down: true,
            } => {
                use KeyCode::*;

                match keycode {
                    Escape => self.edit = None,
                    LControl | RControl => self.create = true,
                    LShift | RShift => self.multi = true,
                    LAlt | RAlt => self.remove = true,
                    Tab => self.switch_mode(),
                    Add => self.start_nodes(),
                    Delete => self.remove_nodes(),
                    _ => (),
                }
                if self.create {
                    match keycode {
                        Space => self.pull = true,
                        S => self.edit = Some(Edit::File(FileAction::Save)),
                        L => self.edit = Some(Edit::File(FileAction::Load)),
                        R => self.reset(Net::new(), Vec::new()),
                        P => self.switch_simulation(),
                        A => {
                            if let DynamicNet::Simulated(net) = &mut self.net {
                                net.add_state();
                                self.simulation = Some(net.states().len() - 1);
                            }
                        }
                        Key1 => self.view_mode = ViewMode::Default,
                        Key2 => self.view_mode = ViewMode::State,
                        Key3 => self.view_mode = ViewMode::Actions,
                        _ => (),
                    }
                }
            }
            Key {
                keycode,
                down: false,
            } => {
                use KeyCode::*;
                match keycode {
                    Space => self.pull = false,
                    LControl | RControl => self.create = false,
                    LShift | RShift => self.multi = false,
                    LAlt | RAlt => self.remove = false,
                    _ => (),
                }
            }
            TextInput(character) => self.text_input(character),
            MouseClick {
                button,
                down: false,
            } => {
                if button == MouseButton::Right {
                    if let Some(Grab {
                        kind: GrabKind::Connect,
                        ..
                    }) = self.grab
                    {
                        let mut node_ids = Vec::new();
                        if let Some(Edit::Nodes(nodes)) = &mut self.edit {
                            for node in nodes {
                                use NodeEdit::*;
                                let node_id = match node {
                                    Place(index) => NodeId {
                                        kind: NodeKind::Place,
                                        index: *index,
                                    },
                                    Transition(index, _) => NodeId {
                                        kind: NodeKind::Transition,
                                        index: *index,
                                    },
                                };
                                node_ids.push(node_id);
                            }
                        }
                        for node_id in node_ids {
                            if let Some(connect_node) = self.click_info(self.relative_mouse_pos()) {
                                if connect_node.kind != node_id.kind {
                                    use NodeKind::*;
                                    match node_id.kind {
                                        Place => {
                                            if self.view_mode == ViewMode::Actions {
                                                continue;
                                            }
                                            if self.remove {
                                                self.net.safe_mut().disconnect_in(
                                                    connect_node.index as u32,
                                                    node_id.index as u32,
                                                );
                                            } else {
                                                if let Some(net) = self.net.default_mut() {
                                                    net.connect_in(
                                                        connect_node.index as u32,
                                                        node_id.index as u32,
                                                    );
                                                }
                                            }
                                        }
                                        Transition => {
                                            if self.view_mode == ViewMode::State {
                                                continue;
                                            }
                                            if self.remove {
                                                if let Some(net) = self.net.default_mut() {
                                                    net.disconnect_out(
                                                        node_id.index as u32,
                                                        connect_node.index as u32,
                                                    );
                                                }
                                            } else {
                                                self.net.safe_mut().connect_out(
                                                    node_id.index as u32,
                                                    connect_node.index as u32,
                                                );
                                            }
                                        }
                                    };
                                } else if node_id.index != connect_node.index || self.create {
                                    use NodeKind::*;
                                    let nodes = match node_id.kind {
                                        Place => &mut self.place_nodes,
                                        Transition => &mut self.transition_nodes,
                                    };
                                    let node_pos = nodes[node_id.index].pos;
                                    let other_pos = nodes[connect_node.index].pos;
                                    let new_id = match node_id.kind {
                                        Place => self.net.safe_mut().add_transition(),
                                        Transition => self.net.safe_mut().add_place(),
                                    };
                                    let new_pos = node_pos
                                        + (other_pos - node_pos) / 4.0
                                        + (self.relative_mouse_pos() - node_pos) / 4.0;
                                    match node_id.kind {
                                        Place => {
                                            /*if self.create {
                                                unimplemented!();
                                            } else*/
                                            {
                                                if let Some(net) = self.net.default_mut() {
                                                    net.connect_in(new_id, node_id.index as u32);
                                                    net.connect_out(
                                                        new_id,
                                                        connect_node.index as u32,
                                                    );
                                                    let transition = self
                                                        .add_transition(new_id as usize, new_pos);
                                                    self.edit = Some(Edit::Nodes(vec![transition]));
                                                }
                                            }
                                        }
                                        Transition => {
                                            /*if self.create {
                                                unimplemented!();
                                            } else*/
                                            {
                                                if let Some(net) = self.net.default_mut() {
                                                    net.connect_in(
                                                        connect_node.index as u32,
                                                        new_id,
                                                    );
                                                    net.connect_out(node_id.index as u32, new_id);
                                                    let place =
                                                        self.add_place(new_id as usize, new_pos);
                                                    self.edit = Some(Edit::Nodes(vec![place]));
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if self.create {
                                use NodeKind::*;
                                match node_id.kind {
                                    Place => {
                                        if self.view_mode == ViewMode::State {
                                            let pos = self.place_nodes[node_id.index].pos;
                                            let new_id = self
                                                .net
                                                .safe_mut()
                                                .add_connected_transition(&[node_id.index as u32]);
                                            let transition = self.add_transition(
                                                new_id as usize,
                                                pos + (self.relative_mouse_pos() - pos) / 2.0,
                                            );
                                            let connect_id = self.net.safe_mut().add_place();
                                            self.net
                                                .safe_mut()
                                                .connect_out(new_id as u32, connect_id);
                                            let place = self.add_place(
                                                connect_id as usize,
                                                self.relative_mouse_pos(),
                                            );
                                            self.edit = Some(Edit::Nodes(vec![transition, place]));
                                        } else {
                                            let connect_id = self
                                                .net
                                                .safe_mut()
                                                .add_connected_transition(&[node_id.index as u32]);
                                            let transition = self.add_transition(
                                                connect_id as usize,
                                                self.relative_mouse_pos(),
                                            );
                                            self.edit = Some(Edit::Nodes(vec![transition]));
                                        }
                                    }
                                    Transition => {
                                        if self.view_mode == ViewMode::Actions {
                                            let pos = self.transition_nodes[node_id.index].pos;
                                            let new_id = self.net.safe_mut().add_place();
                                            self.net
                                                .safe_mut()
                                                .connect_out(node_id.index as u32, new_id);
                                            let place = self.add_place(
                                                new_id as usize,
                                                pos + (self.relative_mouse_pos() - pos) / 2.0,
                                            );
                                            let connect_id = self
                                                .net
                                                .safe_mut()
                                                .add_connected_transition(&[new_id as u32]);
                                            let transition = self.add_transition(
                                                connect_id as usize,
                                                self.relative_mouse_pos(),
                                            );
                                            self.edit = Some(Edit::Nodes(vec![place, transition]));
                                        } else {
                                            let connect_id = self.net.safe_mut().add_place();
                                            self.net
                                                .safe_mut()
                                                .connect_out(node_id.index as u32, connect_id);
                                            let place = self.add_place(
                                                connect_id as usize,
                                                self.relative_mouse_pos(),
                                            );
                                            self.edit = Some(Edit::Nodes(vec![place]));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                self.grab = None;
            }

            MouseClick { button, down: true } => {
                use MouseButton::*;
                let special = match button {
                    Left => false,
                    Right => true,
                    _ => return,
                };

                if let Some(node_id) = self.click_info(self.relative_mouse_pos()) {
                    if let Some(index) = self.simulation {
                        self.edit = None;
                        if let NodeKind::Transition = node_id.kind {
                            if let Some(net) = self.net.simulated_mut() {
                                let state = &mut net.states_mut()[index];
                                if special == state.forward {
                                    state.reverse();
                                }
                                let fire = state.fire();
                                for (i, id) in fire.transitions.iter().enumerate() {
                                    if *id == node_id.index as u32 {
                                        fire.finish(i as u32);
                                        break;
                                    }
                                }
                            }
                        }
                    } else {
                        use NodeKind::*;
                        let grab_pos = self.relative_mouse_pos();
                        let node = match node_id.kind {
                            Transition => &mut self.transition_nodes[node_id.index],
                            Place => &mut self.place_nodes[node_id.index],
                        };
                        let new_node = match node_id.kind {
                            Transition => NodeEdit::Transition(
                                node_id.index,
                                node.text.fragments()[0].text.clone(),
                            ),
                            Place => NodeEdit::Place(node_id.index),
                        };
                        if let (true, Some(Edit::Nodes(nodes))) = (self.multi, &mut self.edit) {
                            nodes.push(new_node.clone());
                        }
                        let net = self.net.safe_mut();
                        if self.create && !special {
                            if let Some(Edit::Nodes(nodes)) = &mut self.edit {
                                let mut node_infos = Vec::new();
                                for node in nodes {
                                    use NodeEdit::*;
                                    let node_info = match node {
                                        Transition(id, _) => {
                                            if self.view_mode == ViewMode::State {
                                                continue;
                                            }
                                            let index =
                                                net.duplicate_transition(*id as u32) as usize;
                                            let pos = self.transition_nodes[*id].pos;
                                            let node_id = NodeId {
                                                kind: NodeKind::Transition,
                                                index,
                                            };
                                            (node_id, pos)
                                        }
                                        Place(id) => {
                                            if self.view_mode == ViewMode::Actions {
                                                continue;
                                            }
                                            let index = net.duplicate_place(*id as u32) as usize;
                                            let pos = self.place_nodes[*id].pos;
                                            let node_id = NodeId {
                                                kind: NodeKind::Place,
                                                index,
                                            };
                                            (node_id, pos)
                                        }
                                    };
                                    node_infos.push(node_info);
                                }
                                let mut new_nodes = Vec::new();
                                for (node_id, pos) in node_infos {
                                    use NodeKind::*;
                                    match node_id.kind {
                                        Transition => {
                                            if self.view_mode == ViewMode::State {
                                                continue;
                                            }
                                            let transition =
                                                self.add_transition(node_id.index, pos);
                                            new_nodes.push(transition);
                                        }
                                        Place => {
                                            if self.view_mode == ViewMode::Actions {
                                                continue;
                                            }
                                            let place = self.add_place(node_id.index, pos);
                                            new_nodes.push(place);
                                        }
                                    }
                                }
                                self.edit = Some(Edit::Nodes(new_nodes));
                            }
                        } else {
                            use GrabKind::*;
                            let grab_kind = if special { Connect } else { Move };
                            self.grab = Some(Grab {
                                pos: grab_pos,
                                kind: grab_kind,
                            });
                        }
                        if let (true, Some(Edit::Nodes(nodes))) =
                            (self.multi || (self.remove && !special), &mut self.edit)
                        {
                            let mut found = false;
                            for (i, node) in nodes.iter().enumerate() {
                                if *node == new_node {
                                    if self.remove && !special {
                                        nodes.remove(i);
                                    }
                                    found = true;
                                    self.grab = None;
                                    break;
                                }
                            }
                            if !found {
                                if self.multi {
                                    nodes.push(new_node);
                                }
                            }
                        } else if !self.multi {
                            self.edit = Some(Edit::Nodes(vec![new_node]));
                        }
                    }
                } else if self.create {
                    let net = self.net.safe_mut();
                    let new_node = if special {
                        if self.view_mode == ViewMode::Actions {
                            return;
                        }
                        let pid = net.add_place() as usize;
                        self.add_place(pid, self.relative_mouse_pos())
                    } else {
                        if self.view_mode == ViewMode::State {
                            return;
                        }
                        let tid = net.add_transition() as usize;
                        self.add_transition(tid, self.relative_mouse_pos())
                    };
                    if let (true, Some(Edit::Nodes(nodes))) = (self.multi, &mut self.edit) {
                        nodes.push(new_node);
                    } else {
                        self.edit = Some(Edit::Nodes(vec![new_node]));
                    }
                    self.grab = Some(Grab {
                        pos: self.relative_mouse_pos(),
                        kind: GrabKind::Move,
                    });
                } else {
                    self.edit = None
                }
            }

            MouseMove { x, y } => {
                self.mouse_pos = Point2::new(x, y);
            }

            Update => {
                let window_left = self.mouse_pos.x - self.window_size.x / 4.0;
                if window_left < 0.0 {
                    self.offset.x += window_left / 0x10 as f32;
                }
                let window_right = 1.0 - self.mouse_pos.x + self.window_size.x * 3.0 / 4.0;
                if window_right < 0.0 {
                    self.offset.x -= window_right / 0x10 as f32;
                }
                let window_up = self.mouse_pos.y - self.window_size.y / 4.0;
                if window_up < 0.0 {
                    self.offset.y += window_up / 0x10 as f32;
                }
                let window_down = 1.0 - self.mouse_pos.y + self.window_size.y * 3.0 / 4.0;
                if window_down < 0.0 {
                    self.offset.y -= window_down / 0x10 as f32;
                }

                if self.pull {
                    let net = self.net.safe();
                    for (node, place) in self.place_nodes.iter_mut().zip(net.places()) {
                        for tid in place.next().iter().chain(place.prev()) {
                            let next_node = &mut self.transition_nodes[*tid as usize];
                            let disvec = next_node.pos - node.pos;
                            let dis = disvec.norm();
                            let dir = disvec / dis;
                            let acc = (0x80 as f32 - dis) / 0x40 as f32;
                            let accvec = dir * acc;
                            node.vel -= accvec;
                            next_node.vel += accvec;
                        }
                    }
                }

                const F: i32 = 4;

                let relative_mouse_pos = self.relative_mouse_pos();
                if let Some(Grab {
                    pos: grab_pos,
                    kind: GrabKind::Move,
                }) = &mut self.grab
                {
                    let accvec: Vector2<f32> = relative_mouse_pos - *grab_pos;

                    if let Some(Edit::Nodes(nodes)) = &self.edit {
                        for node in nodes {
                            use NodeEdit::*;
                            let node = match node {
                                Place(index) => &mut self.place_nodes[*index],
                                Transition(index, _) => &mut self.transition_nodes[*index],
                            };
                            node.vel += accvec / F as f32;
                        }
                    }
                    *grab_pos += accvec;

                    match self.view_mode {
                        ViewMode::Actions => {
                            for (node, place) in
                                self.place_nodes.iter_mut().zip(self.net.safe().places())
                            {
                                if place.next_count == 0 || place.prev_count == 0 {
                                    continue;
                                }
                                let mut next_offset = Vector2::new(0.0, 0.0);
                                let mut prev_offset = Vector2::new(0.0, 0.0);

                                for tid in place.next() {
                                    let next_node = &mut self.transition_nodes[*tid as usize];
                                    next_offset += next_node.pos - node.pos;
                                }

                                for tid in place.prev() {
                                    let prev_node = &mut self.transition_nodes[*tid as usize];
                                    prev_offset += prev_node.pos - node.pos;
                                }

                                let offset = (next_offset / place.next_count as f32
                                    + prev_offset / place.prev_count as f32)
                                    / 2.0;
                                node.vel += offset / F as f32;
                            }
                        }

                        ViewMode::State => {
                            for (node, transition) in self
                                .transition_nodes
                                .iter_mut()
                                .zip(self.net.safe().transitions())
                            {
                                if transition.next_count == 0 || transition.prev_count == 0 {
                                    continue;
                                }
                                let mut next_offset = Vector2::new(0.0, 0.0);
                                let mut prev_offset = Vector2::new(0.0, 0.0);

                                for pid in transition.next() {
                                    let next_node = &mut self.place_nodes[*pid as usize];
                                    next_offset += next_node.pos - node.pos;
                                }

                                for pid in transition.prev() {
                                    let prev_node = &mut self.place_nodes[*pid as usize];
                                    prev_offset += prev_node.pos - node.pos;
                                }

                                let offset = (next_offset / transition.next_count as f32
                                    + prev_offset / transition.prev_count as f32)
                                    / 2.0;
                                node.vel += offset / F as f32;
                            }
                        }

                        ViewMode::Default => (),
                    }
                }

                for node in self
                    .place_nodes
                    .iter_mut()
                    .chain(self.transition_nodes.iter_mut())
                {
                    node.pos += node.vel;
                    node.vel *= (F - 1) as f32 / F as f32
                }
            }

            Draw => {
                let color = if self.is_simulated() {
                    [0.5, 0.5, 0.75, 1.0]
                } else {
                    [0.5, 0.5, 0.25, 1.0]
                };

                ctx.clear(color);

                for (node, place) in self.place_nodes.iter_mut().zip(self.net.safe().places()) {
                    for tid in place.next() {
                        let next_node = &mut self.transition_nodes[*tid as usize];
                        let vp = (next_node.pos - node.pos).normalize();
                        let apos = Point2::new(-vp.y, vp.x) * 4.0;

                        if next_node.pos != node.pos {
                            let line = unsafe {
                                ctx.new_line(
                                    std::mem::transmute::<_, [f32; 2]>(next_node.pos),
                                    std::mem::transmute::<_, [f32; 2]>(node.pos),
                                    4.0,
                                    [1.0, 0.5, 0.0, 1.0],
                                )
                            };
                            ctx.draw(&line, DrawParam::default().dest(apos - self.offset));
                        }
                    }

                    for tid in place.prev() {
                        let prev_node = &mut self.transition_nodes[*tid as usize];
                        let vp = (prev_node.pos - node.pos).normalize();
                        let apos = Point2::new(vp.y, -vp.x) * 4.0;

                        if prev_node.pos != node.pos {
                            let line = unsafe {
                                ctx.new_line(
                                    std::mem::transmute::<_, [f32; 2]>(prev_node.pos),
                                    std::mem::transmute::<_, [f32; 2]>(node.pos),
                                    4.0,
                                    [0.0, 0.5, 1.0, 1.0],
                                )
                            };
                            ctx.draw(&line, DrawParam::default().dest(apos - self.offset));
                        }
                    }
                }

                if self.view_mode != ViewMode::Actions {
                    for (index, node) in self.place_nodes.iter().enumerate() {
                        let count = self.token_count(index);
                        let place_color = if count == 0 {
                            Color::new(1.0, 0.0, 0.0, 1.0)
                        } else {
                            Color::new(0.0, 0.0, 1.0, 1.0)
                        };
                        let mut text = Text::new(count.to_string());
                        text.set_bounds(Point2::new(0x20 as f32, 0x20 as f32), Align::Center);
                        ctx.draw(
                            &self.circle,
                            DrawParam::default()
                                .dest(node.pos - self.offset)
                                .color(place_color),
                        );
                        ctx.draw(
                            &self.circle_outline,
                            DrawParam::default()
                                .dest(node.pos - self.offset)
                                .color(place_color),
                        );
                        ctx.draw(
                            &text,
                            DrawParam::default()
                                .dest(
                                    node.pos - Vector2::new(0x10 as f32, 0x8 as f32) - self.offset,
                                )
                                .color(BLACK),
                        );
                    }
                }

                if self.view_mode != ViewMode::State {
                    for node in self.transition_nodes.iter() {
                        ctx.draw(
                            &self.rectangle,
                            DrawParam::default()
                                .dest(node.pos - self.offset)
                                .color(WHITE),
                        );
                        ctx.draw(
                            &self.rectangle_outline,
                            DrawParam::default()
                                .dest(node.pos - self.offset)
                                .color(WHITE),
                        );
                        ctx.draw(
                            &node.text,
                            DrawParam::default()
                                .dest(
                                    node.pos - Vector2::new(0x40 as f32, 0x10 as f32) - self.offset,
                                )
                                .color(BLACK),
                        )
                    }
                }

                if let Some(edit) = &self.edit {
                    match edit {
                        Edit::File(_) => {
                            let text = Text::new(self.file_path.clone());
                            ctx.draw(&self.top, DrawParam::default());
                            ctx.draw(&text, DrawParam::default());
                        }
                        Edit::Nodes(nodes) => {
                            for node in nodes {
                                match node {
                                    NodeEdit::Place(pid) => {
                                        if self.view_mode == ViewMode::Actions {
                                            continue;
                                        }
                                        let node = &self.place_nodes[*pid as usize];
                                        ctx.draw(
                                            &self.circle_marked,
                                            DrawParam::default().dest(node.pos - self.offset),
                                        )
                                    }
                                    NodeEdit::Transition(tid, _) => {
                                        if self.view_mode == ViewMode::State {
                                            continue;
                                        }
                                        let node = &self.transition_nodes[*tid as usize];
                                        ctx.draw(
                                            &self.rectangle_marked,
                                            DrawParam::default().dest(node.pos - self.offset),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(Grab { pos: grab_pos, .. }) = self.grab {
                    ctx.draw(
                        &self.circle,
                        DrawParam::default()
                            .dest(grab_pos - self.offset)
                            .scale(Vector2::new(0.25, 0.25))
                            .color(Color::new(1.0, 0.0, 1.0, 1.0)),
                    )
                }

                ctx.draw(
                    &self.circle,
                    DrawParam::default()
                        .dest(self.mouse_pos)
                        .scale(Vector2::new(0.25, 0.25))
                        .color(Color::new(0.0, 1.0, 0.0, 1.0)),
                );

                ctx.present()
            }
        }
    }
}
