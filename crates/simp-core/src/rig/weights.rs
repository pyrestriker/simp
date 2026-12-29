//! Skin weights: up to four normalized bone influences per mesh vertex, plus
//! the weight-paint brush.

use glam::Vec3;

use super::{MAX_INFLUENCES, Rig, RigError, WEIGHT_SUM_TOLERANCE};

/// One bone's influence on one vertex. Only weights above zero are stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Influence {
    pub bone: usize,
    pub weight: f32,
}

impl Influence {
    pub const ZERO: Self = Self {
        bone: 0,
        weight: 0.0,
    };

    pub fn new(bone: usize, weight: f32) -> Self {
        Self { bone, weight }
    }
}

/// Stored influences of one vertex, kept in descending weight order.
#[derive(Clone, Copy, Debug, PartialEq)]
struct VertexWeights {
    influences: [Influence; MAX_INFLUENCES],
    count: u8,
}

impl Default for VertexWeights {
    fn default() -> Self {
        Self {
            influences: [Influence::ZERO; MAX_INFLUENCES],
            count: 0,
        }
    }
}

impl VertexWeights {
    fn as_slice(&self) -> &[Influence] {
        &self.influences[..self.count as usize]
    }
}

/// Bone weights for every vertex of a mesh. A weighted vertex has 1 to
/// [`MAX_INFLUENCES`] influences that sum to 1 within
/// [`WEIGHT_SUM_TOLERANCE`]. A new `SkinWeights` starts with every vertex
/// unweighted; `validate` reports those vertices until weights are assigned.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinWeights {
    bone_count: usize,
    vertices: Vec<VertexWeights>,
}

impl SkinWeights {
    /// Weight slots for `vertex_count` vertices and a skeleton of `bone_count`
    /// bones. All vertices start with no influences.
    pub fn new(vertex_count: usize, bone_count: usize) -> Self {
        Self {
            bone_count,
            vertices: vec![VertexWeights::default(); vertex_count],
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn bone_count(&self) -> usize {
        self.bone_count
    }

    /// Stored influences of a vertex in descending weight order.
    ///
    /// Panics if `vertex` is out of range, like indexing a slice. Use
    /// [`Self::vertex_count`] to check the valid range.
    pub fn weights(&self, vertex: usize) -> &[Influence] {
        self.vertices[vertex].as_slice()
    }

    /// Weight of one bone on one vertex, or 0 when the bone has no influence.
    ///
    /// Panics if `vertex` is out of range, like [`Self::weights`].
    pub fn weight_for(&self, vertex: usize, bone: usize) -> f32 {
        self.weights(vertex)
            .iter()
            .find(|influence| influence.bone == bone)
            .map_or(0.0, |influence| influence.weight)
    }

    /// Append one vertex with normalized `influences` and return its index.
    /// A refused or invalid influence list leaves the vertex count unchanged.
    pub fn push_vertex(&mut self, influences: &[Influence]) -> Result<usize, WeightError> {
        let vertex = self.vertices.len();
        self.vertices.push(VertexWeights::default());
        if let Err(error) = self.set_weights(vertex, influences) {
            self.vertices.pop();
            return Err(error);
        }
        Ok(vertex)
    }

    /// Change how many bones the weights may reference. Shrinking is refused
    /// while any vertex still uses a bone at or past the new count.
    pub fn set_bone_count(&mut self, bone_count: usize) -> Result<(), WeightError> {
        if bone_count < self.bone_count {
            for (vertex, weights) in self.vertices.iter().enumerate() {
                for influence in weights.as_slice() {
                    if influence.bone >= bone_count {
                        return Err(WeightError::UnknownBone {
                            vertex,
                            bone: influence.bone,
                        });
                    }
                }
            }
        }
        self.bone_count = bone_count;
        Ok(())
    }

    /// Remove one bone from every vertex's influence list and shift higher bone
    /// indices down by one. Vertices that lose every influence receive
    /// `fallback` with weight 1 when it is given; otherwise they stay empty.
    pub(crate) fn remove_bone(
        &mut self,
        bone: usize,
        fallback: Option<usize>,
    ) -> Result<(), WeightError> {
        if bone >= self.bone_count {
            return Err(WeightError::UnknownBone { vertex: 0, bone });
        }
        let new_count = self.bone_count - 1;
        for vertex in 0..self.vertices.len() {
            let old = self.vertices[vertex].as_slice().to_vec();
            let mut next: Vec<Influence> = old
                .into_iter()
                .filter(|influence| influence.bone != bone)
                .map(|mut influence| {
                    if influence.bone > bone {
                        influence.bone -= 1;
                    }
                    influence
                })
                .collect();
            if next.is_empty() {
                if let Some(fallback) = fallback {
                    next.push(Influence::new(
                        fallback.min(new_count.saturating_sub(1)),
                        1.0,
                    ));
                }
            } else {
                let sum: f32 = next.iter().map(|influence| influence.weight).sum();
                if sum > 0.0 {
                    for influence in &mut next {
                        influence.weight /= sum;
                    }
                } else {
                    next.clear();
                    if let Some(fallback) = fallback {
                        next.push(Influence::new(
                            fallback.min(new_count.saturating_sub(1)),
                            1.0,
                        ));
                    }
                }
            }
            self.store(vertex, next);
        }
        self.bone_count = new_count;
        Ok(())
    }

    /// Set all influences of one vertex. Entries with zero weight are ignored;
    /// positive weights are normalized so the vertex sums to 1. The stored
    /// list is sorted by descending weight, then by bone index.
    pub fn set_weights(
        &mut self,
        vertex: usize,
        influences: &[Influence],
    ) -> Result<(), WeightError> {
        self.check_vertex(vertex)?;
        if influences.len() > MAX_INFLUENCES {
            return Err(WeightError::TooManyInfluences {
                vertex,
                count: influences.len(),
            });
        }
        let mut positive = Vec::with_capacity(influences.len());
        let mut total = 0.0f32;
        for (index, influence) in influences.iter().enumerate() {
            if !influence.weight.is_finite() {
                return Err(WeightError::NonFiniteWeight { vertex });
            }
            if influence.weight < 0.0 {
                return Err(WeightError::NegativeWeight { vertex });
            }
            if influence.bone >= self.bone_count {
                return Err(WeightError::UnknownBone {
                    vertex,
                    bone: influence.bone,
                });
            }
            if influences[..index]
                .iter()
                .any(|other| other.bone == influence.bone)
            {
                return Err(WeightError::DuplicateBone {
                    vertex,
                    bone: influence.bone,
                });
            }
            if influence.weight > 0.0 {
                positive.push(*influence);
                total += influence.weight;
            }
        }
        if positive.is_empty() {
            return Err(WeightError::NoWeight { vertex });
        }
        if !total.is_finite() {
            return Err(WeightError::NonFiniteWeight { vertex });
        }
        // Divide by the sum directly instead of multiplying by `1 / total`:
        // for tiny positive weights the reciprocal overflows to infinity.
        for influence in &mut positive {
            influence.weight /= total;
            if !influence.weight.is_finite() {
                return Err(WeightError::NonFiniteWeight { vertex });
            }
        }
        self.store(vertex, positive);
        Ok(())
    }

    /// Paint one bone's weight on one vertex, keeping the vertex normalized.
    ///
    /// `weight` is the target share for `bone` in 0..=1. Other influences are
    /// scaled together so they share `1 - weight`; a weight of 1 drops the
    /// other bones, and a weight of 0 drops this bone. When no other influence
    /// exists, a positive weight becomes 1. Adding a fifth bone with a partial
    /// weight is refused.
    pub fn set_bone_weight(
        &mut self,
        vertex: usize,
        bone: usize,
        weight: f32,
    ) -> Result<(), WeightError> {
        self.check_vertex(vertex)?;
        if bone >= self.bone_count {
            return Err(WeightError::UnknownBone { vertex, bone });
        }
        if !weight.is_finite() {
            return Err(WeightError::NonFiniteWeight { vertex });
        }
        if !(0.0..=1.0).contains(&weight) {
            return Err(WeightError::WeightOutOfRange { vertex, weight });
        }
        let current: Vec<Influence> = self.weights(vertex).to_vec();
        let had_bone = current.iter().any(|influence| influence.bone == bone);
        if weight == 0.0 && !had_bone {
            return Ok(());
        }
        let others: Vec<Influence> = current
            .into_iter()
            .filter(|influence| influence.bone != bone)
            .collect();
        if weight > 0.0 && weight < 1.0 && !had_bone && others.len() >= MAX_INFLUENCES {
            return Err(WeightError::TooManyInfluences {
                vertex,
                count: others.len() + 1,
            });
        }
        let other_sum: f32 = others.iter().map(|influence| influence.weight).sum();
        let mut next = Vec::with_capacity(MAX_INFLUENCES);
        if weight == 0.0 {
            if others.is_empty() {
                return Err(WeightError::NoWeight { vertex });
            }
            if other_sum <= 0.0 || !other_sum.is_finite() {
                return Err(WeightError::NoWeight { vertex });
            }
            let scale = 1.0 / other_sum;
            for mut influence in others {
                influence.weight *= scale;
                next.push(influence);
            }
        } else if weight >= 1.0 || others.is_empty() || other_sum <= 0.0 {
            next.push(Influence::new(bone, 1.0));
        } else {
            next.push(Influence::new(bone, weight));
            let scale = (1.0 - weight) / other_sum;
            for mut influence in others {
                influence.weight *= scale;
                if influence.weight > 0.0 {
                    next.push(influence);
                }
            }
        }
        self.store(vertex, next);
        Ok(())
    }

    /// Check every vertex for an empty influence list, out-of-range bones,
    /// duplicates, bad weights and a sum that is off by more than
    /// [`WEIGHT_SUM_TOLERANCE`].
    pub fn validate(&self) -> Result<(), WeightError> {
        for (vertex, weights) in self.vertices.iter().enumerate() {
            let count = weights.count as usize;
            if count > MAX_INFLUENCES {
                return Err(WeightError::TooManyInfluences { vertex, count });
            }
            let influences = weights.as_slice();
            if influences.is_empty() {
                return Err(WeightError::NoWeight { vertex });
            }
            let mut sum = 0.0f32;
            for (index, influence) in influences.iter().enumerate() {
                if !influence.weight.is_finite() {
                    return Err(WeightError::NonFiniteWeight { vertex });
                }
                if influence.weight < 0.0 {
                    return Err(WeightError::NegativeWeight { vertex });
                }
                if influence.bone >= self.bone_count {
                    return Err(WeightError::UnknownBone {
                        vertex,
                        bone: influence.bone,
                    });
                }
                if influences[..index]
                    .iter()
                    .any(|other| other.bone == influence.bone)
                {
                    return Err(WeightError::DuplicateBone {
                        vertex,
                        bone: influence.bone,
                    });
                }
                sum += influence.weight;
            }
            if sum <= 0.0 {
                return Err(WeightError::NoWeight { vertex });
            }
            if !sum.is_finite() || (sum - 1.0).abs() > WEIGHT_SUM_TOLERANCE {
                return Err(WeightError::WeightSum { vertex, sum });
            }
        }
        Ok(())
    }

    fn check_vertex(&self, vertex: usize) -> Result<(), WeightError> {
        if vertex >= self.vertices.len() {
            return Err(WeightError::UnknownVertex {
                vertex,
                count: self.vertices.len(),
            });
        }
        Ok(())
    }

    fn store(&mut self, vertex: usize, mut influences: Vec<Influence>) {
        influences.retain(|influence| influence.weight > 0.0);
        influences.sort_by(|a, b| {
            b.weight
                .total_cmp(&a.weight)
                .then_with(|| a.bone.cmp(&b.bone))
        });
        let mut stored = VertexWeights::default();
        for (slot, influence) in influences.iter().enumerate() {
            stored.influences[slot] = *influence;
        }
        stored.count = influences.len() as u8;
        self.vertices[vertex] = stored;
    }
}

/// Result of checking one raw influence list before normalization.
pub(crate) struct RawInfluenceCheck {
    pub weighted: bool,
    pub bad_sum: bool,
    pub problems: Vec<String>,
}

/// Check one raw influence list against the same rules as [`SkinWeights`].
/// Used by `RigFile::to_rig` and `simp check` so loading and checking agree.
/// Detailed per-entry checks stop at [`MAX_INFLUENCES`] entries to keep output
/// and work bounded for malformed lists; the sum still covers all entries.
pub(crate) fn check_raw_influences(
    vertex: usize,
    len: usize,
    influence: impl Fn(usize) -> (usize, f32),
    bone_count: usize,
) -> RawInfluenceCheck {
    let mut problems = Vec::new();
    if len > MAX_INFLUENCES {
        problems.push(format!(
            "rig vertex {vertex} has {len} influences (limit {MAX_INFLUENCES})"
        ));
    }
    let mut sum = 0.0f32;
    let mut positive = 0usize;
    let detailed = len.min(MAX_INFLUENCES);
    let mut seen = [usize::MAX; MAX_INFLUENCES];
    for index in 0..len {
        let (bone, weight) = influence(index);
        if weight.is_finite() {
            sum += weight;
            if weight > 0.0 {
                positive += 1;
            }
        }
        if index >= detailed {
            continue;
        }
        if !weight.is_finite() {
            problems.push(format!(
                "rig vertex {vertex} has a weight that is not finite"
            ));
        } else if weight < 0.0 {
            problems.push(format!(
                "rig vertex {vertex} has a negative weight {weight}"
            ));
        }
        if bone >= bone_count {
            problems.push(format!(
                "rig vertex {vertex} uses bone {bone}, which is out of range"
            ));
        }
        if seen[..index].contains(&bone) {
            problems.push(format!(
                "rig vertex {vertex} uses bone {bone} more than once"
            ));
        } else {
            seen[index] = bone;
        }
    }
    if positive == 0 {
        problems.push(format!("rig vertex {vertex} has no weights"));
        return RawInfluenceCheck {
            weighted: false,
            bad_sum: false,
            problems,
        };
    }
    if !sum.is_finite() || (sum - 1.0).abs() > WEIGHT_SUM_TOLERANCE {
        problems.push(format!("rig vertex {vertex} weights sum to {sum}, not 1"));
        return RawInfluenceCheck {
            weighted: true,
            bad_sum: true,
            problems,
        };
    }
    RawInfluenceCheck {
        weighted: true,
        bad_sum: false,
        problems,
    }
}

/// A weight value, vertex index, bone index or sum is not valid.
#[derive(Clone, Debug, PartialEq)]
pub enum WeightError {
    UnknownVertex { vertex: usize, count: usize },
    UnknownBone { vertex: usize, bone: usize },
    TooManyInfluences { vertex: usize, count: usize },
    DuplicateBone { vertex: usize, bone: usize },
    NonFiniteWeight { vertex: usize },
    NegativeWeight { vertex: usize },
    WeightOutOfRange { vertex: usize, weight: f32 },
    NoWeight { vertex: usize },
    WeightSum { vertex: usize, sum: f32 },
}

impl std::fmt::Display for WeightError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownVertex { vertex, count } => {
                write!(f, "vertex {vertex} is out of range for {count} vertices")
            }
            Self::UnknownBone { vertex, bone } => {
                write!(f, "vertex {vertex} uses bone {bone}, which is out of range")
            }
            Self::TooManyInfluences { vertex, count } => write!(
                f,
                "vertex {vertex} has {count} bone weights; at most {MAX_INFLUENCES} are allowed"
            ),
            Self::DuplicateBone { vertex, bone } => {
                write!(f, "vertex {vertex} lists bone {bone} more than once")
            }
            Self::NonFiniteWeight { vertex } => {
                write!(f, "vertex {vertex} has a weight that is not finite")
            }
            Self::NegativeWeight { vertex } => {
                write!(f, "vertex {vertex} has a negative bone weight")
            }
            Self::WeightOutOfRange { vertex, weight } => {
                write!(f, "vertex {vertex} weight {weight} is outside 0..=1")
            }
            Self::NoWeight { vertex } => write!(f, "vertex {vertex} has no bone weight"),
            Self::WeightSum { vertex, sum } => {
                write!(f, "vertex {vertex} weights sum to {sum}, not 1")
            }
        }
    }
}

impl std::error::Error for WeightError {}

/// Default brush radius for weight painting, in metres.
pub const DEFAULT_WEIGHT_RADIUS: f32 = 0.15;
/// Default brush strength for weight painting, 0..=1.
pub const DEFAULT_WEIGHT_STRENGTH: f32 = 0.5;

/// What a weight-paint dab does to the selected bone's weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeightPaintMode {
    /// Move the bone weight toward the dab's target weight.
    Paint,
    /// Move the bone weight toward zero, keeping another bone's weight.
    Erase,
}

impl WeightPaintMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Paint => "paint",
            Self::Erase => "erase",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "paint" => Some(Self::Paint),
            "erase" => Some(Self::Erase),
            _ => None,
        }
    }
}

/// One weight-paint dab: a sphere in model space that changes one bone's
/// weight on every vertex inside it, with a smooth falloff toward the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightDab {
    pub center: Vec3,
    pub radius: f32,
    /// Brush strength from 0 to 1.
    pub strength: f32,
    /// Target weight from 0 to 1 for [`WeightPaintMode::Paint`].
    pub weight: f32,
    pub mode: WeightPaintMode,
}

/// A weight-paint dab or rig state is not valid.
#[derive(Clone, Debug, PartialEq)]
pub enum WeightPaintError {
    Rig(RigError),
    UnknownBone { bone: usize, count: usize },
    NonFiniteCenter { dab: usize },
    Radius { dab: usize, radius: f32 },
    Strength { dab: usize, strength: f32 },
    Weight { dab: usize, weight: f32 },
}

impl From<RigError> for WeightPaintError {
    fn from(error: RigError) -> Self {
        Self::Rig(error)
    }
}

impl std::fmt::Display for WeightPaintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rig(error) => write!(f, "{error}"),
            Self::UnknownBone { bone, count } => {
                write!(f, "weight bone {bone} is out of range for {count} bones")
            }
            Self::NonFiniteCenter { dab } => {
                write!(f, "weight dab {dab} has a center that is not finite")
            }
            Self::Radius { dab, radius } => {
                write!(f, "weight dab {dab} radius {radius} must be greater than 0")
            }
            Self::Strength { dab, strength } => {
                write!(f, "weight dab {dab} strength {strength} is outside 0..=1")
            }
            Self::Weight { dab, weight } => {
                write!(f, "weight dab {dab} weight {weight} is outside 0..=1")
            }
        }
    }
}

impl std::error::Error for WeightPaintError {}

/// Apply weight-paint dabs to one bone. Each vertex inside a dab moves toward
/// the dab's target weight by `falloff * strength`, where the falloff is a
/// smooth curve from 1 at the center to 0 at the radius. The vertex stays
/// normalized: other bones share the remaining weight. Erasing never removes
/// the last bone from a vertex.
pub fn paint_weights(
    rig: &mut Rig,
    positions: &[Vec3],
    bone: usize,
    dabs: &[WeightDab],
) -> Result<(), WeightPaintError> {
    let bone_count = rig.skeleton().bone_count();
    if bone >= bone_count {
        return Err(WeightPaintError::UnknownBone {
            bone,
            count: bone_count,
        });
    }
    rig.validate(positions.len())?;
    for (index, dab) in dabs.iter().enumerate() {
        if !dab.center.is_finite() {
            return Err(WeightPaintError::NonFiniteCenter { dab: index });
        }
        if !dab.radius.is_finite() || dab.radius <= 0.0 {
            return Err(WeightPaintError::Radius {
                dab: index,
                radius: dab.radius,
            });
        }
        if !dab.strength.is_finite() || !(0.0..=1.0).contains(&dab.strength) {
            return Err(WeightPaintError::Strength {
                dab: index,
                strength: dab.strength,
            });
        }
        if !dab.weight.is_finite() || !(0.0..=1.0).contains(&dab.weight) {
            return Err(WeightPaintError::Weight {
                dab: index,
                weight: dab.weight,
            });
        }
    }
    for dab in dabs {
        for (vertex, &position) in positions.iter().enumerate() {
            let distance = position.distance(dab.center);
            if !distance.is_finite() || distance > dab.radius {
                continue;
            }
            let t = (1.0 - distance / dab.radius).clamp(0.0, 1.0);
            let falloff = t * t * (3.0 - 2.0 * t) * dab.strength;
            if falloff <= 0.0 {
                continue;
            }
            let current = rig.weights().weight_for(vertex, bone);
            let target = match dab.mode {
                WeightPaintMode::Paint => dab.weight,
                WeightPaintMode::Erase => 0.0,
            };
            let next = (current + (target - current) * falloff).clamp(0.0, 1.0);
            if (next - current).abs() < 1e-7 {
                continue;
            }
            if next <= 0.0 {
                let other_sum: f32 = rig
                    .weights()
                    .weights(vertex)
                    .iter()
                    .filter(|influence| influence.bone != bone)
                    .map(|influence| influence.weight)
                    .sum();
                if other_sum <= 1e-7 {
                    continue;
                }
            }
            match rig.set_bone_weight(vertex, bone, next) {
                Ok(()) => {}
                Err(RigError::Weights(WeightError::NoWeight { .. })) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_catches_tampered_weight_storage() {
        let mut weights = SkinWeights::new(1, 2);
        weights
            .set_weights(0, &[Influence::new(0, 0.5), Influence::new(1, 0.5)])
            .unwrap();
        weights.vertices[0].influences[0].weight = 0.25;
        assert_eq!(
            weights.validate(),
            Err(WeightError::WeightSum {
                vertex: 0,
                sum: 0.75
            })
        );

        let mut weights = SkinWeights::new(1, 2);
        weights.set_weights(0, &[Influence::new(0, 1.0)]).unwrap();
        weights.vertices[0].influences[0].weight = f32::NAN;
        assert_eq!(
            weights.validate(),
            Err(WeightError::NonFiniteWeight { vertex: 0 })
        );

        weights.vertices[0].influences[0].weight = -0.5;
        assert_eq!(
            weights.validate(),
            Err(WeightError::NegativeWeight { vertex: 0 })
        );

        weights.vertices[0].influences[0] = Influence::new(3, 1.0);
        assert_eq!(
            weights.validate(),
            Err(WeightError::UnknownBone { vertex: 0, bone: 3 })
        );

        weights.vertices[0].influences = [
            Influence::new(0, 0.5),
            Influence::new(0, 0.5),
            Influence::ZERO,
            Influence::ZERO,
        ];
        weights.vertices[0].count = 2;
        assert_eq!(
            weights.validate(),
            Err(WeightError::DuplicateBone { vertex: 0, bone: 0 })
        );

        weights.vertices[0].count = 5;
        assert_eq!(
            weights.validate(),
            Err(WeightError::TooManyInfluences {
                vertex: 0,
                count: 5
            })
        );

        let mut weights = SkinWeights::new(1, 2);
        weights.vertices[0].influences[0] = Influence::new(0, 0.0);
        weights.vertices[0].count = 1;
        assert_eq!(weights.validate(), Err(WeightError::NoWeight { vertex: 0 }));
    }
}
