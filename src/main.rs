mod render;
use render::*;

use nalgebra::{Point2, Vector2};

use tinyfiledialogs::{open_file_dialog, save_file_dialog_with_filter};

use copypasta::{ClipboardContext, ClipboardProvider};

use pns::{DynamicNet, Net, SafeNet, SimulatedNet, State};

use std::{
    collections::HashMap,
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
enum MoveType {
    Nodes,
    View,
}

#[derive(PartialEq, Copy, Clone)]
enum GrabKind {
    Move(MoveType),
    Connect,
    Select,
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

mod edit_list {
    #[derive(PartialEq, Copy, Clone)]
    pub enum NodeKind {
        Transition,
        Place,
    }

    #[derive(Copy, Clone, PartialEq)]
    pub struct NodeId {
        pub kind: NodeKind,
        pub index: usize,
    }

    pub struct EditList {
        nodes: Vec<NodeId>,
        names: Vec<Option<String>>,
    }

    impl EditList {
        pub fn new() -> EditList {
            EditList {
                nodes: Vec::new(),
                names: Vec::new(),
            }
        }

        pub fn is_empty(&self) -> bool {
            self.nodes.is_empty()
        }

        pub fn clear(&mut self) {
            self.nodes.clear();
            self.names.clear();
        }

        pub fn add(&mut self, node: NodeId, name: Option<String>) {
            self.nodes.push(node);
            self.names.push(name);
        }

        pub fn contains(&mut self, node: &NodeId) -> bool {
            self.nodes.contains(node)
        }

        pub fn remove_node(&mut self, node_id: NodeId) {
            for (i, node) in self.nodes.iter().enumerate() {
                if *node == node_id {
                    self.nodes.remove(i);
                    break;
                }
            }
        }

        pub fn merge_into(&mut self, other: EditList) {
            let EditList { names, nodes } = other;
            for (node, name) in nodes.into_iter().zip(names.into_iter()) {
                self.nodes.push(node);
                self.names.push(name);
            }
        }

        pub fn nodes(&self) -> impl Iterator<Item = &NodeId> {
            self.nodes.iter()
        }

        pub fn named_nodes(&self) -> impl Iterator<Item = (&NodeId, &Option<String>)> {
            self.nodes.iter().zip(&self.names)
        }

        pub fn named_nodes_mut(&mut self) -> impl Iterator<Item = (&NodeId, &mut Option<String>)> {
            self.nodes.iter().zip(&mut self.names)
        }
    }
}

use edit_list::{EditList, NodeId, NodeKind};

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
    edit: EditList,
    static_edit: EditList,
    grab: Option<Grab>,
    multi: bool,
    create: bool,
    remove: bool,
    view_mode: ViewMode,
    file_path: String,
    simulation: Option<usize>,
    mouse_pos: Point2<f32>,
    view_offset: Vector2<f32>,
    view_vel: Vector2<f32>,
    clipboard: ClipboardContext,
}

impl Editor {
    fn new(mut ctx: Context<'_>) -> Editor {
        let net = Net::new();

        let place_nodes = Vec::new();

        let transition_nodes = Vec::new();

        let outline_color = [0.0, 0.0, 0.0, 1.0];
        let marked_color = [0.5, 0.0, 0.5, 1.0];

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
                DrawMode::stroke(2.0),
                [0.0, 0.0],
                0x10 as f32,
                outline_color,
            ),
            circle_marked: ctx.new_circle(
                DrawMode::stroke(3.0),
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
                DrawMode::stroke(1.0),
                Rect::new(-0x40 as f32, -0x10 as f32, 0x80 as f32, 0x20 as f32),
                outline_color,
            ),
            rectangle_marked: ctx.new_rectangle(
                DrawMode::stroke(3.0),
                Rect::new(-0x40 as f32, -0x10 as f32, 0x80 as f32, 0x20 as f32),
                marked_color,
            ),
            top: ctx.new_rectangle(
                DrawMode::fill(),
                Rect::new(0.0, 0.0, W as f32, 0x20 as f32),
                [0.0, 0.0, 0.0, 1.0],
            ),
            edit: EditList::new(),
            static_edit: EditList::new(),
            grab: None,
            multi: false,
            create: false,
            remove: false,
            view_mode: ViewMode::Default,
            file_path: "examples/example".to_string(),
            simulation: None,
            mouse_pos: Point2::new(0.0, 0.0),
            view_vel: Vector2::new(0.0, 0.0),
            view_offset: Vector2::new(0.0, 0.0),
            clipboard: ClipboardContext::new().unwrap(),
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
        self.edit = EditList::new();
        self.view_offset = Vector2::new(0.0, 0.0);

        self.simulation = None;
    }

    fn add_transition(&mut self, tid: usize, pos: Point2<f32>) -> (NodeId, Option<String>) {
        let name = if tid == 0 {
            "Intro".to_string()
        } else {
            format!("Act {}", tid)
        };
        let mut text = Text::new(name.clone());
        text.set_bounds(Point2::new(0x80 as f32, 0x20 as f32), Align::Center);
        self.transition_nodes.push(Node::new(pos, text));
        (
            NodeId {
                kind: NodeKind::Transition,
                index: tid,
            },
            Some(name),
        )
    }

    fn add_place(&mut self, pid: usize, pos: Point2<f32>) -> (NodeId, Option<String>) {
        let net = &mut self.net;
        let mut text = Text::new(net.safe().initial_token_counts()[pid].to_string());
        text.set_bounds(Point2::new(0x20 as f32, 0x20 as f32), Align::Center);
        self.place_nodes.push(Node::new(pos, text));
        (
            NodeId {
                kind: NodeKind::Place,
                index: pid,
            },
            None,
        )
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

    fn box_info(&mut self) -> Vec<NodeId> {
        let mut result = Vec::new();
        if let Some(Grab { pos: grab_pos, .. }) = self.grab {
            let pos1 = grab_pos;
            let pos2 = self.relative_mouse_pos();
            let right = pos1.x.max(pos2.x);
            let left = pos1.x.min(pos2.x);
            let top = pos1.y.max(pos2.y);
            let bottom = pos1.y.min(pos2.y);

            if self.view_mode != ViewMode::State {
                for (id, node) in self.transition_nodes.iter().enumerate().rev() {
                    if node.pos.x - (0x40 as f32) < right
                        && left < node.pos.x + 0x40 as f32
                        && node.pos.y - (0x10 as f32) < top
                        && bottom < node.pos.y + 0x10 as f32
                    {
                        result.push(NodeId {
                            kind: NodeKind::Transition,
                            index: id,
                        });
                    }
                }
            }

            if self.view_mode != ViewMode::Actions {
                for (id, node) in self.place_nodes.iter().enumerate().rev() {
                    if node.pos.x - (0x10 as f32) < right
                        && left < node.pos.x + 0x10 as f32
                        && node.pos.y - (0x10 as f32) < top
                        && bottom < node.pos.y + 0x10 as f32
                    {
                        result.push(NodeId {
                            kind: NodeKind::Place,
                            index: id,
                        });
                    }
                }
            }
        }
        result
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
                + self.net.safe().initial_token_counts()[index]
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
        self.mouse_pos + self.view_offset
    }

    // edit

    fn start_nodes(&mut self) {
        for node in self.edit.nodes() {
            if let &NodeId {
                kind: NodeKind::Place,
                index: pid,
            } = node
            {
                let net = self.net.safe_mut();
                let new_count = net.start(pid as u32, 1);
                let mut text = Text::new(new_count.to_string());
                text.set_bounds(Point2::new(0x20 as f32, 0x20 as f32), Align::Center);
                self.place_nodes[pid].text = text;
            }
        }
    }

    fn remove_nodes(&mut self) {
        for (node, name) in self.edit.named_nodes_mut() {
            if let Some(name) = name {
                match node {
                    NodeId {
                        kind: NodeKind::Place,
                        index: pid,
                    } => {
                        if self.view_mode == ViewMode::Actions {
                            continue;
                        }
                        self.net.safe_mut().remove_place(*pid as u32)
                    }
                    NodeId {
                        kind: NodeKind::Transition,
                        index: tid,
                    } => {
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
        } else if backspace || !self.create {
            for (node, text) in self.edit.named_nodes_mut() {
                if let Some(text) = text {
                    if let NodeId {
                        kind: NodeKind::Transition,
                        index: tid,
                    } = node
                    {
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
                        text.set_bounds(Point2::new(0x80 as f32, 0x20 as f32), Align::Center);
                        self.transition_nodes[*tid].text = text;
                    }
                }
            }
        }
    }

    fn save(&mut self) {
        if let Some(index) = self.simulation {
            if let Some(path) = save_file_dialog_with_filter(
                "Choose a file to save",
                &self.file_path,
                &["*.pni"],
                "Petri net interactive files",
            ) {
                self.file_path = path[..(path.len() - 4)].to_string();
            }
            let pni = format!("{}.pni", self.file_path);
            if let DynamicNet::Simulated(net) = &mut self.net {
                net.states()[index].save(&pni);
            }
        } else {
            if let Some(path) = save_file_dialog_with_filter(
                "Choose a file to save",
                &self.file_path,
                &["*.pns", "*.pnl", "*.pnk"],
                "Petri net files",
            ) {
                self.file_path = path[..(path.len() - 4)].to_string();
            }
            let pns = format!("{}.pns", self.file_path);
            let pnk = format!("{}.pnk", self.file_path);
            let pnl = format!("{}.pnl", self.file_path);

            let net = self.net.safe();
            if let (Ok(mut keys), Ok(mut layout)) = (File::create(pnk), File::create(pnl)) {
                net.save(&pns);
                for node in self.transition_nodes.iter() {
                    let line = &node.text.fragments()[0].text;
                    let _failed = writeln!(keys, "{}", line);
                    unsafe {
                        let _failed =
                            layout.write_all(&std::mem::transmute::<_, [u8; 8]>(node.pos));
                    }
                }
                for node in self.place_nodes.iter() {
                    unsafe {
                        let _failed =
                            layout.write_all(&std::mem::transmute::<_, [u8; 8]>(node.pos));
                    }
                }
            }
        }
    }

    fn load(&mut self) {
        if let Some(_index) = self.simulation {
            if let Some(path) = open_file_dialog(
                "Choose a file to load",
                &self.file_path,
                Some((&["*.pni"], "Petri net interactive files")),
            ) {
                self.file_path = path[..(path.len() - 4)].to_string();
            }
            let pni = format!("{}.pni", self.file_path);
            if let DynamicNet::Simulated(net) = &mut self.net {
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
        } else {
            if let Some(path) = open_file_dialog(
                "Choose a file to load",
                &self.file_path,
                Some((&["*.pns", "*.pnl", "*.pnk"], "Petri net files")),
            ) {
                self.file_path = path[..(path.len() - 4)].to_string();
            }
            let pns = format!("{}.pns", self.file_path);
            let pnk = format!("{}.pnk", self.file_path);
            let pnl = format!("{}.pnl", self.file_path);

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

    fn copy_data(&self) -> Option<String> {
        if self.edit.is_empty() {
            None
        } else {
            let mut result = "".to_string();
            let mut place_mappings = HashMap::new();
            let mut transition_count = 0;
            for node in self.edit.nodes() {
                use NodeKind::*;
                match node {
                    NodeId {
                        kind: Place,
                        index: pid,
                    } => {
                        place_mappings.insert(pid, place_mappings.len());
                    }
                    NodeId {
                        kind: Transition, ..
                    } => {
                        transition_count += 1;
                    }
                };
            }
            result = format!("{}{}\n", result, place_mappings.len());
            for node in self.edit.nodes() {
                if let NodeId {
                    kind: NodeKind::Place,
                    index: pid,
                } = node
                {
                    let count = self.net.safe().initial_token_counts()[*pid as usize];
                    let pos = self.place_nodes[*pid as usize].pos - self.relative_mouse_pos();
                    result = format!("{}{} {} {}\n", result, count, pos.x, pos.y);
                }
            }
            result = format!("{}{}\n", result, transition_count);
            for (node, name) in self.edit.named_nodes() {
                if let Some(name) = name {
                    if let NodeId {
                        kind: NodeKind::Transition,
                        index: tid,
                    } = node
                    {
                        let pos =
                            self.transition_nodes[*tid as usize].pos - self.relative_mouse_pos();
                        result = format!("{}{}\n{} {}\n", result, name, pos.x, pos.y);
                        let transition = &self.net.safe().transitions()[*tid];
                        for pid in transition.prev() {
                            if let Some(mapped_pid) = place_mappings.get(&(*pid as usize)) {
                                result = format!("{}{} ", result, mapped_pid);
                            }
                        }
                        result = format!("{}\n", result);
                        for pid in transition.next() {
                            if let Some(mapped_pid) = place_mappings.get(&(*pid as usize)) {
                                result = format!("{}{} ", result, mapped_pid);
                            }
                        }
                        result = format!("{}\n", result);
                    }
                }
            }
            Some(format!("Petri Net:\n{}", result))
        }
    }

    fn paste_data(&mut self, data: &str) -> Option<()> {
        let mut lines = data.lines();
        let kind = lines.next()?;
        match kind.trim_end() {
            "Petri Net:" => {
                let mut new_nodes = Vec::new();
                if let Ok(place_count) = lines.next()?.parse::<u32>() {
                    let mut new_places = HashMap::new();
                    for i in 0..place_count {
                        let mut pos_line = lines.next()?.split_whitespace();
                        if let (Ok(count), Ok(offset_x), Ok(offset_y)) = (
                            pos_line.next()?.parse::<u32>(),
                            pos_line.next()?.parse::<f32>(),
                            pos_line.next()?.parse::<f32>(),
                        ) {
                            let offset = Vector2::new(offset_x, offset_y);
                            let pos = self.relative_mouse_pos() + offset;
                            let index = self.net.safe_mut().add_place();
                            self.net.safe_mut().start(index, count);
                            let node = self.add_place(index as usize, pos);
                            new_places.insert(i, index);
                            new_nodes.push(node);
                        }
                    }
                    if let Ok(transition_count) = lines.next()?.parse::<u32>() {
                        for _i in 0..transition_count {
                            let name = lines.next()?;
                            let mut pos_line = lines.next()?.split_whitespace();
                            let ins: Vec<u32> = lines
                                .next()?
                                .split_whitespace()
                                .map(|index| new_places[&index.parse::<u32>().unwrap()])
                                .collect();
                            let outs = lines
                                .next()?
                                .split_whitespace()
                                .map(|index| new_places[&index.parse::<u32>().unwrap()]);
                            if let (Ok(offset_x), Ok(offset_y)) = (
                                pos_line.next()?.parse::<f32>(),
                                pos_line.next()?.parse::<f32>(),
                            ) {
                                let offset = Vector2::new(offset_x, offset_y);
                                let pos = self.relative_mouse_pos() + offset;
                                let net = &mut self.net.safe_mut();
                                let index = net.add_connected_transition(&ins[..]);
                                for out in outs {
                                    net.connect_out(index, out);
                                }
                                let node = self.add_transition(index as usize, pos);
                                self.transition_nodes[index as usize].text.fragments_mut()[0]
                                    .text = name.to_string();
                                new_nodes.push(node);
                            }
                        }
                    }
                }
                if !self.multi {
                    self.edit.clear();
                }
                for (node, name) in new_nodes {
                    self.edit.add(node, name);
                }
            }
            _ => (),
        }
        Some(())
    }

    fn grab_node(&mut self, node_id: NodeId, special: bool) {
        use NodeKind::*;
        let grab_pos = self.relative_mouse_pos();
        let node_name = match node_id.kind {
            Transition => Some(
                self.transition_nodes[node_id.index].text.fragments()[0]
                    .text
                    .clone(),
            ),
            Place => None,
        };
        if !self.edit.contains(&node_id) {
            if !self.multi {
                self.edit.clear();
            }
            self.edit.add(node_id, node_name);
        }
        if self.create && !special {
            let nodes = self.edit.nodes();
            let mut node_infos = Vec::new();
            match self.view_mode {
                ViewMode::Default => {
                    let mut pids = Vec::new();
                    let mut tids = Vec::new();
                    for node in nodes {
                        use NodeKind::*;
                        match node {
                            NodeId {
                                kind: Transition,
                                index: tid,
                            } => tids.push(*tid as u32),
                            NodeId {
                                kind: Place,
                                index: pid,
                            } => pids.push(*pid as u32),
                        };
                    }
                    let mut place_mappings = HashMap::new();
                    let mut connecting_tids = Vec::new();
                    for pid in pids {
                        let place = &self.net.safe_mut().places()[pid as usize];
                        let mut duplicate = true;
                        for tid in place.prev().iter().chain(place.next()) {
                            if tids.contains(tid) {
                                duplicate = false;
                            } else {
                                connecting_tids.push(*tid);
                            }
                        }
                        let index = if duplicate {
                            self.net.safe_mut().duplicate_place(pid) as usize
                        } else {
                            let index = self.net.safe_mut().add_place() as usize;
                            place_mappings.insert(pid, index);
                            index
                        };
                        let pos = self.place_nodes[pid as usize].pos;
                        let node_id = NodeId {
                            kind: NodeKind::Place,
                            index,
                        };
                        let node_info = (node_id, pos);
                        node_infos.push(node_info);
                    }
                    for tid in tids {
                        let transition = &self.net.safe_mut().transitions()[tid as usize];
                        let mut prev_ids = Vec::new();
                        let mut next_ids = Vec::new();
                        for pid in transition.prev() {
                            let mapped_pid = if let Some(pid) = place_mappings.get(pid) {
                                *pid as u32
                            } else {
                                *pid
                            };
                            prev_ids.push(mapped_pid);
                        }
                        for pid in transition.next() {
                            let mapped_pid = if let Some(pid) = place_mappings.get(pid) {
                                *pid as u32
                            } else {
                                *pid
                            };
                            next_ids.push(mapped_pid);
                        }
                        let index = self.net.safe_mut().add_connected_transition(&prev_ids[..]);

                        for pid in next_ids {
                            self.net.safe_mut().connect_out(index, pid);
                        }

                        let pos = self.transition_nodes[tid as usize].pos;
                        let node_id = NodeId {
                            kind: NodeKind::Transition,
                            index: index as usize,
                        };
                        let node_info = (node_id, pos);
                        node_infos.push(node_info);
                    }
                    for tid in connecting_tids {
                        let transition = &self.net.safe_mut().transitions()[tid as usize];
                        let mut prev_ids = Vec::new();
                        let mut next_ids = Vec::new();
                        for pid in transition.prev() {
                            let mapped_pid = if let Some(pid) = place_mappings.get(pid) {
                                *pid as u32
                            } else {
                                *pid
                            };
                            prev_ids.push(mapped_pid);
                        }
                        for pid in transition.next() {
                            let mapped_pid = if let Some(pid) = place_mappings.get(pid) {
                                *pid as u32
                            } else {
                                *pid
                            };
                            next_ids.push(mapped_pid);
                        }
                        if let Some(net) = self.net.default_mut() {
                            for pid in prev_ids {
                                net.connect_in(tid, pid);
                            }
                        }
                        for pid in next_ids {
                            self.net.safe_mut().connect_out(tid, pid);
                        }
                    }
                }
                ViewMode::State => {
                    for node in nodes {
                        if let NodeId {
                            kind: NodeKind::Place,
                            index: id,
                        } = node
                        {
                            let index = self.net.safe_mut().duplicate_place(*id as u32) as usize;
                            let pos = self.place_nodes[*id].pos;
                            let node_id = NodeId {
                                kind: NodeKind::Place,
                                index,
                            };
                            let node_info = (node_id, pos);
                            node_infos.push(node_info);
                        }
                    }
                }
                ViewMode::Actions => {
                    for node in nodes {
                        if let NodeId {
                            kind: NodeKind::Transition,
                            index: id,
                        } = node
                        {
                            if self.view_mode == ViewMode::State {
                                continue;
                            }
                            let index =
                                self.net.safe_mut().duplicate_transition(*id as u32) as usize;
                            let pos = self.transition_nodes[*id].pos;
                            let node_id = NodeId {
                                kind: NodeKind::Transition,
                                index,
                            };
                            let node_info = (node_id, pos);
                            node_infos.push(node_info);
                        }
                    }
                }
            }
            let mut new_nodes = Vec::new();
            for (node_id, pos) in node_infos {
                use NodeKind::*;
                match node_id.kind {
                    Transition => {
                        if self.view_mode == ViewMode::State {
                            continue;
                        }
                        let transition = self.add_transition(node_id.index, pos);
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
            let mut new_edit = EditList::new();
            for (node, name) in new_nodes {
                new_edit.add(node, name);
            }
            if self.multi {
                self.static_edit = std::mem::replace(&mut self.edit, new_edit);
            } else {
                self.edit = new_edit;
            }
        }
        if self.remove && !special {
            self.edit.remove_node(node_id);
        }

        if self.create || self.edit.contains(&node_id) {
            use GrabKind::*;
            let grab_kind = if special {
                Connect
            } else {
                Move(MoveType::Nodes)
            };
            self.grab = Some(Grab {
                pos: grab_pos,
                kind: grab_kind,
            });
        }
    }

    fn grab_empty(&mut self, special: bool) {
        if self.create {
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
            if !self.multi && !self.remove {
                self.edit.clear();
            }
            if self.remove {
                self.grab = None
            } else {
                let (new_node, name) = new_node;
                self.edit.add(new_node, name);
                self.grab = Some(Grab {
                    pos: self.relative_mouse_pos(),
                    kind: GrabKind::Move(MoveType::Nodes),
                });
            }
        } else {
            self.grab = Some(Grab {
                pos: self.relative_mouse_pos(),
                kind: if special {
                    GrabKind::Select
                } else {
                    GrabKind::Move(MoveType::View)
                },
            });
            if !self.multi && !special {
                self.edit.clear();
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
                        S => {
                            self.create = false;
                            self.multi = false;
                            self.remove = false;
                            self.save();
                        }

                        L => {
                            self.create = false;
                            self.multi = false;
                            self.remove = false;
                            self.load();
                        }
                        R => self.reset(Net::new(), Vec::new()),
                        P => self.switch_simulation(),
                        A => {
                            if let DynamicNet::Simulated(net) = &mut self.net {
                                net.add_state();
                                self.simulation = Some(net.states().len() - 1);
                            }
                        }
                        C => {
                            if let Some(data) = self.copy_data() {
                                let _result = self.clipboard.set_contents(data);
                            }
                        }
                        V => {
                            if let Ok(content) = self.clipboard.get_contents() {
                                self.paste_data(&content);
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
                self.edit
                    .merge_into(std::mem::replace(&mut self.static_edit, EditList::new()));
                if button == MouseButton::Right {
                    if let Some(Grab { kind, .. }) = self.grab {
                        match kind {
                            GrabKind::Select => {
                                let node_ids = self.box_info();
                                if !self.multi && !self.remove {
                                    self.edit.clear();
                                }
                                for node_id in node_ids {
                                    use NodeKind::*;
                                    let node_name = match node_id.kind {
                                        Transition => Some(
                                            self.transition_nodes[node_id.index].text.fragments()
                                                [0]
                                            .text
                                            .clone(),
                                        ),
                                        Place => None,
                                    };
                                    if self.remove {
                                        self.edit.remove_node(node_id);
                                    } else if !self.edit.contains(&node_id) {
                                        self.edit.add(node_id, node_name);
                                    }
                                }
                            }
                            GrabKind::Connect => {
                                let mut node_ids = Vec::new();
                                for node in self.edit.nodes() {
                                    use NodeKind::*;
                                    let node_id = match node {
                                        NodeId { kind: Place, index } => {
                                            if self.view_mode != ViewMode::Actions {
                                                NodeId {
                                                    kind: NodeKind::Place,
                                                    index: *index,
                                                }
                                            } else {
                                                continue;
                                            }
                                        }
                                        NodeId {
                                            kind: Transition,
                                            index,
                                        } => {
                                            if self.view_mode != ViewMode::State {
                                                NodeId {
                                                    kind: NodeKind::Transition,
                                                    index: *index,
                                                }
                                            } else {
                                                continue;
                                            }
                                        }
                                    };
                                    node_ids.push(node_id);
                                }
                                let mut new_nodes = Vec::new();
                                if let Some(connect_node) =
                                    self.click_info(self.relative_mouse_pos())
                                {
                                    for node_id in node_ids {
                                        if connect_node.kind != node_id.kind {
                                            use NodeKind::*;
                                            match node_id.kind {
                                                Place => {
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
                                        } else if node_id.index != connect_node.index || self.create
                                        {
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
                                                            net.connect_in(
                                                                new_id,
                                                                node_id.index as u32,
                                                            );
                                                            net.connect_out(
                                                                new_id,
                                                                connect_node.index as u32,
                                                            );
                                                            let transition = self.add_transition(
                                                                new_id as usize,
                                                                new_pos,
                                                            );
                                                            new_nodes.push(transition);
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
                                                            net.connect_out(
                                                                node_id.index as u32,
                                                                new_id,
                                                            );
                                                            let place = self.add_place(
                                                                new_id as usize,
                                                                new_pos,
                                                            );
                                                            new_nodes.push(place);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else if self.create {
                                    match self.view_mode {
                                        ViewMode::Default => {
                                            for node_id in node_ids {
                                                use NodeKind::*;
                                                match node_id.kind {
                                                    Place => {
                                                        let connect_id = self
                                                            .net
                                                            .safe_mut()
                                                            .add_connected_transition(&[node_id
                                                                .index
                                                                as u32]);
                                                        let transition = self.add_transition(
                                                            connect_id as usize,
                                                            self.relative_mouse_pos(),
                                                        );
                                                        new_nodes.push(transition);
                                                    }
                                                    Transition => {
                                                        let connect_id =
                                                            self.net.safe_mut().add_place();
                                                        self.net.safe_mut().connect_out(
                                                            node_id.index as u32,
                                                            connect_id,
                                                        );
                                                        let place = self.add_place(
                                                            connect_id as usize,
                                                            self.relative_mouse_pos(),
                                                        );
                                                        new_nodes.push(place);
                                                    }
                                                }
                                            }
                                        }
                                        ViewMode::State => {
                                            let connect_id = self.net.safe_mut().add_place();
                                            let place = self.add_place(
                                                connect_id as usize,
                                                self.relative_mouse_pos(),
                                            );
                                            new_nodes.push(place);
                                            for node_id in node_ids {
                                                let pos = self.place_nodes[node_id.index].pos;
                                                let new_id =
                                                    self.net.safe_mut().add_connected_transition(
                                                        &[node_id.index as u32],
                                                    );
                                                let transition = self.add_transition(
                                                    new_id as usize,
                                                    pos + (self.relative_mouse_pos() - pos) / 2.0,
                                                );
                                                self.net
                                                    .safe_mut()
                                                    .connect_out(new_id as u32, connect_id);
                                                new_nodes.push(transition);
                                            }
                                        }
                                        ViewMode::Actions => {
                                            let mut new_ids = Vec::new();
                                            for node_id in node_ids {
                                                let pos = self.transition_nodes[node_id.index].pos;
                                                let new_id = self.net.safe_mut().add_place();
                                                self.net
                                                    .safe_mut()
                                                    .connect_out(node_id.index as u32, new_id);
                                                let place = self.add_place(
                                                    new_id as usize,
                                                    pos + (self.relative_mouse_pos() - pos) / 2.0,
                                                );
                                                new_nodes.push(place);
                                                new_ids.push(new_id);
                                            }
                                            let connect_id = self
                                                .net
                                                .safe_mut()
                                                .add_connected_transition(&new_ids[..]);
                                            let transition = self.add_transition(
                                                connect_id as usize,
                                                self.relative_mouse_pos(),
                                            );
                                            new_nodes.push(transition);
                                        }
                                    }
                                }
                                let mut new_edit = EditList::new();
                                for (node, name) in new_nodes {
                                    new_edit.add(node, name);
                                }
                                if self.multi {
                                    self.static_edit = std::mem::replace(&mut self.edit, new_edit);
                                } else {
                                    self.edit = new_edit;
                                }
                            }
                            GrabKind::Move(_) => (),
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
                        self.edit.clear();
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
                        self.grab_node(node_id, special);
                    }
                } else {
                    self.grab_empty(special)
                }
            }

            MouseMove { x, y } => {
                self.mouse_pos = Point2::new(x, y);
            }

            Update => {
                if let Some(Grab { kind, .. }) = self.grab {
                    if let GrabKind::Move(MoveType::Nodes) | GrabKind::Connect | GrabKind::Select =
                        kind
                    {
                        const WS: f32 = 6.0;
                        let window_left =
                            (self.mouse_pos.x - self.window_size.x / WS) / self.window_size.x;
                        if window_left < 0.0 {
                            self.view_vel.x = -window_left.powf(2.0) * 0x400 as f32;
                        }
                        let window_right = (1.0 - self.mouse_pos.x
                            + self.window_size.x * (WS - 1.0) / WS)
                            / self.window_size.x;
                        if window_right < 0.0 {
                            self.view_vel.x = window_right.powf(2.0) * 0x400 as f32;
                        }
                        let window_up =
                            (self.mouse_pos.y - self.window_size.y / WS) / self.window_size.y;
                        if window_up < 0.0 {
                            self.view_vel.y = -window_up.powf(2.0) * 0x400 as f32;
                        }
                        let window_down = (1.0 - self.mouse_pos.y
                            + self.window_size.y * (WS - 1.0) / WS)
                            / self.window_size.y;
                        if window_down < 0.0 {
                            self.view_vel.y = window_down.powf(2.0) * 0x400 as f32;
                        }
                    }
                }

                const F: i32 = 4;

                let relative_mouse_pos = self.relative_mouse_pos();
                if let Some(Grab {
                    pos: grab_pos,
                    kind: GrabKind::Move(move_type),
                }) = &mut self.grab
                {
                    let accvec: Vector2<f32> = relative_mouse_pos - *grab_pos;

                    match move_type {
                        MoveType::Nodes => {
                            for node in self.edit.nodes() {
                                use NodeKind::*;
                                let node = match node {
                                    NodeId { kind: Place, index } => &mut self.place_nodes[*index],
                                    NodeId {
                                        kind: Transition,
                                        index,
                                    } => &mut self.transition_nodes[*index],
                                };
                                node.vel += accvec / F as f32;
                            }
                            *grab_pos += accvec;
                        }
                        MoveType::View => {
                            self.view_vel = -accvec / F as f32;
                        }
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
                self.view_offset += self.view_vel;
                self.view_vel *= (F - 1) as f32 / F as f32
            }

            Draw => {
                let color = if self.is_simulated() {
                    [0.5, 0.5, 0.75, 1.0]
                } else {
                    [0.5, 0.5, 0.25, 1.0]
                };

                ctx.clear(color);

                match self.view_mode {
                    ViewMode::Actions => {
                        for (node, place) in self.place_nodes.iter().zip(self.net.safe().places()) {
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

                            let apos = Point2::new(0.0, 0.0);

                            for tid in place.next() {
                                let next_node = &mut self.transition_nodes[*tid as usize];
                                let node_pos = node.pos + offset;
                                next_offset += next_node.pos - node.pos;
                                if next_node.pos != node_pos {
                                    let line = unsafe {
                                        ctx.new_line(
                                            std::mem::transmute::<_, [f32; 2]>(next_node.pos),
                                            std::mem::transmute::<_, [f32; 2]>(node_pos),
                                            4.0,
                                            [1.0, 0.5, 0.0, 1.0],
                                        )
                                    };
                                    ctx.draw(
                                        &line,
                                        DrawParam::default().dest(apos - self.view_offset),
                                    );
                                }
                            }

                            for tid in place.prev() {
                                let prev_node = &mut self.transition_nodes[*tid as usize];
                                let node_pos = node.pos + offset;
                                prev_offset += prev_node.pos - node_pos;
                                if prev_node.pos != node_pos {
                                    let line = unsafe {
                                        ctx.new_line(
                                            std::mem::transmute::<_, [f32; 2]>(prev_node.pos),
                                            std::mem::transmute::<_, [f32; 2]>(node_pos),
                                            4.0,
                                            [0.0, 0.5, 1.0, 1.0],
                                        )
                                    };
                                    ctx.draw(
                                        &line,
                                        DrawParam::default().dest(apos - self.view_offset),
                                    );
                                }
                            }
                        }
                    }

                    ViewMode::State => {
                        for (node, transition) in self
                            .transition_nodes
                            .iter()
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

                            let apos = Point2::new(0.0, 0.0);

                            for pid in transition.next() {
                                let next_node = &mut self.place_nodes[*pid as usize];
                                let node_pos = node.pos + offset;
                                next_offset += next_node.pos - node.pos;
                                if next_node.pos != node_pos {
                                    let line = unsafe {
                                        ctx.new_line(
                                            std::mem::transmute::<_, [f32; 2]>(next_node.pos),
                                            std::mem::transmute::<_, [f32; 2]>(node_pos),
                                            4.0,
                                            [0.0, 0.5, 1.0, 1.0],
                                        )
                                    };
                                    ctx.draw(
                                        &line,
                                        DrawParam::default().dest(apos - self.view_offset),
                                    );
                                }
                            }

                            for pid in transition.prev() {
                                let prev_node = &mut self.place_nodes[*pid as usize];
                                let node_pos = node.pos + offset;
                                prev_offset += prev_node.pos - node_pos;
                                if prev_node.pos != node_pos {
                                    let line = unsafe {
                                        ctx.new_line(
                                            std::mem::transmute::<_, [f32; 2]>(prev_node.pos),
                                            std::mem::transmute::<_, [f32; 2]>(node_pos),
                                            4.0,
                                            [1.0, 0.5, 0.0, 1.0],
                                        )
                                    };
                                    ctx.draw(
                                        &line,
                                        DrawParam::default().dest(apos - self.view_offset),
                                    );
                                }
                            }
                        }
                    }

                    ViewMode::Default => {
                        for (node, place) in self.place_nodes.iter().zip(self.net.safe().places()) {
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
                                    ctx.draw(
                                        &line,
                                        DrawParam::default().dest(apos - self.view_offset),
                                    );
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
                                    ctx.draw(
                                        &line,
                                        DrawParam::default().dest(apos - self.view_offset),
                                    );
                                }
                            }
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
                                .dest(node.pos - self.view_offset)
                                .color(place_color),
                        );
                        ctx.draw(
                            &self.circle_outline,
                            DrawParam::default()
                                .dest(node.pos - self.view_offset)
                                .color(place_color),
                        );
                        ctx.draw(
                            &text,
                            DrawParam::default()
                                .dest(
                                    node.pos
                                        - Vector2::new(0x10 as f32, 0x8 as f32)
                                        - self.view_offset,
                                )
                                .color(WHITE),
                        );
                    }
                }

                if self.view_mode != ViewMode::State {
                    for node in self.transition_nodes.iter() {
                        ctx.draw(
                            &self.rectangle,
                            DrawParam::default()
                                .dest(node.pos - self.view_offset)
                                .color(WHITE),
                        );
                        ctx.draw(
                            &self.rectangle_outline,
                            DrawParam::default()
                                .dest(node.pos - self.view_offset)
                                .color(WHITE),
                        );
                        ctx.draw(
                            &node.text,
                            DrawParam::default()
                                .dest(
                                    node.pos
                                        - Vector2::new(0x40 as f32, 0x10 as f32)
                                        - self.view_offset,
                                )
                                .color(BLACK),
                        )
                    }
                }

                for node in self.edit.nodes() {
                    match node {
                        NodeId {
                            kind: NodeKind::Place,
                            index: pid,
                        } => {
                            if self.view_mode == ViewMode::Actions {
                                continue;
                            }
                            let node = &self.place_nodes[*pid as usize];
                            ctx.draw(
                                &self.circle_marked,
                                DrawParam::default().dest(node.pos - self.view_offset),
                            )
                        }
                        NodeId {
                            kind: NodeKind::Transition,
                            index: tid,
                        } => {
                            if self.view_mode == ViewMode::State {
                                continue;
                            }
                            let node = &self.transition_nodes[*tid as usize];
                            ctx.draw(
                                &self.rectangle_marked,
                                DrawParam::default().dest(node.pos - self.view_offset),
                            )
                        }
                    }
                }

                ctx.draw(
                    &self.circle,
                    DrawParam::default()
                        .dest(self.mouse_pos)
                        .scale(Vector2::new(0.25, 0.25))
                        .color(Color::new(0.0, 1.0, 0.0, 1.0)),
                );

                if let Some(Grab {
                    pos: grab_pos,
                    kind: grab_kind,
                }) = self.grab
                {
                    let local_grab_pos = grab_pos - self.view_offset;
                    ctx.draw(
                        &self.circle,
                        DrawParam::default()
                            .dest(local_grab_pos)
                            .scale(Vector2::new(0.25, 0.25))
                            .color(Color::new(1.0, 0.0, 1.0, 1.0)),
                    );
                    if grab_kind == GrabKind::Select {
                        let area = ctx.new_rectangle(
                            DrawMode::stroke(4.0),
                            if local_grab_pos.y < self.mouse_pos.y {
                                Rect::new(
                                    local_grab_pos.x,
                                    local_grab_pos.y,
                                    self.mouse_pos.x - local_grab_pos.x,
                                    self.mouse_pos.y - local_grab_pos.y,
                                )
                            } else {
                                Rect::new(
                                    self.mouse_pos.x,
                                    self.mouse_pos.y,
                                    local_grab_pos.x - self.mouse_pos.x,
                                    local_grab_pos.y - self.mouse_pos.y,
                                )
                            },
                            [0.0, 0.0, 0.0, 1.0],
                        );
                        ctx.draw(&area, DrawParam::default())
                    }
                }

                ctx.present()
            }
        }
    }
}
