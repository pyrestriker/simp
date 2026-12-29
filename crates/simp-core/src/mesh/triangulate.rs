//! Ear-clipping triangulation for planar polygons.
//!
//! Cloth conversion and hair scatter both need the same result: triangles that
//! keep the polygon winding and cover concave corners. The helper works on
//! vertex indices so callers can keep their own position lists.

use glam::{Vec2, Vec3};

use super::newell_normal;
use crate::mesh::ops::OpError;

/// Triangulate a planar polygon into `out`, keeping its winding and concave
/// corners.
pub(crate) fn triangulate_into(
    positions: &[Vec3],
    corners: &[u32],
    out: &mut Vec<[u32; 3]>,
) -> Result<(), OpError> {
    if corners.len() < 3 {
        return Err(OpError::Unsupported("a face needs three corners"));
    }
    if corners.len() == 3 {
        out.push([corners[0], corners[1], corners[2]]);
        return Ok(());
    }
    let pts: Vec<Vec3> = corners.iter().map(|v| positions[*v as usize]).collect();
    let normal = newell_normal(&pts);
    if normal.length_squared() < 0.5 {
        return Err(OpError::Unsupported("a face has no area"));
    }
    let u = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    }
    .cross(normal)
    .normalize_or_zero();
    let v = normal.cross(u);
    let origin = pts[0];
    let flat: Vec<Vec2> = pts
        .iter()
        .map(|p| Vec2::new((*p - origin).dot(u), (*p - origin).dot(v)))
        .collect();
    let reversed = signed_area(&flat) < 0.0;
    let mut order: Vec<usize> = (0..corners.len()).collect();
    if reversed {
        order.reverse();
    }
    out.reserve(corners.len() - 2);
    while order.len() > 3 {
        let n = order.len();
        let mut clipped = false;
        for i in 0..n {
            let pi = order[(i + n - 1) % n];
            let ci = order[i];
            let ni = order[(i + 1) % n];
            let (a, b, c) = (flat[pi], flat[ci], flat[ni]);
            if cross2(a, b, c) <= 1e-12 {
                continue;
            }
            let mut blocked = false;
            for &j in &order {
                if j == pi || j == ci || j == ni {
                    continue;
                }
                let p = flat[j];
                if cross2(a, b, p) >= 1e-12 && cross2(b, c, p) >= 1e-12 && cross2(c, a, p) >= 1e-12
                {
                    blocked = true;
                    break;
                }
            }
            if blocked || !diagonal_clear(&flat, &order, pi, ni) {
                continue;
            }
            out.push(if reversed {
                [corners[ni], corners[ci], corners[pi]]
            } else {
                [corners[pi], corners[ci], corners[ni]]
            });
            order.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            // A corner on a straight edge can never be an ear. Drop it; the
            // polygon keeps its shape.
            let straight = (0..n).find(|&i| {
                let a = flat[order[(i + n - 1) % n]];
                let b = flat[order[i]];
                let c = flat[order[(i + 1) % n]];
                cross2(a, b, c).abs() <= 1e-10
            });
            match straight {
                Some(i) => {
                    order.remove(i);
                }
                None => return Err(OpError::Unsupported("a face cannot be triangulated")),
            }
        }
    }
    if order.len() == 3 {
        let (a, b, c) = (order[0], order[1], order[2]);
        // A partial subdivision can leave three collinear corners behind. The
        // zero-area triangle adds nothing, so skip it instead of writing a
        // degenerate face.
        if cross2(flat[a], flat[b], flat[c]).abs() > 1e-12 {
            out.push(if reversed {
                [corners[c], corners[b], corners[a]]
            } else {
                [corners[a], corners[b], corners[c]]
            });
        }
    }
    Ok(())
}

/// True when the diagonal from `a` to `b` crosses no other polygon edge.
///
/// Checking only vertices inside the candidate triangle is not enough for a
/// concave polygon: a diagonal can cross an edge while every vertex stays
/// outside. The L-shaped hair test found that case.
fn diagonal_clear(poly: &[Vec2], order: &[usize], a: usize, b: usize) -> bool {
    let n = order.len();
    for i in 0..n {
        let c = order[i];
        let d = order[(i + 1) % n];
        if c == a || c == b || d == a || d == b {
            continue;
        }
        if segments_cross(poly[a], poly[b], poly[c], poly[d]) {
            return false;
        }
    }
    true
}

fn segments_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let ab_c = cross2(a, b, c);
    let ab_d = cross2(a, b, d);
    let cd_a = cross2(c, d, a);
    let cd_b = cross2(c, d, b);
    let eps = 1e-10;
    if ((ab_c > eps && ab_d < -eps) || (ab_c < -eps && ab_d > eps))
        && ((cd_a > eps && cd_b < -eps) || (cd_a < -eps && cd_b > eps))
    {
        return true;
    }
    (ab_c.abs() <= eps && on_segment(a, b, c))
        || (ab_d.abs() <= eps && on_segment(a, b, d))
        || (cd_a.abs() <= eps && on_segment(c, d, a))
        || (cd_b.abs() <= eps && on_segment(c, d, b))
}

fn on_segment(a: Vec2, b: Vec2, p: Vec2) -> bool {
    p.x >= a.x.min(b.x) - 1e-10
        && p.x <= a.x.max(b.x) + 1e-10
        && p.y >= a.y.min(b.y) - 1e-10
        && p.y <= a.y.max(b.y) + 1e-10
}

fn signed_area(poly: &[Vec2]) -> f32 {
    let mut sum = 0.0;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        sum += a.x * b.y - a.y * b.x;
    }
    sum * 0.5
}

fn cross2(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}
