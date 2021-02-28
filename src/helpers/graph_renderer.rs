use nalgebra::Vector2;

use crate::systems::render::RenderEvent;
use nanovg::{Color, Gradient, StrokeOptions, TextOptions};
use pn_editor_core::{ArrowKind, Renderer};

pub struct GraphRenderer {
    width: f32,
    height: f32,
    zoom: f32,
}

impl Renderer for GraphRenderer {
    type Context = RenderEvent;

    const RAD: f32 = 0x10 as f32;
    const HEIGHT: f32 = 0x20 as f32;
    const WIDTH: f32 = 0x80 as f32;

    fn zoom(&self) -> f32 {
        self.zoom
    }
    fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom;
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
    }

    fn set_simulated(&mut self, simulated: bool) {
        let sh = 0.5;
        let color = if simulated {
            [sh, sh, sh + 1.0 / 8.0, 1.0]
        } else {
            [sh, sh, sh - 1.0 / 8.0, 1.0]
        };
        unsafe {
            let [r, g, b, a] = color;
            gl::ClearColor(r, g, b, a);
        }
    }

    fn draw_place(
        &mut self,
        context: &RenderEvent,
        pos: Vector2<f32>,
        name: &Vec<char>,
        name_cursor: usize,
        show_cursor: bool,
        count: u32,
        marked: bool,
    ) {
        let RenderEvent {
            frame,
            default_font: font,
        } = context;
        let pos = pos / self.zoom;
        frame.path(
            |path| {
                let (start_color, end_color) = if count == 0 {
                    (
                        Color::from_rgb(0xE0, 0x40, 0x40),
                        Color::from_rgb(0xA0, 0x20, 0xA0),
                    )
                } else {
                    (
                        Color::from_rgb(0x20, 0x20, 0xE0),
                        Color::from_rgb(0x20, 0xE0, 0xE0),
                    )
                };
                path.circle((pos.x, pos.y), Self::RAD / self.zoom);
                path.fill(
                    Gradient::Radial {
                        center: (
                            pos.x - Self::RAD / self.zoom / 16.0,
                            pos.y + Self::RAD / self.zoom / 16.0,
                        ),
                        inner_radius: Self::RAD / self.zoom * 0.5,
                        outer_radius: Self::RAD / self.zoom,
                        start_color,
                        end_color,
                    },
                    Default::default(),
                );
                if marked {
                    path.stroke(
                        Color::from_rgb(0xC0, 0xC0, 0),
                        StrokeOptions {
                            width: 4.0,
                            ..Default::default()
                        },
                    );
                } else {
                    path.stroke(
                        Color::from_rgb(0, 0, 0),
                        StrokeOptions {
                            width: 2.0,
                            ..Default::default()
                        },
                    );
                }
            },
            Default::default(),
        );
        let options = TextOptions {
            color: Color::new(1.0, 1.0, 1.0, 1.0),
            size: Self::HEIGHT / 2.0 / self.zoom,
            align: nanovg::Alignment::new().center().middle(),
            ..Default::default()
        };

        frame.text(*font, (pos.x, pos.y), count.to_string(), options);
        let mut index = 0;
        let name_string: String = name.iter().collect();
        for (i, line) in frame
            .text_break_lines(*font, &name_string, Self::WIDTH / self.zoom, options)
            .enumerate()
        {
            let (x, y) = (
                pos.x - line.width / 2.0,
                pos.y + Self::HEIGHT / 2.0 * (i as f32 + 1.0) / self.zoom,
            );

            frame.text(
                *font,
                (x, y),
                &line.text,
                TextOptions {
                    color: Color::new(1.0, 1.0, 1.0, 1.0),
                    size: Self::HEIGHT / 2.0 / self.zoom,
                    ..Default::default()
                },
            );

            if show_cursor && index <= name_cursor {
                let mut glyph_positions = frame.text_glyph_positions((x, y), line.text);
                while let Some(glyph) = glyph_positions.next() {
                    if index == name_cursor {
                        index += 1;
                        frame.path(
                            |path| {
                                path.rect((glyph.x, y), (1.0, Self::HEIGHT / 2.0 / self.zoom));
                                path.fill(Color::from_rgba(255, 255, 255, 255), Default::default());
                            },
                            Default::default(),
                        );
                        break;
                    }
                    index += 1;
                }
                let end_line_index = index;
                while index < name.len() && name[index] == ' ' {
                    index += 1;
                }
                if end_line_index == name_cursor {
                    if index == name.len() || end_line_index != index {
                        frame.path(
                            |path| {
                                path.rect(
                                    (x + line.width, y),
                                    (1.0, Self::HEIGHT / 2.0 / self.zoom),
                                );
                                path.fill(Color::from_rgba(255, 255, 255, 255), Default::default());
                            },
                            Default::default(),
                        );
                    }
                }
            }
        }
    }

    fn draw_transition(
        &mut self,
        context: &RenderEvent,
        pos: Vector2<f32>,
        name: &Vec<char>,
        name_cursor: usize,
        show_cursor: bool,
        marked: bool,
        forward: bool,
        backwards: bool,
    ) {
        let RenderEvent {
            frame,
            default_font: font,
        } = context;
        let pos = pos / self.zoom;
        frame.path(
            |path| {
                let (start_color, end_color) = match (forward, backwards) {
                    (true, true) => (
                        Color::from_rgb(0x60, 0xC0, 0x80),
                        Color::from_rgb(0x40, 0xA0, 0x60),
                    ),
                    (true, false) => (
                        Color::from_rgb(0xC0, 0xA0, 0x40),
                        Color::from_rgb(0xE0, 0xC0, 0x60),
                    ),
                    (false, true) => (
                        Color::from_rgb(0x40, 0x80, 0xE0),
                        Color::from_rgb(0x40, 0x60, 0xA0),
                    ),
                    (false, false) => (
                        Color::from_rgb(0x80, 0xE0, 0xE0),
                        Color::from_rgb(0xE0, 0xA0, 0xA0),
                    ),
                };
                let xmin = pos.x - Self::WIDTH / 2.0 / self.zoom;
                let ymin = pos.y - Self::HEIGHT / 2.0 / self.zoom;
                let xmax = pos.x + Self::WIDTH / 2.0 / self.zoom;
                let ymax = pos.y + Self::HEIGHT / 2.0 / self.zoom;
                path.rounded_rect(
                    (xmin, ymin),
                    (Self::WIDTH / self.zoom, Self::HEIGHT / self.zoom),
                    4.0,
                );
                path.fill(
                    Gradient::Linear {
                        start: (xmin, ymin),
                        end: (xmax, ymax),
                        start_color,
                        end_color,
                    },
                    Default::default(),
                );
                if marked {
                    path.stroke(
                        Color::from_rgb(0xC0, 0xC0, 0),
                        StrokeOptions {
                            width: 4.0,
                            ..Default::default()
                        },
                    );
                } else {
                    path.stroke(
                        Color::from_rgb(0, 0, 0),
                        StrokeOptions {
                            width: 2.0,
                            ..Default::default()
                        },
                    );
                }
            },
            Default::default(),
        );
        let mut index = 0;

        let options = TextOptions {
            color: Color::new(0.0, 0.0, 0.0, 1.0),
            size: Self::HEIGHT / 2.0 / self.zoom,
            ..Default::default()
        };
        let name_string: String = name.iter().collect();
        let count = frame
            .text_break_lines(*font, &name_string, Self::WIDTH / self.zoom, options)
            .count();
        let text_lines =
            frame.text_break_lines(*font, &name_string, Self::WIDTH / self.zoom, options);
        for (i, line) in text_lines.enumerate() {
            let (x, y) = (
                pos.x - line.width / 2.0,
                pos.y + Self::HEIGHT / 2.0 * (i as f32 - count as f32 / 2.0) / self.zoom,
            );

            frame.text(*font, (x, y), &line.text, options);

            if show_cursor && index <= name_cursor {
                let mut glyph_positions = frame.text_glyph_positions((x, y), line.text);
                while let Some(glyph) = glyph_positions.next() {
                    if index == name_cursor {
                        index += 1;
                        frame.path(
                            |path| {
                                path.rect((glyph.x, y), (1.0, Self::HEIGHT / 2.0 / self.zoom));
                                path.fill(Color::from_rgba(0, 0, 0, 255), Default::default());
                            },
                            Default::default(),
                        );
                        break;
                    }
                    index += 1;
                }
                let end_line_index = index;
                while index < name.len() && name[index] == ' ' {
                    index += 1;
                }
                if end_line_index == name_cursor {
                    if index == name.len() || end_line_index != index {
                        frame.path(
                            |path| {
                                path.rect(
                                    (x + line.width, y),
                                    (1.0, Self::HEIGHT / 2.0 / self.zoom),
                                );
                                path.fill(Color::from_rgba(0, 0, 0, 255), Default::default());
                            },
                            Default::default(),
                        );
                    }
                }
            }
        }
    }

    fn draw_line(&mut self, context: &RenderEvent, from: Vector2<f32>, to: Vector2<f32>) {
        let RenderEvent {
            frame,
            default_font: _,
        } = context;
        let from = from / self.zoom;
        let to = to / self.zoom;
        frame.path(
            |path| {
                path.move_to((from.x, from.y));
                path.line_to((to.x, to.y));
                path.stroke(
                    Color::new(1.0, 0.5, 0.5, 0.5),
                    StrokeOptions {
                        width: 4.0,
                        ..Default::default()
                    },
                );
            },
            Default::default(),
        );
    }

    fn draw_arrow(
        &mut self,
        context: &RenderEvent,
        from: Vector2<f32>,
        to: Vector2<f32>,
        arrow_kind: ArrowKind,
    ) {
        use ArrowKind::*;
        let (from_point, to_point) = match arrow_kind {
            PointToPlace | PointToTransition => (true, false),
            PlaceToPoint | TransitionToPoint => (false, true),
            PlaceToTransition | TransitionToPlace => (false, false),
        };

        let RenderEvent {
            frame,
            default_font: _,
        } = context;
        let from = from / self.zoom;
        let to = to / self.zoom;
        let dv = to - from;
        let poffset = dv.normalize() * Self::RAD / self.zoom;
        let (toffset, tdirection) = if dv.x.abs() + Self::HEIGHT / 2.0 / self.zoom
            > dv.y.abs() + Self::WIDTH / 2.0 / self.zoom
        {
            let y = dv.y / (dv.x.abs() + (Self::HEIGHT - Self::WIDTH) / 2.0 / self.zoom);
            (
                Vector2::new(
                    if dv.x > 0.0 {
                        Self::WIDTH
                    } else {
                        -Self::WIDTH
                    },
                    y * Self::HEIGHT,
                ) / self.zoom
                    / 2.0,
                Vector2::new(if dv.x > 0.0 { 1.0 } else { -1.0 }, y * y * y).normalize(),
            )
        } else {
            let x = dv.x / (dv.y.abs() + (Self::WIDTH - Self::HEIGHT) / 2.0 / self.zoom);
            (
                Vector2::new(
                    x * Self::WIDTH,
                    if dv.y > 0.0 {
                        Self::HEIGHT
                    } else {
                        -Self::HEIGHT
                    },
                ) / self.zoom
                    / 2.0,
                Vector2::new(x * x * x, if dv.y > 0.0 { 1.0 } else { -1.0 }).normalize(),
            )
        };
        let (from_offset, from_direction, to_offset, to_direction) = match arrow_kind {
            PlaceToPoint | PlaceToTransition | PointToTransition => {
                (poffset, poffset.normalize(), toffset, tdirection)
            }
            PointToPlace | TransitionToPlace | TransitionToPoint => {
                (toffset, tdirection, poffset, poffset.normalize())
            }
        };

        let from = if from_point { from } else { from + from_offset };
        let to = if to_point { to } else { to - to_offset };
        let mag = (to - from).norm();
        let from2 = from + from_direction * mag / 3.0;
        let to2 = to - to_direction * mag / 3.0;

        let last_point = match (from_point, to_point) {
            (true, true) => from,
            (false, true) => from2,
            (_, false) => to2,
        };

        let dir = (to - last_point).normalize();
        let tip = to;
        let to = tip - dir * 8.0;

        frame.path(
            |path| {
                path.move_to((from.x, from.y));
                match (from_point, to_point) {
                    (true, true) => path.line_to((to.x, to.y)),
                    (true, false) => path.quad_bezier_to((to.x, to.y), (to2.x, to2.y)),
                    (false, true) => path.quad_bezier_to((to.x, to.y), (from2.x, from2.y)),
                    (false, false) => {
                        path.cubic_bezier_to((to.x, to.y), (from2.x, from2.y), (to2.x, to2.y))
                    }
                }
                path.stroke(
                    Color::new(0.0, 0.0, 0.0, 1.0),
                    StrokeOptions {
                        width: 4.0,
                        ..Default::default()
                    },
                );
            },
            Default::default(),
        );
        frame.path(
            |path| {
                let orth = Vector2::new(dir.y, -dir.x);
                let left = tip - dir * 16.0 + orth * 8.0;
                let right = tip - dir * 16.0 - orth * 8.0;

                path.move_to((tip.x, tip.y));
                path.line_to((left.x, left.y));
                path.line_to((right.x, right.y));
                path.line_to((tip.x, tip.y));
                path.fill(Color::new(0.0, 0.0, 0.0, 1.0), Default::default())
            },
            Default::default(),
        );
    }

    fn draw_field(&mut self, context: &RenderEvent, text: &String, name_cursor: usize) {
        let RenderEvent {
            frame,
            default_font: font,
        } = context;
        let xmin = 32.0;
        let xmax = self.width - 32.0;
        let ymin = 32.0;
        let ymax = 64.0;
        frame.path(
            |path| {
                path.rounded_rect((xmin, ymin), (xmax - xmin, ymax - ymin), 16.0);
                path.fill(
                    Gradient::Linear {
                        start: (xmin, ymin),
                        end: (xmax, ymax),
                        start_color: Color::from_rgb(0x80, 0x80, 0x80),
                        end_color: Color::from_rgb(0x40, 0xFF, 0xC0),
                    },
                    Default::default(),
                );
                path.stroke(
                    Color::from_rgb(0, 0, 0),
                    StrokeOptions {
                        width: 2.0,
                        ..Default::default()
                    },
                );
            },
            Default::default(),
        );
        let (x, y) = (xmin + 16.0, (ymax + ymin) / 2.0 - 12.0);
        frame.text(
            *font,
            (x, y),
            &text,
            TextOptions {
                color: Color::new(0.0, 0.0, 0.0, 1.0),
                size: 24.0,
                align: nanovg::Alignment::new(),
                ..Default::default()
            },
        );
        let mut index = 0;
        let mut glyph_positions = frame.text_glyph_positions((x, y), text);
        while let Some(glyph) = glyph_positions.next() {
            if index == name_cursor {
                frame.path(
                    |path| {
                        path.rect((glyph.x, y), (1.0, 24.0));
                        path.fill(Color::from_rgba(0, 0, 0, 255), Default::default());
                    },
                    Default::default(),
                );
                break;
            }

            index += 1;
        }
    }

    fn draw_select_box(
        &mut self,
        context: &RenderEvent,
        corner1: Vector2<f32>,
        corner2: Vector2<f32>,
    ) {
        let RenderEvent {
            frame,
            default_font: _,
        } = context;
        let corner1 = corner1 / self.zoom;
        let corner2 = corner2 / self.zoom;
        let (x, y, w, h) = if corner1.y < corner2.y {
            (
                corner1.x,
                corner1.y,
                corner2.x - corner1.x,
                corner2.y - corner1.y,
            )
        } else {
            (
                corner2.x,
                corner2.y,
                corner1.x - corner2.x,
                corner1.y - corner2.y,
            )
        };
        frame.path(
            |path| {
                path.rect((x, y), (w, h));
                path.stroke(
                    Color::new(0.0, 0.0, 0.0, 0.5),
                    StrokeOptions {
                        width: 2.0,
                        ..Default::default()
                    },
                );
            },
            Default::default(),
        );
    }

    fn draw_text_box(
        &mut self,
        context: &RenderEvent,
        text: &Vec<Vec<char>>,
        text_cursor: usize,
        text_line: usize,
        text_offset: usize,
    ) {
        let RenderEvent {
            frame,
            default_font: font,
        } = context;
        frame.path(
            |path| {
                path.rounded_rect(
                    (16.0 + self.width / 2.0, 8.0),
                    (self.width / 2.0 - 32.0, self.height - 32.0),
                    32.0,
                );
                path.fill(Color::from_rgba(0xFF, 0xFF, 0xFF, 0xc0), Default::default());
                path.stroke(
                    Color::from_rgba(0, 0, 0, 0x80),
                    StrokeOptions {
                        width: 4.0,
                        ..Default::default()
                    },
                );
            },
            Default::default(),
        );

        let options = TextOptions {
            color: Color::new(0.0, 0.0, 0.0, 1.0),
            size: Self::HEIGHT / 2.0,
            align: nanovg::Alignment::new().left().top(),
            ..Default::default()
        };

        let (x, y) = (32.0 + self.width / 2.0, 32.0);
        let (w, h) = (self.width / 2.0 - 64.0, self.height - 64.0);

        let line_count = (self.height / Self::HEIGHT * 2.0) as usize - 5;

        let mut current_line = 0;
        for (i, next_line) in text[text_offset..].iter().enumerate() {
            let next_line_string: String = next_line.iter().collect();
            let lines = frame.text_break_lines(*font, next_line_string, w, options);
            let mut index = 0;
            let mut empty = true;
            for line in lines {
                empty = false;
                let (x, y) = (x, y + Self::HEIGHT / 2.0 * current_line as f32);

                frame.text(*font, (x, y), &line.text, options);

                if text_line - text_offset == i && index <= text_cursor {
                    let mut glyph_positions = frame.text_glyph_positions((x, y), line.text);
                    while let Some(glyph) = glyph_positions.next() {
                        if index == text_cursor {
                            index += 1;
                            frame.path(
                                |path| {
                                    path.rect((glyph.x, y), (1.0, Self::HEIGHT / 2.0));
                                    path.fill(Color::from_rgba(0, 0, 0, 255), Default::default());
                                },
                                Default::default(),
                            );
                            break;
                        }
                        index += 1;
                    }
                    let end_line_index = index;
                    while index < next_line.len() && next_line[index] == ' ' {
                        index += 1;
                    }
                    if end_line_index == text_cursor {
                        if index == next_line.len() || end_line_index != index {
                            frame.path(
                                |path| {
                                    path.rect(
                                        (x + line.width, y),
                                        (1.0, Self::HEIGHT / 2.0 / self.zoom),
                                    );
                                    path.fill(Color::from_rgba(0, 0, 0, 255), Default::default());
                                },
                                Default::default(),
                            );
                        }
                    }
                }
                current_line += 1;
                if current_line >= line_count {
                    break;
                }
            }

            if empty {
                if i == text_line - text_offset {
                    frame.path(
                        |path| {
                            path.rect(
                                (x, y + Self::HEIGHT / 2.0 * current_line as f32),
                                (1.0, Self::HEIGHT / 2.0),
                            );
                            path.fill(Color::from_rgba(0, 0, 0, 255), Default::default());
                        },
                        Default::default(),
                    );
                }
                current_line += 1;
            }

            if current_line >= line_count {
                break;
            }
        }
    }
}

impl GraphRenderer {
    pub fn new() -> GraphRenderer {
        GraphRenderer {
            width: Self::WIDTH,
            height: Self::HEIGHT,
            zoom: 1.0,
        }
    }
}
