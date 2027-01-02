//! Save, load and import.
//!
//! An unpainted `.simp` file is one compact JSON object: a format tag, a
//! version, the polygon list, the selection and optional hair guides and
//! settings. A painted document is a stored ZIP container with compact
//! `doc.json`/`meta.json`, PNG layer textures under `tex/` and a 256 px
//! `preview.png`; loading sniffs the `PK` magic. Saves stream entries into a
//! temp file one at a time instead of building a second copy of the file in
//! memory. A painted file without its textures (bare JSON with a `paint` field)
//! is refused.
//!
//! The file stores polygons, not half-edges. Loading runs the same
//! `Mesh::from_polygons` path the primitives use, so a loaded mesh has the same
//! guarantees as a built one. Hair stores guide points and settings, not ribbon
//! triangles, so a loaded layer builds the same ribbons.

use std::io::Write;
use std::path::Path;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::camera::CameraTrack;
use crate::curve::{SurfaceCurveTrack, SurfaceCurves};
use crate::hair::{Guide, Hair, HairSettings, HairTrack, MAX_GUIDES};
use crate::marker::MarkerTrack;
use crate::mesh::{DEFAULT_SHADE_ANGLE_DEG, EdgeId, FaceId, Mesh, Mode, Selection, VertId};
use crate::paint::{
    Channel, LAYER_COUNT, Paint, PaintMeta, PaintMode, VectorPaint, preview_png_256,
};
use crate::rig::{Animation, Influence, Pose, Rig, Skeleton, SkinWeights};
use crate::smooth::subdiv::{SubdivTarget, Tessellation};
use crate::visibility::PartVisibility;

pub mod glb;
pub mod obj;
mod zip;

/// Tag at the top of every file.
pub const FORMAT: &str = "simp";
/// Bump when the layout changes in a way an older build cannot read.
/// Version 1 adds the optional `hair` layer; shading overrides and the
/// tessellation preview are optional additive fields, so version 0 files still
/// load with hard 30-degree shading and no preview.
pub const VERSION: u32 = 1;

fn default_shade_angle() -> f32 {
    DEFAULT_SHADE_ANGLE_DEG
}

fn default_tessellation_target() -> String {
    SubdivTarget::Whole.name().to_string()
}

/// One document on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocFile {
    pub format: String,
    pub version: u32,
    pub positions: Vec<[f32; 3]>,
    pub faces: Vec<Vec<u32>>,
    #[serde(default)]
    pub selection: SelectionFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair: Option<HairFile>,
    /// Optional keyed hair layer transforms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair_animation: Option<HairAnimationFile>,
    /// Soft-normal angle threshold in degrees.
    #[serde(default = "default_shade_angle")]
    pub shade_angle_deg: f32,
    /// Forced-hard edges, as endpoint index pairs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sharp_edges: Vec<[u32; 2]>,
    /// Forced-soft edges, as endpoint index pairs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub smooth_edges: Vec<[u32; 2]>,
    /// Live Catmull-Clark preview level, 0 to 3.
    #[serde(default)]
    pub tessellation_level: u8,
    /// `whole` or `selection`.
    #[serde(default = "default_tessellation_target")]
    pub tessellation_target: String,
    /// Optional per-vertex sculpt mask, one value in 0..=1 per vertex.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mask: Vec<f32>,
    /// Optional paint mode (`pixel` or `vector`), stored even before unwrap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint_mode: Option<String>,
    /// Optional paint metadata; pixel bitmaps live in the ZIP container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<PaintMeta>,
    /// Optional skeleton and skin weights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<RigFile>,
    /// Optional local bone pose for preview deformation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<PoseFile>,
    /// Optional keyframed bone paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<AnimationFile>,
    /// Optional keyframed orbit camera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraFile>,
    /// Optional keyed visibility of connected mesh parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_visibility: Option<PartVisibilityFile>,
    /// Optional named timeline markers for animation sections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markers: Option<MarkersFile>,
    /// Optional cubic Bezier curves stored in face-local coordinates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surface_curves: Vec<SurfaceCurveFile>,
    /// Optional document-wide animated style for surface curves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_curve_animation: Option<SurfaceCurveAnimationFile>,
}

/// One surface curve on disk: one face, four face-local control points, and
/// its own line colour and width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCurveFile {
    pub id: u32,
    pub face: u32,
    pub points: [[f32; 2]; 4],
    #[serde(default)]
    pub closed: bool,
    #[serde(default = "default_surface_curve_color")]
    pub color: [u8; 3],
    #[serde(default = "default_surface_curve_width")]
    pub width: f32,
}

/// One surface-curve style key in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCurveKeyFile {
    pub time: f32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default = "opaque")]
    pub opacity: f32,
    #[serde(default = "default_surface_curve_color")]
    pub color: [u8; 3],
    #[serde(default = "default_surface_curve_width")]
    pub width: f32,
}

/// Animated surface-curve style track on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCurveAnimationFile {
    #[serde(default)]
    pub keys: Vec<SurfaceCurveKeyFile>,
}

fn yes() -> bool {
    true
}

fn opaque() -> f32 {
    1.0
}

fn default_surface_curve_color() -> [u8; 3] {
    crate::curve::DEFAULT_SURFACE_CURVE_COLOR
}

fn default_surface_curve_width() -> f32 {
    crate::curve::DEFAULT_SURFACE_CURVE_WIDTH
}

impl SurfaceCurveAnimationFile {
    fn from_track(track: &SurfaceCurveTrack) -> Self {
        Self {
            keys: track
                .keys()
                .iter()
                .map(|key| SurfaceCurveKeyFile {
                    time: key.time,
                    visible: key.visible,
                    opacity: key.opacity,
                    color: key.color,
                    width: key.width,
                })
                .collect(),
        }
    }

    pub fn to_track(&self) -> Result<SurfaceCurveTrack, String> {
        let mut track = SurfaceCurveTrack::default();
        for (index, key) in self.keys.iter().enumerate() {
            for other in &self.keys[index + 1..] {
                if (key.time - other.time).abs() < 1e-4 {
                    return Err(format!(
                        "bad surface curve key: key times {} and {} are less than 0.0001 s apart",
                        key.time, other.time
                    ));
                }
            }
        }
        for key in &self.keys {
            track
                .set_key(
                    key.time,
                    crate::curve::SurfaceCurveStyle {
                        visible: key.visible,
                        opacity: key.opacity,
                        color: key.color,
                        width: key.width,
                    },
                )
                .map_err(|e| format!("bad surface curve key: {e}"))?;
        }
        track
            .validate()
            .map_err(|e| format!("bad surface curve animation: {e}"))?;
        Ok(track)
    }
}

/// Borrowed `DocFile` view with overridden paint metadata. Saves serialize this
/// instead of cloning the whole document. Field order and skip rules must match
/// [`DocFile`].
#[derive(Serialize)]
struct DocWithPaint<'a> {
    format: &'a str,
    version: u32,
    positions: &'a [[f32; 3]],
    faces: &'a [Vec<u32>],
    selection: &'a SelectionFile,
    #[serde(skip_serializing_if = "Option::is_none")]
    hair: &'a Option<HairFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hair_animation: &'a Option<HairAnimationFile>,
    shade_angle_deg: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sharp_edges: &'a Vec<[u32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    smooth_edges: &'a Vec<[u32; 2]>,
    tessellation_level: u8,
    tessellation_target: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    mask: &'a Vec<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paint_mode: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paint: Option<&'a PaintMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rig: &'a Option<RigFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pose: &'a Option<PoseFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    animation: &'a Option<AnimationFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    camera: &'a Option<CameraFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part_visibility: &'a Option<PartVisibilityFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    markers: &'a Option<MarkersFile>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    surface_curves: &'a Vec<SurfaceCurveFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    surface_curve_animation: &'a Option<SurfaceCurveAnimationFile>,
}

/// One bone in a saved rig.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoneFile {
    pub name: String,
    pub parent: Option<usize>,
    pub head: [f32; 3],
    pub tail: [f32; 3],
}

/// One bone influence on one vertex in a saved rig.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfluenceFile {
    pub bone: usize,
    pub weight: f32,
}

/// Skeleton and skin weights on disk, in object space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RigFile {
    #[serde(default)]
    pub bones: Vec<BoneFile>,
    /// One influence list per mesh vertex, in vertex order.
    #[serde(default)]
    pub influences: Vec<Vec<InfluenceFile>>,
}

impl RigFile {
    fn from_rig(rig: &Rig) -> Self {
        let bones = rig
            .skeleton()
            .bones()
            .iter()
            .map(|bone| BoneFile {
                name: bone.name().to_string(),
                parent: bone.parent(),
                head: bone.head().to_array(),
                tail: bone.tail().to_array(),
            })
            .collect();
        let influences = (0..rig.weights().vertex_count())
            .map(|vertex| {
                rig.weights()
                    .weights(vertex)
                    .iter()
                    .map(|influence| InfluenceFile {
                        bone: influence.bone,
                        weight: influence.weight,
                    })
                    .collect()
            })
            .collect();
        Self { bones, influences }
    }

    /// Rebuild and validate a rig for a mesh with `vertex_count` vertices.
    pub fn to_rig(&self, vertex_count: usize) -> Result<Rig, String> {
        let mut skeleton = Skeleton::new();
        for (index, bone) in self.bones.iter().enumerate() {
            skeleton
                .add_bone(
                    &bone.name,
                    bone.parent,
                    Vec3::from_array(bone.head),
                    Vec3::from_array(bone.tail),
                )
                .map_err(|e| format!("bad rig bone {index}: {e}"))?;
        }
        let mut weights = SkinWeights::new(vertex_count, skeleton.bone_count());
        if !self.influences.is_empty() {
            if self.influences.len() != vertex_count {
                return Err(format!(
                    "bad rig weights in file: {} vertex lists for {vertex_count} vertices",
                    self.influences.len()
                ));
            }
            for (vertex, list) in self.influences.iter().enumerate() {
                let report = crate::rig::check_raw_influences(
                    vertex,
                    list.len(),
                    |index| {
                        let influence = &list[index];
                        (influence.bone, influence.weight)
                    },
                    skeleton.bone_count(),
                );
                if let Some(problem) = report.problems.first() {
                    return Err(format!("bad rig weights: {problem}"));
                }
                let influences: Vec<Influence> = list
                    .iter()
                    .map(|influence| Influence::new(influence.bone, influence.weight))
                    .collect();
                weights
                    .set_weights(vertex, &influences)
                    .map_err(|e| format!("bad rig weights at vertex {vertex}: {e}"))?;
            }
        }
        let rig = Rig::from_parts(skeleton, weights).map_err(|e| e.to_string())?;
        if rig.skeleton().is_empty() {
            return Ok(rig);
        }
        rig.validate(vertex_count)
            .map_err(|e| format!("bad rig in file: {e}"))?;
        Ok(rig)
    }
}

fn one_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

/// One bone's local pose in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseBoneFile {
    /// Quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
    pub translation: [f32; 3],
    /// Local scale along the bone's rest axes; older files default to unit
    /// scale.
    #[serde(default = "one_scale")]
    pub scale: [f32; 3],
}

/// Local pose deltas on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseFile {
    #[serde(default)]
    pub bones: Vec<PoseBoneFile>,
}

impl PoseFile {
    fn from_pose(pose: &Pose) -> Self {
        let bones = (0..pose.bone_count())
            .map(|index| {
                let bone = pose.bone(index).copied().unwrap_or_default();
                PoseBoneFile {
                    rotation: bone.rotation.to_array(),
                    translation: bone.translation.to_array(),
                    scale: bone.scale.to_array(),
                }
            })
            .collect();
        Self { bones }
    }

    pub fn to_pose(&self, bone_count: usize) -> Result<Pose, String> {
        if self.bones.len() != bone_count {
            return Err(format!(
                "pose in file has {} bones but the rig has {bone_count}",
                self.bones.len()
            ));
        }
        let mut pose = Pose::new(bone_count);
        for (index, bone) in self.bones.iter().enumerate() {
            let rotation = glam::Quat::from_array(bone.rotation);
            let translation = Vec3::from_array(bone.translation);
            let scale = Vec3::from_array(bone.scale);
            pose.set_bone(index, rotation, translation)
                .map_err(|e| format!("bad pose bone {index}: {e}"))?;
            pose.set_scale(index, scale)
                .map_err(|e| format!("bad pose bone {index}: {e}"))?;
        }
        Ok(pose)
    }
}

fn identity_rotation() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

/// One key on a bone path in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoneKeyFile {
    pub time: f32,
    pub position: [f32; 3],
    /// Local delta rotation quaternion `[x, y, z, w]`; older files default to
    /// the identity rotation.
    #[serde(default = "identity_rotation")]
    pub rotation: [f32; 4],
    /// Local delta scale; older files default to unit scale.
    #[serde(default = "one_scale")]
    pub scale: [f32; 3],
}

/// One bone's keyed path in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BonePathFile {
    pub bone: usize,
    #[serde(default)]
    pub keys: Vec<BoneKeyFile>,
}

/// Keyframed bone paths on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationFile {
    #[serde(default)]
    pub paths: Vec<BonePathFile>,
}

impl AnimationFile {
    fn from_animation(animation: &Animation) -> Self {
        Self {
            paths: animation
                .paths()
                .iter()
                .map(|path| BonePathFile {
                    bone: path.bone,
                    keys: path
                        .keys
                        .iter()
                        .map(|key| BoneKeyFile {
                            time: key.time,
                            position: key.position.to_array(),
                            rotation: key.rotation.to_array(),
                            scale: key.scale.to_array(),
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    pub fn to_animation(&self, bone_count: usize) -> Result<Animation, String> {
        let mut animation = Animation::default();
        for path in &self.paths {
            if path.bone >= bone_count {
                return Err(format!(
                    "animation path uses bone {}, which is out of range for {bone_count} bones",
                    path.bone
                ));
            }
            if path.keys.is_empty() {
                return Err(format!("animation path for bone {} has no keys", path.bone));
            }
            for key in &path.keys {
                let position = Vec3::from_array(key.position);
                let rotation = Quat::from_array(key.rotation);
                let scale = Vec3::from_array(key.scale);
                animation
                    .set_key_pose_scale(path.bone, key.time, position, rotation, scale)
                    .map_err(|e| format!("bad animation key: {e}"))?;
            }
        }
        animation
            .validate(bone_count)
            .map_err(|e| format!("bad animation: {e}"))?;
        Ok(animation)
    }
}

/// One orbit camera key in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraKeyFile {
    pub time: f32,
    pub target: [f32; 3],
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// Keyframed orbit camera keys on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraFile {
    #[serde(default)]
    pub keys: Vec<CameraKeyFile>,
}

impl CameraFile {
    fn from_track(track: &CameraTrack) -> Self {
        Self {
            keys: track
                .keys()
                .iter()
                .map(|key| CameraKeyFile {
                    time: key.time,
                    target: key.target.to_array(),
                    distance: key.distance,
                    yaw: key.yaw,
                    pitch: key.pitch,
                })
                .collect(),
        }
    }

    pub fn to_track(&self) -> Result<CameraTrack, String> {
        let mut track = CameraTrack::default();
        for key in &self.keys {
            track
                .set_key(
                    key.time,
                    Vec3::from_array(key.target),
                    key.distance,
                    key.yaw,
                    key.pitch,
                )
                .map_err(|e| format!("bad camera key: {e}"))?;
        }
        Ok(track)
    }
}

/// One visibility key in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisibilityKeyFile {
    pub time: f32,
    pub visible: bool,
}

/// One connected mesh part's visibility keys in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartVisibilityPathFile {
    pub part: usize,
    #[serde(default)]
    pub keys: Vec<VisibilityKeyFile>,
}

/// Keyed part visibility on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartVisibilityFile {
    #[serde(default)]
    pub parts: Vec<PartVisibilityPathFile>,
}

impl PartVisibilityFile {
    fn from_track(track: &PartVisibility) -> Self {
        Self {
            parts: track
                .paths()
                .iter()
                .map(|path| PartVisibilityPathFile {
                    part: path.part,
                    keys: path
                        .keys
                        .iter()
                        .map(|key| VisibilityKeyFile {
                            time: key.time,
                            visible: key.visible,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    pub fn to_track(&self, part_count: usize) -> Result<PartVisibility, String> {
        let mut track = PartVisibility::default();
        for path in &self.parts {
            if path.keys.is_empty() {
                return Err(format!(
                    "visibility path for part {} has no keys",
                    path.part
                ));
            }
            for key in &path.keys {
                track
                    .set_key(path.part, key.time, key.visible)
                    .map_err(|e| format!("bad part visibility key: {e}"))?;
            }
        }
        track
            .validate(part_count)
            .map_err(|e| format!("bad part visibility: {e}"))?;
        Ok(track)
    }
}

/// One named timeline marker in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarkerFile {
    pub name: String,
    pub time: f32,
}

/// Named timeline markers on disk, sorted by time then name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarkersFile {
    #[serde(default)]
    pub markers: Vec<MarkerFile>,
}

impl MarkersFile {
    fn from_track(track: &MarkerTrack) -> Self {
        Self {
            markers: track
                .markers()
                .iter()
                .map(|marker| MarkerFile {
                    name: marker.name.clone(),
                    time: marker.time,
                })
                .collect(),
        }
    }

    pub fn to_track(&self) -> Result<MarkerTrack, String> {
        let markers = self
            .markers
            .iter()
            .map(|marker| crate::marker::TimelineMarker {
                time: marker.time,
                name: marker.name.clone(),
            })
            .collect();
        MarkerTrack::from_markers(markers).map_err(|e| format!("bad markers: {e}"))
    }
}

/// What the user had picked, by index. Ids that the loaded mesh does not have
/// are dropped, so a hand-edited file cannot crash a tool.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SelectionFile {
    pub mode: String,
    #[serde(default)]
    pub verts: Vec<u32>,
    #[serde(default)]
    pub edges: Vec<u32>,
    #[serde(default)]
    pub faces: Vec<u32>,
}

/// The hair layer on disk: settings and guide strands in object space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HairFile {
    pub settings: HairSettings,
    #[serde(default)]
    pub guides: Vec<GuideFile>,
}

/// One hair transform key in a saved file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HairKeyFile {
    pub time: f32,
    #[serde(default)]
    pub translation: [f32; 3],
    /// Rotation quaternion `[x, y, z, w]`; older files default to identity.
    #[serde(default = "identity_rotation")]
    pub rotation: [f32; 4],
    /// Scale around each guide root; older files default to unit scale.
    #[serde(default = "one_scale")]
    pub scale: [f32; 3],
}

/// Keyframed hair layer transforms on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HairAnimationFile {
    #[serde(default)]
    pub keys: Vec<HairKeyFile>,
}

impl HairAnimationFile {
    fn from_track(track: &HairTrack) -> Self {
        Self {
            keys: track
                .keys()
                .iter()
                .map(|key| HairKeyFile {
                    time: key.time,
                    translation: key.translation.to_array(),
                    rotation: key.rotation.to_array(),
                    scale: key.scale.to_array(),
                })
                .collect(),
        }
    }

    pub fn to_track(&self) -> Result<HairTrack, String> {
        let mut track = HairTrack::default();
        for key in &self.keys {
            track
                .set_key(
                    key.time,
                    Vec3::from_array(key.translation),
                    Quat::from_array(key.rotation),
                    Vec3::from_array(key.scale),
                )
                .map_err(|e| format!("bad hair key: {e}"))?;
        }
        track
            .validate()
            .map_err(|e| format!("bad hair animation: {e}"))?;
        Ok(track)
    }
}

/// One guide strand, from root to tip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuideFile {
    pub points: Vec<[f32; 3]>,
    pub root_normal: [f32; 3],
}

impl HairFile {
    /// Put every guide and setting into a file record.
    fn from_hair(hair: &Hair) -> Self {
        Self {
            settings: *hair.settings(),
            guides: hair
                .guides()
                .iter()
                .map(|guide| GuideFile {
                    points: guide.points.iter().map(|p| p.to_array()).collect(),
                    root_normal: guide.root_normal.to_array(),
                })
                .collect(),
        }
    }

    /// Check every value, then rebuild the hair layer.
    fn to_hair(&self) -> Result<Hair, String> {
        self.settings
            .validate()
            .map_err(|e| format!("hair settings: {e}"))?;
        if self.guides.len() > MAX_GUIDES {
            return Err(format!(
                "too many hair guides: {} (limit {MAX_GUIDES})",
                self.guides.len()
            ));
        }
        let mut hair = Hair::new(self.settings);
        for (index, guide) in self.guides.iter().enumerate() {
            let points: Vec<Vec3> = guide.points.iter().map(|p| Vec3::from_array(*p)).collect();
            let root_normal = Vec3::from_array(guide.root_normal);
            if !points.iter().all(|p| p.is_finite()) || !root_normal.is_finite() {
                return Err(format!("hair guide {index}: a number is not finite"));
            }
            hair.guides_mut().push(Guide {
                points,
                root_normal,
            });
        }
        Ok(hair)
    }
}

/// A failure while writing a document file: an I/O error, which is reported
/// with the file path, or a data error, which is reported as is.
enum SaveError {
    Io(std::io::Error),
    Data(String),
}

impl SaveError {
    fn with_path(self, path: &Path) -> String {
        match self {
            Self::Io(error) => format!("cannot write {}: {error}", path.display()),
            Self::Data(message) => message,
        }
    }

    fn message(self) -> String {
        match self {
            Self::Io(error) => error.to_string(),
            Self::Data(message) => message,
        }
    }
}

impl From<std::io::Error> for SaveError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

fn json_save_error(error: serde_json::Error) -> SaveError {
    if error.is_io() {
        SaveError::Io(std::io::Error::other(error))
    } else {
        SaveError::Data(error.to_string())
    }
}

/// Write one file through a sibling temp file and rename it over `path`.
///
/// `write` receives the open temp file. An error from `write`, or a failed
/// flush, sync or rename, removes the temp file and leaves the old file
/// unchanged. The temp file sits in the same folder so the rename is atomic.
fn write_atomic_with(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> Result<(), SaveError>,
) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| format!("cannot write {}: path has no file name", path.display()))?;
    let mut tmp_name = name.to_os_string();
    #[cfg(not(target_arch = "wasm32"))]
    let process_id = std::process::id();
    #[cfg(target_arch = "wasm32")]
    let process_id = 0u32;
    tmp_name.push(format!(".{process_id}.tmp"));
    let tmp = parent.join(tmp_name);
    let mut file = std::fs::File::create(&tmp)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    if let Err(error) = write(&mut file) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(error.with_path(path));
    }
    let synced = file.flush().and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = synced {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    if let Err(error) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    Ok(())
}

/// Seconds since the Unix epoch, or zero on a target without a wall clock.
#[cfg(not(target_arch = "wasm32"))]
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn unix_now() -> u64 {
    0
}

impl DocFile {
    /// Write the mesh, selection and hair into a file record.
    pub fn from_parts(mesh: &Mesh, selection: &Selection, hair: &Hair) -> Self {
        let polys = mesh.to_polys();
        let mut sharp_edges = Vec::new();
        let mut smooth_edges = Vec::new();
        for index in 0..mesh.edge_count() {
            let edge = EdgeId::new(index as u32);
            if let Some(sharp) = mesh.edge_override(edge) {
                let (a, b) = mesh.edge_verts(edge);
                let pair = [a.raw().min(b.raw()), a.raw().max(b.raw())];
                if sharp {
                    sharp_edges.push(pair);
                } else {
                    smooth_edges.push(pair);
                }
            }
        }
        Self {
            format: FORMAT.to_string(),
            version: VERSION,
            positions: polys.positions.iter().map(|p| p.to_array()).collect(),
            faces: polys.faces,
            selection: SelectionFile {
                mode: selection.mode.name().to_string(),
                verts: selection.verts.iter().map(|v| v.raw()).collect(),
                edges: selection.edges.iter().map(|e| e.raw()).collect(),
                faces: selection.faces.iter().map(|f| f.raw()).collect(),
            },
            hair: Some(HairFile::from_hair(hair)),
            hair_animation: None,
            shade_angle_deg: mesh.shade_angle_deg(),
            sharp_edges,
            smooth_edges,
            tessellation_level: 0,
            tessellation_target: default_tessellation_target(),
            mask: Vec::new(),
            paint_mode: None,
            paint: None,
            rig: None,
            pose: None,
            animation: None,
            camera: None,
            part_visibility: None,
            markers: None,
            surface_curves: Vec::new(),
            surface_curve_animation: None,
        }
    }

    /// Attach surface curves to the file record. No curves stores nothing.
    pub fn with_surface_curves(mut self, curves: &SurfaceCurves) -> Self {
        self.surface_curves = curves
            .curves()
            .iter()
            .map(|curve| SurfaceCurveFile {
                id: curve.id,
                face: curve.face.raw(),
                points: curve.points,
                closed: curve.closed,
                color: curve.color,
                width: curve.width,
            })
            .collect();
        self
    }

    /// Attach the animated surface-curve style track. An empty track stores
    /// nothing.
    pub fn with_surface_curve_animation(mut self, track: &SurfaceCurveTrack) -> Self {
        if !track.is_empty() {
            self.surface_curve_animation = Some(SurfaceCurveAnimationFile::from_track(track));
        }
        self
    }

    /// Validate and rebuild the surface-curve style track.
    pub fn to_surface_curve_track(&self) -> Result<SurfaceCurveTrack, String> {
        match &self.surface_curve_animation {
            Some(file) => file.to_track(),
            None => Ok(SurfaceCurveTrack::default()),
        }
    }

    /// Validate and rebuild the storage layer for surface curves.
    pub fn to_surface_curves(&self, mesh: &Mesh) -> Result<SurfaceCurves, String> {
        let mut curves = SurfaceCurves::new();
        for (index, file) in self.surface_curves.iter().enumerate() {
            curves
                .add_saved(
                    mesh,
                    crate::curve::SurfaceCurve {
                        id: file.id,
                        face: FaceId::new(file.face),
                        points: file.points,
                        closed: file.closed,
                        color: file.color,
                        width: file.width,
                    },
                )
                .map_err(|error| format!("bad surface curve {}: {error}", index + 1))?;
        }
        Ok(curves)
    }

    /// Attach named timeline markers to the file record. An empty track stores
    /// nothing.
    pub fn with_markers(mut self, markers: &MarkerTrack) -> Self {
        if !markers.is_empty() {
            self.markers = Some(MarkersFile::from_track(markers));
        }
        self
    }

    /// Attach keyed part visibility to the file record. An empty track stores
    /// nothing.
    pub fn with_part_visibility(mut self, part_visibility: &PartVisibility) -> Self {
        if !part_visibility.is_empty() {
            self.part_visibility = Some(PartVisibilityFile::from_track(part_visibility));
        }
        self
    }

    /// Attach keyframed bone paths to the file record. An empty animation
    /// stores nothing.
    pub fn with_animation(mut self, animation: &Animation) -> Self {
        if !animation.is_empty() {
            self.animation = Some(AnimationFile::from_animation(animation));
        }
        self
    }

    /// Attach keyed hair layer transforms to the file record. An empty track
    /// stores nothing.
    pub fn with_hair_animation(mut self, track: &HairTrack) -> Self {
        if !track.is_empty() {
            self.hair_animation = Some(HairAnimationFile::from_track(track));
        }
        self
    }

    /// Attach keyed orbit camera values to the file record. An empty track
    /// stores nothing.
    pub fn with_camera(mut self, camera: &CameraTrack) -> Self {
        if !camera.is_empty() {
            self.camera = Some(CameraFile::from_track(camera));
        }
        self
    }

    /// Attach the rig and pose to the file record. An empty skeleton and rest
    /// pose store nothing.
    pub fn with_rig(mut self, rig: &Rig, pose: &Pose) -> Self {
        if !rig.skeleton().is_empty() {
            self.rig = Some(RigFile::from_rig(rig));
            self.pose = Some(PoseFile::from_pose(pose));
        }
        self
    }

    /// Attach a live tessellation preview setting to the file record.
    pub fn with_tessellation(mut self, tessellation: Tessellation) -> Self {
        self.tessellation_level = tessellation.level;
        self.tessellation_target = tessellation.target.name().to_string();
        self
    }

    /// Attach a sculpt mask to the file record. An empty mask means unmasked.
    pub fn with_mask(mut self, mask: &[f32]) -> Self {
        self.mask = mask.to_vec();
        self
    }

    /// Attach paint mode and metadata to the file record. The mode is stored
    /// whenever it is chosen; metadata is stored only when paint is unwrapped.
    pub fn with_paint(mut self, paint: &Paint) -> Self {
        self.paint_mode = paint.mode().file_name().map(str::to_string);
        self.paint = paint.is_active().then(|| paint.to_meta());
        self
    }

    /// Rebuild the mesh, selection and hair. Errors say which field is wrong.
    pub fn to_parts(&self) -> Result<(Mesh, Selection, Hair), String> {
        let (mesh, selection, hair, _) = self.to_parts_with_tessellation()?;
        Ok((mesh, selection, hair))
    }

    /// Rebuild the mesh, selection, hair and tessellation preview setting.
    pub fn to_parts_with_tessellation(
        &self,
    ) -> Result<(Mesh, Selection, Hair, Tessellation), String> {
        let (mesh, selection, hair, tessellation, _) = self.to_parts_with_sculpt()?;
        Ok((mesh, selection, hair, tessellation))
    }

    /// Rebuild the mesh, selection, hair, tessellation preview and sculpt mask.
    pub fn to_parts_with_sculpt(
        &self,
    ) -> Result<(Mesh, Selection, Hair, Tessellation, Vec<f32>), String> {
        if self.format != FORMAT {
            return Err(format!("not a .simp file (format {:?})", self.format));
        }
        if self.version > VERSION {
            return Err(format!(
                "the file is version {}, this build reads up to {VERSION}",
                self.version
            ));
        }
        let positions: Vec<Vec3> = self
            .positions
            .iter()
            .map(|p| Vec3::from_array(*p))
            .collect();
        let mut mesh = Mesh::from_polygons(positions, self.faces.clone())
            .map_err(|e| format!("bad mesh in file: {e}"))?;
        mesh.set_shade_angle_deg(self.shade_angle_deg)
            .map_err(|e| format!("bad shade angle in file: {e}"))?;
        for pair in &self.sharp_edges {
            if let Some(edge) = edge_from_pair(&mesh, *pair) {
                mesh.set_edge_override(edge, Some(true))
                    .map_err(|e| format!("bad sharp edge in file: {e}"))?;
            }
        }
        for pair in &self.smooth_edges {
            if let Some(edge) = edge_from_pair(&mesh, *pair) {
                mesh.set_edge_override(edge, Some(false))
                    .map_err(|e| format!("bad smooth edge in file: {e}"))?;
            }
        }

        let mode = Mode::from_name(&self.selection.mode)
            .ok_or_else(|| format!("unknown selection mode: {:?}", self.selection.mode))?;
        let mut selection = Selection {
            mode,
            ..Selection::default()
        };
        for &v in &self.selection.verts {
            if (v as usize) < mesh.vert_count() {
                selection.verts.insert(VertId::new(v));
            }
        }
        for &e in &self.selection.edges {
            if (e as usize) < mesh.edge_count() {
                selection.edges.insert(EdgeId::new(e));
            }
        }
        for &f in &self.selection.faces {
            if (f as usize) < mesh.face_count() {
                selection.faces.insert(FaceId::new(f));
            }
        }

        let hair = if self.version >= 1 {
            match &self.hair {
                Some(hair) => hair.to_hair()?,
                None => Hair::default(),
            }
        } else {
            Hair::default()
        };
        let target = SubdivTarget::from_name(&self.tessellation_target).ok_or_else(|| {
            format!(
                "unknown tessellation target: {:?}",
                self.tessellation_target
            )
        })?;
        let tessellation = Tessellation::new(self.tessellation_level, target)
            .map_err(|e| format!("bad tessellation in file: {e}"))?;
        let mask = if self.mask.is_empty() {
            Vec::new()
        } else {
            if self.mask.len() != mesh.vert_count() {
                return Err(format!(
                    "bad sculpt mask in file: {} values for {} vertices",
                    self.mask.len(),
                    mesh.vert_count()
                ));
            }
            for (index, value) in self.mask.iter().enumerate() {
                if !value.is_finite() || !(0.0..=1.0).contains(value) {
                    return Err(format!(
                        "bad sculpt mask in file at vertex {index}: must be between 0 and 1"
                    ));
                }
            }
            self.mask.clone()
        };
        Ok((mesh, selection, hair, tessellation, mask))
    }

    fn rig_and_pose(&self, vertex_count: usize) -> Result<(Rig, Pose), String> {
        let rig = match &self.rig {
            Some(file) => file.to_rig(vertex_count)?,
            None => Rig::new(vertex_count),
        };
        let pose = match &self.pose {
            Some(file) => {
                if self.rig.is_none() {
                    return Err("pose in file has no rig".into());
                }
                file.to_pose(rig.skeleton().bone_count())?
            }
            None => Pose::new(rig.skeleton().bone_count()),
        };
        Ok((rig, pose))
    }

    /// Check the parts that the typed save/load path validates before writing.
    fn validate_for_save(&self) -> Result<(), String> {
        if let Some(file) = &self.rig {
            file.to_rig(self.positions.len())
                .map_err(|e| format!("cannot save rig: {e}"))?;
        }
        if let Some(file) = &self.pose {
            let Some(rig) = &self.rig else {
                return Err("cannot save pose without a rig".into());
            };
            file.to_pose(rig.bones.len())
                .map_err(|e| format!("cannot save pose: {e}"))?;
        }
        if let Some(camera) = &self.camera {
            camera
                .to_track()
                .map_err(|e| format!("cannot save camera: {e}"))?;
        }
        if let Some(markers) = &self.markers {
            markers
                .to_track()
                .map_err(|e| format!("cannot save markers: {e}"))?;
        }
        if let Some(visibility) = &self.part_visibility {
            let positions: Vec<Vec3> = self
                .positions
                .iter()
                .map(|p| Vec3::from_array(*p))
                .collect();
            let mesh = Mesh::from_polygons(positions, self.faces.clone())
                .map_err(|e| format!("cannot save part visibility: bad mesh: {e}"))?;
            let part_count = mesh
                .face_parts()
                .into_iter()
                .max()
                .map_or(0, |part| part as usize + 1);
            visibility
                .to_track(part_count)
                .map_err(|e| format!("cannot save part visibility: {e}"))?;
        }
        if let Some(hair) = &self.hair {
            hair.to_hair()
                .map_err(|e| format!("cannot save hair: {e}"))?;
        }
        if !self.surface_curves.is_empty() {
            let (mesh, _, _) = self.to_parts()?;
            self.to_surface_curves(&mesh)
                .map_err(|e| format!("cannot save surface curves: {e}"))?;
        }
        if self.surface_curve_animation.is_some() {
            self.to_surface_curve_track()
                .map_err(|e| format!("cannot save surface curve animation: {e}"))?;
        }
        if let Some(hair_animation) = &self.hair_animation {
            hair_animation
                .to_track()
                .map_err(|e| format!("cannot save hair animation: {e}"))?;
        }
        let target = SubdivTarget::from_name(&self.tessellation_target).ok_or_else(|| {
            format!(
                "unknown tessellation target: {:?}",
                self.tessellation_target
            )
        })?;
        Tessellation::new(self.tessellation_level, target)
            .map_err(|e| format!("cannot save tessellation: {e}"))?;
        if !self.shade_angle_deg.is_finite()
            || !(0.0..=crate::mesh::MAX_SHADE_ANGLE_DEG).contains(&self.shade_angle_deg)
        {
            return Err("cannot save shade angle: must be between 0 and 180 degrees".into());
        }
        if !self.mask.is_empty() {
            if self.mask.len() != self.positions.len() {
                return Err(format!(
                    "cannot save sculpt mask: {} values for {} vertices",
                    self.mask.len(),
                    self.positions.len()
                ));
            }
            if self
                .mask
                .iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
            {
                return Err("cannot save sculpt mask: values must be between 0 and 1".into());
            }
        }
        Ok(())
    }

    /// Borrowed record with the paint fields overridden for serialization.
    fn record<'a>(
        &'a self,
        paint_mode: Option<&'a str>,
        paint: Option<&'a PaintMeta>,
    ) -> DocWithPaint<'a> {
        DocWithPaint {
            format: &self.format,
            version: self.version,
            positions: &self.positions,
            faces: &self.faces,
            selection: &self.selection,
            hair: &self.hair,
            hair_animation: &self.hair_animation,
            shade_angle_deg: self.shade_angle_deg,
            sharp_edges: &self.sharp_edges,
            smooth_edges: &self.smooth_edges,
            tessellation_level: self.tessellation_level,
            tessellation_target: &self.tessellation_target,
            mask: &self.mask,
            paint_mode,
            paint,
            rig: &self.rig,
            pose: &self.pose,
            animation: &self.animation,
            camera: &self.camera,
            part_visibility: &self.part_visibility,
            markers: &self.markers,
            surface_curves: &self.surface_curves,
            surface_curve_animation: &self.surface_curve_animation,
        }
    }

    /// Serialize the document as compact JSON.
    pub fn to_json(&self) -> Result<String, String> {
        self.validate_for_save()?;
        serde_json::to_string(self).map_err(|e| e.to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("bad .simp JSON: {e}"))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if self.paint.is_some() {
            return Err("painted .simp files must be saved with save_with_paint".into());
        }
        self.validate_for_save()?;
        let paint_mode = self.paint_mode.as_deref();
        write_atomic_with(path, |file| {
            let mut writer = std::io::BufWriter::new(file);
            let record = self.record(paint_mode, None);
            serde_json::to_writer(&mut writer, &record).map_err(json_save_error)?;
            writer.flush()?;
            Ok(())
        })
    }

    /// Validate the document and paint before a save opens its temp file.
    fn validate_paint_save(&self, paint: &Paint) -> Result<(), String> {
        self.validate_for_save()?;
        if !paint.is_active() {
            return Ok(());
        }
        let (mesh, _, _) = self.to_parts()?;
        paint.validate(&mesh)?;
        if paint.is_vector() {
            paint.vector_source().validate()?;
        }
        Ok(())
    }

    /// Write the file to `out`: plain JSON when paint is inactive, otherwise a
    /// stored ZIP container with compact JSON entries and PNG bitmaps. The
    /// caller validates the document and paint first.
    ///
    /// Entries are generated and written one at a time, so neither the whole
    /// set of entries nor a second copy of the archive is held in memory.
    fn write_simp<W: Write>(&self, paint: &Paint, mut out: W) -> Result<W, SaveError> {
        if !paint.is_active() {
            let record = self.record(paint.mode().file_name(), None);
            serde_json::to_writer(&mut out, &record).map_err(json_save_error)?;
            return Ok(out);
        }
        let now = unix_now();
        let vector = paint.is_vector();
        let paint_meta = paint.to_meta();
        let paint_mode = if vector {
            Some("vector")
        } else {
            paint.mode().file_name()
        };
        let record = self.record(paint_mode, Some(&paint_meta));
        let doc_json = serde_json::to_vec(&record).map_err(json_save_error)?;
        let mut zip = zip::Writer::new(out);
        zip.add_entry("doc.json", &doc_json)?;
        drop(doc_json);
        let meta = ContainerMeta {
            format: FORMAT.to_string(),
            version: VERSION,
            container: "zip".to_string(),
            paint_mode: vector.then(|| "vector".to_string()),
            vector_version: vector.then_some(1),
            resolution: paint.resolution(),
            channels: vector.then_some(crate::paint::CHANNEL_COUNT),
            layers: crate::paint::CHANNEL_COUNT * crate::paint::LAYER_COUNT,
            units: Some("metres".to_string()),
            app_version: Some(env!("CARGO_PKG_VERSION").to_string()),
            created: Some(now),
            modified: Some(now),
        };
        let meta_json = serde_json::to_vec(&meta)
            .map_err(|error| SaveError::Data(format!("cannot write meta: {error}")))?;
        zip.add_entry("meta.json", &meta_json)?;
        drop(meta_json);
        if vector {
            let vector = paint.vector_source();
            let vector_json = serde_json::to_vec(&vector.to_json())
                .map_err(|error| SaveError::Data(format!("cannot write vector.json: {error}")))?;
            zip.add_entry("vector.json", &vector_json)?;
            drop(vector_json);
        }
        let preview = preview_png_256(paint).map_err(SaveError::Data)?;
        zip.add_entry("preview.png", &preview)?;
        drop(preview);
        if !vector {
            for channel in Channel::ALL {
                for layer_index in 0..LAYER_COUNT {
                    if let Some((name, png)) = paint
                        .layer_png(channel, layer_index)
                        .map_err(SaveError::Data)?
                    {
                        zip.add_entry(&name, &png)?;
                    }
                }
            }
        }
        zip.finish().map_err(SaveError::Io)
    }

    /// Encode the document to bytes; unwrapped Pixel documents become a stored
    /// ZIP container with layer PNGs, and unwrapped Vector documents become a
    /// stored ZIP container with `vector.json` and no layer PNGs. Mode-only
    /// documents stay plain JSON with `paint_mode`. JSON is compact.
    pub fn to_bytes(&self, paint: &Paint) -> Result<Vec<u8>, String> {
        self.validate_paint_save(paint)?;
        let mut bytes = Vec::new();
        self.write_simp(paint, &mut bytes)
            .map_err(SaveError::message)?;
        Ok(bytes)
    }

    /// Save the document; painted documents become a stored ZIP container with
    /// `doc.json`, `meta.json` and PNG layer bitmaps. The file streams to a
    /// temp file entry by entry, then is renamed over `path`.
    pub fn save_with_paint(&self, path: &Path, paint: &Paint) -> Result<(), String> {
        self.validate_paint_save(paint)?;
        write_atomic_with(path, |file| {
            let mut writer = std::io::BufWriter::new(file);
            self.write_simp(paint, &mut writer)?;
            writer.flush()?;
            Ok(())
        })
    }

    /// Read a file and build its mesh, selection and hair.
    pub fn load(path: &Path) -> Result<(Mesh, Selection, Hair), String> {
        let (mesh, selection, hair, _, _, _) = Self::load_with_paint(path)?;
        Ok((mesh, selection, hair))
    }

    /// Read a file and also return its tessellation preview setting.
    pub fn load_with_tessellation(
        path: &Path,
    ) -> Result<(Mesh, Selection, Hair, Tessellation), String> {
        let (mesh, selection, hair, tessellation, _, _) = Self::load_with_paint(path)?;
        Ok((mesh, selection, hair, tessellation))
    }

    /// Read a file and also return its tessellation preview and sculpt mask.
    pub fn load_with_sculpt(
        path: &Path,
    ) -> Result<(Mesh, Selection, Hair, Tessellation, Vec<f32>), String> {
        let (mesh, selection, hair, tessellation, mask, _) = Self::load_with_paint(path)?;
        Ok((mesh, selection, hair, tessellation, mask))
    }

    /// Read a file and also return its tessellation preview, sculpt mask and paint.
    pub fn load_with_paint(path: &Path) -> Result<PaintedParts, String> {
        let RiggedParts {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            paint,
            ..
        } = Self::load_with_paint_and_rig(path)?;
        Ok((mesh, selection, hair, tessellation, mask, paint))
    }

    /// Shared reader for plain JSON and painted ZIP `.simp` files. It builds
    /// all parts except the rig and pose, so loaders can validate or check
    /// those separately.
    fn load_doc_and_parts(path: &Path) -> Result<(Self, PaintedParts), String> {
        let bytes =
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Self::load_doc_and_parts_from_bytes(&bytes, &path.display().to_string())
    }

    /// Shared in-memory reader. `label` names the source in error messages.
    fn load_doc_and_parts_from_bytes(
        bytes: &[u8],
        label: &str,
    ) -> Result<(Self, PaintedParts), String> {
        if bytes.starts_with(b"PK\x03\x04") {
            let entries = zip::read_store(bytes)?;
            let doc_bytes = entries
                .get("doc.json")
                .ok_or_else(|| "painted .simp file has no doc.json".to_string())?;
            let text = std::str::from_utf8(doc_bytes)
                .map_err(|_| "painted .simp doc.json is not UTF-8".to_string())?;
            let doc = Self::from_json(text)?;
            let meta_bytes = entries
                .get("meta.json")
                .ok_or_else(|| "painted .simp file has no meta.json".to_string())?;
            let meta: ContainerMeta = serde_json::from_slice(meta_bytes)
                .map_err(|e| format!("bad .simp meta.json: {e}"))?;
            if meta.format != FORMAT {
                return Err(format!("not a .simp file (format {:?})", meta.format));
            }
            if meta.version > VERSION {
                return Err(format!(
                    "the file is version {}, this build reads up to {VERSION}",
                    meta.version
                ));
            }
            if meta.container != "zip" {
                return Err(format!("unknown .simp container {:?}", meta.container));
            }
            if let Some(units) = &meta.units
                && units != "metres"
            {
                return Err(format!("unknown units in .simp file: {units:?}"));
            }
            let doc_mode = match doc.paint_mode.as_deref() {
                None => None,
                Some(name) => Some(
                    PaintMode::from_name(name)
                        .ok_or_else(|| format!("unknown paint_mode in .simp file: {name:?}"))?,
                ),
            };
            let meta_mode =
                match meta.paint_mode.as_deref() {
                    None => None,
                    Some(name) => Some(PaintMode::from_name(name).ok_or_else(|| {
                        format!("unknown paint_mode in .simp meta.json: {name:?}")
                    })?),
                };
            let vector_zip =
                doc_mode == Some(PaintMode::Vector) || meta_mode == Some(PaintMode::Vector);
            if vector_zip {
                if doc_mode != Some(PaintMode::Vector) || meta_mode != Some(PaintMode::Vector) {
                    return Err(
                        "painted .simp paint_mode in doc.json and meta.json disagree".into(),
                    );
                }
            } else {
                let allowed = matches!(
                    (doc_mode, meta_mode),
                    (None, None)
                        | (Some(PaintMode::Pixel), None)
                        | (Some(PaintMode::Pixel), Some(PaintMode::Pixel))
                );
                if !allowed {
                    return Err(
                        "painted .simp paint_mode in doc.json and meta.json disagree".into(),
                    );
                }
            }
            let expected_layers = crate::paint::CHANNEL_COUNT * crate::paint::LAYER_COUNT;
            let legacy_layers = crate::paint::LEGACY_CHANNEL_COUNT * crate::paint::LAYER_COUNT;
            if meta.layers != expected_layers && meta.layers != legacy_layers {
                return Err(format!(
                    "painted .simp meta.json expects {expected_layers} layers (or {legacy_layers} for older files), got {}",
                    meta.layers
                ));
            }
            let _ = (meta.app_version.as_deref(), meta.created, meta.modified);
            let (mesh, selection, hair, tessellation, mask) = doc.to_parts_with_sculpt()?;
            let Some(paint_meta) = &doc.paint else {
                return Err("painted .simp file has no paint metadata".into());
            };
            if meta.resolution != paint_meta.resolution {
                return Err(format!(
                    "painted .simp meta.json says {} px but doc.json says {} px",
                    meta.resolution, paint_meta.resolution
                ));
            }
            if vector_zip {
                if meta.vector_version != Some(1) {
                    return Err("Vector .simp meta.json needs vector_version 1".into());
                }
                if meta.channels != Some(crate::paint::CHANNEL_COUNT) {
                    return Err(format!(
                        "Vector .simp meta.json needs channels = {}",
                        crate::paint::CHANNEL_COUNT
                    ));
                }
                if meta.layers != expected_layers {
                    return Err(format!(
                        "Vector .simp meta.json needs layers = {expected_layers}"
                    ));
                }
                if paint_meta.channels.len() != crate::paint::CHANNEL_COUNT {
                    return Err(format!(
                        "vector paint metadata needs {} channels, got {}",
                        crate::paint::CHANNEL_COUNT,
                        paint_meta.channels.len()
                    ));
                }
                if entries.keys().any(|name| name.starts_with("tex/")) {
                    return Err("Vector .simp files must not contain tex/ entries".into());
                }
                let raw: serde_json::Value =
                    serde_json::from_str(text).map_err(|e| format!("bad .simp doc.json: {e}"))?;
                if vector_doc_has_texture_field(&raw) {
                    return Err("Vector .simp paint layers must not have texture fields".into());
                }
                let vector_bytes = entries
                    .get("vector.json")
                    .ok_or_else(|| "Vector .simp file has no vector.json".to_string())?;
                let vector_text = std::str::from_utf8(vector_bytes)
                    .map_err(|_| "Vector .simp vector.json is not UTF-8".to_string())?;
                let vector_value: serde_json::Value = serde_json::from_str(vector_text)
                    .map_err(|e| format!("bad .simp vector.json: {e}"))?;
                let vector = VectorPaint::from_json(&vector_value)
                    .map_err(|e| format!("bad .simp vector.json: {e}"))?;
                let mut paint = Paint::from_vector_meta(paint_meta, vector)
                    .map_err(|e| format!("bad vector paint: {e}"))?;
                paint.bind_mesh(&mesh);
                paint.validate(&mesh)?;
                Ok((doc, (mesh, selection, hair, tessellation, mask, paint)))
            } else {
                if entries.contains_key("vector.json") {
                    return Err("Pixel .simp files must not contain vector.json".into());
                }
                if meta.vector_version.is_some() {
                    return Err("Pixel .simp meta.json must not contain vector_version".into());
                }
                let channels_layers = match paint_meta.channels.len() {
                    crate::paint::CHANNEL_COUNT => expected_layers,
                    crate::paint::LEGACY_CHANNEL_COUNT => legacy_layers,
                    other => {
                        return Err(format!(
                            "paint metadata needs {} channels (or {} for older files), got {other}",
                            crate::paint::CHANNEL_COUNT,
                            crate::paint::LEGACY_CHANNEL_COUNT
                        ));
                    }
                };
                if meta.layers != channels_layers {
                    return Err(format!(
                        "painted .simp meta.json says {} layers but doc.json paint metadata needs {channels_layers}",
                        meta.layers
                    ));
                }
                if let Some(channels) = meta.channels
                    && channels != paint_meta.channels.len()
                {
                    return Err(format!(
                        "painted .simp meta.json says {channels} channels but doc.json paint metadata has {}",
                        paint_meta.channels.len()
                    ));
                }
                let mut paint = Paint::from_meta(paint_meta, &entries)?;
                paint.bind_mesh(&mesh);
                paint.validate(&mesh)?;
                Ok((doc, (mesh, selection, hair, tessellation, mask, paint)))
            }
        } else {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| format!("cannot read {label}: not UTF-8"))?;
            let doc = Self::from_json(text)?;
            let (mesh, selection, hair, tessellation, mask) = doc.to_parts_with_sculpt()?;
            if doc.paint.is_some() {
                return Err("painted .simp file must be a zip container with its textures".into());
            }
            let paint = match doc.paint_mode.as_deref() {
                None => Paint::default(),
                Some(name) => {
                    let mode = PaintMode::from_name(name)
                        .ok_or_else(|| format!("unknown paint_mode in .simp file: {name:?}"))?;
                    Paint::mode_only(mode)
                }
            };
            Ok((doc, (mesh, selection, hair, tessellation, mask, paint)))
        }
    }

    fn rigged_parts(
        doc: &DocFile,
        parts: PaintedParts,
    ) -> Result<(RiggedParts, MarkerTrack), String> {
        let (mesh, selection, hair, tessellation, mask, paint) = parts;
        let (rig, pose) = doc.rig_and_pose(mesh.vert_count())?;
        let animation = match &doc.animation {
            Some(file) => file.to_animation(rig.skeleton().bone_count())?,
            None => Animation::default(),
        };
        let camera = match &doc.camera {
            Some(file) => file.to_track()?,
            None => CameraTrack::default(),
        };
        let part_visibility = load_part_visibility(doc, &mesh)?;
        let hair_animation = match &doc.hair_animation {
            Some(file) => file.to_track()?,
            None => HairTrack::default(),
        };
        let markers = match &doc.markers {
            Some(file) => file.to_track()?,
            None => MarkerTrack::default(),
        };
        let surface_curves = doc.to_surface_curves(&mesh)?;
        let surface_curve_animation = doc.to_surface_curve_track()?;
        Ok((
            RiggedParts {
                mesh,
                selection,
                hair,
                tessellation,
                mask,
                paint,
                rig,
                pose,
                animation,
                camera,
                part_visibility,
                hair_animation,
                surface_curves,
                surface_curve_animation,
            },
            markers,
        ))
    }

    /// Read a file and also return its tessellation preview, sculpt mask, paint,
    /// rig and pose. Timeline markers are validated and dropped; use
    /// [`Self::load_with_paint_and_rig_and_markers`] to keep them.
    pub fn load_with_paint_and_rig(path: &Path) -> Result<RiggedParts, String> {
        Self::load_with_paint_and_rig_and_markers(path).map(|(parts, _)| parts)
    }

    /// Read a file and return the rigged parts plus its timeline markers.
    pub fn load_with_paint_and_rig_and_markers(
        path: &Path,
    ) -> Result<(RiggedParts, MarkerTrack), String> {
        let (doc, parts) = Self::load_doc_and_parts(path)?;
        Self::rigged_parts(&doc, parts)
    }

    /// Read a `.simp` document from memory, with `label` used in error
    /// messages. Works for plain JSON and painted ZIP containers. Timeline
    /// markers are validated and dropped; use
    /// [`Self::load_with_paint_and_rig_bytes_and_markers`] to keep them.
    pub fn load_with_paint_and_rig_bytes(bytes: &[u8], label: &str) -> Result<RiggedParts, String> {
        Self::load_with_paint_and_rig_bytes_and_markers(bytes, label).map(|(parts, _)| parts)
    }

    /// Read a `.simp` document from memory and return the rigged parts plus its
    /// timeline markers.
    pub fn load_with_paint_and_rig_bytes_and_markers(
        bytes: &[u8],
        label: &str,
    ) -> Result<(RiggedParts, MarkerTrack), String> {
        let (doc, parts) = Self::load_doc_and_parts_from_bytes(bytes, label)?;
        Self::rigged_parts(&doc, parts)
    }

    /// Read a file for `simp check`, returning the raw saved rig record without
    /// validating or normalizing its weights so checks can report bad data.
    /// The pose still needs a valid bone count and finite values.
    pub fn load_for_check(path: &Path) -> Result<CheckParts, String> {
        let (doc, parts) = Self::load_doc_and_parts(path)?;
        let (mesh, selection, hair, tessellation, mask, paint) = parts;
        if let Some(pose) = &doc.pose {
            let Some(rig) = &doc.rig else {
                return Err("pose in file has no rig".into());
            };
            pose.to_pose(rig.bones.len())?;
        }
        if let Some(markers) = &doc.markers {
            markers.to_track()?;
        }
        doc.to_surface_curves(&mesh)?;
        doc.to_surface_curve_track()?;
        Ok((mesh, selection, hair, tessellation, mask, paint, doc.rig))
    }
}

/// Mesh, selection, hair, tessellation preview, sculpt mask and paint read
/// from a saved file.
pub type PaintedParts = (Mesh, Selection, Hair, Tessellation, Vec<f32>, Paint);

/// Mesh, selection, hair, tessellation preview, sculpt mask, paint and the raw
/// saved rig record, as read by `DocFile::load_for_check`.
pub type CheckParts = (
    Mesh,
    Selection,
    Hair,
    Tessellation,
    Vec<f32>,
    Paint,
    Option<RigFile>,
);

fn load_part_visibility(doc: &DocFile, mesh: &Mesh) -> Result<PartVisibility, String> {
    match &doc.part_visibility {
        Some(file) => {
            let part_count = mesh
                .face_parts()
                .into_iter()
                .max()
                .map_or(0, |part| part as usize + 1);
            file.to_track(part_count)
        }
        None => Ok(PartVisibility::default()),
    }
}

/// A saved file with its rig, pose, keyframed paths, camera track, keyed part
/// visibility, keyed hair transforms, surface curves and the painted parts.
#[derive(Debug)]
pub struct RiggedParts {
    /// Editable mesh.
    pub mesh: Mesh,
    /// Saved selection.
    pub selection: Selection,
    /// Hair guides and settings.
    pub hair: Hair,
    /// Live Catmull-Clark preview setting.
    pub tessellation: Tessellation,
    /// Per-vertex sculpt mask.
    pub mask: Vec<f32>,
    /// Paint UV layout and layers.
    pub paint: Paint,
    /// Skeleton and skin weights.
    pub rig: Rig,
    /// Local bone pose.
    pub pose: Pose,
    /// Keyframed bone paths.
    pub animation: Animation,
    /// Keyed orbit camera.
    pub camera: CameraTrack,
    /// Keyed visibility of connected mesh parts.
    pub part_visibility: PartVisibility,
    /// Keyed transforms of the hair layer.
    pub hair_animation: HairTrack,
    /// Curves stored on faces in face-local coordinates.
    pub surface_curves: SurfaceCurves,
    /// Animated document-wide style for surface curves.
    pub surface_curve_animation: SurfaceCurveTrack,
}

/// Header stored in `meta.json` of a painted `.simp` container.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct ContainerMeta {
    format: String,
    version: u32,
    container: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paint_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vector_version: Option<u32>,
    resolution: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channels: Option<usize>,
    layers: usize,
    #[serde(default)]
    units: Option<String>,
    #[serde(default)]
    app_version: Option<String>,
    #[serde(default)]
    created: Option<u64>,
    #[serde(default)]
    modified: Option<u64>,
}

fn vector_doc_has_texture_field(raw: &serde_json::Value) -> bool {
    raw.get("paint")
        .and_then(|paint| paint.get("channels"))
        .and_then(|channels| channels.as_array())
        .is_some_and(|channels| {
            channels.iter().any(|channel| {
                channel
                    .get("layers")
                    .and_then(|layers| layers.as_array())
                    .is_some_and(|layers| layers.iter().any(|layer| layer.get("texture").is_some()))
            })
        })
}

fn edge_from_pair(mesh: &Mesh, pair: [u32; 2]) -> Option<EdgeId> {
    mesh.edge_between(VertId::new(pair[0]), VertId::new(pair[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{ops, primitives, validate};
    use crate::paint::{BlendMode, Channel, PaintDab, PaintStrokeOptions};
    use std::collections::HashMap;

    fn cube() -> Mesh {
        primitives::by_name("cube", 1.0).expect("cube")
    }

    fn grown_hair(mesh: &Mesh) -> Hair {
        let settings = HairSettings {
            count: 12,
            segments: 4,
            length: 0.3,
            width: 0.012,
            curl: 0.4,
            seed: 17,
            color: [12, 34, 56],
            roughness: 0.25,
            ..HairSettings::default()
        };
        let mut hair = Hair::new(settings);
        hair.grow(mesh, &Selection::faces([FaceId::new(0)]))
            .expect("grow");
        hair
    }

    #[test]
    fn a_mesh_and_its_selection_survive_a_round_trip() {
        let mut mesh = cube();
        let faces = [FaceId::new(0)].into_iter().collect();
        let selection = ops::extrude(&mut mesh, &faces, 0.4).expect("extrude");
        let file = DocFile::from_parts(&mesh, &selection, &Hair::default());
        let (loaded, loaded_selection, loaded_hair) = file.to_parts().expect("load");
        assert_eq!(loaded, mesh);
        assert_eq!(loaded_selection, selection);
        assert_eq!(loaded_hair, Hair::default());
        assert!(validate::check(&loaded).is_ok());
    }

    #[test]
    fn hair_guides_and_settings_survive_a_round_trip() {
        let mesh = cube();
        let selection = Selection::faces([FaceId::new(2)]);
        let hair = grown_hair(&mesh);
        assert_eq!(hair.guide_count(), 12);
        let file = DocFile::from_parts(&mesh, &selection, &hair);
        assert_eq!(file.version, 1);
        let text = file.to_json().expect("json");
        assert!(text.contains("\"format\":\"simp\""));
        assert!(!text.contains('\n'), "plain JSON is compact");
        assert!(text.contains("\"hair\""));
        let back = DocFile::from_json(&text).expect("parse");
        assert_eq!(back, file);
        let (loaded, loaded_selection, loaded_hair) = back.to_parts().expect("load");
        assert_eq!(loaded, mesh);
        assert_eq!(loaded_selection, selection);
        assert_eq!(loaded_hair.settings(), hair.settings());
        assert_eq!(loaded_hair.guides(), hair.guides());
        assert_eq!(loaded_hair, hair);
    }

    #[test]
    fn hair_settings_survive_a_round_trip_with_no_guides() {
        let mesh = cube();
        let settings = HairSettings {
            count: 24,
            segments: 7,
            length: 0.55,
            width: 0.02,
            curl: 0.75,
            seed: 123,
            color: [1, 2, 3],
            roughness: 0.15,
            ..HairSettings::default()
        };
        let hair = Hair::new(settings);
        assert!(hair.is_empty());
        let file = DocFile::from_parts(&mesh, &Selection::default(), &hair);
        let text = file.to_json().expect("json");
        let back = DocFile::from_json(&text).expect("parse");
        let (_, _, loaded) = back.to_parts().expect("load");
        assert_eq!(loaded, hair);
        assert_eq!(loaded.settings(), &settings);
        assert!(loaded.is_empty());
    }

    #[test]
    fn a_guide_with_another_point_count_survives_a_round_trip() {
        let mesh = cube();
        let mut hair = Hair::new(HairSettings::default());
        hair.guides_mut().push(Guide {
            points: vec![Vec3::ZERO, Vec3::Y],
            root_normal: Vec3::Y,
        });
        let file = DocFile::from_parts(&mesh, &Selection::default(), &hair);
        let (_, _, loaded) = file.to_parts().expect("load");
        assert_eq!(loaded, hair);
    }

    #[test]
    fn shading_and_tessellation_survive_a_round_trip() {
        let mut mesh = cube();
        mesh.set_shade_angle_deg(65.0).expect("angle");
        let edge = EdgeId::new(0);
        mesh.set_edge_override(edge, Some(true)).expect("hard");
        let other = EdgeId::new(1);
        mesh.set_edge_override(other, Some(false)).expect("soft");
        let selection = Selection::faces([FaceId::new(0)]);
        let file = DocFile::from_parts(&mesh, &selection, &Hair::default()).with_tessellation(
            Tessellation {
                level: 2,
                target: SubdivTarget::Selection,
            },
        );
        let text = file.to_json().expect("json");
        let back = DocFile::from_json(&text).expect("parse");
        assert_eq!(back.shade_angle_deg, 65.0);
        assert_eq!(back.tessellation_level, 2);
        assert_eq!(back.tessellation_target, "selection");
        let (loaded, _, _, tessellation) = back.to_parts_with_tessellation().expect("load");
        assert_eq!(loaded.shade_angle_deg(), 65.0);
        assert_eq!(loaded.edge_override(edge), Some(true));
        assert_eq!(loaded.edge_override(other), Some(false));
        assert_eq!(tessellation.level, 2);
        assert_eq!(tessellation.target, SubdivTarget::Selection);
    }

    #[test]
    fn bad_tessellation_or_shade_angle_in_a_file_is_refused() {
        let file = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        let mut bad = file.clone();
        bad.tessellation_level = 4;
        assert!(bad.to_json().is_err());
        bad.tessellation_level = 0;
        bad.tessellation_target = "sideways".into();
        assert!(bad.to_parts().is_err());
        let mut bad = file;
        bad.shade_angle_deg = 181.0;
        assert!(bad.to_json().is_err());
        assert!(bad.to_parts().is_err());
    }

    #[test]
    fn camera_track_round_trips_and_invalid_camera_data_is_refused() {
        let mesh = cube();
        let mut camera = CameraTrack::default();
        camera
            .set_key(0.0, Vec3::new(0.0, 0.5, 0.0), 3.0, 0.7, 0.5)
            .unwrap();
        camera
            .set_key(1.5, Vec3::new(0.0, 1.0, 0.0), 5.0, 1.1, 0.25)
            .unwrap();
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_camera(&camera);
        let text = file.to_json().expect("camera json");
        assert!(text.contains("\"camera\""), "{text}");
        let loaded = DocFile::load_with_paint_and_rig_bytes(text.as_bytes(), "camera.simp")
            .expect("load camera");
        assert_eq!(loaded.camera, camera);

        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let bytes = file.to_bytes(&paint).expect("painted camera bytes");
        let loaded = DocFile::load_with_paint_and_rig_bytes(&bytes, "camera.simp")
            .expect("load painted camera");
        assert_eq!(loaded.camera, camera);

        let mut bad = file.clone();
        bad.camera.as_mut().expect("camera").keys[0].distance = 0.1;
        let error = bad.to_json().expect_err("bad camera must not save");
        assert!(error.contains("cannot save camera"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["camera"]["keys"][0]["pitch"] = serde_json::json!(2.0);
        let bad_text = value.to_string();
        let error = DocFile::load_with_paint_and_rig_bytes(bad_text.as_bytes(), "bad.simp")
            .expect_err("bad camera must not load");
        assert!(error.contains("bad camera key"), "{error}");
    }

    #[test]
    fn surface_curves_round_trip_and_bad_curves_are_refused() {
        let mesh = cube();
        let mut curves = SurfaceCurves::new();
        let first = curves
            .add(
                &mesh,
                FaceId::new(4),
                [[-0.25, 0.0], [-0.1, 0.25], [0.1, -0.25], [0.25, 0.0]],
                false,
            )
            .expect("add curve");
        let second = curves
            .add(
                &mesh,
                FaceId::new(5),
                [[-0.25, 0.0], [-0.1, 0.25], [0.1, -0.25], [0.25, 0.0]],
                false,
            )
            .expect("add second curve");
        curves
            .set_style(&mesh, second, Some([12, 34, 56]), Some(10.0))
            .expect("style second curve");
        curves.remove(first).expect("remove first");
        assert_eq!(curves.get(second).expect("second curve").id, 2);
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_surface_curves(&curves);
        let text = file.to_json().expect("curve json");
        assert!(text.contains("\"surface_curves\""), "{text}");
        let (parts, _) =
            DocFile::load_with_paint_and_rig_bytes_and_markers(text.as_bytes(), "curves.simp")
                .expect("load curves");
        assert_eq!(
            parts.surface_curves, curves,
            "curves keep ids, face and local points"
        );
        assert_eq!(
            parts.surface_curves.curves()[0].id,
            2,
            "saved ids survive a removed id"
        );

        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let bytes = file.to_bytes(&paint).expect("painted curve bytes");
        let (parts, _) = DocFile::load_with_paint_and_rig_bytes_and_markers(&bytes, "curves.simp")
            .expect("load painted curves");
        assert_eq!(parts.surface_curves, curves);

        let mut bad = file.clone();
        bad.surface_curves[0].points = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 0.0]];
        let error = bad.to_json().expect_err("outside curve must not save");
        assert!(error.contains("cannot save surface curves"), "{error}");

        let mut bad_width = file.clone();
        bad_width.surface_curves[0].width = 2000.0;
        let error = bad_width
            .to_json()
            .expect_err("bad curve width must not save");
        assert!(error.contains("cannot save surface curves"), "{error}");
        assert!(error.contains("width"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["surface_curves"][0]["face"] = serde_json::json!(99);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("missing face must not load");
        assert!(error.contains("bad surface curve"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["surface_curves"][0]["width"] = serde_json::json!(2000.0);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("bad curve width must not load");
        assert!(error.contains("bad surface curve 1"), "{error}");
        assert!(error.contains("width"), "{error}");

        // Older files without per-curve colour and width use the 4 px red default.
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let curve = value["surface_curves"][0].as_object_mut().unwrap();
        curve.remove("color");
        curve.remove("width");
        let (parts, _) = DocFile::load_with_paint_and_rig_bytes_and_markers(
            value.to_string().as_bytes(),
            "old-curves.simp",
        )
        .expect("load old curve");
        let old = parts.surface_curves.curves()[0].clone();
        assert_eq!(old.color, crate::curve::DEFAULT_SURFACE_CURVE_COLOR);
        assert_eq!(old.width, 4.0);

        let mut track = SurfaceCurveTrack::default();
        track
            .set_key(
                0.0,
                crate::curve::SurfaceCurveStyle {
                    visible: false,
                    opacity: 0.0,
                    color: [16, 32, 48],
                    width: 0.0,
                },
            )
            .expect("style key");
        track
            .set_key(1.25, crate::curve::SurfaceCurveStyle::default())
            .expect("style key");
        let animated = file.clone().with_surface_curve_animation(&track);
        let animated_text = animated.to_json().expect("animated curve json");
        assert!(
            animated_text.contains("\"surface_curve_animation\""),
            "{animated_text}"
        );
        let (parts, _) = DocFile::load_with_paint_and_rig_bytes_and_markers(
            animated_text.as_bytes(),
            "curves.simp",
        )
        .expect("load curve style");
        assert_eq!(parts.surface_curve_animation, track);
        let animated_bytes = animated
            .to_bytes(&paint)
            .expect("painted curve style bytes");
        let (parts, _) =
            DocFile::load_with_paint_and_rig_bytes_and_markers(&animated_bytes, "curves.simp")
                .expect("load painted curve style");
        assert_eq!(parts.surface_curve_animation, track);

        let mut bad_style = animated.clone();
        bad_style
            .surface_curve_animation
            .as_mut()
            .expect("style track")
            .keys[0]
            .opacity = 2.0;
        let error = bad_style.to_json().expect_err("bad opacity must not save");
        assert!(
            error.contains("cannot save surface curve animation"),
            "{error}"
        );
        let mut value: serde_json::Value = serde_json::from_str(&animated_text).unwrap();
        value["surface_curve_animation"]["keys"][0]["width"] = serde_json::json!(2000.0);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("bad width must not load");
        assert!(error.contains("bad surface curve key"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&animated_text).unwrap();
        value["surface_curve_animation"]["keys"][1]["time"] = serde_json::json!(0.00005);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("near-duplicate key times must not load");
        assert!(error.contains("less than 0.0001 s apart"), "{error}");
    }

    #[test]
    fn markers_round_trip_and_invalid_markers_are_refused() {
        let mesh = cube();
        let mut markers = MarkerTrack::default();
        markers.set_marker(0.0, "Start").expect("start marker");
        markers.set_marker(1.25, "Stop").expect("stop marker");
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_markers(&markers);
        let text = file.to_json().expect("markers json");
        assert!(text.contains("\"markers\""), "{text}");
        assert!(text.contains("\"Start\""), "{text}");
        let (_, loaded) =
            DocFile::load_with_paint_and_rig_bytes_and_markers(text.as_bytes(), "markers.simp")
                .expect("load markers");
        assert_eq!(loaded, markers);

        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let bytes = file.to_bytes(&paint).expect("painted marker bytes");
        let (_, loaded) =
            DocFile::load_with_paint_and_rig_bytes_and_markers(&bytes, "markers.simp")
                .expect("load painted markers");
        assert_eq!(loaded, markers);

        let mut bad = file.clone();
        bad.markers.as_mut().expect("markers").markers[0].time = -1.0;
        let error = bad.to_json().expect_err("bad marker time must not save");
        assert!(error.contains("cannot save markers"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["markers"]["markers"][0]["name"] = serde_json::json!(" ");
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("empty marker name must not load");
        assert!(error.contains("bad marker"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["markers"]["markers"][1]["name"] = serde_json::json!("Start");
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("duplicate marker names must not load");
        assert!(error.contains("unique"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["markers"]["markers"][0]["name"] = serde_json::json!(" Start");
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("untrimmed marker names must not load");
        assert!(error.contains("spaces"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["markers"]["markers"]
            .as_array_mut()
            .unwrap()
            .reverse();
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("unsorted markers must not load");
        assert!(error.contains("sorted"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["markers"]["markers"][1]["time"] = serde_json::json!(601.0);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("marker times past 600 s must not load");
        assert!(error.contains("600 s"), "{error}");

        let path =
            std::env::temp_dir().join(format!("simp-markers-check-{}.simp", std::process::id()));
        std::fs::write(&path, value.to_string()).unwrap();
        let error = DocFile::load_for_check(&path).expect_err("check refuses bad markers");
        assert!(error.contains("600 s"), "{error}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_version_zero_file_loads_with_an_empty_hair_layer() {
        let text = r#"{
            "format": "simp",
            "version": 0,
            "positions": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            "faces": [[0, 1, 2]],
            "selection": { "mode": "face", "verts": [], "edges": [], "faces": [0] }
        }"#;
        let file = DocFile::from_json(text).expect("parse version 0");
        assert!(file.hair.is_none());
        let (mesh, selection, hair) = file.to_parts().expect("load version 0");
        assert_eq!(mesh.face_count(), 1);
        assert!(selection.faces.contains(&FaceId::new(0)));
        assert_eq!(hair, Hair::default());
        assert!(hair.is_empty());

        let mesh = cube();
        let mut tagged = DocFile::from_parts(&mesh, &Selection::default(), &grown_hair(&mesh));
        tagged.version = 0;
        let (_, _, hair) = tagged.to_parts().expect("load tagged version 0");
        assert_eq!(hair, Hair::default(), "version 0 ignores a hair field");
    }

    #[test]
    fn a_newer_or_foreign_file_is_refused() {
        let mut file = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        file.version = VERSION + 1;
        assert!(file.to_parts().is_err());

        let mut file = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        file.format = "obj".into();
        assert!(file.to_parts().is_err());

        let mut file = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        file.selection.mode = "polygon".into();
        assert!(file.to_parts().is_err());
    }

    #[test]
    fn ids_the_mesh_does_not_have_are_dropped() {
        let mut file = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        file.selection.verts = vec![0, 999];
        file.selection.faces = vec![0, 42];
        let (_, selection, _) = file.to_parts().expect("load");
        assert_eq!(selection.verts.len(), 1);
        assert_eq!(selection.faces.len(), 1);
        assert!(selection.verts.contains(&VertId::new(0)));
    }

    #[test]
    fn bad_hair_in_a_file_is_refused() {
        let mesh = cube();
        let hair = grown_hair(&mesh);
        let selection = Selection::faces([FaceId::new(0)]);
        let mut file = DocFile::from_parts(&mesh, &selection, &hair);
        file.hair.as_mut().expect("hair").settings.count = 0;
        let error = file.to_parts().expect_err("bad settings");
        assert!(error.contains("hair settings"), "{error}");

        let mut file = DocFile::from_parts(&mesh, &selection, &hair);
        let first = file.hair.as_ref().expect("hair").guides[0].clone();
        file.hair.as_mut().expect("hair").guides = vec![first; MAX_GUIDES + 1];
        let error = file.to_parts().expect_err("too many guides");
        assert!(error.contains("too many hair guides"), "{error}");

        let mut file = DocFile::from_parts(&mesh, &selection, &hair);
        file.hair.as_mut().expect("hair").guides[0].points[0][0] = f32::NAN;
        let error = file.to_parts().expect_err("NaN point");
        assert!(error.contains("not finite"), "{error}");
    }

    #[test]
    fn invalid_hair_is_refused_before_save() {
        let mesh = cube();
        let bad = Hair::new(HairSettings {
            count: 0,
            ..HairSettings::default()
        });
        let file = DocFile::from_parts(&mesh, &Selection::default(), &bad);
        let error = file.to_json().expect_err("invalid settings must not save");
        assert!(error.contains("hair settings"), "{error}");

        let mut hair = Hair::new(HairSettings::default());
        hair.guides_mut().push(Guide {
            points: vec![Vec3::ZERO, Vec3::new(f32::NAN, 0.0, 0.0)],
            root_normal: Vec3::Y,
        });
        let file = DocFile::from_parts(&mesh, &Selection::default(), &hair);
        let error = file.to_json().expect_err("non-finite guide must not save");
        assert!(error.contains("not finite"), "{error}");
    }

    #[test]
    fn doc_file_bytes_round_trip_plain_and_painted() {
        let mesh = cube();
        let plain = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default());
        let bytes = plain.to_bytes(&Paint::default()).expect("plain bytes");
        let loaded =
            DocFile::load_with_paint_and_rig_bytes(&bytes, "inline.simp").expect("load plain");
        assert_eq!(loaded.mesh.face_count(), mesh.face_count());
        assert!(!loaded.paint.is_active());

        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let bytes = plain.to_bytes(&paint).expect("painted bytes");
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let loaded =
            DocFile::load_with_paint_and_rig_bytes(&bytes, "painted.simp").expect("load painted");
        assert_eq!(loaded.mesh.face_count(), mesh.face_count());
        assert!(loaded.paint.is_active());
        assert_eq!(loaded.paint.resolution(), 64);

        let error = DocFile::load_with_paint_and_rig_bytes(b"not a simp", "bad.simp")
            .expect_err("bad bytes must fail");
        assert!(error.contains("JSON"), "{error}");
        let error = DocFile::load_with_paint_and_rig_bytes(&[0xFF, 0xFE], "bad.simp")
            .expect_err("non UTF-8 bytes must fail");
        assert!(error.contains("bad.simp"), "{error}");
    }

    #[test]
    fn a_file_is_written_and_read_back() {
        let mesh = cube();
        let selection = Selection::faces([FaceId::new(1)]);
        let hair = grown_hair(&mesh);
        let file = DocFile::from_parts(&mesh, &selection, &hair);
        let path = std::env::temp_dir().join(format!("simp-io-{}.simp", std::process::id()));
        file.save(&path).expect("save");
        let (loaded, loaded_selection, loaded_hair) = DocFile::load(&path).expect("load");
        assert_eq!(loaded, mesh);
        assert!(loaded_selection.faces.contains(&FaceId::new(1)));
        assert_eq!(loaded_hair, hair);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_missing_file_reports_its_name() {
        let path = std::env::temp_dir().join("simp-does-not-exist.simp");
        let err = DocFile::load(&path).expect_err("must fail");
        assert!(err.contains("simp-does-not-exist.simp"), "{err}");
    }

    #[test]
    fn a_broken_polygon_list_is_refused() {
        let mut file = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        file.faces.push(vec![0, 1]);
        assert!(file.to_parts().is_err(), "a two-corner face is not a face");
    }

    #[test]
    fn painted_files_save_as_zip_and_load_their_layers() {
        let mesh = cube();
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let uv = (0..64 * 64)
            .find(|index| paint.coverage()[*index] != 0)
            .map(|index| {
                [
                    ((index % 64) as f32 + 0.5) / 64.0,
                    ((index / 64) as f32 + 0.5) / 64.0,
                ]
            })
            .expect("covered texel");
        paint
            .stroke(
                &PaintStrokeOptions {
                    channel: Channel::Base,
                    layer: 0,
                    color: [200, 30, 40],
                    value: 1.0,
                    radius: 0.1,
                    hardness: 0.5,
                    flow: 1.0,
                    opacity: 1.0,
                    erase: false,
                    invert: false,
                },
                &[PaintDab { uv, pressure: 1.0 }],
            )
            .expect("stroke");
        paint
            .set_layer(
                Channel::Base,
                0,
                Some("Paint"),
                Some(BlendMode::Multiply),
                Some(0.7),
            )
            .expect("set layer");
        let selection = Selection::faces([FaceId::new(2)]);
        let file = DocFile::from_parts(&mesh, &selection, &grown_hair(&mesh))
            .with_tessellation(Tessellation {
                level: 1,
                target: SubdivTarget::Selection,
            })
            .with_mask(&[0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0])
            .with_paint(&paint);
        let path = std::env::temp_dir().join(format!("simp-io-paint-{}.simp", std::process::id()));
        file.save_with_paint(&path, &paint).expect("save painted");
        let bytes = std::fs::read(&path).expect("read zip");
        assert!(bytes.starts_with(b"PK\x03\x04"), "painted file is a zip");
        let (loaded, loaded_selection, loaded_hair, tess, mask, loaded_paint) =
            DocFile::load_with_paint(&path).expect("load painted");
        assert_eq!(loaded, mesh);
        assert_eq!(loaded_selection, selection);
        assert_eq!(loaded_hair, grown_hair(&mesh));
        assert_eq!(tess.level, 1);
        assert_eq!(mask.len(), 8);
        assert_eq!(loaded_paint, paint);
        assert!(loaded_paint.layer(Channel::Base, 0).unwrap().name == "Paint");
        let _ = std::fs::remove_file(&path);

        let json_path =
            std::env::temp_dir().join(format!("simp-io-paint-json-{}.simp", std::process::id()));
        std::fs::write(&json_path, file.to_json().expect("json with paint meta")).unwrap();
        let error = DocFile::load_with_paint(&json_path).expect_err("bare JSON paint is refused");
        assert!(error.contains("zip container"), "{error}");
        let _ = std::fs::remove_file(&json_path);
        assert!(
            file.save(&path).is_err(),
            "painted docs need save_with_paint"
        );
        let plain = DocFile::from_parts(&mesh, &selection, &Hair::default());
        plain.save(&path).expect("unpainted still saves JSON");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with('{'), "unpainted file stays JSON");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn legacy_four_channel_painted_files_load_with_empty_new_channels() {
        let mesh = cube();
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        for channel in [
            Channel::Base,
            Channel::Roughness,
            Channel::Metalness,
            Channel::Height,
        ] {
            paint
                .fill(&crate::PaintFillOptions {
                    channel,
                    layer: 0,
                    color: [30, 60, 90],
                    value: 0.3,
                    erase: false,
                    invert: false,
                    uv: None,
                })
                .expect("fill old channel");
        }
        let mut doc =
            DocFile::from_parts(&mesh, &Selection::default(), &Hair::default()).with_paint(&paint);
        let mut legacy_meta = paint.to_meta();
        legacy_meta
            .channels
            .truncate(crate::paint::LEGACY_CHANNEL_COUNT);
        doc.paint = Some(legacy_meta);
        let layers = crate::paint::LEGACY_CHANNEL_COUNT * crate::paint::LAYER_COUNT;
        let legacy_meta_json = ContainerMeta {
            format: FORMAT.to_string(),
            version: VERSION,
            container: "zip".to_string(),
            paint_mode: None,
            vector_version: None,
            resolution: 64,
            channels: None,
            layers,
            units: Some("metres".to_string()),
            app_version: None,
            created: None,
            modified: None,
        };
        let mut entries = vec![
            (
                "doc.json".to_string(),
                doc.to_json().expect("doc json").into_bytes(),
            ),
            (
                "meta.json".to_string(),
                serde_json::to_string(&legacy_meta_json)
                    .expect("meta json")
                    .into_bytes(),
            ),
        ];
        entries.extend(paint.layer_pngs().expect("layer pngs"));
        let bytes = zip::store_bytes(&entries).expect("legacy zip");
        let (loaded, parts) =
            DocFile::load_doc_and_parts_from_bytes(&bytes, "legacy.simp").expect("load legacy");
        assert_eq!(parts.0.face_count(), mesh.face_count());
        let _ = loaded;
        let loaded_paint = &parts.5;
        assert_eq!(loaded_paint.uv(), paint.uv());
        for channel in [
            Channel::Base,
            Channel::Roughness,
            Channel::Metalness,
            Channel::Height,
        ] {
            for layer in 0..crate::paint::LAYER_COUNT {
                assert_eq!(
                    loaded_paint.layer(channel, layer),
                    paint.layer(channel, layer)
                );
            }
        }
        assert!(!loaded_paint.channel_painted(Channel::Occlusion));
        assert!(!loaded_paint.channel_painted(Channel::Emissive));
        assert_eq!(
            loaded_paint.to_meta().channels.len(),
            crate::paint::CHANNEL_COUNT
        );

        let wrong_layers = ContainerMeta {
            layers: crate::paint::CHANNEL_COUNT * crate::paint::LAYER_COUNT,
            ..legacy_meta_json
        };
        entries[1] = (
            "meta.json".to_string(),
            serde_json::to_string(&wrong_layers)
                .expect("wrong meta")
                .into_bytes(),
        );
        let bad = zip::store_bytes(&entries).expect("bad zip");
        let error = DocFile::load_doc_and_parts_from_bytes(&bad, "bad.simp")
            .expect_err("layer count and channel count must agree");
        assert!(error.contains("needs 12"), "{error}");
    }

    #[test]
    fn part_visibility_round_trips_and_invalid_parts_are_refused() {
        let mesh = Mesh::from_polygons(
            vec![
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(3.0, 0.0, 0.0),
                Vec3::new(2.0, 1.0, 0.0),
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5]],
        )
        .expect("two parts");
        let mut track = PartVisibility::default();
        track.set_key(0, 0.5, false).expect("hide key");
        track.set_key(1, 1.0, true).expect("show key");
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_part_visibility(&track);
        let text = file.to_json().expect("visibility json");
        assert!(text.contains("\"part_visibility\""), "{text}");
        let loaded = DocFile::load_with_paint_and_rig_bytes(text.as_bytes(), "visibility.simp")
            .expect("load visibility");
        assert_eq!(loaded.part_visibility, track);

        let mut bad = file.clone();
        bad.part_visibility.as_mut().expect("visibility").parts[0].part = 99;
        let error = bad
            .to_json()
            .expect_err("bad visibility part must not save");
        assert!(error.contains("cannot save part visibility"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["part_visibility"]["parts"][0]["part"] = serde_json::json!(99);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("bad visibility part must not load");
        assert!(error.contains("bad part visibility"), "{error}");

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value["part_visibility"]["parts"][0]["keys"] = serde_json::json!([]);
        let error =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "bad.simp")
                .expect_err("empty visibility path must not load");
        assert!(error.contains("has no keys"), "{error}");
    }

    #[test]
    fn pose_and_key_scales_round_trip_and_legacy_files_default_to_unit() {
        let mesh = cube();
        let mut rig = Rig::new(mesh.vert_count());
        rig.add_bone(
            "root",
            None,
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(0.0, 0.5, 0.0),
        )
        .expect("root");
        for vertex in 0..mesh.vert_count() {
            rig.set_weights(vertex, &[Influence::new(0, 1.0)])
                .expect("weights");
        }
        let mut pose = Pose::new(1);
        pose.set_scale(0, Vec3::new(2.0, 3.0, 4.0))
            .expect("pose scale");
        let mut animation = Animation::default();
        animation
            .set_key_pose_scale(0, 0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.5, 1.0, 2.0))
            .expect("scaled key");
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_rig(&rig, &pose)
            .with_animation(&animation);
        let text = file.to_json().expect("scaled json");
        assert!(text.contains("1.5"), "{text}");
        let bytes = file.to_bytes(&Paint::default()).expect("scaled bytes");
        let loaded =
            DocFile::load_with_paint_and_rig_bytes(&bytes, "scaled.simp").expect("load scaled");
        assert_eq!(loaded.pose, pose);
        assert_eq!(loaded.animation, animation);

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        for bone in value["pose"]["bones"].as_array_mut().expect("pose bones") {
            bone.as_object_mut().expect("bone").remove("scale");
        }
        for path in value["animation"]["paths"]
            .as_array_mut()
            .expect("animation paths")
        {
            for key in path["keys"].as_array_mut().expect("keys") {
                key.as_object_mut().expect("key").remove("scale");
            }
        }
        let legacy =
            DocFile::load_with_paint_and_rig_bytes(value.to_string().as_bytes(), "legacy.simp")
                .expect("load legacy scales");
        assert_eq!(legacy.pose.bone(0).expect("pose bone").scale, Vec3::ONE);
        assert_eq!(legacy.animation.keys(0)[0].scale, Vec3::ONE);
    }

    #[test]
    fn rig_skeleton_and_skin_weights_survive_save_and_load() {
        let mesh = cube();
        let mut rig = Rig::new(mesh.vert_count());
        let hips = rig
            .add_bone("hips", None, Vec3::new(0.0, -0.5, 0.0), Vec3::ZERO)
            .expect("hips");
        let spine = rig
            .add_bone("spine", Some(hips), Vec3::ZERO, Vec3::new(0.0, 0.5, 0.0))
            .expect("spine");
        for vertex in 0..mesh.vert_count() {
            let influences = if vertex % 2 == 0 {
                vec![Influence::new(spine, 0.75), Influence::new(hips, 0.25)]
            } else {
                vec![Influence::new(hips, 1.0)]
            };
            rig.set_weights(vertex, &influences).expect("weights");
        }
        let pose = Pose::new(2);
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_rig(&rig, &pose);
        let rig_file = file.rig.as_ref().expect("rig stored");
        assert_eq!(rig_file.bones.len(), 2);
        assert_eq!(rig_file.bones[1].name, "spine");
        assert_eq!(rig_file.bones[1].parent, Some(hips));
        assert_eq!(rig_file.influences.len(), mesh.vert_count());
        assert_eq!(rig_file.influences[0].len(), 2);
        assert_eq!(rig_file.influences[1].len(), 1);
        let text = file.to_json().expect("json");
        assert!(text.contains("\"rig\""), "{text}");
        assert!(text.contains("\"hips\""), "{text}");
        assert!(text.contains("\"weight\":0.75"), "{text}");

        let dir = std::env::temp_dir().join(format!("simp-io-rig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let plain_path = dir.join("rig.simp");
        file.save(&plain_path).expect("save rig json");
        let RiggedParts {
            mesh: loaded,
            rig: loaded_rig,
            pose: loaded_pose,
            ..
        } = DocFile::load_with_paint_and_rig(&plain_path).expect("load rig json");
        assert_eq!(loaded, mesh);
        assert_eq!(loaded_rig, rig);
        assert_eq!(loaded_pose, pose);
        assert_eq!(loaded_rig.skeleton().bone(1).name(), "spine");
        assert_eq!(loaded_rig.skeleton().bone(1).parent(), Some(hips));
        for vertex in 0..mesh.vert_count() {
            assert_eq!(
                loaded_rig.weights().weights(vertex),
                rig.weights().weights(vertex),
                "vertex {vertex} weights"
            );
        }

        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let painted = file.with_paint(&paint);
        let painted_path = dir.join("rig-painted.simp");
        painted
            .save_with_paint(&painted_path, &paint)
            .expect("save painted rig");
        let RiggedParts {
            paint: loaded_paint,
            rig: loaded_rig,
            pose: loaded_pose,
            ..
        } = DocFile::load_with_paint_and_rig(&painted_path).expect("load painted rig");
        assert_eq!(loaded_paint, paint);
        assert_eq!(loaded_rig, rig);
        assert_eq!(loaded_pose, pose);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rig_load_and_save_reject_unweighted_vertices_and_bad_weight_sums() {
        let mesh = cube();
        let rig = Rig::auto_bone(&mesh).expect("auto bone");
        let pose = Pose::new(rig.skeleton().bone_count());
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_rig(&rig, &pose);

        let mut unweighted = file.clone();
        unweighted.rig.as_mut().expect("rig").influences[0].clear();
        let error = unweighted
            .rig
            .as_ref()
            .expect("rig")
            .to_rig(mesh.vert_count())
            .expect_err("unweighted vertex must fail");
        assert!(
            error.contains("vertex 0") && error.contains("no weights"),
            "{error}"
        );
        let error = unweighted.to_json().expect_err("unweighted save must fail");
        assert!(error.contains("no weights"), "{error}");

        let mut bad_sum = file.clone();
        bad_sum.rig.as_mut().expect("rig").influences[0] = vec![InfluenceFile {
            bone: 0,
            weight: 0.75,
        }];
        let error = bad_sum
            .rig
            .as_ref()
            .expect("rig")
            .to_rig(mesh.vert_count())
            .expect_err("bad weight sum must fail");
        assert!(error.contains("weights sum to 0.75, not 1"), "{error}");
        let error = bad_sum.to_json().expect_err("bad sum save must fail");
        assert!(error.contains("sum to 0.75"), "{error}");

        let dir = std::env::temp_dir().join(format!(
            "simp-io-rig-bad-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.simp");
        let mut value: serde_json::Value =
            serde_json::from_str(&file.to_json().expect("json")).expect("value");
        value["rig"]["influences"][0] = serde_json::json!([{"bone": 0, "weight": 0.75}]);
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
        let error = DocFile::load_with_paint_and_rig(&path).expect_err("bad file must fail");
        assert!(error.contains("sum to 0.75"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn vector_test_paint(mesh: &Mesh) -> Paint {
        use crate::paint::vector::{PaintMode, ShapeInput};
        let mut paint = Paint::unwrap_mode(mesh, 64, PaintMode::Vector).expect("vector unwrap");
        let circle = ShapeInput::from_json(
            &serde_json::json!({
                "kind": "circle",
                "center": [0.5, 0.5],
                "radius": 0.2,
                "fill": {"type": "solid", "color": "#e8c547"},
                "opacity": 0.8
            }),
            Channel::Base,
        )
        .expect("circle");
        let gradient = ShapeInput::from_json(
            &serde_json::json!({
                "kind": "rect",
                "center": [0.4, 0.4],
                "half_size": [0.1, 0.05],
                "rotation": 0.25,
                "fill": {
                    "type": "linear",
                    "from": [0.3, 0.4],
                    "to": [0.5, 0.4],
                    "stops": [
                        {"at": 0.0, "value": 0.1},
                        {"at": 1.0, "value": 0.9}
                    ]
                },
                "opacity": 1.0
            }),
            Channel::Roughness,
        )
        .expect("gradient");
        paint
            .vector_mut()
            .expect("vector")
            .add_shapes(Channel::Base, 0, &[circle])
            .expect("base shape");
        paint
            .vector_mut()
            .expect("vector")
            .add_shapes(Channel::Roughness, 1, &[gradient])
            .expect("roughness shape");
        paint
            .set_layer(
                Channel::Base,
                0,
                Some("Paint"),
                Some(BlendMode::Multiply),
                Some(0.5),
            )
            .expect("layer metadata");
        paint
    }

    #[test]
    fn vector_files_save_as_zip_and_load_their_source() {
        let mesh = cube();
        let paint = vector_test_paint(&mesh);
        let doc =
            DocFile::from_parts(&mesh, &Selection::default(), &Hair::default()).with_paint(&paint);
        assert_eq!(doc.paint_mode.as_deref(), Some("vector"));
        let bytes = doc.to_bytes(&paint).expect("vector zip bytes");
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let entries = zip::read_store(&bytes).expect("zip entries");
        for name in ["doc.json", "meta.json", "vector.json", "preview.png"] {
            assert!(entries.contains_key(name), "missing {name}");
        }
        assert!(
            !entries.keys().any(|name| name.starts_with("tex/")),
            "vector zip has no tex entries: {:?}",
            entries.keys().collect::<Vec<_>>()
        );
        let doc_json: serde_json::Value =
            serde_json::from_slice(&entries["doc.json"]).expect("doc json");
        assert_eq!(doc_json["paint_mode"], "vector");
        for channel in doc_json["paint"]["channels"].as_array().unwrap() {
            for layer in channel["layers"].as_array().unwrap() {
                assert!(layer.get("texture").is_none(), "layer: {layer}");
            }
        }
        let meta: serde_json::Value =
            serde_json::from_slice(&entries["meta.json"]).expect("meta json");
        assert_eq!(meta["paint_mode"], "vector");
        assert_eq!(meta["vector_version"], 1);
        assert_eq!(meta["channels"], 6);
        assert_eq!(meta["layers"], 18);
        assert_eq!(meta["resolution"], 64);
        let source: serde_json::Value =
            serde_json::from_slice(&entries["vector.json"]).expect("source json");
        assert_eq!(
            source,
            paint.vector_source().to_json(),
            "source vector.json matches the in-memory source"
        );
        let (loaded, parts) =
            DocFile::load_doc_and_parts_from_bytes(&bytes, "vector.simp").expect("load vector");
        assert_eq!(loaded.paint_mode.as_deref(), Some("vector"));
        assert_eq!(parts.5, paint);

        // Mode-only files stay plain JSON and load inactive with their mode.
        let mode_only = Paint::mode_only(crate::paint::vector::PaintMode::Vector);
        let mode_doc = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_paint(&mode_only);
        let bytes = mode_doc.to_bytes(&mode_only).expect("mode-only bytes");
        assert_eq!(bytes.first(), Some(&b'{'));
        let plain: serde_json::Value = serde_json::from_slice(&bytes).expect("plain json");
        assert_eq!(plain["paint_mode"], "vector");
        assert!(plain.get("paint").is_none());
        let (loaded, parts) =
            DocFile::load_doc_and_parts_from_bytes(&bytes, "mode.simp").expect("load mode-only");
        assert_eq!(loaded.paint_mode.as_deref(), Some("vector"));
        assert_eq!(parts.5, mode_only);
        assert_eq!(parts.5.mode(), crate::paint::vector::PaintMode::Vector);
        assert!(!parts.5.is_active());

        // Pixel ZIPs keep paint_mode "pixel" in doc.json and no Vector meta fields.
        let pixel = Paint::unwrap(&mesh, 64).expect("pixel unwrap");
        let pixel_doc =
            DocFile::from_parts(&mesh, &Selection::default(), &Hair::default()).with_paint(&pixel);
        let bytes = pixel_doc.to_bytes(&pixel).expect("pixel bytes");
        let entries = zip::read_store(&bytes).expect("pixel entries");
        let doc_json: serde_json::Value =
            serde_json::from_slice(&entries["doc.json"]).expect("pixel doc json");
        assert_eq!(doc_json["paint_mode"], "pixel");
        let meta: serde_json::Value =
            serde_json::from_slice(&entries["meta.json"]).expect("pixel meta json");
        assert!(meta.get("paint_mode").is_none());
        assert!(meta.get("vector_version").is_none());
        assert!(meta.get("channels").is_none());
    }

    #[test]
    fn vector_zip_format_problems_are_refused() {
        let mesh = cube();
        let paint = vector_test_paint(&mesh);
        let doc =
            DocFile::from_parts(&mesh, &Selection::default(), &Hair::default()).with_paint(&paint);
        let base = zip::read_store(&doc.to_bytes(&paint).expect("zip")).expect("entries");
        let entries_bytes = |entries: &HashMap<String, Vec<u8>>| -> Vec<u8> {
            let list: Vec<(String, Vec<u8>)> = entries
                .iter()
                .map(|(name, bytes)| (name.clone(), bytes.clone()))
                .collect();
            zip::store_bytes(&list).expect("store zip")
        };
        let edit_json = |entries: &mut HashMap<String, Vec<u8>>,
                         name: &str,
                         change: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value =
                serde_json::from_slice(&entries[name]).expect("json");
            change(&mut value);
            entries.insert(
                name.to_string(),
                serde_json::to_vec_pretty(&value).expect("json bytes"),
            );
        };
        let expect_refused = |entries: &HashMap<String, Vec<u8>>, needle: &str| {
            let bytes = entries_bytes(entries);
            let error = DocFile::load_doc_and_parts_from_bytes(&bytes, "bad-vector.simp")
                .expect_err("bad vector file must be refused");
            assert!(error.contains(needle), "expected {needle:?} in {error:?}");
        };

        let mut entries = base.clone();
        edit_json(&mut entries, "meta.json", &|value| {
            value["vector_version"] = serde_json::json!(2);
        });
        expect_refused(&entries, "vector_version");

        let mut entries = base.clone();
        edit_json(&mut entries, "meta.json", &|value| {
            value.as_object_mut().unwrap().remove("paint_mode");
        });
        expect_refused(&entries, "disagree");

        let mut entries = base.clone();
        edit_json(&mut entries, "meta.json", &|value| {
            value["channels"] = serde_json::json!(5);
        });
        expect_refused(&entries, "channels");

        let mut entries = base.clone();
        edit_json(&mut entries, "meta.json", &|value| {
            value.as_object_mut().unwrap().remove("channels");
        });
        expect_refused(&entries, "channels");

        let mut entries = base.clone();
        edit_json(&mut entries, "doc.json", &|value| {
            value["paint_mode"] = serde_json::json!("pixel");
        });
        expect_refused(&entries, "disagree");

        let mut entries = base.clone();
        edit_json(&mut entries, "doc.json", &|value| {
            value["paint"]["channels"][0]["layers"][0]["texture"] =
                serde_json::json!("tex/base/0.png");
        });
        expect_refused(&entries, "texture");

        let mut entries = base.clone();
        entries.remove("vector.json");
        expect_refused(&entries, "vector.json");

        let mut entries = base.clone();
        entries.insert("tex/base/0.png".to_string(), vec![1, 2, 3]);
        expect_refused(&entries, "tex/");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["version"] = serde_json::json!(2);
        });
        expect_refused(&entries, "version");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["extra"] = serde_json::json!(true);
        });
        expect_refused(&entries, "unknown");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["layers"][0]["shapes"][0]["extra"] = serde_json::json!(true);
        });
        expect_refused(&entries, "unknown");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["layers"][0]["shapes"][0]["fill"] =
                serde_json::json!({"type": "solid", "value": 0.5});
        });
        expect_refused(&entries, "must use");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            let shapes = value["layers"][0]["shapes"].as_array_mut().unwrap();
            let mut added = shapes[0].clone();
            added["id"] = serde_json::json!(3);
            added["extra"] = serde_json::json!(true);
            shapes.push(added);
        });
        expect_refused(&entries, "unknown shape");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["layers"][4]["shapes"][0]["id"] = serde_json::json!(1);
        });
        expect_refused(&entries, "duplicate");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["next_shape_id"] = serde_json::json!(2);
        });
        expect_refused(&entries, "less than next_shape_id");

        let mut entries = base.clone();
        edit_json(&mut entries, "vector.json", &|value| {
            value["layers"].as_array_mut().unwrap().pop();
        });
        expect_refused(&entries, "18 layer");

        // Pixel ZIPs refuse vector.json and explicit channel mismatches.
        let pixel = Paint::unwrap(&mesh, 64).expect("pixel unwrap");
        let pixel_doc =
            DocFile::from_parts(&mesh, &Selection::default(), &Hair::default()).with_paint(&pixel);
        let mut pixel_entries = zip::read_store(&pixel_doc.to_bytes(&pixel).expect("pixel zip"))
            .expect("pixel entries");
        pixel_entries.insert("vector.json".to_string(), b"{}".to_vec());
        expect_refused(&pixel_entries, "vector.json");

        let mut pixel_entries = zip::read_store(&pixel_doc.to_bytes(&pixel).expect("pixel zip"))
            .expect("pixel entries");
        edit_json(&mut pixel_entries, "meta.json", &|value| {
            value["channels"] = serde_json::json!(4);
        });
        expect_refused(&pixel_entries, "channels");

        // Plain JSON keeps mode-only loading but refuses unknown modes.
        let plain_doc = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default());
        let mut value = serde_json::to_value(&plain_doc).unwrap();
        value["paint_mode"] = serde_json::json!("sketch");
        let error = DocFile::load_doc_and_parts_from_bytes(
            serde_json::to_string(&value).unwrap().as_bytes(),
            "bad-mode.simp",
        )
        .expect_err("unknown mode refused");
        assert!(error.contains("unknown paint_mode"), "{error}");
    }

    #[test]
    fn saves_replace_targets_by_rename_and_clean_up_temp_files() {
        let dir = std::env::temp_dir().join(format!("simp-io-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mesh = cube();
        let plain = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default());
        let json_path = dir.join("model.simp");
        plain.save(&json_path).expect("first save");
        #[cfg(unix)]
        let first_json_inode = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata(&json_path).unwrap().ino()
        };
        plain.save(&json_path).expect("second save");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_ne!(
                first_json_inode,
                std::fs::metadata(&json_path).unwrap().ino(),
                "a JSON save must replace the file by renaming a temp file"
            );
        }

        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let painted_path = dir.join("painted.simp");
        plain
            .save_with_paint(&painted_path, &paint)
            .expect("first painted save");
        #[cfg(unix)]
        let first_painted_inode = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata(&painted_path).unwrap().ino()
        };
        plain
            .save_with_paint(&painted_path, &paint)
            .expect("second painted save");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_ne!(
                first_painted_inode,
                std::fs::metadata(&painted_path).unwrap().ino(),
                "a painted save must replace the file by renaming a temp file"
            );
        }

        let before = std::fs::read(&json_path).expect("read old save");
        let mut changed = plain.clone();
        changed.shade_angle_deg = 45.0;
        let mut tmp_name = json_path.file_name().unwrap().to_os_string();
        tmp_name.push(format!(".{}.tmp", std::process::id()));
        let hold = json_path.with_file_name(tmp_name);
        std::fs::create_dir(&hold).unwrap();
        let error = changed
            .save(&json_path)
            .expect_err("a temp path directory blocks the save");
        assert!(error.contains("model.simp"), "{error}");
        assert_eq!(
            std::fs::read(&json_path).unwrap(),
            before,
            "a failed save must leave the old save bytes unchanged"
        );
        std::fs::remove_dir(&hold).unwrap();

        let temp_files = || {
            std::fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.ends_with(".tmp"))
                .collect::<Vec<_>>()
        };
        assert!(
            temp_files().is_empty(),
            "temp files left: {:?}",
            temp_files()
        );

        let blocked = dir.join("blocked.simp");
        std::fs::create_dir(&blocked).unwrap();
        let error = plain
            .save(&blocked)
            .expect_err("cannot rename over a directory");
        assert!(error.contains("blocked.simp"), "{error}");
        assert!(blocked.is_dir(), "the failed save must keep the target");
        assert!(
            temp_files().is_empty(),
            "a failed save must remove the temp file: {:?}",
            temp_files()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_write_compact_json_and_stream_the_same_entries() {
        let dir = std::env::temp_dir().join(format!(
            "simp-io-compact-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mesh = cube();
        let plain = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default());

        // Plain JSON is compact in memory and on disk, and the on-disk bytes
        // match to_bytes exactly.
        let text = plain.to_json().expect("json");
        assert!(
            text.starts_with("{\"format\":\"simp\""),
            "{}",
            &text[..60.min(text.len())]
        );
        assert!(!text.contains('\n'), "compact JSON has no line breaks");
        let plain_path = dir.join("plain.simp");
        plain.save(&plain_path).expect("save plain");
        assert_eq!(
            std::fs::read(&plain_path).expect("read plain"),
            text.as_bytes(),
            "plain save writes the compact JSON"
        );
        assert_eq!(
            plain.to_bytes(&Paint::default()).expect("plain bytes"),
            text.as_bytes()
        );

        // Pixel ZIP: save_with_paint and to_bytes hold the same entries, and
        // every JSON entry is compact.
        let mut pixel = Paint::unwrap(&mesh, 64).expect("unwrap");
        let res = pixel.resolution() as usize;
        let mut covered = None;
        for y in 0..res {
            for x in 0..res {
                if pixel.coverage()[y * res + x] != 0 {
                    covered = Some([(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32]);
                    break;
                }
            }
            if covered.is_some() {
                break;
            }
        }
        let uv = covered.expect("covered texel");
        pixel
            .stroke(
                &crate::paint::PaintStrokeOptions {
                    channel: Channel::Base,
                    layer: 0,
                    color: [200, 30, 40],
                    value: 1.0,
                    radius: 0.1,
                    hardness: 0.5,
                    flow: 1.0,
                    opacity: 1.0,
                    erase: false,
                    invert: false,
                },
                &[crate::paint::PaintDab { uv, pressure: 1.0 }],
            )
            .expect("stroke");
        let pixel_doc = plain.clone().with_paint(&pixel);
        let memory = pixel_doc.to_bytes(&pixel).expect("pixel bytes");
        let pixel_path = dir.join("painted.simp");
        pixel_doc
            .save_with_paint(&pixel_path, &pixel)
            .expect("save painted");
        let saved = std::fs::read(&pixel_path).expect("read painted");
        let saved_entries = zip::read_store(&saved).expect("saved zip");
        let memory_entries = zip::read_store(&memory).expect("memory zip");
        let mut saved_names: Vec<&String> = saved_entries.keys().collect();
        let mut memory_names: Vec<&String> = memory_entries.keys().collect();
        saved_names.sort();
        memory_names.sort();
        assert_eq!(saved_names, memory_names);
        assert_eq!(
            saved_entries["doc.json"],
            pixel_doc.to_json().expect("pixel doc json").as_bytes(),
            "streamed doc.json matches the full DocFile JSON"
        );
        for name in &saved_names {
            let saved_data = &saved_entries[*name];
            let memory_data = &memory_entries[*name];
            if *name == "meta.json" {
                let mut saved_meta: serde_json::Value =
                    serde_json::from_slice(saved_data).expect("saved meta");
                let mut memory_meta: serde_json::Value =
                    serde_json::from_slice(memory_data).expect("memory meta");
                for meta in [&mut saved_meta, &mut memory_meta] {
                    meta["created"] = serde_json::Value::Null;
                    meta["modified"] = serde_json::Value::Null;
                }
                assert_eq!(saved_meta, memory_meta, "meta.json content differs");
            } else {
                assert_eq!(saved_data, memory_data, "{name} differs");
            }
            if name.ends_with(".json") {
                assert!(!saved_data.contains(&b'\n'), "{name} must be compact JSON");
            }
        }
        for name in ["doc.json", "meta.json"] {
            assert!(!saved_entries[name].is_empty());
        }

        // Vector ZIP: vector.json and meta.json are compact, there are no
        // layer PNGs, and the file still loads back to the same paint.
        let vector = vector_test_paint(&mesh);
        let vector_doc = plain.with_paint(&vector);
        let vector_path = dir.join("vector.simp");
        vector_doc
            .save_with_paint(&vector_path, &vector)
            .expect("save vector");
        let bytes = std::fs::read(&vector_path).expect("read vector");
        let entries = zip::read_store(&bytes).expect("vector zip");
        assert_eq!(
            entries["doc.json"],
            vector_doc.to_json().expect("vector doc json").as_bytes(),
            "streamed vector doc.json matches the full DocFile JSON"
        );
        for name in ["doc.json", "meta.json", "vector.json"] {
            assert!(entries.contains_key(name), "missing {name}");
            assert!(
                !entries[name].contains(&b'\n'),
                "{name} must be compact JSON"
            );
            assert_eq!(
                entries[name].first(),
                Some(&b'{'),
                "{name} is a JSON object"
            );
        }
        assert!(!entries.keys().any(|name| name.starts_with("tex/")));
        let (loaded, parts) =
            DocFile::load_doc_and_parts_from_bytes(&bytes, "vector.simp").expect("load vector");
        assert_eq!(loaded.paint_mode.as_deref(), Some("vector"));
        assert_eq!(parts.5, vector);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_validates_before_creating_a_temp_file() {
        let dir = std::env::temp_dir().join(format!(
            "simp-io-validate-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let blocked = dir.join("blocked.simp");
        std::fs::create_dir(&blocked).unwrap();
        let mut doc = DocFile::from_parts(&cube(), &Selection::default(), &Hair::default());
        doc.shade_angle_deg = f32::NAN;
        for error in [
            doc.save(&blocked).expect_err("invalid shade angle"),
            doc.save_with_paint(&blocked, &Paint::default())
                .expect_err("invalid shade angle"),
        ] {
            assert!(error.contains("shade angle"), "{error}");
        }
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, vec![std::ffi::OsString::from("blocked.simp")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
