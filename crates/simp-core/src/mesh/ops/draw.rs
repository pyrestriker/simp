//! Draw a shape on a plane and split every face it lands on.

use glam::{Vec2, Vec3};

use super::split::plane_axes;
use super::{Keep, OpError, split};
use crate::curve::{FaceFrame, SURFACE_CURVE_SEGMENTS, SurfaceCurves};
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
    /// A cubic Bezier curve from its start, two handles and end.
    Bezier,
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
            "bezier" => Some(Self::Bezier),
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
    /// centre, a start and an end for an arc, a start, two handles and an end
    /// for a Bezier curve, and the whole path for a line or a polyline.
    pub points: Vec<Vec3>,
    /// Segments around a circle, or along an arc or Bezier curve.
    pub segments: u32,
    /// Join the last point to the first: lines, polylines and Bezier curves only.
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
            Shape::Bezier => {
                if self.points.len() != 4 {
                    return Err(OpError::Unsupported("a Bezier curve needs four points"));
                }
                let p0 = self.points[0];
                let p1 = self.points[1];
                let p2 = self.points[2];
                let p3 = self.points[3];
                let points: Vec<Vec3> = (0..=segments)
                    .map(|i| {
                        let t = i as f32 / segments as f32;
                        let rest = 1.0 - t;
                        p0 * (rest * rest * rest)
                            + p1 * (3.0 * rest * rest * t)
                            + p2 * (3.0 * rest * t * t)
                            + p3 * (t * t * t)
                    })
                    .collect();
                if points
                    .windows(2)
                    .all(|pair| pair[0].distance(pair[1]) <= 1e-6)
                {
                    return Err(OpError::Unsupported("the curve has no length"));
                }
                Ok(points)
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
        Shape::Line | Shape::Polyline | Shape::Bezier => draw.close,
    };
    split(mesh, &points, closed, Keep::Both, draw.separate, true)
}

/// Bake every surface curve into the mesh as straight edges and leave the
/// faces from the last split selected.
///
/// Open curves that end inside their face get a straight edge from each end to
/// the nearest point on the face border, so the cut divides a face. Curves are
/// sampled before any split runs, and the mesh changes only when every curve
/// can be baked. The caller clears the curves after a successful bake.
pub fn bake_curves(mesh: &mut Mesh, curves: &SurfaceCurves) -> Result<Selection, String> {
    if curves.is_empty() {
        return Err("there are no surface curves to bake".into());
    }
    curves.validate(mesh)?;
    let mut paths = Vec::with_capacity(curves.len());
    for curve in curves.curves() {
        let frame = FaceFrame::of(mesh, curve.face)
            .ok_or_else(|| "the curve face does not exist or has no plane".to_string())?;
        let mut path = curve.world_samples(frame, SURFACE_CURVE_SEGMENTS);
        if !curve.closed {
            let corners: Vec<Vec2> = mesh
                .face_positions(curve.face)
                .into_iter()
                .map(|point| frame.to_local(point))
                .collect();
            let start = Vec2::from_array(curve.points[0]);
            let foot = closest_on_polygon(start, &corners);
            if foot.distance_squared(start) > 1e-10 {
                path.insert(0, frame.to_world(foot));
            }
            let end = Vec2::from_array(curve.points[3]);
            let foot = closest_on_polygon(end, &corners);
            if foot.distance_squared(end) > 1e-10 {
                path.push(frame.to_world(foot));
            }
        }
        paths.push((path, curve.closed));
    }
    let mut baked = mesh.clone();
    let mut selection = Selection::default();
    for (path, closed) in paths {
        selection = split(&mut baked, &path, closed, Keep::Both, false, true)
            .map_err(|error| error.to_string())?;
    }
    *mesh = baked;
    Ok(selection)
}

/// The point of segment `a`..`b` closest to `point`.
fn closest_on_segment(point: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-12 {
        return a;
    }
    a + ab * ((point - a).dot(ab) / len_sq).clamp(0.0, 1.0)
}

/// The point of the polygon border closest to `point`.
fn closest_on_polygon(point: Vec2, polygon: &[Vec2]) -> Vec2 {
    let mut best = polygon[0];
    let mut best_distance = f32::INFINITY;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[(i + 1) % polygon.len()];
        let foot = closest_on_segment(point, a, b);
        let distance = foot.distance_squared(point);
        if distance < best_distance {
            best_distance = distance;
            best = foot;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::SurfaceCurves;
    use crate::mesh::{FaceId, primitives, validate};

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
    fn a_bezier_curve_samples_the_cubic_between_its_ends() {
        let draw = on_top(
            Shape::Bezier,
            vec![
                Vec3::new(-0.5, 0.5, 0.0),
                Vec3::new(-0.3, 0.5, 0.4),
                Vec3::new(0.3, 0.5, 0.4),
                Vec3::new(0.5, 0.5, 0.0),
            ],
        );
        let curve = draw.loop_points().expect("curve");
        assert_eq!(curve.len(), 9, "eight segments and their end");
        assert!(curve[0].distance(Vec3::new(-0.5, 0.5, 0.0)) < 1e-6);
        assert!(curve[8].distance(Vec3::new(0.5, 0.5, 0.0)) < 1e-6);
        assert!(
            curve[4].distance(Vec3::new(0.0, 0.5, 0.3)) < 1e-5,
            "the curve follows its handles: {:?}",
            curve[4]
        );
        for point in &curve {
            assert!((point.y - 0.5).abs() < 1e-6, "{point:?}");
        }
    }

    #[test]
    fn a_bezier_curve_needs_exactly_four_points_and_length() {
        let mut draw = on_top(Shape::Bezier, vec![Vec3::new(0.0, 0.5, 0.0); 3]);
        assert!(draw.loop_points().is_err(), "three points are not a curve");
        draw.points = vec![Vec3::new(0.0, 0.5, 0.0); 5];
        assert!(
            draw.loop_points().is_err(),
            "extra points are refused, not ignored"
        );
        draw.points = vec![Vec3::new(0.0, 0.5, 0.0); 4];
        draw.close = false;
        assert!(
            draw.loop_points().is_err(),
            "a zero-length curve is refused"
        );
    }

    #[test]
    fn a_bezier_curve_cuts_a_face_and_a_closed_one_selects_its_region() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let mut open = on_top(
            Shape::Bezier,
            vec![
                Vec3::new(-0.5, 0.5, 0.0),
                Vec3::new(-0.2, 0.5, -0.6),
                Vec3::new(0.2, 0.5, 0.6),
                Vec3::new(0.5, 0.5, 0.0),
            ],
        );
        open.close = false;
        let selection = super::draw(&mut mesh, &open).expect("open curve");
        assert_eq!(mesh.face_count(), 7, "the top face splits in two");
        assert_eq!(selection.faces.len(), 2, "the cut faces are selected");
        assert!(mesh.boundary_edges().is_empty(), "the cube stays closed");
        assert!(validate::check(&mesh).is_ok());
        assert!(
            mesh.positions().any(|p| p.z.abs() > 0.1),
            "the cut follows the curve"
        );

        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let closed = on_top(
            Shape::Bezier,
            vec![
                Vec3::new(-0.2, 0.5, -0.2),
                Vec3::new(-0.2, 0.5, 0.3),
                Vec3::new(0.2, 0.5, 0.3),
                Vec3::new(0.2, 0.5, -0.2),
            ],
        );
        let selection = super::draw(&mut mesh, &closed).expect("closed curve");
        assert_eq!(mesh.face_count(), 8, "the region splits the top face");
        assert_eq!(selection.faces.len(), 1, "the drawn region is selected");
        assert!(mesh.boundary_edges().is_empty());
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn a_crossing_bezier_curve_is_refused_without_a_change() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let before = mesh.clone();
        let mut draw = on_top(
            Shape::Bezier,
            vec![
                Vec3::new(-0.3, 0.5, 0.0),
                Vec3::new(0.5, 0.5, 0.8),
                Vec3::new(-0.5, 0.5, -0.8),
                Vec3::new(0.3, 0.5, 0.0),
            ],
        );
        draw.close = false;
        let error = super::draw(&mut mesh, &draw).expect_err("a loop crosses itself");
        assert!(error.to_string().contains("crosses itself"), "{error}");
        assert_eq!(mesh, before, "a refused curve changes nothing");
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
    fn baking_an_open_curve_splits_its_face_along_the_samples() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let mut curves = SurfaceCurves::new();
        curves
            .add(
                &mesh,
                FaceId::new(4),
                [[-0.5, 0.0], [-0.2, 0.35], [0.2, -0.35], [0.5, 0.0]],
                false,
            )
            .expect("add");
        let frame = FaceFrame::of(&mesh, FaceId::new(4)).expect("frame");
        let samples = curves.curves()[0].world_samples(frame, SURFACE_CURVE_SEGMENTS);
        let selection = bake_curves(&mut mesh, &curves).expect("bake");
        assert_eq!(mesh.face_count(), 7, "the top face splits in two");
        assert_eq!(selection.faces.len(), 2, "both cut faces are selected");
        assert!(mesh.boundary_edges().is_empty(), "the cube stays closed");
        assert!(validate::check(&mesh).is_ok());
        for point in &samples {
            assert!(
                mesh.positions()
                    .any(|vertex| vertex.distance(*point) < 1e-4),
                "the baked mesh keeps the curve point {point:?}"
            );
        }
    }

    #[test]
    fn baking_an_interior_open_curve_reaches_the_face_border() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let mut curves = SurfaceCurves::new();
        curves
            .add(
                &mesh,
                FaceId::new(4),
                [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]],
                false,
            )
            .expect("add");
        let frame = FaceFrame::of(&mesh, FaceId::new(4)).expect("frame");
        let samples = curves.curves()[0].world_samples(frame, SURFACE_CURVE_SEGMENTS);
        let selection = bake_curves(&mut mesh, &curves).expect("bake");
        assert_eq!(mesh.face_count(), 7, "the top face splits in two");
        assert_eq!(selection.faces.len(), 2, "both cut faces are selected");
        assert!(mesh.boundary_edges().is_empty(), "the cube stays closed");
        assert!(validate::check(&mesh).is_ok());
        for point in &samples {
            assert!(
                mesh.positions()
                    .any(|vertex| vertex.distance(*point) < 1e-4),
                "the baked mesh keeps the curve point {point:?}"
            );
        }
        for local in [Vec2::new(-0.5, 0.0), Vec2::new(0.5, 0.0)] {
            let foot = frame.to_world(local);
            assert!(
                mesh.positions().any(|vertex| vertex.distance(foot) < 1e-4),
                "the cut reaches the face border at {foot:?}"
            );
        }
    }

    #[test]
    fn baking_a_closed_curve_selects_the_region_inside_it() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let mut curves = SurfaceCurves::new();
        curves
            .add(
                &mesh,
                FaceId::new(4),
                [[-0.2, -0.2], [-0.2, 0.3], [0.2, 0.3], [0.2, -0.2]],
                true,
            )
            .expect("add");
        let selection = bake_curves(&mut mesh, &curves).expect("bake");
        assert_eq!(mesh.face_count(), 8, "the top face becomes three");
        assert_eq!(selection.faces.len(), 1, "the region inside is selected");
        assert!(mesh.boundary_edges().is_empty(), "the cube stays closed");
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn baking_two_curves_splits_both_and_selects_the_last_cut() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let mut curves = SurfaceCurves::new();
        curves
            .add(
                &mesh,
                FaceId::new(4),
                [[-0.5, 0.0], [-0.2, 0.35], [0.2, -0.35], [0.5, 0.0]],
                false,
            )
            .expect("first curve");
        curves
            .add(
                &mesh,
                FaceId::new(4),
                [[-0.5, 0.25], [-0.2, 0.42], [0.2, 0.42], [0.5, 0.25]],
                false,
            )
            .expect("second curve");
        let frame = FaceFrame::of(&mesh, FaceId::new(4)).expect("frame");
        let samples: Vec<Vec3> = curves
            .curves()
            .iter()
            .flat_map(|curve| curve.world_samples(frame, SURFACE_CURVE_SEGMENTS))
            .collect();
        let selection = bake_curves(&mut mesh, &curves).expect("bake");
        assert_eq!(mesh.face_count(), 8, "the top face becomes three");
        assert_eq!(
            selection.faces.len(),
            2,
            "the faces from the last split are selected"
        );
        assert!(mesh.boundary_edges().is_empty(), "the cube stays closed");
        assert!(validate::check(&mesh).is_ok());
        for point in &samples {
            assert!(
                mesh.positions()
                    .any(|vertex| vertex.distance(*point) < 1e-4),
                "the baked mesh keeps the curve point {point:?}"
            );
        }
    }

    #[test]
    fn baking_needs_at_least_one_curve() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        let before = mesh.clone();
        let error = bake_curves(&mut mesh, &SurfaceCurves::new()).expect_err("no curves");
        assert!(error.contains("no surface curves"), "{error}");
        assert_eq!(mesh, before, "a refused bake leaves the mesh alone");
    }

    #[test]
    fn names_read_back_for_every_shape() {
        for (name, shape) in [
            ("line", Shape::Line),
            ("rect", Shape::Rect),
            ("circle", Shape::Circle),
            ("arc", Shape::Arc),
            ("bezier", Shape::Bezier),
            ("polyline", Shape::Polyline),
        ] {
            assert_eq!(Shape::from_name(name), Some(shape));
        }
        assert_eq!(Shape::from_name("blob"), None);
        assert!(Shape::Rect.always_closed() && Shape::Circle.always_closed());
        assert!(!Shape::Line.always_closed() && !Shape::Arc.always_closed());
        assert!(!Shape::Bezier.always_closed());
    }
}
