use ggez::{Context, ContextBuilder, GameResult, conf::WindowMode};
use ggez::event::{self, EventHandler};
use ggez::graphics::{self, Text, Mesh, DrawMode, BLACK, WHITE, Rect, DrawParam, Color, Align};
use ggez::input::{
    mouse::{self, MouseButton},
    keyboard::{KeyCode, KeyMods},
};

use nalgebra::{Point2, Vector2};

use pns::Net;

use std::{env, path, io::{BufReader, BufRead}, fs::File};

const W: usize = 16 * 60;
const B: usize = 0x40;
const H: usize =  9 * 60;

fn main() -> GameResult<()>{

    let resource_dir = if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        let mut path = path::PathBuf::from(manifest_dir);
        path.push("resources");
        path
    } else {
        path::PathBuf::from("./resources")
    };
    
    
    let (ctx, event_loop) = &mut ContextBuilder::new("Petri netidor", "porky11")
        .window_mode(WindowMode::default().dimensions(W as f32, H as f32))
        .add_resource_path(resource_dir)
        .build()?;

    let net = Net::load("examples/example.pns").unwrap();
    
    let mut names = Vec::new();

    let file = File::open("examples/example.pnk").unwrap();
    for line in BufReader::new(file).lines() {
        names.push(line.unwrap());
    }

    let mut editor = Editor::new(ctx, net, names)?;

    event::run(ctx, event_loop, &mut editor)
}

struct Node {
    pos: Point2<f32>,
    vel: Vector2<f32>,
    text: Text,
}

struct Editor {
    net: Net,
    place_nodes: Vec<Node>,
    transition_nodes: Vec<Node>,
    circle: Mesh,
    rectangle: Mesh,
    grab: Option<(bool, usize, Vector2<f32>, bool)>,
    pull: bool,
}

impl Editor {
    fn new<T: IntoIterator<Item = String>>(ctx: &mut Context, net: Net, names: T) -> GameResult<Editor> {
        let places = net.places();
        let mut place_nodes = Vec::with_capacity(places.len());

        let transitions = net.transitions();
        let mut transition_nodes = Vec::with_capacity(transitions.len());
        
        for (i, count) in net.initial_token_counts().iter().enumerate() {
            let mut text = Text::new(count.to_string());
            text.set_bounds(
                Point2::new(0x20 as f32, 0x20 as f32),
                Align::Center,
            );
            let node = Node {
                pos: Point2::new((B + i * 0x100 % (W - B)) as f32, (B + i * 0x100 / (W - B) * 0x40) as f32),
                vel: Vector2::new(0.0, 0.0),
                text,
            };
            place_nodes.push(node);
        }

        for (i, name) in names.into_iter().enumerate() {
            let mut text = Text::new(name);
            text.set_bounds(
                Point2::new(0x80 as f32, 0x20 as f32),
                Align::Center,
            );
            let node = Node {
                pos: Point2::new((B + (0x80 + i * 0x100) % (W - B)) as f32, (B + (0x80 + i * 0x100) / (W - B) * 0x40) as f32),
                vel: Vector2::new(0.0, 0.0),
                text,
            };
            transition_nodes.push(node);
        }

        Ok(
            Editor {
                net,
                place_nodes,
                transition_nodes,
                circle: Mesh::new_circle(
                    ctx,
                    DrawMode::Fill,
                    [0.0, 0.0],
                    0x10 as f32,
                    1.0,
                    WHITE
                )?,
                rectangle: Mesh::new_rectangle(
                    ctx,
                    DrawMode::Fill,
                    Rect::new(
                        -0x40 as f32, -0x10 as f32,
                        0x80 as f32, 0x20 as f32,
                    ),
                    WHITE,
                )?,
                grab: None,
                pull: false,
            }
        )
    }
}




impl EventHandler for Editor {

    fn key_down_event(
        &mut self,
        _ctx: &mut Context,
        keycode: KeyCode,
        _keymods: KeyMods,
        _repeat: bool
    ) {
        if keycode == KeyCode::Space {
            self.pull = true;
        }
    }

    fn key_up_event(
        &mut self,
        _ctx: &mut Context,
        keycode: KeyCode,
        _keymods: KeyMods,
    ) {
        if keycode == KeyCode::Space {
            self.pull = false;
        }
    }

    fn mouse_button_up_event(
        &mut self,
        _ctx: &mut Context,
        _button: MouseButton,
        _x: f32,
        _y: f32
    ) {
        self.grab = None;
    }
    

    fn mouse_button_down_event(
        &mut self,
        _ctx: &mut Context,
        button: MouseButton,
        x: f32,
        y: f32
    ) {
        use self::MouseButton::*;
        let pull = match button {
            Left => false,
            Right => true,
            _ => return,
        };
        for (grab_id, node) in self.transition_nodes.iter_mut().enumerate() {
            if
                node.pos.x - (0x40 as f32) < x
                && x < node.pos.x + 0x40 as f32
                && node.pos.y - (0x10 as f32) < y
                && y < node.pos.y + 0x10 as f32
            {
                let grab_offset = Point2::new(x, y) - node.pos;
                self.grab = Some((true, grab_id, grab_offset, pull));
                break;
            }
        }

        for (grab_id, node) in self.place_nodes.iter_mut().enumerate() {
            if
                node.pos.x - (0x40 as f32) < x
                && x < node.pos.x + 0x40 as f32
                && node.pos.y - (0x10 as f32) < y
                && y < node.pos.y + 0x10 as f32
            {
                let grab_offset = Point2::new(x, y) - node.pos;
                self.grab = Some((false, grab_id, grab_offset, pull));
                break;
            }
        }
    }

    fn update(&mut self, ctx: &mut Context) -> GameResult<()> {
        if self.pull {
            for (node, place) in self.place_nodes.iter_mut().zip(self.net.places()) {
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

        if let Some((t, id, grab_offset, pull)) = self.grab {
            let mouse_pos = mouse::position(ctx);
            let (node, pns_node, other_nodes) = if t {(
                    &mut self.transition_nodes[id],
                    &self.net.transitions()[id],
                    &mut self.place_nodes,
                )} else {(
                    &mut self.place_nodes[id],
                    &self.net.places()[id],
                    &mut self.transition_nodes,
                )};
            let grab_pos = node.pos + grab_offset;
            let accvec = (mouse_pos - grab_pos) / 4 as f32;

            node.vel += accvec;

            if pull {
                for id in pns_node.next().iter().chain(pns_node.prev()) {
                    let id = *id as usize;
                    let other_node = &mut other_nodes[id];
                    let disvec = other_node.pos - node.pos;
                    let dis = disvec.norm();
                    let dir = disvec / dis;
                    let acc = (0x80 as f32 - dis) / 0x40 as f32;
                    let accvec = dir * acc;
                    //node.vel -= accvec;
                    other_node.vel += accvec;
                }
            }
        }


        for node in self.place_nodes.iter_mut()
                .chain(self.transition_nodes.iter_mut()) {
            node.pos += node.vel;
            node.vel *= 3 as f32 / 4 as f32
        }
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult<()> {

        graphics::clear(ctx, [0.125, 0.25, 0.0, 1.0].into());
        
        for (node, place) in self.place_nodes.iter_mut().zip(self.net.places()) {

            for tid in place.next() {
                let next_node = &mut self.transition_nodes[*tid as usize];
                let line = Mesh::new_line(
                    ctx,
                    &[next_node.pos, node.pos], 4.0,
                    Color::new(1.0, 1.0, 0.0, 1.0)
                )?;
                graphics::draw(ctx, &line, DrawParam::default())?;
            }

            for tid in place.prev() {
                let prev_node = &mut self.transition_nodes[*tid as usize];
                let line = Mesh::new_line(
                    ctx,
                    &[prev_node.pos, node.pos], 4.0,
                    Color::new(0.0, 1.0, 1.0, 1.0)
                )?;
                graphics::draw(ctx, &line, DrawParam::default())?;
            }
        }

        for (node, count) in self.place_nodes.iter().zip(self.net.initial_token_counts()) {
            let place_color = if *count == 0 {
                Color::new(1.0, 0.0, 0.0, 1.0)
            } else {
                Color::new(0.0, 0.0, 1.0, 1.0)
            };
            graphics::draw(ctx, &self.circle, DrawParam::default().dest(node.pos).color(place_color))?;
            graphics::draw(ctx, &node.text, DrawParam::default().dest(node.pos - Vector2::new(0x10 as f32, 0x10 as f32)).color(BLACK))?;
        }

        for node in self.transition_nodes.iter() {
            graphics::draw(ctx, &self.rectangle, DrawParam::default().dest(node.pos).color(WHITE))?;
            graphics::draw(ctx, &node.text, DrawParam::default().dest(node.pos - Vector2::new(0x40 as f32, 0x10 as f32)).color(BLACK))?;
        }
        
        if let Some((t, id, grab_offset, _pull)) = self.grab {
            let node = if t {
                    &mut self.transition_nodes[id]
                } else {
                    &mut self.place_nodes[id]
                };
            let grab_pos = node.pos + grab_offset;
            graphics::draw(ctx, &self.circle, DrawParam::default().dest(grab_pos).scale(Vector2::new(0.25, 0.25)).color(Color::new(1.0, 0.0, 1.0, 1.0)))?;
        }

        let mouse_pos = mouse::position(ctx);
        graphics::draw(ctx, &self.circle, DrawParam::default().dest(mouse_pos).scale(Vector2::new(0.25, 0.25)).color(Color::new(0.0, 1.0, 0.0, 1.0)))?;
        
        graphics::present(ctx)?;

        Ok(())
    }
}

