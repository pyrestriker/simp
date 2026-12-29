//! Draw a shape on a plane and split every face it lands on.

use glam::Vec3;

use super::split::plane_axes;
use super::{Keep, OpError, split};
use crate::mesh::{Mesh, Selection};

/// The shapes a draw can make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// A straight line between two points.
    Line,
    /// A rectangle from two opposite corners.
    #[default]
    Rect,
    /// A circle from its centre and one point on the rim.
    Circle,
    /// An arc from its centre, a start point and an end point.
    Arc,
    /// The points as given, joined.
    Polyline,
}

impl Shape {
    /// Read a shape name from a command parameter.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "line" => Some(Self::Line),
            "rect" => Some(Self::Rect),
            "circle" => Some(Self::Circle),
            "arc" => Some(Self::Arc),
            "polyline" => Some(Self::Polyline),
            _ => None,
        }
    }

    /// `true` when the shape closes into a region wherever it is placed.
    pub fn always_closed(self) -> bool {
        matches!(self, Self::Rect | Self::Circle)
    }
}

/// One draw: a shape on a plane, given by a few points in metres.
#[derive(Clone, Debug)]
pub struct Draw {
    pub shape: Shape,
    /// The normal of the plane the shape lies on.
    pub normal: Vec3,
    /// Two corners for a rectangle, a centre and a rim point for a circle, a
    /// centre, a start and an end for an arc, and the whole path for a line or a
    /// polyline.
    pub points: Vec<Vec3>,
    /// Segments around a circle, or along an arc.
    pub segments: u32,
    /// Join the last point to the first: lines and polylines only.
    pub close: bool,
    /// Give each side of a closed shape its own copy of it, so the parts come
    /// apart. Left off, a shape only cuts the surface.
    pub separate: bool,
}

impl Draw {
    /// The loop the draw describes, in order.
    pub fn loop_points(&self) -> Result<Vec<Vec3>, OpError> {
        let needed = match self.shape {
            Shape::Arc => 3,
            _ => 2,
        };
        if self.points.len() < needed {
            return Err(OpError::Unsupported("the shape needs more points"));
        }
        let normal = self.normal.normalize_or_zero();
        if normal.length_squared() < 0.5 {
            return Err(OpError::Unsupported("the shape has no plane"));
        }
        let (u, v) = plane_axes(normal);
        let segments = self.segments.clamp(3, 64);

        match self.shape {
            Shape::Line | Shape::Polyline => Ok(self.points.clone()),
            Shape::Rect => {
                let (a, b) = (self.points[0], self.points[1]);
                let (du, dv) = ((b - a).dot(u), (b - a).dot(v));
                if du.abs() < 1e-6 || dv.abs() < 1e-6 {
                    return Err(OpError::Unsupported(
                        "the rectangle has no area on this plane",
                    ));
                }
                let corner = a + u * du;
                Ok(vec![a, corner, corner + v * dv, a + v * dv])
            }
            Shape::Circle => {
                let centre = self.points[0];
                let radius = centre.distance(self.points[1]);
                if radius < 1e-6 {
                    return Err(OpError::Unsupported("the circle has no radius"));
                }
                Ok((0..segments)
                    .map(|i| {
                        let angle = i as f32 * std::f32::consts::TAU / segments as f32;
                        centre + (u * angle.cos() + v * angle.sin()) * radius
                    })
                    .collect())
            }
            Shape::Arc => {
                let centre = self.points[0];
                let angle = |p: Vec3| {
                    let d = p - centre;
                    d.dot(v).atan2(d.dot(u))
                };
                let start = angle(self.points[1]);
                let mut sweep = angle(self.points[2]) - start;
                if sweep.abs() < 1e-6 {
                    return Err(OpError::Unsupported("the arc has no length"));
                }
                while sweep <= 0.0 {
                    sweep += std::f32::consts::TAU;
                }
                let radius = centre.distance(self.points[1]);
                let count = self.segments.clamp(1, 64);
                Ok((0..=count)
                    .map(|i| {
                        let at = start + sweep * i as f32 / count as f32;
                        centre + (u * at.cos() + v * at.sin()) * radius
                    })
                    .collect())
            }
        }
    }
}

/// Draw a shape into the mesh. Every face the shape crosses is split, and a
/// closed shape leaves its region selected.
pub fn draw(mesh: &mut Mesh, draw: &Draw) -> Result<Selection, OpError> {
    let points = draw.loop_points()?;
    let closed = match draw.shape {
        Shape::Arc => false,
        Shape::Rect | Shape::Circle => true,
        Shape::Line | Shape::Polyline => draw.close,
    };
    split(mesh, &points, closed, Keep::Both, draw.separate, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{primitives, validate};

    fn on_top(shape: Shape, points: Vec<Vec3>) -> Draw {
        Draw {
            shape,
            normal: Vec3::Y,
            points,
            segments: 8,
            close: true,
            separate: false,
        }
    }

    #[test]
    fn a_rectangle_becomes_four_corners_on_its_plane() {
        let draw = on_top(
            Shape::Rect,
            vec![Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.3, 0.5, 0.2)],
        );
        let corners = draw.loop_points().expect("corners");
        assert_eq!(corners.len(), 4);
        for corner in &corners {
            assert!((corner.y - 0.5).abs() < 1e-6, "{corner:?}");
        }
        // The two corners given are opposite ones.
        assert!(corners[0].distance(Vec3::new(0.0, 0.5, 0.0)) < 1e-6);
        assert!(
            corners
                .iter()
                .any(|c| c.distance(Vec3::new(0.3, 0.5, 0.2)) < 1e-6)
        );
    }

    #[test]
    fn a_circle_becomes_a_polygon_of_the_asked_size() {
        let mut draw = on_top(
            Shape::Circle,
            vec![Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.25, 0.5, 0.0)],
        );
        draw.segments = 12;
        let ring = draw.loop_points().expect("ring");
        assert_eq!(ring.len(), 12);
        let centre = Vec3::new(0.0, 0.5, 0.0);
        for p in &ring {
            assert!((p.distance(centre) - 0.25).abs() < 1e-5, "{p:?}");
        }

        draw.segments = 200;
        assert_eq!(draw.loop_points().expect("clamped").len(), 64);
    }

    #[test]
    fn an_arc_walks_from_the_start_to_the_end() {
        let draw = on_top(
            Shape::Arc,
            vec![
                Vec3::ZERO,
                Vec3::new(0.5, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 0.5),
            ],
        );
        let arc = draw.loop_points().expect("arc");
        assert_eq!(arc.len(), 9, "eight segments and their end");
        assert!(arc[0].distance(Vec3::new(0.5, 0.0, 0.0)) < 1e-6);
        assert!(arc[8].distance(Vec3::new(0.0, 0.0, 0.5)) < 1e-6);
    }

    #[test]
    fn a_draw_needs_points_and_a_plane() {
        let mut draw = on_top(Shape::Rect, vec![Vec3::ZERO]);
        assert!(draw.loop_points().is_err(), "one corner is not a rectangle");
        draw.points.push(Vec3::X);
        draw.normal = Vec3::ZERO;
        assert!(draw.loop_points().is_err(), "a shape needs a plane");
        draw.normal = Vec3::Y;
        draw.points = vec![Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0)];
        assert!(
            draw.loop_points().is_err(),
            "a rectangle along its own normal has no area"
        );
    }

    #[test]
    fn a_drawn_rectangle_splits_the_face_under_it() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let draw = on_top(
            Shape::Rect,
            vec![Vec3::new(-0.15, 0.5, -0.15), Vec3::new(0.15, 0.5, 0.15)],
        );
        let selection = super::draw(&mut mesh, &draw).expect("draw");
        assert_eq!(mesh.face_count(), 8);
        assert_eq!(selection.faces.len(), 1, "the drawn region");
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn names_read_back_for_every_shape() {
        for (name, shape) in [
            ("line", Shape::Line),
            ("rect", Shape::Rect),
            ("circle", Shape::Circle),
            ("arc", Shape::Arc),
            ("polyline", Shape::Polyline),
        ] {
            assert_eq!(Shape::from_name(name), Some(shape));
        }
        assert_eq!(Shape::from_name("blob"), None);
        assert!(Shape::Rect.always_closed() && Shape::Circle.always_closed());
        assert!(!Shape::Line.always_closed() && !Shape::Arc.always_closed());
    }
}
