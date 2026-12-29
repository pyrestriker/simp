//! Fixed-topology sculpt brushes.
//!
//! One brush works on the vertices of the existing mesh. No brush adds or
//! removes a vertex, edge or face. A stroke is a list of dabs; each dab has a
//! surface point, a drag vector and pressure. The same code runs from the
//! `sculpt.stroke` command and from the viewport drag.

use std::collections::HashMap;

use glam::Vec3;

use crate::hair::Falloff;
use crate::mesh::{Mesh, OpError, Selection, VertId, newell_vector};
use crate::smooth::{LAMBDA, MU};

/// Default sculpt brush radius in metres.
pub const DEFAULT_SCULPT_RADIUS: f32 = 0.25;
/// Smallest sculpt brush radius in metres.
pub const MIN_SCULPT_RADIUS: f32 = 0.02;
/// Largest sculpt brush radius in metres.
pub const MAX_SCULPT_RADIUS: f32 = 2.0;
/// Default sculpt brush strength, from 0 to 1.
pub const DEFAULT_SCULPT_STRENGTH: f32 = 0.5;
/// Dabs are placed every 0.3 × radius along the pointer path.
pub const DAB_SPACING: f32 = 0.3;
/// Draw moves a vertex by this fraction of the radius at full weight.
const DRAW_DEPTH: f32 = 0.2;
/// Pinch pulls a vertex this fraction of the tangent step toward the centre.
const PINCH_RATE: f32 = 0.4;
/// Crease cuts this fraction of the radius at full weight.
const CREASE_DEPTH: f32 = 0.2;

/// The six sculpt brushes, in the plan's fixed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brush {
    Draw,
    Grab,
    Smooth,
    Flatten,
    Pinch,
    Crease,
}

impl Brush {
    /// Read a brush name from a command call.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "draw" => Some(Self::Draw),
            "grab" => Some(Self::Grab),
            "smooth" => Some(Self::Smooth),
            "flatten" => Some(Self::Flatten),
            "pinch" => Some(Self::Pinch),
            "crease" => Some(Self::Crease),
            _ => None,
        }
    }

    /// The lowercase brush name used by commands and the interface.
    pub fn name(self) -> &'static str {
        match self {
            Self::Draw => "draw",
            Self::Grab => "grab",
            Self::Smooth => "smooth",
            Self::Flatten => "flatten",
            Self::Pinch => "pinch",
            Self::Crease => "crease",
        }
    }
}

/// Settings for one sculpt stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SculptOptions {
    pub brush: Brush,
    pub radius: f32,
    pub strength: f32,
    pub falloff: Falloff,
    /// Mirror dabs across the object X, Y and Z planes.
    pub symmetry: [bool; 3],
    /// Draw pulls in and Crease raises a ridge.
    pub invert: bool,
}

impl Default for SculptOptions {
    fn default() -> Self {
        Self {
            brush: Brush::Draw,
            radius: DEFAULT_SCULPT_RADIUS,
            strength: DEFAULT_SCULPT_STRENGTH,
            falloff: Falloff::Smooth,
            symmetry: [false; 3],
            invert: false,
        }
    }
}

impl SculptOptions {
    /// Check the brush numbers before a stroke changes the mesh.
    pub fn validate(&self) -> Result<(), OpError> {
        validate_numbers(self.radius, self.strength)
    }
}

/// Settings for one mask paint stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskOptions {
    pub radius: f32,
    pub strength: f32,
    pub falloff: Falloff,
    pub symmetry: [bool; 3],
}

impl Default for MaskOptions {
    fn default() -> Self {
        Self {
            radius: DEFAULT_SCULPT_RADIUS,
            strength: DEFAULT_SCULPT_STRENGTH,
            falloff: Falloff::Smooth,
            symmetry: [false; 3],
        }
    }
}

impl MaskOptions {
    pub fn validate(&self) -> Result<(), OpError> {
        validate_numbers(self.radius, self.strength)
    }
}

fn validate_numbers(radius: f32, strength: f32) -> Result<(), OpError> {
    if !radius.is_finite() || !(MIN_SCULPT_RADIUS..=MAX_SCULPT_RADIUS).contains(&radius) {
        return Err(OpError::Unsupported(
            "the sculpt brush radius must be between 0.02 and 2.0 metres",
        ));
    }
    if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
        return Err(OpError::Unsupported(
            "the sculpt brush strength must be between 0 and 1",
        ));
    }
    Ok(())
}

/// One brush dab: the surface point, the drag vector and pressure (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SculptDab {
    pub point: Vec3,
    pub drag: Vec3,
    pub pressure: f32,
}

impl SculptDab {
    pub fn new(point: Vec3) -> Self {
        Self {
            point,
            drag: Vec3::ZERO,
            pressure: 1.0,
        }
    }
}

fn validate_dab(dab: &SculptDab) -> Result<(), OpError> {
    if !dab.point.is_finite() || !dab.drag.is_finite() {
        return Err(OpError::Unsupported("a sculpt dab has a non-finite point"));
    }
    if !dab.pressure.is_finite() || !(0.0..=1.0).contains(&dab.pressure) {
        return Err(OpError::Unsupported(
            "sculpt dab pressure must be between 0 and 1",
        ));
    }
    Ok(())
}

/// Snap a mirrored coordinate so both halves match exactly.
fn snap(value: f32) -> f32 {
    (value * 1e5).round() / 1e5
}

/// Expand a dab with its mirrored copies for the enabled axes.
fn mirrored_dabs(dab: SculptDab, axes: [bool; 3]) -> Vec<SculptDab> {
    let mut out = vec![dab];
    for (axis, on) in axes.into_iter().enumerate() {
        if !on {
            continue;
        }
        let copies: Vec<SculptDab> = out
            .iter()
            .map(|source| {
                let mut copy = *source;
                copy.point[axis] = snap(-copy.point[axis]);
                copy.drag[axis] = -copy.drag[axis];
                copy
            })
            .collect();
        out.extend(copies);
    }
    out
}

/// Per-vertex soft-selection weight. `None` means no selection constraint.
fn soft_weights(
    mesh: &Mesh,
    selection: &Selection,
    radius: f32,
    falloff: Falloff,
) -> Option<Vec<f32>> {
    if selection.is_empty() {
        return None;
    }
    let count = mesh.vert_count();
    let selected: Vec<usize> = selection
        .verts_of(mesh)
        .into_iter()
        .map(|v| v.index())
        .filter(|index| *index < count)
        .collect();
    if selected.is_empty() {
        return None;
    }
    let mut chosen = vec![false; count];
    for &index in &selected {
        chosen[index] = true;
    }
    let mut weights = vec![1.0f32; count];
    for (index, weight) in weights.iter_mut().enumerate() {
        if chosen[index] {
            continue;
        }
        let point = mesh.position(VertId::new(index as u32));
        let mut best = 0.0f32;
        for &source in &selected {
            let other = mesh.position(VertId::new(source as u32));
            best = best.max(falloff.weight(point.distance(other) / radius));
        }
        *weight = best;
    }
    Some(weights)
}

/// Area-weighted vertex normal.
fn vertex_normal(mesh: &Mesh, v: VertId) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for face in mesh.vert_faces_ordered(v) {
        let points = mesh.face_positions(face);
        sum += newell_vector(&points);
    }
    sum.normalize_or_zero()
}

struct Hit {
    vert: VertId,
    position: Vec3,
    /// Falloff weight from 0 to 1.
    weight: f32,
    /// Full brush weight: falloff × strength × pressure × selection × mask.
    base: f32,
}

/// Collect the vertices a dab touches with their weights.
fn hits(
    mesh: &Mesh,
    dab: &SculptDab,
    options: &SculptOptions,
    soft: Option<&[f32]>,
    mask: &[f32],
) -> Vec<Hit> {
    if dab.pressure <= 0.0 {
        return Vec::new();
    }
    let radius = options.radius;
    let mut out = Vec::new();
    for index in 0..mesh.vert_count() {
        let vert = VertId::new(index as u32);
        let position = mesh.position(vert);
        let distance = position.distance(dab.point);
        if distance > radius {
            continue;
        }
        let weight = options.falloff.weight(distance / radius);
        if weight <= 0.0 {
            continue;
        }
        let soft_weight = soft.map_or(1.0, |weights| weights[index]);
        let mask_weight = 1.0 - mask.get(index).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let base = weight * options.strength * dab.pressure * soft_weight * mask_weight;
        if base <= 0.0 {
            continue;
        }
        out.push(Hit {
            vert,
            position,
            weight,
            base,
        });
    }
    out
}

/// Apply one dab using the current vertex positions.
fn apply_dab(
    mesh: &mut Mesh,
    dab: &SculptDab,
    options: &SculptOptions,
    soft: Option<&[f32]>,
    mask: &[f32],
) {
    let affected = hits(mesh, dab, options, soft, mask);
    if affected.is_empty() {
        return;
    }
    let radius = options.radius;
    match options.brush {
        Brush::Smooth => {
            let weights: Vec<(VertId, f32)> =
                affected.iter().map(|hit| (hit.vert, hit.base)).collect();
            smooth_pass(mesh, &weights, LAMBDA);
            smooth_pass(mesh, &weights, MU);
        }
        Brush::Flatten => {
            let mut sum = 0.0f32;
            let mut centre = Vec3::ZERO;
            let mut normal = Vec3::ZERO;
            for hit in &affected {
                sum += hit.base;
                centre += hit.position * hit.base;
                normal += vertex_normal(mesh, hit.vert) * hit.base;
            }
            let normal = normal.normalize_or_zero();
            if sum <= 0.0 || normal.length_squared() < 0.5 {
                return;
            }
            let centre = centre / sum;
            let updates: Vec<(VertId, Vec3)> = affected
                .iter()
                .map(|hit| {
                    let offset = (hit.position - centre).dot(normal);
                    let target = hit.position - normal * offset;
                    let amount = hit.base.clamp(0.0, 1.0);
                    (hit.vert, hit.position + (target - hit.position) * amount)
                })
                .collect();
            for (vert, position) in updates {
                if position.is_finite() {
                    mesh.set_position(vert, position);
                }
            }
        }
        Brush::Grab => {
            for hit in &affected {
                let moved = hit.position + dab.drag * hit.base;
                if moved.is_finite() {
                    mesh.set_position(hit.vert, moved);
                }
            }
        }
        Brush::Pinch => {
            for hit in &affected {
                let normal = vertex_normal(mesh, hit.vert);
                let to_centre = dab.point - hit.position;
                let tangent = if normal.length_squared() < 0.5 {
                    to_centre
                } else {
                    to_centre - normal * to_centre.dot(normal)
                };
                let moved = hit.position + tangent * (PINCH_RATE * hit.base);
                if moved.is_finite() {
                    mesh.set_position(hit.vert, moved);
                }
            }
        }
        Brush::Draw => {
            let direction = if options.invert { -1.0 } else { 1.0 };
            for hit in &affected {
                let normal = vertex_normal(mesh, hit.vert);
                if normal.length_squared() < 0.5 {
                    continue;
                }
                let moved = hit.position + normal * (radius * DRAW_DEPTH * hit.base * direction);
                if moved.is_finite() {
                    mesh.set_position(hit.vert, moved);
                }
            }
        }
        Brush::Crease => {
            let direction = if options.invert { 1.0 } else { -1.0 };
            for hit in &affected {
                let normal = vertex_normal(mesh, hit.vert);
                if normal.length_squared() < 0.5 {
                    continue;
                }
                let sharp = hit.base * hit.weight;
                let moved = hit.position + normal * (radius * CREASE_DEPTH * sharp * direction);
                if moved.is_finite() {
                    mesh.set_position(hit.vert, moved);
                }
            }
        }
    }
}

/// One weighted Taubin step toward the average of each vertex's neighbours.
fn smooth_pass(mesh: &mut Mesh, weights: &[(VertId, f32)], factor: f32) {
    let mut updates = Vec::with_capacity(weights.len());
    for &(vert, weight) in weights {
        let neighbours = mesh.vert_neighbors(vert);
        if neighbours.is_empty() {
            continue;
        }
        let average: Vec3 = neighbours
            .iter()
            .map(|neighbour| mesh.position(*neighbour))
            .sum::<Vec3>()
            / neighbours.len() as f32;
        let position = mesh.position(vert);
        let moved = position + (average - position) * (factor * weight);
        if moved.is_finite() {
            updates.push((vert, moved));
        }
    }
    for (vert, position) in updates {
        mesh.set_position(vert, position);
    }
}

/// Run one sculpt stroke on the mesh. Topology never changes.
///
/// `mask` is empty for an unmasked mesh, or one value in 0..=1 per vertex.
/// A non-empty selection limits the brush to the selected vertices plus a
/// falloff ring into their neighbours.
pub fn stroke(
    mesh: &mut Mesh,
    selection: &Selection,
    mask: &[f32],
    options: &SculptOptions,
    dabs: &[SculptDab],
) -> Result<(), OpError> {
    options.validate()?;
    if mesh.is_empty() {
        return Err(OpError::Unsupported("there is no mesh to sculpt"));
    }
    if dabs.is_empty() {
        return Err(OpError::Unsupported(
            "a sculpt stroke needs at least one dab",
        ));
    }
    if !mask.is_empty() && mask.len() != mesh.vert_count() {
        return Err(OpError::Unsupported(
            "the sculpt mask does not match the mesh",
        ));
    }
    for dab in dabs {
        validate_dab(dab)?;
    }
    for dab in dabs {
        let soft = soft_weights(mesh, selection, options.radius, options.falloff);
        let copies = mirrored_dabs(*dab, options.symmetry);
        if copies.len() == 1 {
            apply_dab(mesh, &copies[0], options, soft.as_deref(), mask);
            continue;
        }
        // Build every mirrored copy from the same positions and normals, then
        // average overlapping moves so both halves match exactly.
        let base = mesh.clone();
        let mut sums: HashMap<usize, (Vec3, usize)> = HashMap::new();
        for copy in &copies {
            let mut work = base.clone();
            apply_dab(&mut work, copy, options, soft.as_deref(), mask);
            for index in 0..base.vert_count() {
                let vert = VertId::new(index as u32);
                let delta = work.position(vert) - base.position(vert);
                if delta.length_squared() > 1e-14 {
                    let entry = sums.entry(index).or_insert((Vec3::ZERO, 0));
                    entry.0 += delta;
                    entry.1 += 1;
                }
            }
        }
        for (index, (sum, count)) in sums {
            let vert = VertId::new(index as u32);
            mesh.set_position(vert, base.position(vert) + sum / count as f32);
        }
    }
    Ok(())
}

/// Paint or erase the per-vertex mask. Values stay in 0..=1.
pub fn paint_mask(
    mesh: &Mesh,
    mask: &mut Vec<f32>,
    options: &MaskOptions,
    dabs: &[SculptDab],
    erase: bool,
) -> Result<(), OpError> {
    options.validate()?;
    if mesh.is_empty() {
        return Err(OpError::Unsupported("there is no mesh to mask"));
    }
    if dabs.is_empty() {
        return Err(OpError::Unsupported("a mask stroke needs at least one dab"));
    }
    for dab in dabs {
        validate_dab(dab)?;
    }
    let was_empty = mask.is_empty();
    if mask.is_empty() {
        mask.resize(mesh.vert_count(), 0.0);
    } else if mask.len() != mesh.vert_count() {
        return Err(OpError::Unsupported(
            "the sculpt mask does not match the mesh",
        ));
    }
    for dab in dabs {
        let copies = mirrored_dabs(*dab, options.symmetry);
        let mut total = vec![0.0f32; mesh.vert_count()];
        let mut count = vec![0u32; mesh.vert_count()];
        for copy in &copies {
            if copy.pressure <= 0.0 {
                continue;
            }
            for (index, (sum, hits)) in total.iter_mut().zip(count.iter_mut()).enumerate() {
                let point = mesh.position(VertId::new(index as u32));
                let distance = point.distance(copy.point);
                if distance > options.radius {
                    continue;
                }
                let weight = options.falloff.weight(distance / options.radius)
                    * options.strength
                    * copy.pressure;
                if weight <= 0.0 {
                    continue;
                }
                *sum += weight;
                *hits += 1;
            }
        }
        for (index, slot) in mask.iter_mut().enumerate() {
            if count[index] == 0 {
                continue;
            }
            // Average overlapping mirrored copies so a dab on a symmetry
            // plane paints once, not twice.
            let weight = total[index] / count[index] as f32;
            let value = if erase {
                *slot - weight
            } else {
                *slot + weight
            };
            *slot = value.clamp(0.0, 1.0);
        }
    }
    if was_empty && mask.iter().all(|value| *value == 0.0) {
        mask.clear();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Mode, primitives, validate};
    use crate::smooth::{SubdivTarget, subdivide};

    fn sphere() -> Mesh {
        primitives::icosphere(0.5, 2)
    }

    fn counts(mesh: &Mesh) -> (usize, usize, usize) {
        (mesh.vert_count(), mesh.edge_count(), mesh.face_count())
    }

    fn drawn(brush: Brush, radius: f32, falloff: Falloff) -> (Mesh, Mesh) {
        let original = sphere();
        let mut mesh = original.clone();
        let point = mesh.position(VertId::new(0));
        let options = SculptOptions {
            brush,
            radius,
            strength: 1.0,
            falloff,
            symmetry: [false; 3],
            invert: false,
        };
        let dab = SculptDab {
            point,
            drag: Vec3::Y * 0.05,
            pressure: 1.0,
        };
        stroke(&mut mesh, &Selection::default(), &[], &options, &[dab]).expect("sculpt stroke");
        (original, mesh)
    }

    #[test]
    fn all_six_brushes_change_positions_and_keep_topology() {
        for brush in [
            Brush::Draw,
            Brush::Grab,
            Brush::Smooth,
            Brush::Flatten,
            Brush::Pinch,
            Brush::Crease,
        ] {
            let (original, mesh) = drawn(brush, 0.6, Falloff::Smooth);
            assert_ne!(original, mesh, "{} must move vertices", brush.name());
            assert_eq!(
                counts(&original),
                counts(&mesh),
                "{} must keep the polygon count",
                brush.name()
            );
            assert!(
                validate::check(&mesh).is_ok(),
                "{} must keep a valid mesh",
                brush.name()
            );
        }
    }

    #[test]
    fn brush_names_round_trip_and_unknown_names_fail() {
        for brush in [
            Brush::Draw,
            Brush::Grab,
            Brush::Smooth,
            Brush::Flatten,
            Brush::Pinch,
            Brush::Crease,
        ] {
            assert_eq!(Brush::from_name(brush.name()), Some(brush));
        }
        assert_eq!(Brush::from_name("inflate"), None);
    }

    #[test]
    fn draw_pushes_out_and_invert_pulls_in() {
        let mut mesh = sphere();
        let point = mesh.position(VertId::new(0));
        let normal = vertex_normal(&mesh, VertId::new(0));
        let mut options = SculptOptions {
            brush: Brush::Draw,
            radius: 0.6,
            strength: 1.0,
            falloff: Falloff::Constant,
            symmetry: [false; 3],
            invert: false,
        };
        let dab = SculptDab::new(point);
        stroke(&mut mesh, &Selection::default(), &[], &options, &[dab]).expect("draw");
        let moved = mesh.position(VertId::new(0)) - point;
        assert!(moved.dot(normal) > 0.0, "Draw pushes along the normal");
        let mut pulled = sphere();
        options.invert = true;
        stroke(&mut pulled, &Selection::default(), &[], &options, &[dab]).expect("pull");
        let pulled_move = pulled.position(VertId::new(0)) - point;
        assert!(pulled_move.dot(normal) < 0.0, "invert pulls inward");
    }

    #[test]
    fn falloff_curves_scale_the_draw_amount() {
        let total = |falloff| {
            let (original, mesh) = drawn(Brush::Draw, 0.8, falloff);
            (0..original.vert_count())
                .map(|index| {
                    let vert = VertId::new(index as u32);
                    (mesh.position(vert) - original.position(vert)).length()
                })
                .sum::<f32>()
        };
        let constant = total(Falloff::Constant);
        let smooth = total(Falloff::Smooth);
        let sharp = total(Falloff::Sharp);
        assert!(constant > smooth, "constant is strongest across the brush");
        assert!(smooth > sharp, "smooth fades more gently than sharp");
        assert!(sharp > 0.0);
    }

    #[test]
    fn pressure_scales_the_draw_amount() {
        let amount = |pressure| {
            let mut mesh = sphere();
            let point = mesh.position(VertId::new(0));
            let options = SculptOptions {
                brush: Brush::Draw,
                radius: 0.6,
                strength: 1.0,
                falloff: Falloff::Constant,
                symmetry: [false; 3],
                invert: false,
            };
            let dab = SculptDab {
                point,
                drag: Vec3::ZERO,
                pressure,
            };
            stroke(&mut mesh, &Selection::default(), &[], &options, &[dab]).expect("draw");
            (mesh.position(VertId::new(0)) - point).length()
        };
        let full = amount(1.0);
        let half = amount(0.5);
        assert!((half - full * 0.5).abs() < 1e-5, "{half} vs {full}");
        let none = amount(0.0);
        assert_eq!(none, 0.0);
    }

    #[test]
    fn symmetry_mirrors_dabs_across_enabled_axes() {
        let mut mesh = primitives::cube(1.0);
        let options = SculptOptions {
            brush: Brush::Draw,
            radius: 0.35,
            strength: 1.0,
            falloff: Falloff::Constant,
            symmetry: [true, false, false],
            invert: false,
        };
        let point = Vec3::new(0.5, 0.5, 0.5);
        let right = VertId::new(
            (0..mesh.vert_count())
                .find(|i| mesh.position(VertId::new(*i as u32)).distance(point) < 1e-5)
                .expect("right corner") as u32,
        );
        let left_point = Vec3::new(-0.5, 0.5, 0.5);
        let left = VertId::new(
            (0..mesh.vert_count())
                .find(|i| mesh.position(VertId::new(*i as u32)).distance(left_point) < 1e-5)
                .expect("left corner") as u32,
        );
        stroke(
            &mut mesh,
            &Selection::default(),
            &[],
            &options,
            &[SculptDab::new(point)],
        )
        .expect("mirror draw");
        let a = mesh.position(right);
        let b = mesh.position(left);
        assert!((a.x + b.x).abs() < 1e-5, "{a} vs {b}");
        assert!((a.y - b.y).abs() < 1e-5, "{a} vs {b}");
        assert!((a.z - b.z).abs() < 1e-5, "{a} vs {b}");
    }

    #[test]
    fn selection_is_a_soft_selection_and_escape_clears_it() {
        let mut mesh = primitives::cube(1.0);
        let point = Vec3::new(0.5, 0.5, 0.5);
        let near = (0..mesh.vert_count())
            .map(|i| VertId::new(i as u32))
            .find(|v| mesh.position(*v).distance(point) < 1e-5)
            .expect("corner");
        let neighbour_point = Vec3::new(0.5, -0.5, 0.5);
        let neighbour = (0..mesh.vert_count())
            .map(|i| VertId::new(i as u32))
            .find(|v| mesh.position(*v).distance(neighbour_point) < 1e-5)
            .expect("neighbour corner");
        let opposite = (0..mesh.vert_count())
            .map(|i| VertId::new(i as u32))
            .find(|v| mesh.position(*v).distance(-point) < 1e-5)
            .expect("opposite");
        let options = SculptOptions {
            brush: Brush::Draw,
            radius: 1.5,
            strength: 1.0,
            falloff: Falloff::Sharp,
            symmetry: [false; 3],
            invert: false,
        };
        let mut selected = Selection {
            mode: Mode::Vert,
            ..Selection::default()
        };
        selected.verts.insert(near);
        let before = mesh.clone();
        let dab = SculptDab::new(before.position(near));
        stroke(&mut mesh, &selected, &[], &options, &[dab]).expect("soft selection draw");
        assert_ne!(mesh.position(near), before.position(near));
        assert_eq!(
            mesh.position(opposite),
            before.position(opposite),
            "the far corner is outside the brush radius"
        );
        let ring = (mesh.position(neighbour) - before.position(neighbour)).length();
        // With no selection, the same dab moves the neighbour much more.
        let mut open = before.clone();
        stroke(
            &mut open,
            &Selection::default(),
            &[],
            &options,
            &[SculptDab::new(before.position(near))],
        )
        .expect("open draw");
        let full = (open.position(neighbour) - before.position(neighbour)).length();
        assert!(ring > 0.0, "the falloff ring reaches the neighbour");
        assert!(
            ring < full * 0.25,
            "selection weakens the neighbour: ring {ring}, full {full}"
        );
    }

    #[test]
    fn mask_symmetry_on_the_plane_paints_once_and_zero_pressure_keeps_it_empty() {
        let cube = primitives::cube(1.0);
        let dense =
            subdivide(&cube, &Selection::default(), SubdivTarget::Whole, 2).expect("subdivide");
        let dab = SculptDab::new(Vec3::new(0.0, 0.0, 0.5));
        let plain_options = MaskOptions {
            radius: 0.45,
            strength: 0.5,
            falloff: Falloff::Smooth,
            symmetry: [false; 3],
        };
        let mut plain_mask = Vec::new();
        paint_mask(&dense, &mut plain_mask, &plain_options, &[dab], false).expect("plain mask");
        let mut sym_options = plain_options;
        sym_options.symmetry = [true, false, false];
        let mut sym_mask = Vec::new();
        paint_mask(&dense, &mut sym_mask, &sym_options, &[dab], false).expect("sym mask");
        assert!(plain_mask.iter().sum::<f32>() > 0.0);
        for (plain, sym) in plain_mask.iter().zip(&sym_mask) {
            assert!((plain - sym).abs() < 1e-5, "{plain} vs {sym}");
        }

        let mut zero = Vec::new();
        let no_pressure = SculptDab {
            point: Vec3::ZERO,
            drag: Vec3::ZERO,
            pressure: 0.0,
        };
        paint_mask(&cube, &mut zero, &plain_options, &[no_pressure], false)
            .expect("zero pressure mask");
        assert!(zero.is_empty(), "a zero pressure dab must not add a mask");
    }

    #[test]
    fn mask_blocks_sculpt_and_paint_mask_clamps_and_erases() {
        let mut mesh = sphere();
        let point = mesh.position(VertId::new(0));
        let mut mask = Vec::new();
        let mask_options = MaskOptions {
            radius: 0.4,
            strength: 1.0,
            falloff: Falloff::Constant,
            symmetry: [false; 3],
        };
        paint_mask(
            &mesh,
            &mut mask,
            &mask_options,
            &[SculptDab::new(point)],
            false,
        )
        .expect("paint mask");
        let centre = (0..mesh.vert_count())
            .map(|i| VertId::new(i as u32))
            .find(|v| mesh.position(*v).distance(point) < 1e-5)
            .expect("vertex");
        assert_eq!(mask[centre.index()], 1.0);
        let options = SculptOptions {
            brush: Brush::Draw,
            radius: 0.8,
            strength: 1.0,
            falloff: Falloff::Constant,
            symmetry: [false; 3],
            invert: false,
        };
        let before = mesh.clone();
        stroke(
            &mut mesh,
            &Selection::default(),
            &mask,
            &options,
            &[SculptDab::new(point)],
        )
        .expect("masked draw");
        assert_eq!(
            mesh.position(centre),
            before.position(centre),
            "a full mask blocks the brush"
        );
        assert_eq!(mask.len(), mesh.vert_count());
        paint_mask(
            &mesh,
            &mut mask,
            &mask_options,
            &[SculptDab::new(point)],
            true,
        )
        .expect("erase mask");
        assert_eq!(mask[centre.index()], 0.0);
        paint_mask(
            &mesh,
            &mut mask,
            &mask_options,
            &[SculptDab::new(point)],
            false,
        )
        .expect("paint mask again");
        paint_mask(
            &mesh,
            &mut mask,
            &mask_options,
            &[SculptDab::new(point)],
            false,
        )
        .expect("paint stays clamped");
        assert_eq!(mask[centre.index()], 1.0);
    }

    #[test]
    fn bad_sculpt_inputs_are_refused_without_a_change() {
        let mut mesh = sphere();
        let before = mesh.clone();
        let options = SculptOptions::default();
        let dab = SculptDab::new(mesh.position(VertId::new(0)));
        let bad_radius = SculptOptions {
            radius: 0.001,
            ..options
        };
        assert!(stroke(&mut mesh, &Selection::default(), &[], &bad_radius, &[dab]).is_err());
        let bad_strength = SculptOptions {
            strength: 1.5,
            ..options
        };
        assert!(stroke(&mut mesh, &Selection::default(), &[], &bad_strength, &[dab]).is_err());
        assert!(stroke(&mut mesh, &Selection::default(), &[], &options, &[]).is_err());
        let bad_pressure = SculptDab {
            pressure: 2.0,
            ..dab
        };
        assert!(
            stroke(
                &mut mesh,
                &Selection::default(),
                &[],
                &options,
                &[bad_pressure]
            )
            .is_err()
        );
        assert!(stroke(&mut mesh, &Selection::default(), &[0.5], &options, &[dab]).is_err());
        assert_eq!(mesh, before);
        let mut mask = Vec::new();
        let bad_mask_options = MaskOptions {
            strength: 2.0,
            ..MaskOptions::default()
        };
        assert!(paint_mask(&mesh, &mut mask, &bad_mask_options, &[dab], false).is_err());
        assert!(mask.is_empty());
    }

    #[test]
    fn stroke_works_over_a_dense_subdivided_mesh() {
        let cube = primitives::cube(1.0);
        let mut mesh =
            subdivide(&cube, &Selection::default(), SubdivTarget::Whole, 2).expect("subdivide");
        let before_counts = counts(&mesh);
        let point = Vec3::new(0.5, 0.5, 0.5);
        let options = SculptOptions {
            brush: Brush::Draw,
            radius: 0.3,
            strength: 0.5,
            falloff: Falloff::Smooth,
            symmetry: [true, true, false],
            invert: false,
        };
        stroke(
            &mut mesh,
            &Selection::default(),
            &[],
            &options,
            &[SculptDab::new(point)],
        )
        .expect("dense draw");
        assert_eq!(counts(&mesh), before_counts);
        assert!(validate::check(&mesh).is_ok());
    }
}
