use crate::render::*;

use nalgebra::Vector2;

pub mod consts {
    pub const RAD: f32 = 0x10 as f32;
    pub const HSIZE: f32 = 0x20 as f32;
    pub const WSIZE: f32 = 0x80 as f32;
}

use consts::*;

pub struct GraphRenderer {
    circle: Shape,
    circle_outline: Shape,
    circle_marked: Shape,
    rectangle: Shape,
    rectangle_outline: Shape,
    rectangle_marked: Shape,
    top: Shape,
}

impl GraphRenderer {
    pub fn new(ctx: &mut Context) -> GraphRenderer {
        let outline_color = [0.0, 0.0, 0.0, 1.0];
        let marked_color = [0.5, 0.0, 0.5, 1.0];

        GraphRenderer {
            circle: ctx.new_circle(DrawMode::fill(), [0.0, 0.0], RAD, [1.0, 1.0, 1.0, 1.0]),
            circle_outline: ctx.new_circle(DrawMode::stroke(2.0), [0.0, 0.0], RAD, outline_color),
            circle_marked: ctx.new_circle(DrawMode::stroke(3.0), [0.0, 0.0], RAD, marked_color),
            rectangle: ctx.new_rectangle(
                DrawMode::fill(),
                -WSIZE / 2.0,
                -HSIZE / 2.0,
                WSIZE,
                HSIZE,
                [1.0, 1.0, 1.0, 1.0],
            ),
            rectangle_outline: ctx.new_rectangle(
                DrawMode::stroke(1.0),
                -WSIZE / 2.0,
                -HSIZE / 2.0,
                WSIZE,
                HSIZE,
                outline_color,
            ),
            rectangle_marked: ctx.new_rectangle(
                DrawMode::stroke(3.0),
                -WSIZE / 2.0,
                -HSIZE / 2.0,
                WSIZE,
                HSIZE,
                marked_color,
            ),
            top: ctx.new_rectangle(
                DrawMode::fill(),
                0.0,
                0.0,
                (16 * 60) as f32,
                HSIZE,
                [0.0, 0.0, 0.0, 1.0],
            ),
        }
    }

    pub fn resize(&mut self, ctx: &mut Context, width: f32, _height: f32) {
        self.top = ctx.new_rectangle(
            DrawMode::fill(),
            0.0,
            0.0,
            width,
            HSIZE,
            [0.0, 0.0, 0.0, 1.0],
        )
    }

    pub fn draw_place(&mut self, ctx: &mut Context, pos: Vector2<f32>, name: &Text, count: u32) {
        let place_color = if count == 0 {
            [1.0, 0.0, 0.0, 1.0]
        } else {
            [0.0, 0.0, 1.0, 1.0]
        };
        let mut text = Text::new(count.to_string());
        text.limit_region(RAD * 2.0, RAD * 2.0);
        ctx.draw_shape(&self.circle, pos.into(), Some(place_color));
        ctx.draw_shape(&self.circle_outline, pos.into(), Some(place_color));
        ctx.draw_text(&text, (pos - Vector2::new(RAD, 8.0)).into(), Some(WHITE));
        ctx.draw_text(
            &name,
            (pos - Vector2::new(WSIZE / 2.0, HSIZE / -2.0)).into(),
            Some(BLACK),
        );
    }

    pub fn draw_transition(&mut self, ctx: &mut Context, pos: Vector2<f32>, name: &Text) {
        ctx.draw_shape(&self.rectangle, pos.into(), Some(WHITE));
        ctx.draw_shape(&self.rectangle_outline, pos.into(), Some(WHITE));
        ctx.draw_text(
            &name,
            (pos - Vector2::new(WSIZE / 2.0, HSIZE / 2.0)).into(),
            Some(BLACK),
        )
    }

    pub fn mark_place(&mut self, ctx: &mut Context, pos: Vector2<f32>) {
        ctx.draw_shape(&self.circle_marked, pos.into(), None)
    }

    pub fn mark_transition(&mut self, ctx: &mut Context, pos: Vector2<f32>) {
        ctx.draw_shape(&self.rectangle_marked, pos.into(), None)
    }

    pub fn draw_field(&mut self, ctx: &mut Context, text: &Text) {
        ctx.draw_shape(&self.top, [0.0, 0.0], None);
        ctx.draw_text(text, [0.0, 0.0], None);
    }
}
