use crate::helpers::{
    ending_less_path,
    graph_renderer::{consts::*, GraphRenderer},
};

use crate::systems::input::{KeyCode, Modifiers, MouseButton};

use nalgebra::Vector2;

use crate::events::SystemEvent;
use crate::state::GlobalState;
use crate::systems::{input::InputEvent, render::RenderEvent};

use engine::{Change, Layer};

use tinyfiledialogs::{
    message_box_yes_no, open_file_dialog, save_file_dialog_with_filter, MessageBoxIcon, YesNo,
};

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

struct NodeTransform {
    pos: Vector2<f32>,
    vel: Vector2<f32>,
}

struct Node {
    transforms: Vec<NodeTransform>,
    name: Vec<char>,
    name_cursor: usize,
    content: Vec<Vec<char>>,
    content_line: usize,
    content_cursor: usize,
    content_offset: usize,
}

impl Node {
    fn new(positions: &[Vector2<f32>], name: String) -> Node {
        let name_cursor = name.len();
        Node {
            transforms: positions
                .iter()
                .map(|&pos| NodeTransform {
                    pos,
                    vel: Vector2::new(0.0, 0.0),
                })
                .collect(),
            name: name.chars().collect(),
            name_cursor,
            content: vec![Vec::new()],
            content_line: 0,
            content_cursor: 0,
            content_offset: 0,
        }
    }
}

mod edit_list {
    use std::collections::{BTreeSet as Set, HashMap as Map};

    #[derive(PartialEq, Copy, Clone)]
    pub enum NodeKind {
        Transition,
        Place,
    }

    #[derive(Copy, Clone, PartialEq)]
    pub struct NodeId {
        pub kind: NodeKind,
        pub index: u32,
        pub subindex: usize,
    }

    pub struct EditList {
        pub tids: Set<u32>,
        pub pids: Set<u32>,
    }

    impl EditList {
        pub fn new() -> EditList {
            EditList {
                pids: Set::new(),
                tids: Set::new(),
            }
        }
    }

    pub struct SelectionMap(Map<u32, Set<usize>>);

    impl SelectionMap {
        fn new() -> SelectionMap {
            SelectionMap(Map::new())
        }

        pub fn insert(&mut self, index: u32, subindex: usize) {
            if let Some(set) = self.0.get_mut(&index) {
                set.insert(subindex);
            } else {
                let mut set = Set::new();
                set.insert(subindex);
                self.0.insert(index, set);
            }
        }

        pub fn contains(&self, index: &u32, subindex: &usize) -> bool {
            if let Some(set) = self.0.get(index) {
                set.contains(subindex)
            } else {
                false
            }
        }

        pub fn contains_key(&self, index: &u32) -> bool {
            self.0.contains_key(index)
        }

        pub fn iter(&self) -> impl Iterator<Item = (&u32, &Set<usize>)> {
            self.0.iter()
        }

        pub fn keys(&self) -> impl Iterator<Item = &u32> {
            self.0.keys()
        }

        fn remove(&mut self, index: &u32, subindex: &usize) {
            if let Some(set) = self.0.get_mut(index) {
                set.remove(subindex);
                if set.is_empty() {
                    self.0.remove(index);
                }
            }
        }

        pub fn is_empty(&self) -> bool {
            self.0.is_empty()
        }

        pub fn len(&self) -> usize {
            self.0.len()
        }

        pub fn is_single(&self) -> bool {
            if self.len() != 1 {
                return false;
            }
            self.iter().next().unwrap().1.len() == 1
        }

        fn clear(&mut self) {
            self.0.clear()
        }
    }

    pub struct SelectionList {
        pub tids: SelectionMap,
        pub pids: SelectionMap,
    }

    impl SelectionList {
        pub fn new() -> SelectionList {
            SelectionList {
                pids: SelectionMap::new(),
                tids: SelectionMap::new(),
            }
        }

        pub fn is_empty(&self) -> bool {
            self.pids.is_empty() && self.tids.is_empty()
        }

        pub fn clear(&mut self) {
            self.pids.clear();
            self.tids.clear();
        }

        pub fn add(&mut self, node: NodeId) {
            use NodeKind::*;
            match node.kind {
                Place => self.pids.insert(node.index, node.subindex),
                Transition => self.tids.insert(node.index, node.subindex),
            }
        }

        pub fn contains(&mut self, node: &NodeId) -> bool {
            use NodeKind::*;
            match node.kind {
                Place => self.pids.contains(&node.index, &node.subindex),
                Transition => self.tids.contains(&node.index, &node.subindex),
            }
        }

        pub fn remove_node(&mut self, node: NodeId) {
            use NodeKind::*;
            match node.kind {
                Place => self.pids.remove(&node.index, &node.subindex),
                Transition => self.tids.remove(&node.index, &node.subindex),
            }
        }
    }
}

use edit_list::{EditList, NodeId, NodeKind, SelectionList};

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

#[derive(PartialEq, Copy, Clone)]
enum DuplicationType {
    New,
    Linked,
}

#[derive(PartialEq)]
struct Grab {
    kind: GrabKind,
    pos: Vector2<f32>,
    moved: bool,
    deselect: bool,
    duplicate: Option<DuplicationType>,
}

#[derive(PartialEq)]
enum ViewMode {
    Default,
    State,
    Actions,
}

struct StringSearcher {
    name: Vec<char>,
    name_cursor: usize,
    index: Option<NodeId>,
    list: EditList,
}

struct StateInfo {
    state_path: String,
    save_path: bool,
    changes: bool,
    callables: Vec<(bool, bool)>,
}

impl StateInfo {
    fn update_state(&mut self, state: &mut State) {
        for added in state.added_transitions().iter() {
            self.callables[*added as usize].0 = true;
        }
        for removed in state.removed_transitions().iter() {
            self.callables[*removed as usize].0 = false;
        }
        for added in state.added_transitions_backwards().iter() {
            self.callables[*added as usize].1 = true;
        }
        for removed in state.removed_transitions_backwards().iter() {
            self.callables[*removed as usize].1 = false;
        }
    }
}

pub struct GraphEditor {
    net: DynamicNet,
    place_nodes: Vec<Node>,
    transition_nodes: Vec<Node>,
    text_content_shown: bool,
    window_size: Vector2<f32>,
    selected: SelectionList,
    grab: Option<Grab>,
    modifiers: Modifiers,
    pull: bool,
    view_mode: ViewMode,
    pub net_path: String,
    pub save_path: bool,
    state_infos: Vec<StateInfo>,
    simulation: usize,
    mouse_pos: Vector2<f32>,
    view_offset: Vector2<f32>,
    view_vel: Vector2<f32>,
    clipboard: ClipboardContext,
    string_searcher: Option<StringSearcher>,
    changes: bool,
    zoom: f32,
    graph_renderer: GraphRenderer,
}

impl GraphEditor {
    pub fn new() -> GraphEditor {
        let net = Net::new();
        let graph_renderer = GraphRenderer::new();

        let mut result = GraphEditor {
            net: net.dynamic(),
            place_nodes: Vec::new(),
            transition_nodes: Vec::new(),
            text_content_shown: false,
            window_size: Vector2::new(W as f32, H as f32),
            selected: SelectionList::new(),
            grab: None,
            modifiers: Modifiers {
                shift: false,
                ctrl: false,
                alt: false,
                logo: false,
            },
            pull: false,
            view_mode: ViewMode::Default,
            net_path: "examples/example".to_string(),
            state_infos: Vec::new(),
            save_path: false,
            simulation: 0,
            mouse_pos: Vector2::new(0.0, 0.0),
            view_vel: Vector2::new(0.0, 0.0),
            view_offset: Vector2::new(0.0, 0.0),
            string_searcher: None,
            clipboard: ClipboardContext::new().unwrap(),
            changes: false,
            zoom: 1.0,
            graph_renderer,
        };
        result.simulated_color();
        result
    }

    // helpers

    fn reset<Net: SafeNet, T: IntoIterator<Item = String>, U: IntoIterator<Item = String>>(
        &mut self,
        net: Net,
        names: T,
        place_names: U,
    ) {
        let mut names = names.into_iter();
        let mut place_names = place_names.into_iter();
        let places = net.places();
        let mut place_nodes = Vec::with_capacity(places.len());

        let transitions = net.transitions();
        let mut transition_nodes = Vec::with_capacity(transitions.len());

        let r = self.window_size.x as usize - B;

        for i in 0..net.places().len() {
            let name = place_names.next().unwrap_or(String::new());
            let node = Node::new(
                &[Vector2::new(
                    (B + i * 0x100 % r) as f32,
                    (B + i * 0x100 / r * 0x40) as f32,
                )],
                name,
            );
            place_nodes.push(node);
        }

        for i in 0..net.transitions().len() {
            let name = names.next().unwrap_or(if i == 0 {
                "Intro".to_string()
            } else {
                format!("Act {}", i)
            });
            let node = Node::new(
                &[Vector2::new(
                    (B + (0x80 + i * 0x100) % r) as f32,
                    (B + (0x80 + i * 0x100) / r * 0x40) as f32,
                )],
                name,
            );
            transition_nodes.push(node);
        }

        self.net = net.dynamic();

        self.simulated_color();

        self.state_infos = Vec::new();
        self.zoom = 1.0;
        self.graph_renderer.zoom = 1.0;

        self.place_nodes = place_nodes;
        self.transition_nodes = transition_nodes;
        self.selected = SelectionList::new();
        self.view_offset = Vector2::new(0.0, 0.0);

        self.simulation = 0;
        self.changes = false;
    }

    fn add_transition(
        &mut self,
        tid: u32,
        positions: &[Vector2<f32>],
        name: Option<String>,
    ) -> Vec<NodeId> {
        self.changes = true;
        let name = if let Some(name) = name {
            name
        } else {
            if tid == 0 {
                "Intro".to_string()
            } else {
                format!("Act {}", tid)
            }
        };
        let new_node = Node::new(positions, name);
        if tid < self.transition_nodes.len() as u32 {
            self.transition_nodes[tid as usize] = new_node;
        } else {
            self.transition_nodes.push(new_node);
            if let DynamicNet::Simulated(net) = &mut self.net {
                for (info, state) in &mut self.state_infos.iter_mut().zip(&mut net.states) {
                    info.callables.push((false, false));
                    info.update_state(state);
                }
            }
        }
        (0..positions.len())
            .map(|subindex| NodeId {
                kind: NodeKind::Transition,
                index: tid,
                subindex,
            })
            .collect()
    }

    fn add_transition_linked(&mut self, tid: u32, positions: &[Vector2<f32>]) -> Vec<NodeId> {
        self.changes = true;
        let node = &mut self.transition_nodes[tid as usize];
        let old_len = node.transforms.len();
        node.transforms
            .extend(positions.iter().map(|&pos| NodeTransform {
                pos,
                vel: Vector2::new(0.0, 0.0),
            }));
        (0..positions.len())
            .map(|subindex| NodeId {
                kind: NodeKind::Transition,
                index: tid,
                subindex: subindex + old_len,
            })
            .collect()
    }

    fn add_place(
        &mut self,
        pid: u32,
        positions: &[Vector2<f32>],
        name: Option<String>,
    ) -> Vec<NodeId> {
        self.changes = true;
        let new_node = Node::new(
            positions,
            if let Some(name) = name {
                name
            } else {
                String::new()
            },
        );
        if pid < self.place_nodes.len() as u32 {
            self.place_nodes[pid as usize] = new_node;
        } else {
            self.place_nodes.push(new_node);
        }
        (0..positions.len())
            .map(|subindex| NodeId {
                kind: NodeKind::Place,
                index: pid,
                subindex,
            })
            .collect()
    }

    fn add_place_linked(&mut self, pid: u32, positions: &[Vector2<f32>]) -> Vec<NodeId> {
        self.changes = true;
        let node = &mut self.place_nodes[pid as usize];
        let old_len = node.transforms.len();
        node.transforms
            .extend(positions.iter().map(|&pos| NodeTransform {
                pos,
                vel: Vector2::new(0.0, 0.0),
            }));
        (0..positions.len())
            .map(|subindex| NodeId {
                kind: NodeKind::Place,
                index: pid,
                subindex: subindex + old_len,
            })
            .collect()
    }

    fn click_info(&mut self, pos: Vector2<f32>) -> Option<NodeId> {
        if self.view_mode != ViewMode::State {
            for (id, node) in self.transition_nodes.iter().enumerate().rev() {
                for (subindex, transform) in node.transforms.iter().enumerate() {
                    if transform.pos.x - WSIZE / 2.0 < pos.x
                        && pos.x < transform.pos.x + WSIZE / 2.0
                        && transform.pos.y - HSIZE / 2.0 < pos.y
                        && pos.y < transform.pos.y + HSIZE / 2.0
                    {
                        return Some(NodeId {
                            kind: NodeKind::Transition,
                            index: id as u32,
                            subindex,
                        });
                    }
                }
            }
        }

        if self.view_mode != ViewMode::Actions {
            for (id, node) in self.place_nodes.iter().enumerate().rev() {
                for (subindex, transform) in node.transforms.iter().enumerate() {
                    if (transform.pos - pos).norm() < RAD {
                        return Some(NodeId {
                            kind: NodeKind::Place,
                            index: id as u32,
                            subindex,
                        });
                    }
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
                    for (subindex, transform) in node.transforms.iter().enumerate() {
                        if transform.pos.x - WSIZE / 2.0 < right
                            && left < transform.pos.x + WSIZE / 2.0
                            && transform.pos.y - HSIZE / 2.0 < top
                            && bottom < transform.pos.y + HSIZE / 2.0
                        {
                            result.push(NodeId {
                                kind: NodeKind::Transition,
                                index: id as u32,
                                subindex,
                            });
                        }
                    }
                }
            }

            if self.view_mode != ViewMode::Actions {
                for (id, node) in self.place_nodes.iter().enumerate().rev() {
                    for (subindex, transform) in node.transforms.iter().enumerate() {
                        if transform.pos.x - RAD < right
                            && left < transform.pos.x + RAD
                            && transform.pos.y - RAD < top
                            && bottom < transform.pos.y + RAD
                        {
                            result.push(NodeId {
                                kind: NodeKind::Place,
                                index: id as u32,
                                subindex,
                            });
                        }
                    }
                }
            }
        }
        result
    }

    pub fn simulated_color(&mut self) {
        let sh = 0.5;
        let color = if self.net.simulated().is_some() {
            [sh, sh, sh + 1.0 / 8.0, 1.0]
        } else {
            [sh, sh, sh - 1.0 / 8.0, 1.0]
        };
        unsafe {
            let [r, g, b, a] = color;
            gl::ClearColor(r, g, b, a);
        }
    }

    fn switch_mode(&mut self) {
        use DynamicNet::*;
        if !self.ensure_saved(true) {
            return;
        }
        replace_with::replace_with_or_abort(&mut self.net, |old_net| match old_net {
            Default(net) => Simulated(SimulatedNet::from_net(net)),
            Simulated(net) => Default(net.release()),
        });
        self.simulated_color();
        if let Simulated(net) = &mut self.net {
            net.add_state();
            let mut info = StateInfo {
                state_path: "examples/example".to_string(),
                save_path: false,
                changes: false,
                callables: (0..net.transition_count)
                    .map(|_index| (false, false))
                    .collect(),
            };
            self.simulation = 0;
            info.update_state(&mut net.states[0]);
            self.state_infos.push(info);
        } else {
            self.state_infos = Vec::new();
        }
    }

    fn switch_simulation(&mut self) {
        if let Some(net) = self.net.simulated() {
            self.simulation += 1;
            if self.simulation == net.len() {
                self.simulation = 0;
            }
        }
    }

    fn token_count(&self, index: usize) -> u32 {
        if let Some(net) = self.net.simulated() {
            net.state(self.simulation).token_counts()[index]
                + self.net.safe().initial_token_counts()[index]
        } else {
            self.net.safe().initial_token_counts()[index]
        }
    }

    fn relative_mouse_pos(&self) -> Vector2<f32> {
        self.mouse_pos * self.zoom + self.view_offset
    }

    // edit

    fn start_nodes(&mut self) {
        self.changes = true;
        for pid in self.selected.pids.keys() {
            let net = self.net.safe_mut();
            net.start(*pid, 1);
        }
    }

    fn remove_nodes(&mut self) {
        self.changes = true;
        if self.view_mode != ViewMode::Actions {
            for (pid, subindices) in self.selected.pids.iter() {
                let transforms = &mut self.place_nodes[*pid as usize].transforms;
                for index in subindices.iter().rev() {
                    transforms.remove(*index);
                }
                if transforms.is_empty() {
                    self.net.safe_mut().remove_place(*pid);
                }
            }
        }
        if self.view_mode != ViewMode::State {
            if let Some(net) = self.net.default_mut() {
                for (tid, subindices) in self.selected.tids.iter() {
                    let transforms = &mut self.transition_nodes[*tid as usize].transforms;
                    for index in subindices.iter().rev() {
                        transforms.remove(*index);
                    }
                    if transforms.is_empty() {
                        net.remove_transition(*tid);
                    }
                }
            }
        }
        self.selected.clear()
    }

    fn text_input(&mut self, character: char) {
        fn edit_string(
            back_multi: bool,
            text: &mut Vec<char>,
            index: &mut usize,
            character: char,
        ) -> bool {
            let whitespace = character.is_whitespace();
            let control = character.is_control();
            if !whitespace && !control {
                text.insert(*index, character);
                *index += 1;
            } else if whitespace && character != '\t' {
                if *index != 0 && text[*index - 1] != ' ' {
                    if *index == text.len() || text[*index] != ' ' {
                        text.insert(*index, ' ');
                    }
                    *index += 1;
                }
            } else if character == '\x08' && *index > 0 {
                if back_multi {
                    while *index > 0 {
                        *index -= 1;
                        let c = text.remove(*index);
                        if !c.is_alphanumeric() {
                            break;
                        }
                    }
                } else {
                    *index -= 1;
                    text.remove(*index);
                }
                if *index == 0 && text.len() > 0 && text[0].is_whitespace() {
                    text.remove(0);
                }
            } else if character == '\x7F' && *index < text.len() {
                if back_multi {
                    while *index < text.len() {
                        let c = text.remove(*index);
                        if !c.is_alphanumeric() {
                            break;
                        }
                    }
                } else {
                    text.remove(*index);
                }
            } else {
                return false;
            }
            true
        }

        if character == '\r' || character == '\n' {
            if self.text_content_shown && self.selected.tids.len() == 1 {
                self.changes = true;
                let node =
                    &mut self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];
                let line = node.content[node.content_line].split_off(node.content_cursor);
                node.content_line += 1;
                let line_count = (self.window_size.y / HSIZE * 2.0) as usize - 5;
                if node.content_line >= node.content_offset + line_count {
                    node.content_offset = node.content_line - line_count;
                }
                node.content_cursor = 0;
                node.content.insert(node.content_line, line);
            } else if let Some(string_searcher) = &mut self.string_searcher {
                if !self.modifiers.shift {
                    self.selected.clear();
                }
                if self.modifiers.ctrl {
                    for pid in &string_searcher.list.pids {
                        if !self.selected.pids.contains_key(pid) {
                            self.selected.pids.insert(*pid, 0);
                        }
                    }
                    for tid in &string_searcher.list.tids {
                        if !self.selected.tids.contains_key(tid) {
                            self.selected.tids.insert(*tid, 0);
                        }
                    }
                } else {
                    if let Some(index) = string_searcher.index {
                        use NodeKind::*;
                        match index.kind {
                            Place => {
                                let pid = *string_searcher
                                    .list
                                    .pids
                                    .iter()
                                    .nth(index.index as usize)
                                    .unwrap();
                                if !self.selected.pids.contains_key(&pid) {
                                    self.selected.pids.insert(pid, 0);
                                }
                            }
                            Transition => {
                                let tid = *string_searcher
                                    .list
                                    .tids
                                    .iter()
                                    .nth(index.index as usize)
                                    .unwrap();
                                if !self.selected.tids.contains_key(&tid) {
                                    self.selected.tids.insert(tid, 0);
                                }
                            }
                        }
                    }
                }
                self.string_searcher = None;
            }
        } else if character == '\x08' || character == '\x7F' || !self.modifiers.ctrl {
            if let Some(string_searcher) = &mut self.string_searcher {
                if !edit_string(
                    self.modifiers.ctrl,
                    &mut string_searcher.name,
                    &mut string_searcher.name_cursor,
                    character,
                ) {
                    return;
                }
                let subtext = &string_searcher.name;
                if subtext.is_empty() {
                    string_searcher.list.pids.clear();
                    string_searcher.list.tids.clear();
                    string_searcher.index = None;
                } else {
                    string_searcher.list.pids = self
                        .place_nodes
                        .iter()
                        .enumerate()
                        .filter_map(|(pid, node)| {
                            let node_name: String = node.name.iter().collect();
                            let subtext: String = subtext.iter().collect();
                            if node_name.contains(&subtext) {
                                return Some(pid as u32);
                            }
                            None
                        })
                        .collect();
                    string_searcher.list.tids = self
                        .transition_nodes
                        .iter()
                        .enumerate()
                        .filter_map(|(tid, node)| {
                            let node_name: String = node.name.iter().collect();
                            let subtext: String = subtext.iter().collect();
                            if node_name.contains(&subtext) {
                                return Some(tid as u32);
                            }

                            None
                        })
                        .collect();
                    match (
                        string_searcher.list.pids.is_empty(),
                        string_searcher.list.tids.is_empty(),
                    ) {
                        (true, true) => string_searcher.index = None,
                        (true, false) => {
                            string_searcher.index = Some(NodeId {
                                kind: NodeKind::Transition,
                                index: 0,
                                subindex: 0,
                            })
                        }
                        (false, true) => {
                            string_searcher.index = Some(NodeId {
                                kind: NodeKind::Place,
                                index: 0,
                                subindex: 0,
                            })
                        }
                        (false, false) => {
                            if let Some(index) = &mut string_searcher.index {
                                index.index = 0;
                            } else {
                                string_searcher.index = Some(NodeId {
                                    kind: NodeKind::Transition,
                                    index: 0,
                                    subindex: 0,
                                });
                            }
                        }
                    }
                }
            } else if self.text_content_shown && self.selected.tids.len() == 1 {
                self.changes = true;
                let node =
                    &mut self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];
                if node.content_cursor == 0 && character == '\x08' && node.content_line > 0 {
                    let line = node.content.remove(node.content_line);
                    node.content_line -= 1;
                    if node.content_offset > 0 {
                        node.content_offset -= 1;
                    }
                    node.content_cursor = node.content[node.content_line].len();
                    node.content[node.content_line].extend(&line);
                } else {
                    edit_string(
                        self.modifiers.ctrl,
                        &mut node.content[node.content_line],
                        &mut node.content_cursor,
                        character,
                    );
                }
            } else {
                self.changes = true;
                for tid in self.selected.tids.keys() {
                    let node = &mut self.transition_nodes[*tid as usize];
                    edit_string(
                        self.modifiers.ctrl,
                        &mut node.name,
                        &mut node.name_cursor,
                        character,
                    );
                }
                for pid in self.selected.pids.keys() {
                    let node = &mut self.place_nodes[*pid as usize];
                    edit_string(
                        self.modifiers.ctrl,
                        &mut node.name,
                        &mut node.name_cursor,
                        character,
                    );
                }
            }
        }
    }

    fn save_progress(&mut self, force_path: bool) {
        if self.net.simulated().is_some() {
            self.reset_press_state();
            let info = &mut self.state_infos[self.simulation];
            if !info.save_path || force_path {
                if let Some(path) = save_file_dialog_with_filter(
                    "Choose a file to save",
                    &info.state_path,
                    &["*.pni"],
                    "Petri net interactive files",
                ) {
                    info.state_path = ending_less_path(path);
                    self.save_path = true;
                } else {
                    return;
                }
            }
            let pni = format!("{}.pni", info.state_path);
            if let Some(net) = self.net.simulated() {
                net.state(self.simulation).save(&pni);
            }
            info.changes = false;
        }
    }

    fn save(&mut self, force_path: bool) {
        if !self.save_path || force_path {
            self.reset_press_state();
            if let Some(path) = save_file_dialog_with_filter(
                "Choose a file to save",
                &self.net_path,
                &["*.pns", "*.pnl", "*.pnk", "*.pnkp", "*.story"],
                "Petri net files",
            ) {
                self.net_path = ending_less_path(path);
                self.save_path = true;
            } else {
                return;
            }
        }
        let pns = format!("{}.pns", self.net_path);
        let pnl = format!("{}.pnl", self.net_path);
        let pnk = format!("{}.pnk", self.net_path);
        let pnkp = format!("{}.pnkp", self.net_path);
        let story = format!("{}.story", self.net_path);

        let net = self.net.safe();
        if let (Ok(mut layout), Ok(mut keys), Ok(mut place_keys), Ok(mut story)) = (
            File::create(pnl),
            File::create(pnk),
            File::create(pnkp),
            File::create(story),
        ) {
            net.save(&pns);
            for node in self.transition_nodes.iter() {
                if !node.transforms.is_empty() {
                    let line: String = node.name.iter().collect();
                    let _failed = writeln!(keys, "{}", line);
                    let lines: Vec<_> = node
                        .content
                        .iter()
                        .filter(|line| !line.is_empty())
                        .collect();
                    if !lines.is_empty() {
                        let _failed = writeln!(story, "{}", line);
                        for line in lines {
                            let line: String = line.iter().collect();
                            let _failed = writeln!(story, "{}", &line);
                        }
                        let _failed = writeln!(story, "");
                    }
                    if node.transforms.len() > 1 {
                        unsafe {
                            let _failed = layout.write_all(&std::mem::transmute::<_, [u8; 8]>((
                                std::f32::NAN,
                                node.transforms.len() as u32,
                            )));
                        }
                    }
                    for transform in &node.transforms {
                        unsafe {
                            let _failed = layout.write_all(&std::mem::transmute::<_, [u8; 8]>(
                                transform.pos
                                    - self.window_size / 2.0 * self.zoom
                                    - self.view_offset,
                            ));
                        }
                    }
                } else {
                    let _failed = writeln!(keys, "");
                    unsafe {
                        let _failed =
                            layout.write_all(&std::mem::transmute::<_, [u8; 8]>(0x7FFFFFFFu64));
                    }
                }
            }
            for node in self.place_nodes.iter() {
                if !node.transforms.is_empty() {
                    let line: String = node.name.iter().collect();
                    let _failed = writeln!(place_keys, "{}", line);
                    if node.transforms.len() > 1 {
                        unsafe {
                            let _failed = layout.write_all(&std::mem::transmute::<_, [u8; 8]>((
                                std::f32::NAN,
                                node.transforms.len() as u32,
                            )));
                        }
                    }
                    for transform in &node.transforms {
                        unsafe {
                            let _failed = layout.write_all(&std::mem::transmute::<_, [u8; 8]>(
                                transform.pos
                                    - self.window_size / 2.0 * self.zoom
                                    - self.view_offset,
                            ));
                        }
                    }
                } else {
                    let _failed = writeln!(place_keys, "");
                    unsafe {
                        let _failed =
                            layout.write_all(&std::mem::transmute::<_, [u8; 8]>(0x7FFFFFFFu64));
                    }
                }
            }
            self.changes = false;
        }
    }

    fn ensure_saved(&mut self, state_only: bool) -> bool {
        let mut ask = if state_only { false } else { self.changes };
        if !ask {
            for info in &self.state_infos {
                if info.changes {
                    ask = true;
                    break;
                }
            }
        }
        if ask {
            use YesNo::*;
            self.reset_press_state();
            Yes == message_box_yes_no(
                "Warning!",
                "There are unsaved changes, that will be lost\nAre you sure?",
                MessageBoxIcon::Warning,
                No,
            )
        } else {
            true
        }
    }

    fn reset_press_state(&mut self) {
        self.pull = false;
    }

    pub fn load_net(&mut self) {
        let pns = format!("{}.pns", self.net_path);
        let pnl = format!("{}.pnl", self.net_path);
        let pnk = format!("{}.pnk", self.net_path);
        let pnkp = format!("{}.pnkp", self.net_path);
        let story = format!("{}.story", self.net_path);

        if let Some(net) = Net::load(&pns) {
            self.save_path = true;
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
            let mut place_names = Vec::new();
            if let Ok(file) = File::open(pnkp) {
                for line in BufReader::new(file).lines() {
                    if let Ok(line) = line {
                        place_names.push(line)
                    } else {
                        return;
                    }
                }
            }
            self.reset(net, names, place_names);
            if let Ok(file) = File::open(story) {
                let mut current_key = None;
                let mut current_content = Vec::new();
                let mut contents = HashMap::new();
                for line in BufReader::new(file).lines() {
                    if let Ok(line) = line {
                        let line: Vec<_> = line.trim().chars().collect();
                        if line.is_empty() {
                            if let Some(key) = current_key {
                                contents.insert(key, current_content);
                                current_key = None;
                                current_content = Vec::new();
                            }
                        } else if let None = current_key {
                            current_key = Some(line);
                        } else {
                            current_content.push(line);
                        }
                    } else {
                        return;
                    }
                }
                if let Some(key) = current_key {
                    contents.insert(key, current_content);
                }
                for node in &mut self.transition_nodes {
                    if let Some(content) = contents.remove(&node.name) {
                        if !content.is_empty() {
                            node.content = content;
                        }
                    }
                }
            }
        }
        if let Ok(mut layout) = File::open(pnl) {
            for node in self.transition_nodes.iter_mut() {
                use std::io::Read;
                node.transforms.clear();
                let mut buffer: [u8; 8] = unsafe { std::mem::zeroed() };
                let _failed = layout.read(&mut buffer);
                if 0x7FFFFFFFu64 != unsafe { std::mem::transmute(buffer) } {
                    let (first, count): (f32, u32) = unsafe { std::mem::transmute(buffer) };
                    if first.is_nan() {
                        for _i in 0..count {
                            let _failed = layout.read(&mut buffer);
                            let mut transform = NodeTransform {
                                pos: unsafe { std::mem::transmute(buffer) },
                                vel: Vector2::new(0.0, 0.0),
                            };
                            transform.pos += self.window_size / 2.0;
                            node.transforms.push(transform);
                        }
                    } else {
                        let mut transform = NodeTransform {
                            pos: unsafe { std::mem::transmute(buffer) },
                            vel: Vector2::new(0.0, 0.0),
                        };
                        transform.pos += self.window_size / 2.0;
                        node.transforms.push(transform);
                    }
                } else {
                    node.transforms.clear();
                }
            }
            for node in self.place_nodes.iter_mut() {
                use std::io::Read;
                node.transforms.clear();
                let mut buffer: [u8; 8] = unsafe { std::mem::zeroed() };
                let _failed = layout.read(&mut buffer);
                if 0x7FFFFFFFu64 != unsafe { std::mem::transmute(buffer) } {
                    let (first, count): (f32, u32) = unsafe { std::mem::transmute(buffer) };
                    if first.is_nan() {
                        for _i in 0..count {
                            let _failed = layout.read(&mut buffer);
                            let mut transform = NodeTransform {
                                pos: unsafe { std::mem::transmute(buffer) },
                                vel: Vector2::new(0.0, 0.0),
                            };
                            transform.pos += self.window_size / 2.0;
                            node.transforms.push(transform);
                        }
                    } else {
                        let mut transform = NodeTransform {
                            pos: unsafe { std::mem::transmute(buffer) },
                            vel: Vector2::new(0.0, 0.0),
                        };
                        transform.pos += self.window_size / 2.0;
                        node.transforms.push(transform);
                    }
                } else {
                    node.transforms.clear();
                }
            }
        }
    }

    fn load_progress(&mut self) {
        if self.net.simulated_mut().is_some() {
            self.reset_press_state();
            let info = &mut self.state_infos[self.simulation];
            if let Some(path) = open_file_dialog(
                "Choose a file to load",
                &info.state_path,
                Some((&["*.pni"], "Petri net interactive files")),
            ) {
                info.state_path = ending_less_path(path);
                let pni = format!("{}.pni", info.state_path);
                if let Some(net) = self.net.simulated_mut() {
                    if let Some(_) = net.load_state(&pni) {
                        info.save_path = true;
                        self.simulation = net.states.len() - 1;
                    }
                }
            }
        }
    }

    fn load(&mut self) {
        if !self.ensure_saved(false) {
            return;
        }
        self.reset_press_state();
        if let Some(path) = open_file_dialog(
            "Choose a file to load",
            &self.net_path,
            Some((
                &["*.pns", "*.pnl", "*.pnk", "*.pnkp", "*.story"],
                "Petri net files",
            )),
        ) {
            self.net_path = ending_less_path(path);
            self.load_net()
        }
    }

    fn copy_data(&self) -> Option<String> {
        if self.selected.is_empty() {
            None
        } else {
            let mut result = "".to_string();
            let mut place_mappings = HashMap::new();
            let transition_count = self.selected.tids.len();
            for pid in self.selected.pids.keys() {
                place_mappings.insert(pid, place_mappings.len());
            }
            result = format!("{}{}\n", result, place_mappings.len());
            for (pid, subindices) in self.selected.pids.iter() {
                let node = &self.place_nodes[*pid as usize];
                let name: String = node.name.iter().collect();
                let count = self.net.safe().initial_token_counts()[*pid as usize];
                result = format!("{}{}\n{}\n{}\n", result, name, count, subindices.len());
                for &subindex in subindices {
                    let transform = &node.transforms[subindex];
                    let pos = transform.pos - self.relative_mouse_pos();
                    result = format!("{}{} {}\n", result, pos.x, pos.y);
                }
            }
            result = format!("{}{}\n", result, transition_count);
            for (tid, subindices) in self.selected.tids.iter() {
                let node = &self.transition_nodes[*tid as usize];
                let name: String = node.name.iter().collect();
                result = format!("{}{}\n{}\n", result, name, subindices.len());
                for &subindex in subindices {
                    let transform = &node.transforms[subindex];
                    let pos = transform.pos - self.relative_mouse_pos();
                    result = format!("{}{} {}\n", result, pos.x, pos.y);
                }
                let transition = &self.net.safe().transitions()[*tid as usize];
                for pid in transition.prev() {
                    if let Some(mapped_pid) = place_mappings.get(pid) {
                        result = format!("{}{} ", result, mapped_pid);
                    }
                }
                result = format!("{}\n", result);
                for pid in transition.next() {
                    if let Some(mapped_pid) = place_mappings.get(pid) {
                        result = format!("{}{} ", result, mapped_pid);
                    }
                }
                result = format!("{}\n", result);
            }
            Some(format!("Petri Net:\n{}", result))
        }
    }

    fn paste_data(&mut self, data: &str) -> Option<()> {
        self.changes = true;
        let mut lines = data.lines();
        let kind = lines.next()?;
        if kind.trim_end() != "Petri Net:" {
            return None;
        }
        let mut new_nodes = Vec::new();
        if let Ok(place_count) = lines.next()?.parse::<u32>() {
            let mut new_places = HashMap::new();
            for i in 0..place_count {
                let name = lines.next()?;
                let count = lines.next()?.parse::<u32>().ok()?;
                let mut positions = Vec::new();
                for _ in 0..lines.next()?.parse::<u32>().ok()? {
                    let mut pos_line = lines.next()?.split_whitespace();
                    let offset_x = pos_line.next()?.parse::<f32>().ok()?;
                    let offset_y = pos_line.next()?.parse::<f32>().ok()?;
                    positions.push(self.relative_mouse_pos() + Vector2::new(offset_x, offset_y));
                }
                let index = self.net.safe_mut().add_place();
                self.net.safe_mut().start(index, count);
                let nodes = self.add_place(index, &positions[..], None);
                new_places.insert(i, index);
                self.place_nodes[index as usize].name = name.chars().collect();
                new_nodes.extend(nodes);
            }
            if let Ok(transition_count) = lines.next()?.parse::<u32>() {
                for _i in 0..transition_count {
                    let name = lines.next()?;
                    let mut positions = Vec::new();
                    for _ in 0..lines.next()?.parse::<u32>().ok()? {
                        let mut pos_line = lines.next()?.split_whitespace();
                        let offset_x = pos_line.next()?.parse::<f32>().ok()?;
                        let offset_y = pos_line.next()?.parse::<f32>().ok()?;
                        positions
                            .push(self.relative_mouse_pos() + Vector2::new(offset_x, offset_y));
                    }
                    let ins: Vec<u32> = lines
                        .next()?
                        .split_whitespace()
                        .map(|index| new_places[&index.parse::<u32>().ok().unwrap()])
                        .collect();
                    let outs = lines
                        .next()?
                        .split_whitespace()
                        .map(|index| new_places[&index.parse::<u32>().ok().unwrap()]);
                    let net = &mut self.net.safe_mut();
                    let index = net.add_connected_transition(&ins[..]);
                    for out in outs {
                        net.connect_out(index, out);
                    }
                    let nodes = self.add_transition(index, &positions[..], None);
                    self.transition_nodes[index as usize].name = name.chars().collect();
                    new_nodes.extend(nodes);
                }
            }
        }
        if !self.modifiers.shift {
            self.selected.clear();
        }
        for node in new_nodes {
            self.selected.add(node);
        }
        Some(())
    }

    fn grab_node(&mut self, node_id: NodeId, special: bool) {
        self.changes = true;
        let grab_pos = self.relative_mouse_pos();
        let contains_node = self.selected.contains(&node_id);
        if !self.modifiers.shift {
            self.selected.clear();
        }
        let is_single = (self.selected.pids.is_single() && self.selected.tids.is_empty())
            || (self.selected.tids.is_single() && self.selected.pids.is_empty());
        if !contains_node || !self.modifiers.shift {
            self.selected.add(node_id)
        }
        use GrabKind::*;
        let grab_kind = if special {
            Connect
        } else {
            Move(MoveType::Nodes)
        };
        self.grab = Some(Grab {
            pos: grab_pos,
            kind: grab_kind,
            moved: false,
            deselect: (is_single || self.modifiers.shift) && contains_node,
            duplicate: if !special && (self.modifiers.ctrl || self.modifiers.alt) {
                Some(if self.modifiers.ctrl {
                    DuplicationType::New
                } else {
                    DuplicationType::Linked
                })
            } else {
                None
            },
        });
    }

    fn grab_empty(&mut self, special: bool) {
        if self.modifiers.ctrl {
            self.changes = true;
            let net = self.net.safe_mut();
            let new_nodes = if special {
                if self.view_mode == ViewMode::Actions {
                    return;
                }
                let pid = net.add_place();
                self.add_place(pid, &[self.relative_mouse_pos()], None)
            } else {
                if self.view_mode == ViewMode::State {
                    return;
                }
                let tid = net.add_transition();
                self.add_transition(tid, &[self.relative_mouse_pos()], None)
            };
            if !self.modifiers.shift {
                self.selected.clear();
            }
            for node in new_nodes {
                self.selected.add(node);
            }
            self.grab = Some(Grab {
                pos: self.relative_mouse_pos(),
                kind: GrabKind::Move(MoveType::Nodes),
                moved: false,
                deselect: false,
                duplicate: None,
            });
        } else {
            self.grab = Some(Grab {
                pos: self.relative_mouse_pos(),
                kind: if special {
                    GrabKind::Select
                } else {
                    GrabKind::Move(MoveType::View)
                },
                moved: false,
                deselect: false,
                duplicate: None,
            });
            if !self.modifiers.shift && !special {
                self.selected.clear();
            }
        }
    }

    fn move_cursor(&mut self, forward: bool, multiple: bool) {
        if self.text_content_shown && self.selected.tids.len() == 1 {
            let node =
                &mut self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];
            if multiple && !forward && node.content_cursor > 0 {
                node.content_cursor -= 1;
            }
            loop {
                if forward {
                    if node.content_cursor < node.content[node.content_line].len() {
                        node.content_cursor += 1;
                        if node.content_cursor == node.content[node.content_line].len() {
                            break;
                        }
                    } else {
                        if node.content_line < node.content.len() - 1 {
                            node.content_line += 1;
                            node.content_cursor = 0;
                        }
                        break;
                    }
                } else {
                    if node.content_cursor > 0 {
                        node.content_cursor -= 1;
                    } else {
                        if node.content_line > 0 {
                            node.content_line -= 1;
                            node.content_cursor = node.content[node.content_line].len();
                        }
                        break;
                    }
                }
                if !multiple
                    || !node.content[node.content_line][node.content_cursor].is_alphanumeric()
                {
                    if multiple && !forward {
                        node.content_cursor += 1;
                    }
                    break;
                }
            }
        } else if let Some(string_searcher) = &mut self.string_searcher {
            if multiple && !forward && string_searcher.name_cursor > 0 {
                string_searcher.name_cursor -= 1;
            }
            loop {
                if forward {
                    if string_searcher.name_cursor < string_searcher.name.len() {
                        string_searcher.name_cursor += 1;
                        if string_searcher.name_cursor == string_searcher.name.len() {
                            break;
                        }
                    } else {
                        break;
                    }
                } else {
                    if string_searcher.name_cursor > 0 {
                        string_searcher.name_cursor -= 1
                    } else {
                        break;
                    }
                }
                if !multiple || !string_searcher.name[string_searcher.name_cursor].is_alphanumeric()
                {
                    if multiple && !forward {
                        string_searcher.name_cursor += 1;
                    }
                    break;
                }
            }
        } else {
            if forward {
                for pid in self.selected.pids.keys() {
                    let node = &mut self.place_nodes[*pid as usize];
                    loop {
                        if node.name_cursor < node.name.len() {
                            node.name_cursor += 1;
                            if node.name_cursor == node.name.len() {
                                break;
                            }
                        } else {
                            break;
                        }
                        if !multiple || !node.name[node.name_cursor].is_alphanumeric() {
                            break;
                        }
                    }
                }
                for tid in self.selected.tids.keys() {
                    let node = &mut self.transition_nodes[*tid as usize];
                    loop {
                        if node.name_cursor < node.name.len() {
                            node.name_cursor += 1;
                            if node.name_cursor == node.name.len() {
                                break;
                            }
                        } else {
                            break;
                        }
                        if !multiple || !node.name[node.name_cursor].is_alphanumeric() {
                            break;
                        }
                    }
                }
            } else {
                for pid in self.selected.pids.keys() {
                    let node = &mut self.place_nodes[*pid as usize];
                    if multiple && node.name_cursor > 0 {
                        node.name_cursor -= 1;
                    }
                    loop {
                        if node.name_cursor > 0 {
                            node.name_cursor -= 1
                        } else {
                            break;
                        }
                        if !multiple || !node.name[node.name_cursor].is_alphanumeric() {
                            if multiple {
                                node.name_cursor += 1;
                            }
                            break;
                        }
                    }
                }
                for tid in self.selected.tids.keys() {
                    let node = &mut self.transition_nodes[*tid as usize];
                    if multiple && node.name_cursor > 0 {
                        node.name_cursor -= 1;
                    }
                    loop {
                        if node.name_cursor > 0 {
                            node.name_cursor -= 1
                        } else {
                            break;
                        }
                        if !multiple || !node.name[node.name_cursor].is_alphanumeric() {
                            if multiple {
                                node.name_cursor += 1;
                            }
                            break;
                        }
                    }
                }
            }
        }
    }

    fn move_line(&mut self, down: bool) {
        if self.text_content_shown && self.selected.tids.len() == 1 {
            let node =
                &mut self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];
            if down {
                if node.content_line < node.content.len() - 1 {
                    node.content_line += 1;
                    if node.content_cursor > node.content[node.content_line].len() {
                        node.content_cursor = node.content[node.content_line].len();
                    }
                    let line_count = (self.window_size.y / HSIZE * 2.0) as usize - 5;
                    if node.content_line >= node.content_offset + line_count {
                        node.content_offset = node.content_line - line_count;
                    }
                } else {
                    node.content_cursor = node.content[node.content_line].len();
                }
            } else {
                if node.content_line > 0 {
                    node.content_line -= 1;
                    if node.content_cursor > node.content[node.content_line].len() {
                        node.content_cursor = node.content[node.content_line].len();
                    }
                    if node.content_line < node.content_offset {
                        node.content_offset = node.content_line;
                    }
                } else {
                    node.content_cursor = 0;
                }
            }
        }
    }

    fn move_page(&mut self, down: bool) {
        if self.text_content_shown && self.selected.tids.len() == 1 {
            let node =
                &mut self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];
            let line_count = (self.window_size.y / HSIZE * 2.0) as usize - 5;
            if down {
                if node.content_offset + line_count * 2 < node.content.len() - 1 {
                    node.content_offset += line_count;
                } else if node.content_offset + line_count < node.content.len() - 1 {
                    node.content_offset = node.content.len() - 1 - line_count;
                }

                if node.content_line + line_count < node.content.len() - 1 {
                    node.content_line += line_count;
                } else {
                    node.content_line = node.content.len() - 1;
                    node.content_cursor = node.content[node.content_line].len();
                }
            } else {
                if node.content_offset > line_count {
                    node.content_offset -= line_count;
                } else {
                    node.content_offset = 0;
                }
                if node.content_line > line_count {
                    node.content_line -= line_count;
                } else {
                    node.content_line = 0;
                    node.content_cursor = 0;
                }
            }
            if node.content[node.content_line].len() < node.content_cursor {
                node.content_cursor = node.content[node.content_line].len();
            }
        }
    }

    fn move_cursor_border(&mut self, end: bool, all_lines: bool) {
        if self.text_content_shown && self.selected.tids.len() == 1 {
            let node =
                &mut self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];

            if end {
                if all_lines {
                    let line_count = (self.window_size.y / HSIZE * 2.0) as usize - 5;
                    if node.content.len() > line_count {
                        node.content_offset = node.content.len() - 1 - line_count;
                    }
                    node.content_line = node.content.len() - 1;
                }
                node.content_cursor = node.content[node.content_line].len();
            } else {
                if all_lines {
                    node.content_offset = 0;
                    node.content_line = 0;
                }
                node.content_cursor = 0;
            }
        } else if let Some(string_searcher) = &mut self.string_searcher {
            if end {
                string_searcher.name_cursor = string_searcher.name.len();
            } else {
                string_searcher.name_cursor = 0;
            }
        } else {
            if end {
                for pid in self.selected.pids.keys() {
                    let node = &mut self.place_nodes[*pid as usize];
                    node.name_cursor = node.name.len();
                }
                for tid in self.selected.tids.keys() {
                    let node = &mut self.transition_nodes[*tid as usize];
                    node.name_cursor = node.name.len();
                }
            } else {
                for pid in self.selected.pids.keys() {
                    self.place_nodes[*pid as usize].name_cursor = 0;
                }
                for tid in self.selected.tids.keys() {
                    self.transition_nodes[*tid as usize].name_cursor = 0;
                }
            }
        }
    }

    fn connect_place(&mut self, connect_node: NodeId, new_nodes: &mut Vec<NodeId>) {
        let mut new_transitions = Vec::new();
        for (&pid, subindices) in self.selected.pids.iter() {
            if connect_node.kind != NodeKind::Place {
                if self.modifiers.alt {
                    self.net.safe_mut().disconnect_in(connect_node.index, pid);
                } else {
                    if let Some(net) = self.net.default_mut() {
                        net.connect_in(connect_node.index, pid);
                    }
                }
            } else if pid != connect_node.index || self.modifiers.shift {
                let node = &self.place_nodes[pid as usize];
                let node_pos: Vector2<f32> =
                    subindices.iter().map(|&tid| node.transforms[tid].pos).sum();
                let node_pos = node_pos / subindices.len() as f32;
                let other = &self.place_nodes[connect_node.index as usize];
                let other_pos = other.transforms[connect_node.subindex].pos;
                let new_pos = node_pos
                    + (other_pos - node_pos) / 4.0
                    + (self.relative_mouse_pos() - node_pos) / 4.0;
                if let Some(net) = self.net.default_mut() {
                    let new_id = net.add_transition();
                    net.connect_in(new_id, pid);
                    net.connect_out(new_id, connect_node.index);
                    new_transitions.push((new_id, new_pos));
                }
            } else {
                new_nodes.push(connect_node);
            }
        }
        for (new_id, new_pos) in new_transitions {
            let transition = self.add_transition(new_id, &[new_pos], None);
            new_nodes.extend(transition);
        }
    }

    fn connect_transition(&mut self, connect_node: NodeId, new_nodes: &mut Vec<NodeId>) {
        let mut new_places = Vec::new();
        for (&tid, subindices) in self.selected.tids.iter() {
            if connect_node.kind != NodeKind::Transition {
                if self.modifiers.alt {
                    if let Some(net) = self.net.default_mut() {
                        net.disconnect_out(tid, connect_node.index);
                    }
                } else {
                    self.net.safe_mut().connect_out(tid, connect_node.index);
                }
            } else if tid != connect_node.index || self.modifiers.ctrl {
                let node = &self.transition_nodes[tid as usize];
                let node_pos: Vector2<f32> =
                    subindices.iter().map(|&tid| node.transforms[tid].pos).sum();
                let node_pos = node_pos / subindices.len() as f32;
                let other = &self.transition_nodes[connect_node.index as usize];
                let other_pos = other.transforms[connect_node.subindex].pos;
                let new_pos = node_pos
                    + (other_pos - node_pos) / 4.0
                    + (self.relative_mouse_pos() - node_pos) / 4.0;
                if let Some(net) = self.net.default_mut() {
                    let new_id = net.add_place();
                    net.connect_in(connect_node.index, new_id);
                    net.connect_out(tid, new_id);
                    new_places.push((new_id, new_pos));
                }
            } else {
                new_nodes.push(connect_node);
            }
        }
        for (new_id, new_pos) in new_places {
            let place = self.add_place(new_id, &[new_pos], None);
            new_nodes.extend(place);
        }
    }

    fn release_connect(&mut self) {
        let mut new_nodes = Vec::new();
        if let Some(connect_node) = self.click_info(self.relative_mouse_pos()) {
            self.connect_place(connect_node, &mut new_nodes);
            self.connect_transition(connect_node, &mut new_nodes);
        } else if self.modifiers.ctrl {
            match self.view_mode {
                ViewMode::Default => {
                    if self.selected.pids.len() > 0 {
                        let pids: Vec<_> = self.selected.pids.keys().cloned().collect();
                        let connect_id = self.net.safe_mut().add_connected_transition(&pids[..]);
                        let transition =
                            self.add_transition(connect_id, &[self.relative_mouse_pos()], None);
                        new_nodes.extend(transition);
                    }
                    if self.selected.tids.len() > 0 {
                        let connect_id = self.net.safe_mut().add_place();
                        let place = self.add_place(connect_id, &[self.relative_mouse_pos()], None);
                        new_nodes.extend(place);
                        for tid in self.selected.tids.keys() {
                            self.net.safe_mut().connect_out(*tid, connect_id);
                        }
                    }
                }
                ViewMode::State => {
                    let connect_id = self.net.safe_mut().add_place();
                    let place = self.add_place(connect_id, &[self.relative_mouse_pos()], None);
                    new_nodes.extend(place);
                    let selected_pids: Vec<_> = self.selected.pids.keys().cloned().collect();
                    for pid in selected_pids {
                        let node = &self.place_nodes[pid as usize];
                        if let Some((pos, _)) =
                            node.transforms.iter().fold(None, |result, transform| {
                                let new_distance =
                                    (transform.pos - self.relative_mouse_pos()).norm_squared();
                                if let Some((position, distance)) = result {
                                    if new_distance >= distance {
                                        return Some((position, distance));
                                    }
                                }
                                Some((transform.pos, new_distance))
                            })
                        {
                            let new_id = self.net.safe_mut().add_connected_transition(&[pid]);
                            let transition = self.add_transition(
                                new_id,
                                &[pos + (self.relative_mouse_pos() - pos) / 2.0],
                                None,
                            );
                            self.net.safe_mut().connect_out(new_id, connect_id);
                            new_nodes.extend(transition);
                        }
                    }
                }
                ViewMode::Actions => {
                    let mut new_ids = Vec::new();
                    let selected_tids: Vec<_> = self.selected.tids.keys().cloned().collect();
                    for tid in selected_tids {
                        let node = &self.transition_nodes[tid as usize];
                        if let Some((pos, _)) =
                            node.transforms.iter().fold(None, |result, transform| {
                                let new_distance =
                                    (transform.pos - self.relative_mouse_pos()).norm_squared();
                                if let Some((position, distance)) = result {
                                    if new_distance >= distance {
                                        return Some((position, distance));
                                    }
                                }
                                Some((transform.pos, new_distance))
                            })
                        {
                            let new_id = self.net.safe_mut().add_place();
                            self.net.safe_mut().connect_out(tid, new_id);
                            let place = self.add_place(
                                new_id,
                                &[pos + (self.relative_mouse_pos() - pos) / 2.0],
                                None,
                            );
                            new_nodes.extend(place);
                            new_ids.push(new_id);
                        }
                    }
                    let connect_id = self.net.safe_mut().add_connected_transition(&new_ids[..]);
                    let transition =
                        self.add_transition(connect_id, &[self.relative_mouse_pos()], None);
                    new_nodes.extend(transition);
                }
            }
        }
        let mut new_edit = SelectionList::new();
        for node in new_nodes {
            new_edit.add(node);
        }
        self.selected = new_edit;
    }
}

impl Layer<GlobalState, SystemEvent> for GraphEditor {
    fn update(
        &mut self,
        _state: &mut GlobalState,
        event: &SystemEvent,
    ) -> Change<GlobalState, SystemEvent> {
        use SystemEvent::*;
        match event {
            Input(ev) => {
                use InputEvent::*;
                match ev {
                    Resize { width, height } => {
                        let half_size = self.window_size / 2.0;
                        for node in self
                            .transition_nodes
                            .iter_mut()
                            .chain(&mut self.place_nodes)
                        {
                            for transform in &mut node.transforms {
                                transform.pos -= half_size * self.zoom;
                            }
                        }
                        self.window_size = Vector2::new(*width as f32, *height as f32);
                        let half_size = self.window_size / 2.0;
                        for node in self
                            .transition_nodes
                            .iter_mut()
                            .chain(&mut self.place_nodes)
                        {
                            for transform in &mut node.transforms {
                                transform.pos += half_size * self.zoom;
                            }
                        }
                        let size = self.window_size;
                        self.graph_renderer.resize(size.x, size.y, self.zoom);
                        Change::none()
                    }
                    Key {
                        keycode,
                        down: true,
                        modifiers,
                        ..
                    } => {
                        self.modifiers = *modifiers;

                        use KeyCode::*;
                        match keycode {
                            Escape => {
                                self.string_searcher = None;
                                self.text_content_shown = false;
                            }
                            Left => self.move_cursor(false, self.modifiers.ctrl),
                            Right => self.move_cursor(true, self.modifiers.ctrl),
                            Up => self.move_line(false),
                            Down => self.move_line(true),
                            PageUp => self.move_page(false),
                            PageDown => self.move_page(true),
                            Home => self.move_cursor_border(false, self.modifiers.ctrl),
                            End => self.move_cursor_border(true, self.modifiers.ctrl),
                            Tab => {
                                if let Some(string_searcher) = &mut self.string_searcher {
                                    if let Some(index) = &mut string_searcher.index {
                                        use NodeKind::*;
                                        match index.kind {
                                            Place => {
                                                if self.modifiers.ctrl {
                                                    if !string_searcher.list.tids.is_empty() {
                                                        index.kind = Transition;
                                                        index.index = 0;
                                                    }
                                                } else {
                                                    index.index += 1;
                                                    if string_searcher.list.pids.len() as u32
                                                        == index.index
                                                    {
                                                        if !string_searcher.list.tids.is_empty() {
                                                            index.kind = Transition;
                                                        }
                                                        index.index = 0;
                                                    }
                                                }
                                            }
                                            Transition => {
                                                if self.modifiers.ctrl {
                                                    if !string_searcher.list.pids.is_empty() {
                                                        index.kind = Place;
                                                        index.index = 0;
                                                    }
                                                } else {
                                                    index.index += 1;
                                                    if string_searcher.list.tids.len() as u32
                                                        == index.index
                                                    {
                                                        if !string_searcher.list.pids.is_empty() {
                                                            index.kind = Place;
                                                        }
                                                        index.index = 0;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    self.switch_simulation()
                                }
                            }
                            Add => {
                                if self.modifiers.ctrl {
                                    self.start_nodes()
                                }
                            }
                            Delete => {
                                if self.modifiers.alt {
                                    self.remove_nodes();
                                }
                            }
                            _ => (),
                        }
                        if self.modifiers.ctrl {
                            match keycode {
                                Space => self.pull = true,
                                S => self.save(self.modifiers.shift),
                                O => self.load(),
                                E => self.text_content_shown = !self.text_content_shown,
                                F => {
                                    if self.string_searcher.is_none() {
                                        self.string_searcher = Some(StringSearcher {
                                            name: Vec::new(),
                                            name_cursor: 0,
                                            index: None,
                                            list: EditList::new(),
                                        });
                                    }
                                }
                                N => {
                                    if self.ensure_saved(false) {
                                        self.save_path = false;
                                        self.reset(Net::new(), None, None)
                                    }
                                }
                                P => self.switch_mode(),
                                A => {
                                    if let DynamicNet::Simulated(net) = &mut self.net {
                                        net.add_state();
                                        let new_index = net.states.len() - 1;
                                        let mut info = StateInfo {
                                            state_path: format!("examples/example{}", new_index),
                                            save_path: false,
                                            changes: false,
                                            callables: (0..net.transition_count)
                                                .map(|_index| (false, false))
                                                .collect(),
                                        };
                                        self.simulation = new_index;
                                        info.update_state(&mut net.state_mut(new_index).state);
                                        self.state_infos.push(info);
                                    }
                                }
                                C => {
                                    if let Some(data) = self.copy_data() {
                                        let _result = self.clipboard.set_contents(data);
                                    }
                                }
                                X => {
                                    if let Some(data) = self.copy_data() {
                                        let _result = self.clipboard.set_contents(data);
                                    }
                                    self.remove_nodes()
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
                        } else if self.modifiers.alt {
                            match keycode {
                                S => self.save_progress(self.modifiers.shift),
                                O => self.load_progress(),
                                _ => (),
                            }
                        }
                        Change::none()
                    }
                    Key {
                        keycode,
                        down: false,
                        modifiers,
                        ..
                    } => {
                        self.modifiers = *modifiers;

                        use KeyCode::*;
                        match keycode {
                            Space => self.pull = false,
                            _ => (),
                        }
                        Change::none()
                    }
                    TextInput(character) => {
                        self.text_input(*character);
                        Change::none()
                    }
                    MouseWheel(roll) => {
                        self.view_offset = self.relative_mouse_pos();
                        self.zoom *= 2.0f32.powf(roll / -0x10 as f32);
                        self.view_offset = self.view_offset * 2.0 - self.relative_mouse_pos();

                        let size = self.window_size;
                        self.graph_renderer.resize(size.x, size.y, self.zoom);
                        Change::none()
                    }
                    MouseClick {
                        button,
                        down: false,
                        modifiers,
                        ..
                    } => {
                        self.modifiers = *modifiers;

                        if let Some(Grab {
                            kind: GrabKind::Move(MoveType::Nodes),
                            moved: false,
                            deselect: true,
                            ..
                        }) = self.grab
                        {
                            let click_pos = self.relative_mouse_pos();
                            if let Some(node_id) = self.click_info(click_pos) {
                                self.selected.remove_node(node_id);
                            }
                        }

                        if *button == MouseButton::Right {
                            if let Some(Grab { kind, .. }) = self.grab {
                                match kind {
                                    GrabKind::Select => {
                                        let node_ids = self.box_info();
                                        if !self.modifiers.shift && !self.modifiers.alt {
                                            self.selected.clear();
                                        }
                                        for node_id in node_ids {
                                            if self.modifiers.alt {
                                                self.selected.remove_node(node_id);
                                            } else if !self.selected.contains(&node_id) {
                                                self.selected.add(node_id);
                                            }
                                        }
                                    }
                                    GrabKind::Connect => self.release_connect(),
                                    GrabKind::Move(_) => (),
                                }
                            }
                        }
                        self.grab = None;
                        Change::none()
                    }

                    MouseClick {
                        button,
                        down: true,
                        modifiers,
                        ..
                    } => {
                        self.modifiers = *modifiers;
                        use MouseButton::*;
                        let special = match button {
                            Left => false,
                            Right => true,
                            _ => return Change::pass(),
                        };

                        if let Some(node_id) = self.click_info(self.relative_mouse_pos()) {
                            if let (true, Some(net)) =
                                (self.modifiers.alt, self.net.simulated_mut())
                            {
                                self.selected.clear();
                                if let NodeKind::Transition = node_id.kind {
                                    let state = &mut net.state_mut(self.simulation);
                                    let info = &mut self.state_infos[self.simulation];
                                    let fire = if special {
                                        state.unfire()
                                    } else {
                                        state.fire()
                                    };
                                    for (i, id) in fire.transitions.iter().enumerate() {
                                        if *id == node_id.index {
                                            fire.finish(i as u32);
                                            info.changes = true;
                                            info.update_state(&mut state.state);
                                            break;
                                        }
                                    }
                                }
                            } else {
                                self.grab_node(node_id, special);
                            }
                        } else {
                            self.grab_empty(special)
                        }
                        Change::none()
                    }

                    MouseMove { x, y } => {
                        if let Some(Grab {
                            moved, duplicate, ..
                        }) = &mut self.grab
                        {
                            if !*moved {
                                *moved = true;

                                if let Some(duplication_type) = duplicate {
                                    let linked = *duplication_type == DuplicationType::Linked;

                                    struct NodeInfo {
                                        kind: NodeKind,
                                        index: u32,
                                        name: Vec<char>,
                                        positions: Vec<Vector2<f32>>,
                                    }
                                    let mut node_infos: Vec<NodeInfo> = Vec::new();
                                    match self.view_mode {
                                        ViewMode::Default => {
                                            let pids = &self.selected.pids;
                                            let tids = &self.selected.tids;

                                            let mut place_mappings = HashMap::new();
                                            let mut connecting_tids = Vec::new();
                                            for (pid, subindices) in pids.iter() {
                                                let index = if !linked {
                                                    let place = &self.net.safe_mut().places()
                                                        [*pid as usize];
                                                    let mut duplicate = true;
                                                    for tid in
                                                        place.prev().iter().chain(place.next())
                                                    {
                                                        if tids.contains_key(tid) {
                                                            duplicate = false;
                                                        } else {
                                                            connecting_tids.push(*tid);
                                                        }
                                                    }
                                                    if duplicate {
                                                        self.net.safe_mut().duplicate_place(*pid)
                                                    } else {
                                                        let net = self.net.safe_mut();
                                                        let index = net.add_place();
                                                        net.start(
                                                            index,
                                                            net.initial_token_counts()
                                                                [*pid as usize],
                                                        );
                                                        place_mappings.insert(*pid, index);
                                                        index
                                                    }
                                                } else {
                                                    *pid
                                                };
                                                let node = &self.place_nodes[*pid as usize];
                                                node_infos.push(NodeInfo {
                                                    kind: NodeKind::Place,
                                                    index,
                                                    name: node.name.clone(),
                                                    positions: subindices
                                                        .iter()
                                                        .map(|&subindex| {
                                                            node.transforms[subindex].pos
                                                        })
                                                        .collect(),
                                                });
                                            }
                                            for (tid, subindices) in tids.iter() {
                                                let index = if !linked {
                                                    let transition =
                                                        &self.net.safe_mut().transitions()
                                                            [*tid as usize];
                                                    let mut prev_ids = Vec::new();
                                                    let mut next_ids = Vec::new();
                                                    for pid in transition.prev() {
                                                        let mapped_pid = if let Some(pid) =
                                                            place_mappings.get(pid)
                                                        {
                                                            *pid
                                                        } else {
                                                            *pid
                                                        };
                                                        prev_ids.push(mapped_pid);
                                                    }
                                                    for pid in transition.next() {
                                                        let mapped_pid = if let Some(pid) =
                                                            place_mappings.get(pid)
                                                        {
                                                            *pid
                                                        } else {
                                                            *pid
                                                        };
                                                        next_ids.push(mapped_pid);
                                                    }
                                                    let index = self
                                                        .net
                                                        .safe_mut()
                                                        .add_connected_transition(&prev_ids[..]);

                                                    for pid in next_ids {
                                                        self.net.safe_mut().connect_out(index, pid);
                                                    }
                                                    index
                                                } else {
                                                    *tid
                                                };
                                                let node = &self.transition_nodes[*tid as usize];
                                                node_infos.push(NodeInfo {
                                                    kind: NodeKind::Transition,
                                                    index,
                                                    name: node.name.clone(),
                                                    positions: subindices
                                                        .iter()
                                                        .map(|&subindex| {
                                                            node.transforms[subindex].pos
                                                        })
                                                        .collect(),
                                                });
                                            }
                                            if !linked {
                                                for tid in connecting_tids {
                                                    let transition =
                                                        &self.net.safe_mut().transitions()
                                                            [tid as usize];
                                                    let mut prev_ids = Vec::new();
                                                    let mut next_ids = Vec::new();
                                                    for pid in transition.prev() {
                                                        let mapped_pid = if let Some(pid) =
                                                            place_mappings.get(pid)
                                                        {
                                                            *pid
                                                        } else {
                                                            *pid
                                                        };
                                                        prev_ids.push(mapped_pid);
                                                    }
                                                    for pid in transition.next() {
                                                        let mapped_pid = if let Some(pid) =
                                                            place_mappings.get(pid)
                                                        {
                                                            *pid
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
                                        }
                                        ViewMode::State => {
                                            for (pid, subindices) in self.selected.pids.iter() {
                                                let index = if linked {
                                                    *pid
                                                } else {
                                                    self.net.safe_mut().duplicate_place(*pid)
                                                };
                                                let node = &self.place_nodes[*pid as usize];
                                                node_infos.push(NodeInfo {
                                                    kind: NodeKind::Place,
                                                    index,
                                                    name: node.name.clone(),
                                                    positions: subindices
                                                        .iter()
                                                        .map(|&subindex| {
                                                            node.transforms[subindex].pos
                                                        })
                                                        .collect(),
                                                });
                                            }
                                        }
                                        ViewMode::Actions => {
                                            for (tid, subindices) in self.selected.tids.iter() {
                                                let index = if linked {
                                                    *tid
                                                } else {
                                                    self.net.safe_mut().duplicate_transition(*tid)
                                                };
                                                let node = &self.transition_nodes[*tid as usize];
                                                node_infos.push(NodeInfo {
                                                    kind: NodeKind::Transition,
                                                    index,
                                                    name: node.name.clone(),
                                                    positions: subindices
                                                        .iter()
                                                        .map(|&subindex| {
                                                            node.transforms[subindex].pos
                                                        })
                                                        .collect(),
                                                });
                                            }
                                        }
                                    }
                                    let mut new_nodes = Vec::new();
                                    for NodeInfo {
                                        kind,
                                        index,
                                        name,
                                        positions,
                                    } in node_infos
                                    {
                                        let name: String = name.iter().collect();
                                        use NodeKind::*;
                                        match kind {
                                            Transition => {
                                                if self.view_mode == ViewMode::State {
                                                    continue;
                                                }
                                                let transition = if linked {
                                                    self.add_transition_linked(
                                                        index,
                                                        &positions[..],
                                                    )
                                                } else {
                                                    self.add_transition(
                                                        index,
                                                        &positions[..],
                                                        Some(name),
                                                    )
                                                };
                                                new_nodes.extend(transition);
                                            }
                                            Place => {
                                                if self.view_mode == ViewMode::Actions {
                                                    continue;
                                                }
                                                let place = if linked {
                                                    self.add_place_linked(index, &positions[..])
                                                } else {
                                                    self.add_place(
                                                        index,
                                                        &positions[..],
                                                        Some(name),
                                                    )
                                                };
                                                new_nodes.extend(place);
                                            }
                                        }
                                    }
                                    let mut new_edit = SelectionList::new();
                                    for node in new_nodes {
                                        new_edit.add(node);
                                    }
                                    self.selected = new_edit;
                                }
                            }
                        }

                        self.mouse_pos = Vector2::new(*x, *y);
                        Change::none()
                    }
                    Quit => {
                        if self.ensure_saved(false) {
                            Change::close()
                        } else {
                            Change::none()
                        }
                    }
                    File { .. } => Change::none(),
                }
            }
            _ => Change::pass(),
        }
    }

    fn passive_update(&mut self, _state: &mut GlobalState, event: &SystemEvent) {
        use SystemEvent::*;
        match event {
            Render(RenderEvent {
                frame,
                default_font,
            }) => {
                if self.view_mode != ViewMode::Actions {
                    for &pid in self.selected.pids.keys() {
                        let node = &self.place_nodes[pid as usize];
                        if node.transforms.len() > 1 {
                            let mut center = Vector2::new(0.0, 0.0);
                            for transform in &node.transforms {
                                center += transform.pos;
                            }
                            center /= node.transforms.len() as f32;

                            for transform in &node.transforms {
                                let pos = transform.pos - self.view_offset;
                                self.graph_renderer.draw_line(
                                    frame,
                                    pos,
                                    center - self.view_offset,
                                );
                            }
                        }
                    }
                }

                if self.view_mode != ViewMode::State {
                    for &tid in self.selected.tids.keys() {
                        let node = &self.transition_nodes[tid as usize];
                        if node.transforms.len() > 1 {
                            let mut center = Vector2::new(0.0, 0.0);
                            for transform in &node.transforms {
                                center += transform.pos;
                            }
                            center /= node.transforms.len() as f32;

                            for transform in &node.transforms {
                                let pos = transform.pos - self.view_offset;
                                self.graph_renderer.draw_line(
                                    frame,
                                    pos,
                                    center - self.view_offset,
                                );
                            }
                        }
                    }
                }

                if self.view_mode != ViewMode::Actions {
                    for (index, node) in self.place_nodes.iter().enumerate() {
                        let show_cursor = self.selected.pids.contains_key(&(index as u32))
                            && (!self.text_content_shown || self.selected.tids.len() != 1);

                        for (subindex, transform) in node.transforms.iter().enumerate() {
                            let count = self.token_count(index);
                            self.graph_renderer.draw_place(
                                frame,
                                transform.pos - self.view_offset,
                                default_font,
                                &node.name,
                                node.name_cursor,
                                show_cursor,
                                count,
                                self.selected.pids.contains(&(index as u32), &subindex),
                            );
                        }
                    }

                    if let Some(Grab {
                        kind: GrabKind::Connect,
                        ..
                    }) = self.grab
                    {
                        for (pid, subindices) in self.selected.pids.iter() {
                            let node = &self.place_nodes[*pid as usize];
                            for &subindex in subindices {
                                let transform = &node.transforms[subindex];
                                self.graph_renderer.draw_arrow(
                                    frame,
                                    transform.pos - self.view_offset,
                                    self.mouse_pos * self.zoom,
                                    true,
                                    false,
                                    true,
                                );
                            }
                        }
                    }
                }

                if self.view_mode != ViewMode::State {
                    for (index, node) in self.transition_nodes.iter().enumerate() {
                        let (forward, backwards) = if let Some(_) = self.net.simulated() {
                            let info = &self.state_infos[self.simulation];
                            info.callables[index]
                        } else {
                            (false, false)
                        };
                        let show_cursor = self.selected.tids.contains_key(&(index as u32))
                            && (!self.text_content_shown || self.selected.tids.len() != 1);
                        for (subindex, transform) in node.transforms.iter().enumerate() {
                            self.graph_renderer.draw_transition(
                                frame,
                                transform.pos - self.view_offset,
                                default_font,
                                &node.name,
                                node.name_cursor,
                                show_cursor,
                                self.selected.tids.contains(&(index as u32), &subindex),
                                forward,
                                backwards,
                            );
                        }
                    }

                    if let Some(Grab {
                        kind: GrabKind::Connect,
                        ..
                    }) = self.grab
                    {
                        for (tid, subindices) in self.selected.tids.iter() {
                            let node = &self.transition_nodes[*tid as usize];
                            for &subindex in subindices {
                                let transform = &node.transforms[subindex];
                                self.graph_renderer.draw_arrow(
                                    frame,
                                    transform.pos - self.view_offset,
                                    self.mouse_pos * self.zoom,
                                    false,
                                    false,
                                    true,
                                );
                            }
                        }
                    }
                }

                if let Some(Grab {
                    pos: grab_pos,
                    kind: grab_kind,
                    ..
                }) = self.grab
                {
                    if grab_kind == GrabKind::Select {
                        let local_grab_pos = grab_pos - self.view_offset;
                        let real_mouse_pos = self.mouse_pos * self.zoom;
                        self.graph_renderer
                            .draw_select_box(frame, local_grab_pos, real_mouse_pos);
                    }
                }

                match self.view_mode {
                    ViewMode::Actions => {
                        for place in self.net.safe().places() {
                            if place.next_count == 0 || place.prev_count == 0 {
                                continue;
                            }
                            let mut next_offset = Vector2::new(0.0, 0.0);
                            let mut prev_offset = Vector2::new(0.0, 0.0);

                            for tid in place.next() {
                                let transforms = &self.transition_nodes[*tid as usize].transforms;
                                if !transforms.is_empty() {
                                    let mut current_offset = Vector2::new(0.0, 0.0);
                                    for next_transform in transforms {
                                        current_offset += next_transform.pos;
                                    }
                                    next_offset += current_offset / transforms.len() as f32;
                                }
                            }

                            for tid in place.prev() {
                                let transforms = &self.transition_nodes[*tid as usize].transforms;
                                if !transforms.is_empty() {
                                    let mut current_offset = Vector2::new(0.0, 0.0);
                                    for prev_transform in transforms {
                                        current_offset += prev_transform.pos;
                                    }
                                    prev_offset += current_offset / transforms.len() as f32;
                                }
                            }

                            let offset = (next_offset / place.next_count as f32
                                + prev_offset / place.prev_count as f32)
                                / 2.0;

                            for tid in place.next() {
                                for next_transform in
                                    &self.transition_nodes[*tid as usize].transforms
                                {
                                    next_offset += next_transform.pos;
                                    self.graph_renderer.draw_arrow(
                                        frame,
                                        offset - self.view_offset,
                                        next_transform.pos - self.view_offset,
                                        true,
                                        true,
                                        false,
                                    );
                                }
                            }

                            for tid in place.prev() {
                                for prev_transform in
                                    &self.transition_nodes[*tid as usize].transforms
                                {
                                    prev_offset += prev_transform.pos - offset;
                                    self.graph_renderer.draw_arrow(
                                        frame,
                                        prev_transform.pos - self.view_offset,
                                        offset - self.view_offset,
                                        false,
                                        false,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    ViewMode::State => {
                        for transition in self.net.safe().transitions() {
                            if transition.next_count == 0 || transition.prev_count == 0 {
                                continue;
                            }
                            let mut next_offset = Vector2::new(0.0, 0.0);
                            let mut prev_offset = Vector2::new(0.0, 0.0);

                            for pid in transition.next() {
                                let transforms = &self.place_nodes[*pid as usize].transforms;
                                if !transforms.is_empty() {
                                    let mut current_offset = Vector2::new(0.0, 0.0);
                                    for next_transform in transforms {
                                        current_offset += next_transform.pos;
                                    }
                                    next_offset += current_offset / transforms.len() as f32;
                                }
                            }

                            for pid in transition.prev() {
                                let transforms = &self.place_nodes[*pid as usize].transforms;
                                if !transforms.is_empty() {
                                    let mut current_offset = Vector2::new(0.0, 0.0);
                                    for prev_transform in transforms {
                                        current_offset += prev_transform.pos;
                                    }
                                    prev_offset += current_offset / transforms.len() as f32;
                                }
                            }

                            let offset = (next_offset / transition.next_count as f32
                                + prev_offset / transition.prev_count as f32)
                                / 2.0;

                            for pid in transition.next() {
                                for next_transform in &self.place_nodes[*pid as usize].transforms {
                                    next_offset += next_transform.pos - offset;
                                    self.graph_renderer.draw_arrow(
                                        frame,
                                        offset - self.view_offset,
                                        next_transform.pos - self.view_offset,
                                        false,
                                        true,
                                        false,
                                    );
                                }
                            }

                            for pid in transition.prev() {
                                for prev_transform in &self.place_nodes[*pid as usize].transforms {
                                    prev_offset += prev_transform.pos - offset;
                                    self.graph_renderer.draw_arrow(
                                        frame,
                                        prev_transform.pos - self.view_offset,
                                        offset - self.view_offset,
                                        true,
                                        false,
                                        true,
                                    );
                                }
                            }
                        }
                    }

                    ViewMode::Default => {
                        use itertools::iproduct;

                        for (node, place) in self.place_nodes.iter().zip(self.net.safe().places()) {
                            for tid in place.next() {
                                if let Some((pos, next_pos, _)) = iproduct!(
                                    &node.transforms,
                                    &self.transition_nodes[*tid as usize].transforms
                                )
                                .fold(None, |result, (transform, next_transform)| {
                                    let new_distance =
                                        (next_transform.pos - transform.pos).norm_squared();
                                    if let Some((_, _, distance)) = result {
                                        if new_distance >= distance {
                                            return result;
                                        }
                                    }
                                    Some((transform.pos, next_transform.pos, new_distance))
                                }) {
                                    self.graph_renderer.draw_arrow(
                                        frame,
                                        pos - self.view_offset,
                                        next_pos - self.view_offset,
                                        true,
                                        false,
                                        false,
                                    );
                                }
                            }

                            for tid in place.prev() {
                                if let Some((pos, prev_pos, _)) = iproduct!(
                                    &node.transforms,
                                    &self.transition_nodes[*tid as usize].transforms
                                )
                                .fold(None, |result, (transform, prev_transform)| {
                                    let new_distance =
                                        (prev_transform.pos - transform.pos).norm_squared();
                                    if let Some((_, _, distance)) = result {
                                        if new_distance >= distance {
                                            return result;
                                        }
                                    }
                                    Some((transform.pos, prev_transform.pos, new_distance))
                                }) {
                                    self.graph_renderer.draw_arrow(
                                        frame,
                                        prev_pos - self.view_offset,
                                        pos - self.view_offset,
                                        false,
                                        false,
                                        false,
                                    );
                                }
                            }
                        }
                    }
                }

                if let Some(string_searcher) = &self.string_searcher {
                    let name: String = string_searcher.name.iter().collect();
                    self.graph_renderer.draw_field(
                        frame,
                        default_font,
                        &name,
                        string_searcher.name_cursor,
                    );
                }

                if self.text_content_shown && self.selected.tids.len() == 1 {
                    let node =
                        &self.transition_nodes[*self.selected.tids.keys().next().unwrap() as usize];
                    self.graph_renderer.draw_text_box(
                        frame,
                        default_font,
                        &node.content,
                        node.content_cursor,
                        node.content_line,
                        node.content_offset,
                    );
                }
            }
            Update => {
                if let Some(Grab { kind, .. }) = self.grab {
                    if let GrabKind::Move(MoveType::Nodes) | GrabKind::Connect | GrabKind::Select =
                        kind
                    {
                        const WS: f32 = 6.0;
                        let velfac = self.zoom * 0x400 as f32;
                        let window_left =
                            (self.mouse_pos.x - self.window_size.x / WS) / self.window_size.x;
                        if window_left < 0.0 {
                            self.view_vel.x = -window_left.powf(2.0) * velfac;
                        }
                        let window_right = (1.0 - self.mouse_pos.x
                            + self.window_size.x * (WS - 1.0) / WS)
                            / self.window_size.x;
                        if window_right < 0.0 {
                            self.view_vel.x = window_right.powf(2.0) * velfac;
                        }
                        let window_up =
                            (self.mouse_pos.y - self.window_size.y / WS) / self.window_size.y;
                        if window_up < 0.0 {
                            self.view_vel.y = -window_up.powf(2.0) * velfac;
                        }
                        let window_down = (1.0 - self.mouse_pos.y
                            + self.window_size.y * (WS - 1.0) / WS)
                            / self.window_size.y;
                        if window_down < 0.0 {
                            self.view_vel.y = window_down.powf(2.0) * velfac;
                        }
                    }
                }

                const F: f32 = 4.0;

                let relative_mouse_pos = self.relative_mouse_pos();
                if let Some(Grab {
                    pos: grab_pos,
                    kind: GrabKind::Move(move_type),
                    ..
                }) = &mut self.grab
                {
                    let accvec: Vector2<f32> = relative_mouse_pos - *grab_pos;

                    match move_type {
                        MoveType::Nodes => {
                            for (pid, subindices) in self.selected.pids.iter() {
                                let transforms = &mut self.place_nodes[*pid as usize].transforms;
                                for &subindex in subindices {
                                    transforms[subindex].vel += accvec / F;
                                }
                            }
                            for (tid, subindices) in self.selected.tids.iter() {
                                let transforms =
                                    &mut self.transition_nodes[*tid as usize].transforms;
                                for &subindex in subindices {
                                    transforms[subindex].vel += accvec / F;
                                }
                            }
                            *grab_pos += accvec;
                        }
                        MoveType::View => {
                            self.view_vel = -accvec / F;
                        }
                    }
                }

                if self.pull {
                    fn pull_nodes(indices: &[u32], node: &mut Node, other_nodes: &mut Vec<Node>) {
                        for transform in &mut node.transforms {
                            let count = indices.len() as f32;
                            let mut avarage_distance = 0.0;
                            for index in indices {
                                let other_node = &mut other_nodes[*index as usize];
                                for other_transform in &other_node.transforms {
                                    let distance_vector = transform.pos - other_transform.pos;
                                    avarage_distance += distance_vector.norm();
                                }
                            }
                            avarage_distance /= count;
                            for index in indices {
                                let other_node = &mut other_nodes[*index as usize];
                                for other_transform in &mut other_node.transforms {
                                    let distance_vector = transform.pos - other_transform.pos;
                                    let current_distance = distance_vector.norm();
                                    let accvec = distance_vector / current_distance
                                        * (avarage_distance - current_distance);
                                    transform.vel += accvec / F / count / 4.0;
                                    other_transform.vel -= accvec / F / count / 4.0;
                                }
                            }
                        }
                    }

                    for pid in 0..(self.place_nodes.len()) {
                        let node = &mut self.place_nodes[pid];
                        let place = &self.net.safe().places()[pid];
                        if place.next_count > 0 {
                            pull_nodes(place.next(), node, &mut self.transition_nodes);
                        }
                        if place.prev_count > 0 {
                            pull_nodes(place.prev(), node, &mut self.transition_nodes);
                        }
                    }

                    for tid in 0..(self.transition_nodes.len()) {
                        let node = &mut self.transition_nodes[tid];
                        let transition = &self.net.safe().transitions()[tid];
                        if transition.next_count > 0 {
                            pull_nodes(transition.next(), node, &mut self.place_nodes);
                        }
                        if transition.prev_count > 0 {
                            pull_nodes(transition.prev(), node, &mut self.place_nodes);
                        }
                    }
                }

                if let Some(string_searcher) = &self.string_searcher {
                    if let Some(index) = string_searcher.index {
                        use NodeKind::*;
                        let view_center = Vector2::new(
                            self.window_size.x / 2.0 * self.zoom,
                            self.window_size.y / 2.0 * self.zoom,
                        ) + self.view_offset;
                        if let Some(goal_pos) = match index.kind {
                            Place => {
                                let id = index.index;
                                let pid =
                                    *string_searcher.list.pids.iter().nth(id as usize).unwrap();
                                let node = &self.place_nodes[pid as usize];
                                node.transforms.iter().fold(None, |result, transform| {
                                    let new_distance = (transform.pos - view_center).norm_squared();
                                    if let Some((position, distance)) = result {
                                        if new_distance >= distance {
                                            return Some((position, distance));
                                        }
                                    }
                                    Some((transform.pos, new_distance))
                                })
                            }
                            Transition => {
                                let id = index.index;
                                let tid =
                                    *string_searcher.list.tids.iter().nth(id as usize).unwrap();
                                let node = &self.transition_nodes[tid as usize];
                                node.transforms.iter().fold(None, |result, transform| {
                                    let new_distance = (transform.pos - view_center).norm_squared();
                                    if let Some((position, distance)) = result {
                                        if new_distance >= distance {
                                            return Some((position, distance));
                                        }
                                    }
                                    Some((transform.pos, new_distance))
                                })
                            }
                        } {
                            self.view_vel = (goal_pos.0 - view_center) / F;
                        }
                    }
                }

                for node in self
                    .place_nodes
                    .iter_mut()
                    .chain(self.transition_nodes.iter_mut())
                {
                    for transform in &mut node.transforms {
                        transform.pos += transform.vel;
                        transform.vel *= (F - 1.0) / F
                    }
                }
                self.view_offset += self.view_vel;
                self.view_vel *= (F - 1.0) / F
            }
            Input(ev) => match ev {
                InputEvent::Key { modifiers, .. } => self.modifiers = *modifiers,
                InputEvent::MouseClick { modifiers, .. } => self.modifiers = *modifiers,
                _ => (),
            },
        }
    }
}
