//! Tool icons, drawn as plain vector strokes with the painter.
//!
//! Each icon is laid out on a 16 by 16 grid and scaled into the box it is
//! given, so no image files or fonts are needed.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

/// The icon of a tool button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A mouse pointer arrow.
    Select,
    /// A four-way arrow.
    Move,
    /// A square with a diagonal two-way arrow, for Size.
    Size,
    /// A circular arrow, for Rotate.
    Rotate,
    /// A slanted pencil, for Draw.
    Draw,
    /// A square cleaved in two along a diagonal, with a gap between the halves.
    Slice,
    /// A square face with an arrow pulling out of the top and pushing into the bottom.
    PushPull,
    /// A square with an arrow pulling up out of it.
    Extrude,
    /// A square with a smaller square inside it.
    Inset,
    /// A square with one cut corner.
    Bevel,
    /// A square with a line across its middle.
    LoopCut,
    /// A trash can.
    Delete,
    /// A hanging wavy cloth sheet.
    Cloth,
    /// Three curved hair strands.
    Hair,
    /// A diagonal stroke with a dot at each end.
    Line,
    /// A rectangle outline.
    Rect,
    /// A circle outline.
    Circle,
    /// A half circle arc between two end dots.
    Arc,
    /// An S-shaped Bezier curve between two end dots.
    Bezier,
    /// A bent line with dots at both ends.
    Poly,
    /// A box seen from a corner, with three edges meeting in the middle.
    Cube,
    /// A flat diamond, like a plane seen at an angle.
    Plane,
    /// A tube: an ellipse on top and a half ellipse at the foot.
    Cylinder,
    /// A triangle with a half ellipse at its foot.
    Cone,
    /// A circle holding a triangle, like a ball of flat faces.
    Icosphere,
    /// A circle holding a square, like a ball of quads.
    QuadSphere,
    /// Four small squares, for the All selection action.
    All,
    /// A square split in two with one half filled, for Invert.
    Invert,
    /// A small square with arrows pointing out, for Grow.
    Grow,
    /// A square with arrows pointing in, for Shrink.
    Shrink,
    /// Two overlapping squares, for Linked.
    Linked,
    /// A square loop with a dot on each corner, for Loop.
    Loop,
    /// Two ovals, one inside the other, for Ring.
    Ring,
    /// A diagonal cross, for Clear.
    Clear,
    /// A cogwheel, for Settings.
    Cog,
}

/// Points on an ellipse arc, from `start` to `end` radians, round a centre.
fn arc(centre: (f32, f32), rx: f32, ry: f32, start: f32, end: f32) -> Vec<(f32, f32)> {
    let steps = 20;
    (0..=steps)
        .map(|i| {
            let t = start + (end - start) * i as f32 / steps as f32;
            (centre.0 + rx * t.cos(), centre.1 + ry * t.sin())
        })
        .collect()
}

/// Paint `icon` inside `rect`, in `color`.
///
/// The icon fits the smaller side of `rect` and sits in its top left corner.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let size = rect.width().min(rect.height());
    let k = size / 16.0;
    let at = |x: f32, y: f32| Pos2::new(rect.min.x + x * k, rect.min.y + y * k);
    let stroke = Stroke::new((1.35 * k).max(1.2), color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let closed = |points: &[(f32, f32)]| {
        painter.add(Shape::closed_line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        Icon::Select => closed(&[
            (3.0, 2.0),
            (3.0, 13.0),
            (6.2, 10.2),
            (8.2, 14.2),
            (10.2, 13.2),
            (8.2, 9.2),
            (12.5, 9.2),
        ]),
        Icon::Move => {
            line(&[(2.0, 8.0), (14.0, 8.0)]);
            line(&[(8.0, 2.0), (8.0, 14.0)]);
            line(&[(4.5, 5.8), (2.0, 8.0), (4.5, 10.2)]);
            line(&[(11.5, 5.8), (14.0, 8.0), (11.5, 10.2)]);
            line(&[(5.8, 4.5), (8.0, 2.0), (10.2, 4.5)]);
            line(&[(5.8, 11.5), (8.0, 14.0), (10.2, 11.5)]);
        }
        Icon::Size => {
            closed(&[(3.0, 3.0), (13.0, 3.0), (13.0, 13.0), (3.0, 13.0)]);
            line(&[(5.8, 10.2), (10.2, 5.8)]);
            line(&[(7.0, 5.8), (10.2, 5.8), (10.2, 9.0)]);
            line(&[(5.8, 7.0), (5.8, 10.2), (9.0, 10.2)]);
        }
        Icon::Rotate => {
            line(&arc((8.0, 8.0), 5.2, 5.2, 0.9, 5.5));
            line(&[(10.4, 2.2), (12.7, 4.1), (11.3, 6.6)]);
        }
        Icon::Draw => {
            closed(&[
                (10.2, 2.8),
                (13.2, 5.8),
                (5.6, 13.4),
                (2.4, 13.6),
                (2.6, 10.4),
            ]);
            line(&[(9.2, 3.8), (12.2, 6.8)]);
        }
        Icon::Slice => {
            closed(&[(2.0, 2.0), (12.0, 2.0), (2.0, 12.0)]);
            closed(&[(14.0, 14.0), (4.0, 14.0), (14.0, 4.0)]);
        }
        Icon::PushPull => {
            closed(&[(3.5, 6.0), (12.5, 6.0), (12.5, 10.0), (3.5, 10.0)]);
            line(&[(8.0, 2.0), (8.0, 14.0)]);
            line(&[(5.6, 4.4), (8.0, 2.0), (10.4, 4.4)]);
            line(&[(5.6, 11.6), (8.0, 14.0), (10.4, 11.6)]);
        }
        Icon::Extrude => {
            closed(&[(2.5, 9.5), (9.5, 9.5), (9.5, 14.5), (2.5, 14.5)]);
            line(&[(6.0, 9.5), (6.0, 2.5)]);
            line(&[(3.8, 4.7), (6.0, 2.5), (8.2, 4.7)]);
        }
        Icon::Inset => {
            closed(&[(2.5, 2.5), (13.5, 2.5), (13.5, 13.5), (2.5, 13.5)]);
            closed(&[(6.0, 6.0), (10.0, 6.0), (10.0, 10.0), (6.0, 10.0)]);
        }
        Icon::Bevel => closed(&[
            (2.5, 2.5),
            (10.0, 2.5),
            (13.5, 6.0),
            (13.5, 13.5),
            (2.5, 13.5),
        ]),
        Icon::LoopCut => {
            closed(&[(3.0, 2.5), (13.0, 2.5), (13.0, 13.5), (3.0, 13.5)]);
            line(&[(1.0, 8.0), (15.0, 8.0)]);
        }
        Icon::Delete => {
            line(&[(2.5, 4.2), (13.5, 4.2)]);
            line(&[(5.8, 4.2), (5.8, 2.3), (10.2, 2.3), (10.2, 4.2)]);
            closed(&[(4.2, 4.2), (4.6, 13.8), (11.4, 13.8), (11.8, 4.2)]);
            line(&[(6.8, 6.6), (6.8, 11.4)]);
            line(&[(9.2, 6.6), (9.2, 11.4)]);
        }
        Icon::Cloth => {
            line(&[(2.5, 3.0), (13.5, 3.0)]);
            line(&[(2.5, 3.0), (3.2, 9.2), (2.6, 13.5)]);
            line(&[(13.5, 3.0), (12.8, 9.2), (13.4, 13.5)]);
            line(&[(2.6, 13.5), (8.0, 12.2), (13.4, 13.5)]);
            line(&[(6.0, 3.2), (6.5, 7.8), (6.0, 10.8)]);
            line(&[(10.0, 3.2), (9.5, 7.8), (10.0, 10.8)]);
        }
        Icon::Hair => {
            line(&[(4.0, 13.5), (4.6, 7.0), (3.2, 2.5)]);
            line(&[(8.0, 13.5), (8.2, 6.5), (8.0, 2.0)]);
            line(&[(12.0, 13.5), (11.4, 7.0), (12.8, 2.5)]);
        }
        Icon::Line => {
            line(&[(2.8, 13.2), (13.2, 2.8)]);
            painter.circle_filled(at(2.8, 13.2), 1.6 * k, color);
            painter.circle_filled(at(13.2, 2.8), 1.6 * k, color);
        }
        Icon::Rect => closed(&[(3.0, 4.0), (13.0, 4.0), (13.0, 12.0), (3.0, 12.0)]),
        Icon::Circle => {
            painter.circle_stroke(at(8.0, 8.0), 5.5 * k, stroke);
        }
        Icon::Arc => {
            line(&arc(
                (8.0, 12.0),
                6.0,
                7.0,
                std::f32::consts::PI,
                std::f32::consts::TAU,
            ));
            painter.circle_filled(at(2.0, 12.0), 1.4 * k, color);
            painter.circle_filled(at(14.0, 12.0), 1.4 * k, color);
        }
        Icon::Bezier => {
            line(&[
                (2.0, 11.0),
                (2.88, 8.53),
                (4.3, 7.53),
                (6.06, 7.52),
                (8.0, 8.0),
                (9.94, 8.48),
                (11.7, 8.47),
                (13.12, 7.47),
                (14.0, 5.0),
            ]);
            painter.circle_filled(at(2.0, 11.0), 1.4 * k, color);
            painter.circle_filled(at(14.0, 5.0), 1.4 * k, color);
        }
        Icon::Poly => {
            line(&[(2.5, 11.5), (5.5, 5.5), (9.5, 10.5), (13.5, 4.0)]);
            painter.circle_filled(at(2.5, 11.5), 1.4 * k, color);
            painter.circle_filled(at(13.5, 4.0), 1.4 * k, color);
        }
        Icon::Cube => {
            closed(&[
                (8.0, 1.8),
                (13.8, 5.0),
                (13.8, 11.0),
                (8.0, 14.2),
                (2.2, 11.0),
                (2.2, 5.0),
            ]);
            line(&[(8.0, 1.8), (8.0, 7.8)]);
            line(&[(8.0, 7.8), (2.2, 5.0)]);
            line(&[(8.0, 7.8), (13.8, 5.0)]);
        }
        Icon::Plane => closed(&[(8.0, 2.2), (13.8, 8.0), (8.0, 13.8), (2.2, 8.0)]),
        Icon::Cylinder => {
            closed(&arc((8.0, 4.2), 4.8, 1.9, 0.0, std::f32::consts::TAU));
            line(&[(3.2, 4.2), (3.2, 11.8)]);
            line(&[(12.8, 4.2), (12.8, 11.8)]);
            line(&arc((8.0, 11.8), 4.8, 1.9, 0.0, std::f32::consts::PI));
        }
        Icon::Cone => {
            line(&[(8.0, 2.0), (3.2, 11.8)]);
            line(&[(8.0, 2.0), (12.8, 11.8)]);
            line(&arc((8.0, 11.8), 4.8, 1.9, 0.0, std::f32::consts::PI));
        }
        Icon::Icosphere => {
            painter.circle_stroke(at(8.0, 8.0), 5.8 * k, stroke);
            closed(&[(8.0, 2.2), (13.0, 11.2), (3.0, 11.2)]);
        }
        Icon::QuadSphere => {
            painter.circle_stroke(at(8.0, 8.0), 5.8 * k, stroke);
            closed(&[(4.8, 4.8), (11.2, 4.8), (11.2, 11.2), (4.8, 11.2)]);
        }
        Icon::All => {
            for (x, y) in [(2.8, 2.8), (9.2, 2.8), (2.8, 9.2), (9.2, 9.2)] {
                closed(&[(x, y), (x + 4.0, y), (x + 4.0, y + 4.0), (x, y + 4.0)]);
            }
        }
        Icon::Invert => {
            closed(&[(2.8, 2.8), (13.2, 2.8), (13.2, 13.2), (2.8, 13.2)]);
            painter.rect_filled(Rect::from_min_max(at(3.8, 3.8), at(8.0, 12.2)), 0.0, color);
        }
        Icon::Grow => {
            closed(&[(5.0, 5.0), (11.0, 5.0), (11.0, 11.0), (5.0, 11.0)]);
            line(&[(5.0, 5.0), (2.5, 2.5)]);
            line(&[(2.5, 2.5), (4.6, 2.5)]);
            line(&[(2.5, 2.5), (2.5, 4.6)]);
            line(&[(11.0, 11.0), (13.5, 13.5)]);
            line(&[(13.5, 13.5), (11.4, 13.5)]);
            line(&[(13.5, 13.5), (13.5, 11.4)]);
        }
        Icon::Shrink => {
            closed(&[(2.5, 2.5), (13.5, 2.5), (13.5, 13.5), (2.5, 13.5)]);
            line(&[(4.2, 4.2), (8.0, 8.0)]);
            line(&[(8.0, 8.0), (6.2, 8.0)]);
            line(&[(8.0, 8.0), (8.0, 6.2)]);
            line(&[(11.8, 11.8), (8.0, 8.0)]);
            line(&[(8.0, 8.0), (9.8, 8.0)]);
            line(&[(8.0, 8.0), (8.0, 9.8)]);
        }
        Icon::Linked => {
            closed(&[(2.8, 4.0), (9.2, 4.0), (9.2, 10.4), (2.8, 10.4)]);
            closed(&[(6.8, 5.6), (13.2, 5.6), (13.2, 12.0), (6.8, 12.0)]);
        }
        Icon::Loop => {
            closed(&[(3.0, 4.0), (13.0, 4.0), (13.0, 12.0), (3.0, 12.0)]);
            for (x, y) in [(3.0, 4.0), (13.0, 4.0), (13.0, 12.0), (3.0, 12.0)] {
                painter.circle_filled(at(x, y), 1.5 * k, color);
            }
        }
        Icon::Ring => {
            line(&arc((8.0, 8.0), 5.6, 3.9, 0.0, std::f32::consts::TAU));
            line(&arc((8.0, 8.0), 3.4, 2.0, 0.0, std::f32::consts::TAU));
        }
        Icon::Clear => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Cog => {
            painter.circle_stroke(at(8.0, 8.0), 4.0 * k, stroke);
            painter.circle_stroke(at(8.0, 8.0), 1.5 * k, stroke);
            for tooth in 0..8 {
                let angle = tooth as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = angle.sin_cos();
                line(&[
                    (8.0 + cos * 4.0, 8.0 + sin * 4.0),
                    (8.0 + cos * 6.4, 8.0 + sin * 6.4),
                ]);
            }
        }
    }
}
