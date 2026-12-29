//! Automatic skeleton building and distance-based skin weights.
//!
//! [`auto_bone`] looks at the mesh shape. It picks a body axis (Y when the
//! model is upright, otherwise the longest side), places a short chain of core
//! bones along the body, and adds bones that reach each extremity found around
//! the body. [`distance_weights`] then binds every vertex to its nearest bones
//! by inverse-distance falloff.

use glam::Vec3;

use super::{
    CHEST, HEAD, HIPS, MAX_BONES, MAX_INFLUENCES, MIN_BONE_LENGTH, RigError, SPINE, Skeleton,
    SkeletonError, SkinWeights,
};

/// Falloff power used by [`Rig::auto_bone`](super::Rig::auto_bone) and the
/// default distance-weights command.
pub const DEFAULT_DISTANCE_POWER: f32 = 4.0;
/// Smallest accepted distance falloff power.
pub const MIN_DISTANCE_POWER: f32 = 1.0;
/// Largest accepted distance falloff power.
pub const MAX_DISTANCE_POWER: f32 = 8.0;

/// Automatic skeleton building failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutoBoneError {
    /// The mesh has no vertices.
    EmptyMesh,
    /// A vertex position is not finite.
    NonFinitePosition { vertex: usize },
    /// The mesh has no measurable size along any axis.
    Degenerate,
    /// The generated skeleton was not valid.
    Skeleton(SkeletonError),
}

impl From<SkeletonError> for AutoBoneError {
    fn from(error: SkeletonError) -> Self {
        Self::Skeleton(error)
    }
}

impl std::fmt::Display for AutoBoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyMesh => write!(f, "auto-bone needs a mesh with vertices"),
            Self::NonFinitePosition { vertex } => {
                write!(
                    f,
                    "auto-bone found a non-finite position at vertex {vertex}"
                )
            }
            Self::Degenerate => write!(f, "auto-bone needs a mesh with measurable size"),
            Self::Skeleton(error) => write!(f, "auto-bone skeleton: {error}"),
        }
    }
}

impl std::error::Error for AutoBoneError {}

const EPSILON: f32 = 1e-6;

fn percentile_sorted(sorted: &[f32], fraction: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() - 1) as f32 * fraction).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

/// Compute the distance from `point` to the line segment `a..=b`.
pub(crate) fn segment_distance(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let length_sq = ab.length_squared();
    if length_sq <= EPSILON * EPSILON {
        return point.distance(a);
    }
    let t = ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0);
    point.distance(a + ab * t)
}

fn closest_body_bone(skeleton: &Skeleton, point: Vec3, body: &[usize]) -> Option<usize> {
    body.iter().copied().min_by(|&a, &b| {
        let da = segment_distance(point, skeleton.bone(a).head(), skeleton.bone(a).tail());
        let db = segment_distance(point, skeleton.bone(b).head(), skeleton.bone(b).tail());
        da.total_cmp(&db).then_with(|| a.cmp(&b))
    })
}

fn unique_name(skeleton: &Skeleton, base: &str) -> String {
    if skeleton.find(base).is_none() {
        return base.to_string();
    }
    let mut attempt = 2usize;
    loop {
        let name = format!("{base}_{attempt}");
        if skeleton.find(&name).is_none() {
            return name;
        }
        attempt += 1;
    }
}

fn is_axis(direction: Vec3, axis: Vec3) -> bool {
    direction.dot(axis).abs() > 0.9
}

fn extremity_base(direction: Vec3) -> String {
    if is_axis(direction, Vec3::X) {
        if direction.x >= 0.0 {
            "arm_l".to_string()
        } else {
            "arm_r".to_string()
        }
    } else if is_axis(direction, Vec3::Z) {
        if direction.z >= 0.0 {
            "ext_front".to_string()
        } else {
            "ext_back".to_string()
        }
    } else if direction.y >= 0.0 {
        "ext_top".to_string()
    } else {
        "ext_bottom".to_string()
    }
}

fn extremity_names(base: &str, segments: usize) -> Vec<&'static str> {
    if segments == 2 {
        match base {
            "arm_l" => vec!["upper_arm_l", "forearm_l"],
            "arm_r" => vec!["upper_arm_r", "forearm_r"],
            "ext_front" => vec!["ext_front_1", "ext_front_2"],
            "ext_back" => vec!["ext_back_1", "ext_back_2"],
            "ext_top" => vec!["ext_top_1", "ext_top_2"],
            _ => vec!["ext_bottom_1", "ext_bottom_2"],
        }
    } else {
        match base {
            "arm_l" => vec!["arm_l"],
            "arm_r" => vec!["arm_r"],
            "ext_front" => vec!["ext_front"],
            "ext_back" => vec!["ext_back"],
            "ext_top" => vec!["ext_top"],
            _ => vec!["ext_bottom"],
        }
    }
}

/// Build a skeleton that approximates the mesh shape.
///
/// The mesh is measured along a body axis (Y for upright models, otherwise the
/// longest bounding-box side). Four core bones (`hips`, `spine`, `chest`,
/// `head`) run along the body centerline. Vertices outside the body core are
/// grouped by the direction they stick out, and each group gets a bone chain
/// from the nearest body bone to the farthest point of that extremity.
pub fn auto_bone(mesh: &crate::mesh::Mesh) -> Result<Skeleton, AutoBoneError> {
    let points: Vec<Vec3> = mesh.positions().collect();
    if points.is_empty() {
        return Err(AutoBoneError::EmptyMesh);
    }
    for (vertex, point) in points.iter().enumerate() {
        if !point.is_finite() {
            return Err(AutoBoneError::NonFinitePosition { vertex });
        }
    }
    let mut min = points[0];
    let mut max = points[0];
    for &point in &points[1..] {
        min = min.min(point);
        max = max.max(point);
    }
    let extent = max - min;
    let max_extent = extent.x.max(extent.y).max(extent.z);
    if max_extent <= EPSILON {
        return Err(AutoBoneError::Degenerate);
    }
    let center = (min + max) * 0.5;
    // Prefer Y when the model stands upright, even if outstretched arms are
    // slightly wider than the height.
    let axis = if extent.y > EPSILON && extent.y >= max_extent * 0.5 {
        Vec3::Y
    } else if extent.x >= extent.z {
        Vec3::X
    } else {
        Vec3::Z
    };
    let (perp1, perp2) = if axis == Vec3::X {
        (Vec3::Z, Vec3::Y)
    } else if axis == Vec3::Y {
        (Vec3::X, Vec3::Z)
    } else {
        (Vec3::X, Vec3::Y)
    };
    let center_axis = center.dot(axis);
    let centerline = |t: f32| center + axis * (t - center_axis);

    let mut ts = Vec::with_capacity(points.len());
    let mut radials = Vec::with_capacity(points.len());
    let mut perp_deltas = Vec::with_capacity(points.len());
    for &point in &points {
        let t = point.dot(axis);
        let delta = point - centerline(t);
        ts.push(t);
        radials.push(delta.length());
        perp_deltas.push((delta.dot(perp1), delta.dot(perp2)));
    }
    let mut sorted = radials.clone();
    sorted.sort_by(f32::total_cmp);
    let q1 = percentile_sorted(&sorted, 0.25);
    // A shape whose vertices all sit near the same radius (a cube, sphere or
    // capsule) is all body. Limbs that stick out past the core are grouped
    // below.
    let r_core = (q1 * 1.6).max(max_extent * 0.03);

    let mut t_lo = f32::INFINITY;
    let mut t_hi = f32::NEG_INFINITY;
    let mut core_count = 0usize;
    for (index, &radial) in radials.iter().enumerate() {
        if radial <= r_core {
            t_lo = t_lo.min(ts[index]);
            t_hi = t_hi.max(ts[index]);
            core_count += 1;
        }
    }
    if core_count == 0 {
        for &t in &ts {
            t_lo = t_lo.min(t);
            t_hi = t_hi.max(t);
        }
    }
    let axis_len = extent.dot(axis.abs());
    if t_hi - t_lo <= EPSILON || t_hi - t_lo < axis_len * 0.05 {
        t_lo = center_axis - axis_len * 0.5;
        t_hi = center_axis + axis_len * 0.5;
    }
    let body_span = t_hi - t_lo;
    if body_span <= MIN_BONE_LENGTH * 10.0 {
        return Err(AutoBoneError::Degenerate);
    }

    let mut skeleton = Skeleton::new();
    let fractions = [0.0, 0.3, 0.65, 0.85, 1.0];
    let names = [HIPS, SPINE, CHEST, HEAD];
    let mut body = Vec::with_capacity(names.len());
    let mut parent = None;
    for (slot, name) in names.iter().enumerate() {
        let head = centerline(t_lo + body_span * fractions[slot]);
        let tail = centerline(t_lo + body_span * fractions[slot + 1]);
        let index = skeleton.add_bone(name, parent, head, tail)?;
        body.push(index);
        parent = Some(index);
    }

    // Six direction groups: both ends of the body axis and four sideways
    // directions. A group with vertices beyond the body core becomes a bone
    // chain from the nearest body bone to the farthest vertex in the group.
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); 6];
    for (index, &radial) in radials.iter().enumerate() {
        if radial <= r_core {
            continue;
        }
        let t = ts[index];
        let group = if t > t_hi + body_span * 0.15 {
            0
        } else if t < t_lo - body_span * 0.15 {
            1
        } else {
            let (d1, d2) = perp_deltas[index];
            if d1.abs() >= d2.abs() {
                if d1 >= 0.0 { 2 } else { 3 }
            } else if d2 >= 0.0 {
                4
            } else {
                5
            }
        };
        groups[group].push(index);
    }

    let directions = [axis, -axis, perp1, -perp1, perp2, -perp2];
    for (group_index, members) in groups.iter().enumerate() {
        if members.is_empty() || skeleton.bone_count() + 2 > MAX_BONES {
            continue;
        }
        let direction = directions[group_index];
        let t_anchor = match group_index {
            0 => t_hi,
            1 => t_lo,
            _ => {
                let sum: f32 = members.iter().map(|&index| ts[index]).sum();
                (sum / members.len() as f32).clamp(t_lo, t_hi)
            }
        };
        let anchor = centerline(t_anchor);
        let tip_index = members
            .iter()
            .copied()
            .max_by(|&a, &b| {
                points[a]
                    .dot(direction)
                    .total_cmp(&points[b].dot(direction))
                    .then_with(|| b.cmp(&a))
            })
            .unwrap_or(members[0]);
        let tip = points[tip_index];
        let length = tip.distance(anchor);
        if length <= (max_extent * 0.015).max(MIN_BONE_LENGTH * 10.0) {
            continue;
        }
        let Some(body_parent) = closest_body_bone(&skeleton, anchor, &body) else {
            continue;
        };
        let segments = if length > body_span * 0.35 { 2 } else { 1 };
        let base = extremity_base(direction);
        let labels = extremity_names(&base, segments);
        let mut parent = Some(body_parent);
        let joint = skeleton.bone(body_parent).tail();
        for (segment, label) in labels.iter().enumerate() {
            let start = if segment == 0 {
                joint
            } else {
                anchor.lerp(tip, 0.5)
            };
            let end = if segments == 1 {
                tip
            } else if segment == 0 {
                anchor.lerp(tip, 0.5)
            } else {
                tip
            };
            if end.distance(start) <= MIN_BONE_LENGTH * 2.0 {
                break;
            }
            let name = unique_name(&skeleton, label);
            match skeleton.add_bone(&name, parent, start, end) {
                Ok(index) => parent = Some(index),
                Err(_) => break,
            }
        }
    }
    skeleton.validate()?;
    Ok(skeleton)
}

/// Build normalized skin weights from bone distances.
///
/// Every vertex takes the [`MAX_INFLUENCES`] nearest bone segments. Its weight
/// for each selected bone is `1 / (distance + 0.0001)^power`; the weights are
/// then normalized to sum to 1. A higher power keeps vertices tighter to their
/// nearest bone.
pub fn distance_weights(
    skeleton: &Skeleton,
    positions: impl IntoIterator<Item = Vec3>,
    power: f32,
) -> Result<SkinWeights, RigError> {
    skeleton.validate()?;
    if !power.is_finite() || !(MIN_DISTANCE_POWER..=MAX_DISTANCE_POWER).contains(&power) {
        return Err(RigError::DistancePower { power });
    }
    let points: Vec<Vec3> = positions.into_iter().collect();
    for (vertex, point) in points.iter().enumerate() {
        if !point.is_finite() {
            return Err(RigError::NonFinitePosition { vertex });
        }
    }
    let bone_count = skeleton.bone_count();
    if bone_count == 0 && !points.is_empty() {
        return Err(RigError::NoBones);
    }
    let mut weights = SkinWeights::new(points.len(), bone_count);
    if bone_count == 0 {
        return Ok(weights);
    }
    let segments: Vec<(Vec3, Vec3)> = skeleton
        .bones()
        .iter()
        .map(|bone| (bone.head(), bone.tail()))
        .collect();
    for (vertex, &point) in points.iter().enumerate() {
        let mut nearest: Vec<(usize, f32)> = segments
            .iter()
            .enumerate()
            .map(|(bone, &(head, tail))| (bone, segment_distance(point, head, tail)))
            .collect();
        nearest.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        nearest.truncate(MAX_INFLUENCES);
        let raw: Vec<f32> = nearest
            .iter()
            .map(|&(_, distance)| 1.0 / (distance + 1e-4).powf(power))
            .collect();
        let total: f32 = raw.iter().sum();
        if total <= 0.0 || !total.is_finite() {
            return Err(RigError::NonFinitePosition { vertex });
        }
        let influences: Vec<super::Influence> = nearest
            .iter()
            .zip(raw.iter())
            .filter_map(|(&(bone, _), &weight)| {
                let weight = weight / total;
                (weight > 0.0 && weight.is_finite()).then_some(super::Influence::new(bone, weight))
            })
            .collect();
        if influences.is_empty() {
            return Err(RigError::NonFinitePosition { vertex });
        }
        weights.set_weights(vertex, &influences)?;
    }
    Ok(weights)
}
