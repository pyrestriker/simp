//! Triangle contacts and closest-point helpers.

use glam::Vec3;

use super::collider::{box_distance2, box_gap2};

/// Extra margin on the squared-distance reject so round-off cannot drop a
/// contact whose distance is just under `thickness`.
const DISTANCE_MARGIN: f32 = 1.000_001;
/// Extra margin on the cloth-plane reject, for the same reason.
const PLANE_MARGIN: f32 = 1.000_1;

/// One contact between a cloth triangle and an object triangle.
#[derive(Clone, Copy)]
pub(super) struct TriContact {
    /// Vector added to each affected cloth corner.
    pub(super) correction: Vec3,
    /// Direction of the correction, used for friction.
    pub(super) normal: Vec3,
    /// Cloth corners that carry the correction.
    pub(super) affected: [bool; 3],
    /// Larger values win when one cloth triangle touches several objects.
    pub(super) score: f32,
}

/// Find the contact between two triangles if they cross or lie closer than
/// `thickness`. The object triangle is a solid patch, so `object_normal` points
/// out of the object.
pub(super) fn triangle_contact(
    cloth: &[Vec3; 3],
    object: &[Vec3; 3],
    object_normal: Vec3,
    cloth_normal: Vec3,
    thickness: f32,
    cloth_lo: Vec3,
    cloth_hi: Vec3,
) -> Option<TriContact> {
    let distances = cloth.map(|corner| (corner - object[0]).dot(object_normal));
    let min_d = distances[0].min(distances[1]).min(distances[2]);
    let max_d = distances[0].max(distances[1]).max(distances[2]);
    if min_d >= thickness || max_d <= -thickness {
        return None;
    }
    // The same test from the cloth plane: an object triangle that stays more
    // than `thickness` clear of the cloth plane cannot touch or cross it. The
    // small margin keeps round-off near the boundary from dropping a contact.
    // A degenerate cloth triangle has a zero normal and skips the test.
    let limit = thickness * PLANE_MARGIN;
    let object_d = object.map(|corner| (corner - cloth[0]).dot(cloth_normal));
    let object_min = object_d[0].min(object_d[1]).min(object_d[2]);
    let object_max = object_d[0].max(object_d[1]).max(object_d[2]);
    if object_min >= limit || object_max <= -limit {
        return None;
    }
    // A crossing needs the cloth triangle to reach the object's plane. Most
    // nearby pairs stay on one side, so skip the edge crossing tests for them.
    if min_d <= 1e-6 && max_d >= -1e-6 {
        for i in 0..3 {
            if segment_triangle_intersection(cloth[i], cloth[(i + 1) % 3], object)
                || segment_triangle_intersection(object[i], object[(i + 1) % 3], cloth)
            {
                return Some(TriContact {
                    correction: object_normal * thickness,
                    normal: object_normal,
                    affected: [true; 3],
                    score: thickness * 2.0,
                });
            }
        }
    }

    // Object corners poking into a cloth face are the common small-object
    // contact. Cloth corners against object faces are handled by the point
    // pass, so the face pass only needs object corners and edge pairs.
    let limit2 = thickness * thickness;
    let mut best: Option<TriContact> = None;
    for &corner in object {
        if box_distance2(corner, cloth_lo, cloth_hi) >= limit2 {
            continue;
        }
        let closest = closest_on_triangle(corner, cloth[0], cloth[1], cloth[2]);
        if let Some(contact) =
            proximity_contact(closest - corner, [true; 3], object_normal, thickness)
            && best.is_none_or(|best| contact.score > best.score)
        {
            best = Some(contact);
        }
    }
    if best.is_some() {
        return best;
    }

    // Edge pairs cover both triangle boundaries and cuts where one triangle
    // crosses the other through their interiors. Skip pairs whose boxes are
    // more than `thickness` apart; their closest points cannot make contact.
    let object_edges = [
        (object[0], object[1]),
        (object[1], object[2]),
        (object[2], object[0]),
    ];
    let object_boxes = object_edges.map(|(a, b)| (a.min(b), a.max(b)));
    for i in 0..3 {
        let a0 = cloth[i];
        let a1 = cloth[(i + 1) % 3];
        let cloth_edge_lo = a0.min(a1);
        let cloth_edge_hi = a0.max(a1);
        for (j, &(b0, b1)) in object_edges.iter().enumerate() {
            let (object_lo, object_hi) = object_boxes[j];
            if box_gap2(cloth_edge_lo, cloth_edge_hi, object_lo, object_hi) >= limit2 {
                continue;
            }
            let (on_cloth, on_object) = closest_on_segments(a0, a1, b0, b1);
            let mut affected = [false; 3];
            affected[i] = true;
            affected[(i + 1) % 3] = true;
            if let Some(contact) =
                proximity_contact(on_cloth - on_object, affected, object_normal, thickness)
                && best.is_none_or(|best| contact.score > best.score)
            {
                best = Some(contact);
            }
        }
    }
    best
}

/// Turn a gap vector from an object point to a cloth point into a contact.
fn proximity_contact(
    off: Vec3,
    affected: [bool; 3],
    object_normal: Vec3,
    thickness: f32,
) -> Option<TriContact> {
    let distance2 = off.length_squared();
    if distance2 > thickness * thickness * DISTANCE_MARGIN {
        return None;
    }
    let distance = off.length();
    if distance >= thickness {
        return None;
    }
    let normal = if distance > 1e-6 && off.dot(object_normal) >= 0.0 {
        off / distance
    } else {
        object_normal
    };
    Some(TriContact {
        correction: normal * (thickness - distance),
        normal,
        affected,
        score: thickness - distance,
    })
}

/// The closest points of two line segments: first on `a0..a1`, then on `b0..b1`.
fn closest_on_segments(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> (Vec3, Vec3) {
    let d1 = a1 - a0;
    let d2 = b1 - b0;
    let r = a0 - b0;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let (mut s, mut t);
    if a <= 1e-12 && e <= 1e-12 {
        return (a0, b0);
    }
    if a <= 1e-12 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-12 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            s = if denom.abs() > 1e-12 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
        }
    }
    (a0 + d1 * s, b0 + d2 * t)
}

/// True when segment `a..b` crosses triangle `tri`.
fn segment_triangle_intersection(a: Vec3, b: Vec3, tri: &[Vec3; 3]) -> bool {
    let dir = b - a;
    let e1 = tri[1] - tri[0];
    let e2 = tri[2] - tri[0];
    let pvec = dir.cross(e2);
    let det = e1.dot(pvec);
    if det.abs() <= 1e-10 {
        return false;
    }
    let inv = 1.0 / det;
    let tvec = a - tri[0];
    let u = tvec.dot(pvec) * inv;
    if u < -1e-6 || u > 1.0 + 1e-6 {
        return false;
    }
    let qvec = tvec.cross(e1);
    let v = dir.dot(qvec) * inv;
    if v < -1e-6 || u + v > 1.0 + 1e-6 {
        return false;
    }
    let t = e2.dot(qvec) * inv;
    (-1e-6..=1.0 + 1e-6).contains(&t)
}

/// The point of triangle `a,b,c` closest to `p`.
pub(super) fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}
