//! Hair and fur: guide strands, seeded scatter and ribbon triangles.
//!
//! A hair layer holds guide polylines in object space. Each guide starts at a
//! root on a mesh face and has one point per segment. Ribbons are built from
//! the guides on demand, so the saved data stays small and the triangle order
//! stays deterministic.

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::mesh::ops::OpError;
use crate::mesh::triangulate::triangulate_into;
use crate::mesh::{FaceId, Mesh, Selection};
use crate::tri::TriMesh;

pub mod keyframe;
pub use keyframe::{
    HAIR_KEY_REMOVE_WINDOW, HAIR_KEY_REPLACE_WINDOW, HairKeyError, HairKeyframe, HairTrack,
};

/// Most guides one hair layer can hold.
pub const MAX_GUIDES: usize = 1024;
/// Fewest segments in one guide.
pub const MIN_SEGMENTS: usize = 2;
/// Most segments in one guide.
pub const MAX_SEGMENTS: usize = 8;

/// Default number of roots one Grow adds.
pub const DEFAULT_COUNT: usize = 256;
/// Default segments in one guide.
pub const DEFAULT_SEGMENTS: usize = 5;
/// Default guide length in metres.
pub const DEFAULT_LENGTH: f32 = 0.2;
/// Default ribbon width in metres.
pub const DEFAULT_WIDTH: f32 = 0.008;
/// Default curl amount, from 0 to 1.
pub const DEFAULT_CURL: f32 = 0.0;
/// Default scatter seed.
pub const DEFAULT_SEED: u32 = 0;
/// Default hair colour, sRGB.
pub const DEFAULT_COLOR: [u8; 3] = [0x3b, 0x2a, 0x1e];
/// Default hair roughness, from 0 to 1.
pub const DEFAULT_ROUGHNESS: f32 = 0.6;
/// Default hair stiffness, from 0 (soft, drooping) to 1 (stiff, straight).
pub const DEFAULT_STIFFNESS: f32 = 1.0;

/// The kind of procedural hair geometry to grow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HairModel {
    /// Thin individual strands.
    #[default]
    Strands,
    /// Broad tufts that look like patches of moss or grass.
    Patches,
    /// Short, full tufts that taper to a soft point, like an animal coat.
    Fur,
    /// Pointed leaf shapes.
    Leaves,
    /// Long tapered feathers.
    Feathers,
}

impl HairModel {
    pub const ALL: [Self; 5] = [
        Self::Strands,
        Self::Patches,
        Self::Fur,
        Self::Leaves,
        Self::Feathers,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Strands => "strands",
            Self::Patches => "patches",
            Self::Fur => "fur",
            Self::Leaves => "leaves",
            Self::Feathers => "feathers",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Strands => "Strands",
            Self::Patches => "Patches",
            Self::Fur => "Fur",
            Self::Leaves => "Leaves",
            Self::Feathers => "Feathers",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "strands" | "hair" => Some(Self::Strands),
            "patches" | "patch" => Some(Self::Patches),
            "fur" | "furs" => Some(Self::Fur),
            "leaves" | "leaf" => Some(Self::Leaves),
            "feathers" | "feather" => Some(Self::Feathers),
            _ => None,
        }
    }

    /// Shared hover hint for the Hair model dropdown.
    pub fn menu_hint() -> &'static str {
        "Choose the kind of procedural hair geometry: thin strands, broad patches, short fur, leaves or feathers."
    }
}

fn default_stiffness() -> f32 {
    DEFAULT_STIFFNESS
}
/// Default grooming brush radius in metres.
pub const DEFAULT_STROKE_RADIUS: f32 = 0.08;
/// Default grooming brush strength, from 0 to 1.
pub const DEFAULT_STROKE_STRENGTH: f32 = 0.5;
/// Smallest grooming brush radius in metres.
pub const MIN_STROKE_RADIUS: f32 = 0.005;
/// Largest grooming brush radius in metres.
pub const MAX_STROKE_RADIUS: f32 = 1.0;

/// A grooming tool for `Hair::stroke`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeTool {
    Comb,
    Clump,
    Trim,
}

impl StrokeTool {
    /// Read a tool name from a command call.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "comb" => Some(Self::Comb),
            "clump" => Some(Self::Clump),
            "trim" => Some(Self::Trim),
            _ => None,
        }
    }

    /// The lowercase tool name used by commands and the interface.
    pub fn name(self) -> &'static str {
        match self {
            Self::Comb => "comb",
            Self::Clump => "clump",
            Self::Trim => "trim",
        }
    }
}

/// A brush falloff curve for `Hair::stroke`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falloff {
    Smooth,
    Sphere,
    Sharp,
    Linear,
    Constant,
}

impl Falloff {
    /// Read a falloff name from a command call.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "smooth" => Some(Self::Smooth),
            "sphere" => Some(Self::Sphere),
            "sharp" => Some(Self::Sharp),
            "linear" => Some(Self::Linear),
            "constant" => Some(Self::Constant),
            _ => None,
        }
    }

    /// The lowercase falloff name used by commands and the interface.
    pub fn name(self) -> &'static str {
        match self {
            Self::Smooth => "smooth",
            Self::Sphere => "sphere",
            Self::Sharp => "sharp",
            Self::Linear => "linear",
            Self::Constant => "constant",
        }
    }

    /// Weight at a normalised distance `t` from the brush centre.
    pub fn weight(self, t: f32) -> f32 {
        if !t.is_finite() || t > 1.0 {
            return 0.0;
        }
        let t = t.max(0.0);
        match self {
            Self::Smooth => 1.0 - t * t * (3.0 - 2.0 * t),
            Self::Sphere => (1.0 - t * t).max(0.0).sqrt(),
            Self::Sharp => (1.0 - t).powi(3),
            Self::Linear => 1.0 - t,
            Self::Constant => 1.0,
        }
    }
}

/// Settings for one grooming stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeOptions {
    pub tool: StrokeTool,
    pub radius: f32,
    pub strength: f32,
    pub falloff: Falloff,
    pub smooth: bool,
    /// Mirror the brush across the X, Y and Z planes.
    pub symmetry: [bool; 3],
}

impl Default for StrokeOptions {
    fn default() -> Self {
        Self {
            tool: StrokeTool::Comb,
            radius: DEFAULT_STROKE_RADIUS,
            strength: DEFAULT_STROKE_STRENGTH,
            falloff: Falloff::Smooth,
            smooth: false,
            symmetry: [false; 3],
        }
    }
}

impl StrokeOptions {
    /// Check the brush numbers before a stroke changes the layer.
    pub fn validate(&self) -> Result<(), OpError> {
        if !self.radius.is_finite()
            || !(MIN_STROKE_RADIUS..=MAX_STROKE_RADIUS).contains(&self.radius)
        {
            return Err(OpError::Unsupported(
                "the hair brush radius must be between 0.005 and 1.0 metres",
            ));
        }
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(OpError::Unsupported(
                "the hair brush strength must be between 0 and 1",
            ));
        }
        Ok(())
    }
}

/// One brush dab: the hit point, the drag vector and the picked guide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeDab {
    pub point: Vec3,
    pub drag: Vec3,
    pub guide: usize,
}

/// Settings for one hair layer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HairSettings {
    /// Roots one Grow adds.
    pub count: usize,
    /// Points per guide, minus one.
    pub segments: usize,
    /// Guide length in metres.
    pub length: f32,
    /// Ribbon width at the root in metres.
    pub width: f32,
    /// Sideways wave amount, from 0 to 1.
    pub curl: f32,
    /// Scatter seed.
    pub seed: u32,
    /// Base colour, sRGB.
    pub color: [u8; 3],
    /// Roughness, from 0 to 1.
    pub roughness: f32,
    /// Procedural geometry type: strands, patches, fur, leaves or feathers.
    #[serde(default)]
    pub model: HairModel,
    /// Bend resistance, from 0 (soft droop) to 1 (stiff straight).
    #[serde(default = "default_stiffness")]
    pub stiffness: f32,
}

impl Default for HairSettings {
    fn default() -> Self {
        Self {
            count: DEFAULT_COUNT,
            segments: DEFAULT_SEGMENTS,
            length: DEFAULT_LENGTH,
            width: DEFAULT_WIDTH,
            curl: DEFAULT_CURL,
            seed: DEFAULT_SEED,
            color: DEFAULT_COLOR,
            roughness: DEFAULT_ROUGHNESS,
            model: HairModel::Strands,
            stiffness: DEFAULT_STIFFNESS,
        }
    }
}

impl HairSettings {
    /// Check every setting before a Grow changes the layer.
    pub fn validate(&self) -> Result<(), OpError> {
        if !(1..=MAX_GUIDES).contains(&self.count) {
            return Err(OpError::Unsupported(
                "the hair count must be between 1 and 1024",
            ));
        }
        if !(MIN_SEGMENTS..=MAX_SEGMENTS).contains(&self.segments) {
            return Err(OpError::Unsupported(
                "the hair segments must be between 2 and 8",
            ));
        }
        if !self.length.is_finite() || !(0.01..=2.0).contains(&self.length) {
            return Err(OpError::Unsupported(
                "the hair length must be between 0.01 and 2.0 metres",
            ));
        }
        if !self.width.is_finite() || !(0.002..=0.05).contains(&self.width) {
            return Err(OpError::Unsupported(
                "the hair width must be between 0.002 and 0.05 metres",
            ));
        }
        if !self.curl.is_finite() || !(0.0..=1.0).contains(&self.curl) {
            return Err(OpError::Unsupported(
                "the hair curl must be between 0 and 1",
            ));
        }
        if !self.roughness.is_finite() || !(0.0..=1.0).contains(&self.roughness) {
            return Err(OpError::Unsupported(
                "the hair roughness must be between 0 and 1",
            ));
        }
        if !self.stiffness.is_finite() || !(0.0..=1.0).contains(&self.stiffness) {
            return Err(OpError::Unsupported(
                "the hair stiffness must be between 0 and 1",
            ));
        }
        Ok(())
    }
}

/// One guide strand. `points` has `segments + 1` points, from root to tip.
#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    /// Points from root to tip, in object space.
    pub points: Vec<Vec3>,
    /// Surface normal at the root.
    pub root_normal: Vec3,
}

impl Guide {
    /// The root point.
    pub fn root(&self) -> Vec3 {
        self.points.first().copied().unwrap_or(Vec3::ZERO)
    }

    /// The tip point.
    pub fn tip(&self) -> Vec3 {
        self.points.last().copied().unwrap_or(Vec3::ZERO)
    }

    /// Number of segments in this guide.
    pub fn segments(&self) -> usize {
        self.points.len().saturating_sub(1)
    }
}

/// One editable hair layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Hair {
    guides: Vec<Guide>,
    settings: HairSettings,
    /// Scale applied to ribbon curl by `transformed_about_roots`; saved
    /// layers start at 1 so their settings stay untouched.
    curl_scale: f32,
}

impl Default for Hair {
    fn default() -> Self {
        Self::new(HairSettings::default())
    }
}

impl Hair {
    /// An empty layer with `settings`.
    pub fn new(settings: HairSettings) -> Self {
        Self {
            guides: Vec::new(),
            settings,
            curl_scale: 1.0,
        }
    }

    /// The layer settings.
    pub fn settings(&self) -> &HairSettings {
        &self.settings
    }

    /// Change the layer settings without touching the guide shape.
    pub fn settings_mut(&mut self) -> &mut HairSettings {
        &mut self.settings
    }

    /// Change the layer settings and keep every guide root fixed.
    ///
    /// A new length scales each guide from its own root. A new segment count
    /// resamples each guide evenly by arc length to `segments + 1` points.
    pub fn set_settings(&mut self, settings: HairSettings) -> Result<(), OpError> {
        settings.validate()?;
        let old = self.settings;
        let rescale = settings.length != old.length;
        let resample = settings.segments != old.segments;
        if rescale || resample {
            let scale = if rescale && old.length > 0.0 {
                settings.length / old.length
            } else {
                1.0
            };
            for guide in &mut self.guides {
                let root = guide.root();
                if rescale {
                    for point in &mut guide.points {
                        *point = root + (*point - root) * scale;
                    }
                }
                if resample {
                    guide.points = resample_polyline(&guide.points, settings.segments);
                }
            }
        }
        self.settings = settings;
        Ok(())
    }

    /// Move, rotate and scale every guide and root normal about `pivot`.
    ///
    /// The order matches a mesh transform: rotate, then scale about the pivot,
    /// then translate. Scale components must be positive and finite. Root
    /// normals rotate with the guide and keep a unit length; under a
    /// non-uniform scale they use the inverse transpose, so they stay normal
    /// to the scaled surface. Translation alone leaves root normals unchanged.
    pub fn transform(&mut self, pivot: Vec3, translate: Vec3, rotation: Quat, scale: Vec3) {
        let inverse_scale = Vec3::new(
            reciprocal_or_one(scale.x),
            reciprocal_or_one(scale.y),
            reciprocal_or_one(scale.z),
        );
        let turn_normals = rotation != Quat::IDENTITY || scale != Vec3::ONE;
        for guide in &mut self.guides {
            for point in &mut guide.points {
                let local = *point - pivot;
                *point = pivot + (rotation * local) * scale + translate;
            }
            if turn_normals {
                let rotated = rotation * guide.root_normal;
                let normal = Vec3::new(
                    rotated.x * inverse_scale.x,
                    rotated.y * inverse_scale.y,
                    rotated.z * inverse_scale.z,
                );
                guide.root_normal = normal.normalize_or_zero();
            }
        }
    }

    /// Return a copy with every guide transformed about its own root:
    /// rotate and scale the points from the root, then add `translation`.
    /// Root points move only by `translation`; root normals rotate and use the
    /// inverse transpose for non-uniform scale, then normalize. The ribbon
    /// width scales too (by the geometric mean of the scale axes), so a small
    /// scale shrinks whole ribbons and a unit scale leaves the settings alone.
    pub fn transformed_about_roots(&self, translation: Vec3, rotation: Quat, scale: Vec3) -> Hair {
        let mut out = self.clone();
        let width_scale = (scale.x * scale.y * scale.z).cbrt();
        if (width_scale - 1.0).abs() > 1e-6 {
            let mut settings = *out.settings();
            settings.width *= width_scale;
            out.settings = settings;
            out.curl_scale *= width_scale;
        }
        let inverse_scale = Vec3::new(
            reciprocal_or_one(scale.x),
            reciprocal_or_one(scale.y),
            reciprocal_or_one(scale.z),
        );
        let turn_normals = rotation != Quat::IDENTITY || scale != Vec3::ONE;
        for guide in &mut out.guides {
            let root = guide.root();
            for point in &mut guide.points {
                let local = *point - root;
                *point = root + (rotation * local) * scale + translation;
            }
            if turn_normals {
                let rotated = rotation * guide.root_normal;
                let normal = Vec3::new(
                    rotated.x * inverse_scale.x,
                    rotated.y * inverse_scale.y,
                    rotated.z * inverse_scale.z,
                );
                guide.root_normal = normal.normalize_or_zero();
            }
        }
        out
    }

    /// The guides, in growth order.
    pub fn guides(&self) -> &[Guide] {
        &self.guides
    }

    /// Mutable guides, for grooming.
    pub fn guides_mut(&mut self) -> &mut Vec<Guide> {
        &mut self.guides
    }

    /// True when the layer has no guides.
    pub fn is_empty(&self) -> bool {
        self.guides.is_empty()
    }

    /// Number of guides.
    pub fn guide_count(&self) -> usize {
        self.guides.len()
    }

    /// Number of ribbon triangles the layer makes.
    pub fn triangle_count(&self) -> usize {
        self.guides.iter().map(|guide| guide.segments() * 2).sum()
    }

    /// Remove every guide. The settings stay.
    pub fn clear(&mut self) {
        self.guides.clear();
        self.curl_scale = 1.0;
    }

    /// Add roots on the selected faces, or on every face when no face is
    /// selected.
    ///
    /// Roots are spread per face. Each face gets a share by area, with at least
    /// one root when the count is at least the face count. A face uses its own
    /// seeded sequence, so the same mesh, selection, settings and seed give the
    /// same roots. A second Grow skips the samples already used and extends the
    /// pattern.
    pub fn grow(&mut self, mesh: &Mesh, selection: &Selection) -> Result<usize, OpError> {
        self.settings.validate()?;
        if mesh.is_empty() {
            return Err(OpError::Unsupported("the mesh has no faces"));
        }
        let count = self.settings.count;
        let remaining = MAX_GUIDES.saturating_sub(self.guides.len());
        if count > remaining {
            return Err(OpError::Unsupported(
                "the hair guide cap is 1024; clear some guides first",
            ));
        }

        let faces = selected_faces(mesh, selection)?;
        let samples = face_samples(mesh, &faces)?;
        let allocations = allocate(count, &samples);
        let existing = self.guides.len();
        let mut new_guides = Vec::with_capacity(count);

        for (sample, amount) in samples.iter().zip(allocations) {
            if amount == 0 {
                continue;
            }
            let mut rng = Rng::new(
                self.settings
                    .seed
                    .wrapping_add(sample.face.raw().wrapping_mul(0x9e37_79b9)),
            );
            rng.skip(existing);
            for _ in 0..amount {
                let root = sample_point(&mut rng, sample);
                if !root.is_finite() {
                    return Err(OpError::Unsupported("a hair root is not a number"));
                }
                new_guides.push(straight_guide(root, sample.normal, &self.settings));
            }
        }

        let added = new_guides.len();
        self.guides.extend(new_guides);
        Ok(added)
    }

    /// Groom every guide with one brush stroke.
    ///
    /// Roots never move. A brush dab affects guide points within `radius` of
    /// its hit point, scaled by the falloff and by the point's distance from
    /// the root toward the tip. Symmetry adds mirrored dabs across the named
    /// planes through the origin. Returns the number of guide touches.
    pub fn stroke(
        &mut self,
        options: &StrokeOptions,
        dabs: &[StrokeDab],
    ) -> Result<usize, OpError> {
        options.validate()?;
        if self.guides.is_empty() {
            return Err(OpError::Unsupported("there is no hair to groom"));
        }
        if dabs.is_empty() {
            return Err(OpError::Unsupported("a hair stroke needs at least one dab"));
        }
        for dab in dabs {
            if !dab.point.is_finite() || !dab.drag.is_finite() {
                return Err(OpError::Unsupported("a hair dab is not a number"));
            }
            if dab.guide >= self.guides.len() {
                return Err(OpError::Unsupported("the picked hair guide does not exist"));
            }
        }

        let tips: Vec<Vec3> = self.guides.iter().map(Guide::tip).collect();
        let segments = self.settings.segments;
        let mut touched = 0usize;
        for dab in dabs {
            for mask in symmetry_masks(options.symmetry) {
                let hit = mirror(dab.point, mask);
                let drag = mirror(dab.drag, mask);
                touched += match options.tool {
                    StrokeTool::Comb => comb_dab(&mut self.guides, options, hit, drag),
                    StrokeTool::Clump => {
                        let target = mirror(tips[dab.guide], mask);
                        clump_dab(&mut self.guides, options, hit, target)
                    }
                    StrokeTool::Trim => trim_dab(&mut self.guides, options, hit, segments),
                };
            }
        }
        Ok(touched)
    }

    /// Check that guides are well formed and every guide builds its ribbons.
    ///
    /// Returns `None` when the hair layer is valid for export and check, or a
    /// description of the first problem: a guide with fewer than two points,
    /// a non-finite point or normal, a skipped ribbon (built triangle count
    /// differs from the expected count), or non-finite ribbon output.
    pub fn ribbon_problem(&self) -> Option<String> {
        for (index, guide) in self.guides.iter().enumerate() {
            if guide.points.len() < 2 {
                return Some(format!("hair guide {index} needs at least 2 points"));
            }
            if !guide.root_normal.is_finite() {
                return Some(format!("hair guide {index} root normal is not finite"));
            }
            for (point_index, point) in guide.points.iter().enumerate() {
                if !point.is_finite() {
                    return Some(format!(
                        "hair guide {index} point {point_index} is not finite"
                    ));
                }
            }
        }
        let built = self.ribbons();
        if built.triangle_count() != self.triangle_count() {
            return Some(format!(
                "hair ribbons build {} triangles, expected {}",
                built.triangle_count(),
                self.triangle_count()
            ));
        }
        if !built.is_finite() {
            return Some("hair ribbon positions or normals are not finite".to_string());
        }
        None
    }

    /// Build one double-sided triangle strip per guide.
    ///
    /// The strip has two triangles per segment and smooth normals. A guide with
    /// fewer than two points, or one that cannot make a frame, is skipped.
    pub fn ribbons(&self) -> TriMesh {
        let mut tri = TriMesh::default();
        for guide in &self.guides {
            push_ribbon(&mut tri, guide, &self.settings, self.curl_scale);
        }
        tri
    }
}

fn reciprocal_or_one(value: f32) -> f32 {
    if value.abs() > 1e-12 {
        value.recip()
    } else {
        1.0
    }
}

/// Resample a polyline to `segments + 1` points, evenly along its arc length.
fn resample_polyline(points: &[Vec3], segments: usize) -> Vec<Vec3> {
    let target = segments + 1;
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut cumulative = Vec::with_capacity(points.len());
    cumulative.push(0.0f32);
    for pair in points.windows(2) {
        cumulative.push(cumulative[cumulative.len() - 1] + pair[0].distance(pair[1]));
    }
    let total = cumulative[cumulative.len() - 1];
    if !total.is_finite() || total <= 1e-9 {
        return vec![points[0]; target];
    }
    let mut out = Vec::with_capacity(target);
    let mut segment = 0usize;
    for i in 0..=segments {
        let along = total * i as f32 / segments as f32;
        while segment + 2 < points.len() && cumulative[segment + 1] < along {
            segment += 1;
        }
        let start = cumulative[segment];
        let end = cumulative[segment + 1];
        let t = if end > start {
            ((along - start) / (end - start)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(points[segment].lerp(points[segment + 1], t));
    }
    out
}

fn symmetry_masks(axes: [bool; 3]) -> Vec<u8> {
    let mut masks = vec![0u8];
    for (axis, on) in axes.into_iter().enumerate() {
        if on {
            let bit = 1u8 << axis;
            let extra: Vec<u8> = masks.iter().map(|mask| mask | bit).collect();
            masks.extend(extra);
        }
    }
    masks
}

fn mirror(point: Vec3, mask: u8) -> Vec3 {
    let mut out = point;
    if mask & 1 != 0 {
        out.x = -out.x;
    }
    if mask & 2 != 0 {
        out.y = -out.y;
    }
    if mask & 4 != 0 {
        out.z = -out.z;
    }
    out
}

/// Per-point brush weight: radial falloff times root-to-tip ramp.
fn point_weights(guide: &Guide, options: &StrokeOptions, hit: Vec3) -> Vec<f32> {
    let n = guide.points.len();
    let mut weights = vec![0.0f32; n];
    if n < 2 || !options.radius.is_finite() || options.radius <= 0.0 {
        return weights;
    }
    let span = (n - 1) as f32;
    for i in 1..n {
        let distance = guide.points[i].distance(hit);
        if distance > options.radius {
            continue;
        }
        let t = distance / options.radius;
        weights[i] = options.falloff.weight(t) * (i as f32 / span);
    }
    weights
}

fn smooth_points(points: &mut [Vec3], weights: &[f32]) {
    let n = points.len();
    if n < 3 {
        return;
    }
    let before = points.to_vec();
    for i in 1..n {
        let weight = weights.get(i).copied().unwrap_or(0.0);
        if weight <= 0.0 {
            continue;
        }
        let average = if i + 1 < n {
            (before[i - 1] + before[i + 1]) * 0.5
        } else {
            before[i - 1]
        };
        points[i] = before[i].lerp(average, 0.5 * weight);
    }
}

fn comb_dab(guides: &mut [Guide], options: &StrokeOptions, hit: Vec3, drag: Vec3) -> usize {
    let mut touched = 0;
    for guide in guides {
        let weights = point_weights(guide, options, hit);
        if !weights.iter().any(|weight| *weight > 0.0) {
            continue;
        }
        touched += 1;
        for i in 1..guide.points.len() {
            guide.points[i] += drag * (options.strength * weights[i]);
        }
        if options.smooth && options.strength > 0.0 && drag.length_squared() > 1e-12 {
            smooth_points(&mut guide.points, &weights);
        }
    }
    touched
}

fn clump_dab(guides: &mut [Guide], options: &StrokeOptions, hit: Vec3, target: Vec3) -> usize {
    let mut touched = 0;
    for guide in guides {
        let weights = point_weights(guide, options, hit);
        if !weights.iter().any(|weight| *weight > 0.0) {
            continue;
        }
        touched += 1;
        for i in 1..guide.points.len() {
            let weight = options.strength * weights[i];
            if weight > 0.0 {
                guide.points[i] = guide.points[i].lerp(target, weight);
            }
        }
        if options.smooth && options.strength > 0.0 {
            smooth_points(&mut guide.points, &weights);
        }
    }
    touched
}

fn trim_dab(guides: &mut [Guide], options: &StrokeOptions, hit: Vec3, segments: usize) -> usize {
    let mut touched = 0;
    for guide in guides {
        if guide.points.len() < 2 {
            continue;
        }
        let mut cumulative = Vec::with_capacity(guide.points.len());
        cumulative.push(0.0f32);
        for pair in guide.points.windows(2) {
            cumulative.push(cumulative[cumulative.len() - 1] + pair[0].distance(pair[1]));
        }
        let total = cumulative[cumulative.len() - 1];
        if !total.is_finite() || total <= 1e-9 {
            continue;
        }

        let mut best_distance = f32::INFINITY;
        let mut best_segment = 0usize;
        let mut best_point = guide.points[0];
        for i in 0..guide.points.len() - 1 {
            let a = guide.points[i];
            let b = guide.points[i + 1];
            let ab = b - a;
            let len2 = ab.length_squared();
            let t = if len2 > 1e-12 {
                ((hit - a).dot(ab) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let point = a + ab * t;
            let distance = point.distance(hit);
            if distance < best_distance {
                best_distance = distance;
                best_segment = i;
                best_point = point;
            }
        }
        if best_distance > options.radius {
            continue;
        }
        let first_length = cumulative[1];
        let cut_length = cumulative[best_segment] + guide.points[best_segment].distance(best_point);
        if cut_length <= first_length + 1e-5 || cut_length >= total - 1e-5 {
            continue;
        }
        let mut kept = guide.points[..=best_segment].to_vec();
        if kept
            .last()
            .is_none_or(|last| last.distance(best_point) > 1e-7)
        {
            kept.push(best_point);
        }
        guide.points = resample_polyline(&kept, segments);
        touched += 1;
    }
    touched
}

/// A face ready for scatter: its normal, triangles and triangle areas.
struct FaceSample {
    face: FaceId,
    normal: Vec3,
    tris: Vec<[Vec3; 3]>,
    areas: Vec<f32>,
    total_area: f32,
}

fn selected_faces(mesh: &Mesh, selection: &Selection) -> Result<Vec<FaceId>, OpError> {
    if selection.faces.is_empty() {
        return Ok((0..mesh.face_count())
            .map(|i| FaceId::new(i as u32))
            .collect());
    }
    let faces: Vec<FaceId> = selection
        .faces
        .iter()
        .copied()
        .filter(|face| face.index() < mesh.face_count())
        .collect();
    if faces.is_empty() {
        return Err(OpError::Unsupported("the selection has no faces"));
    }
    Ok(faces)
}

fn face_samples(mesh: &Mesh, faces: &[FaceId]) -> Result<Vec<FaceSample>, OpError> {
    let positions: Vec<Vec3> = mesh.positions().collect();
    let mut out = Vec::new();
    for &face in faces {
        let normal = mesh.face_normal(face);
        if normal.length_squared() < 0.5 {
            continue;
        }
        let corners: Vec<u32> = mesh.face_verts(face).iter().map(|v| v.raw()).collect();
        let mut indices = Vec::new();
        triangulate_into(&positions, &corners, &mut indices)?;
        let mut tris = Vec::with_capacity(indices.len());
        let mut areas = Vec::with_capacity(indices.len());
        let mut total_area = 0.0;
        for [a, b, c] in indices {
            let (pa, pb, pc) = (
                positions[a as usize],
                positions[b as usize],
                positions[c as usize],
            );
            let area = (pb - pa).cross(pc - pa).length() * 0.5;
            if area > 1e-12 {
                tris.push([pa, pb, pc]);
                areas.push(area);
                total_area += area;
            }
        }
        if total_area > 1e-12 {
            out.push(FaceSample {
                face,
                normal,
                tris,
                areas,
                total_area,
            });
        }
    }
    if out.is_empty() {
        return Err(OpError::Unsupported("the selected faces have no area"));
    }
    Ok(out)
}

/// Split `count` roots across faces by area.
///
/// When `count` is at least the face count, every face gets one root first, so
/// a small face still gets hair. The rest follow the cumulative area.
fn allocate(count: usize, samples: &[FaceSample]) -> Vec<usize> {
    let n = samples.len();
    let total: f64 = samples.iter().map(|s| s.total_area as f64).sum();
    let mut out = vec![0usize; n];
    let extra = if count >= n {
        out.fill(1);
        count - n
    } else {
        count
    };
    let mut cumulative = 0.0;
    let mut previous = 0;
    for (i, sample) in samples.iter().enumerate() {
        cumulative += sample.total_area as f64;
        let target = (extra as f64 * cumulative / total).round() as usize;
        out[i] += target - previous;
        previous = target;
    }
    out
}

fn sample_point(rng: &mut Rng, sample: &FaceSample) -> Vec3 {
    let mut pick = rng.next_f32() * sample.total_area;
    let mut chosen = sample.tris.len() - 1;
    for (i, area) in sample.areas.iter().enumerate() {
        if pick < *area {
            chosen = i;
            break;
        }
        pick -= *area;
    }
    let [a, b, c] = sample.tris[chosen];
    let r1 = rng.next_f32().sqrt();
    let r2 = rng.next_f32();
    a * (1.0 - r1) + b * (r1 * (1.0 - r2)) + c * (r1 * r2)
}

fn straight_guide(root: Vec3, normal: Vec3, settings: &HairSettings) -> Guide {
    let segments = settings.segments;
    let compliance = 1.0 - settings.stiffness.clamp(0.0, 1.0);
    let side = if normal.cross(Vec3::Y).length_squared() > 1e-4 {
        normal.cross(Vec3::Y).normalize_or_zero()
    } else {
        Vec3::X
    };
    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let droop = compliance * settings.length * t * t * 0.6;
        points
            .push(root + normal * (settings.length * t) + side * droop - Vec3::Y * (droop * 0.35));
    }
    Guide {
        points,
        root_normal: normal,
    }
}

fn push_ribbon(tri: &mut TriMesh, guide: &Guide, settings: &HairSettings, curl_scale: f32) {
    let points = &guide.points;
    if points.len() < 2 {
        return;
    }
    let n = points.len();
    let mut frames = Vec::with_capacity(n);
    let mut prev_side = Vec3::ZERO;

    for i in 0..n {
        let tangent = tangent_at(points, i);
        if tangent.length_squared() < 0.5 {
            return;
        }
        let side = if i == 0 {
            root_side(tangent, guide.root_normal)
        } else {
            let projected = prev_side - tangent * prev_side.dot(tangent);
            if projected.length_squared() > 1e-12 {
                projected.normalize()
            } else {
                root_side(tangent, guide.root_normal)
            }
        };
        if side.length_squared() < 0.5 {
            return;
        }
        let normal = side.cross(tangent).normalize_or_zero();
        if normal.length_squared() < 0.5 {
            return;
        }
        frames.push((side, normal));
        prev_side = side;
    }

    let base = tri.positions.len() as u32;
    for (i, point) in points.iter().enumerate() {
        let (side, normal) = frames[i];
        let t = i as f32 / (n - 1) as f32;
        let curl =
            settings.curl * 0.15 * settings.length * curl_scale * (std::f32::consts::TAU * t).sin();
        let (width_scale, profile) = match settings.model {
            HairModel::Strands => (1.0, 1.0 - 0.8 * t),
            HairModel::Patches => (3.2, 1.0 - 0.3 * t),
            HairModel::Fur => {
                let fur = ((1.0 - t).powf(0.45) * (0.72 + 0.28 * (std::f32::consts::PI * t).sin()))
                    .max(0.06);
                (1.9, fur)
            }
            HairModel::Leaves => {
                let leaf = (std::f32::consts::PI * t).sin().max(0.0).powf(0.65);
                (2.8, leaf.max(0.04))
            }
            HairModel::Feathers => {
                let feather =
                    (1.0 - t).powf(0.7) * (0.55 + 0.45 * (std::f32::consts::PI * t).sin());
                (3.6, feather.max(0.04))
            }
        };
        let half = settings.width * width_scale * profile * 0.5;
        let center = *point + side * curl;
        for p in [center - side * half, center + side * half] {
            tri.positions.push(p.to_array());
            tri.normals.push(normal.to_array());
        }
    }
    for i in 0..n - 1 {
        let left = base + (i as u32) * 2;
        let right = left + 1;
        let next_left = left + 2;
        let next_right = left + 3;
        tri.indices
            .extend_from_slice(&[left, right, next_left, right, next_right, next_left]);
    }
}

fn tangent_at(points: &[Vec3], i: usize) -> Vec3 {
    let n = points.len();
    let (a, b) = if i == 0 {
        (points[0], points[1])
    } else if i == n - 1 {
        (points[n - 2], points[n - 1])
    } else {
        (points[i - 1], points[i + 1])
    };
    (b - a).normalize_or_zero()
}

fn root_side(tangent: Vec3, root_normal: Vec3) -> Vec3 {
    let side = tangent.cross(root_normal).normalize_or_zero();
    if side.length_squared() > 0.5 {
        side
    } else {
        tangent
            .cross(least_aligned_axis(tangent))
            .normalize_or_zero()
    }
}

fn least_aligned_axis(tangent: Vec3) -> Vec3 {
    let mut best = Vec3::X;
    let mut best_abs = tangent.dot(best).abs();
    for axis in [Vec3::Y, Vec3::Z] {
        let abs = tangent.dot(axis).abs();
        if abs < best_abs {
            best = axis;
            best_abs = abs;
        }
    }
    best
}

/// Small deterministic random number generator for scatter.
struct Rng {
    state: u32,
}

impl Rng {
    fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x9e37_79b9);
        let mut z = self.state;
        z = (z ^ (z >> 16)).wrapping_mul(0x85eb_ca6b);
        z = (z ^ (z >> 13)).wrapping_mul(0xc2b2_ae35);
        z ^ (z >> 16)
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            self.next_u32();
        }
    }
}

#[cfg(test)]
mod tests;
