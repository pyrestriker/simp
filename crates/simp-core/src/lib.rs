//! SIMP geometry core.
//!
//! [`mesh::Mesh`] is the half-edge mesh the editor edits. [`tri::TriMesh`] is the
//! flat triangle list the renderer draws. [`hair::Hair`] holds guide strands and
//! builds ribbon triangles. Spike S0 settled that topology is ours: `smesh` was
//! rejected, so this module owns the links.

pub mod bake;
pub mod camera;
pub mod card;
pub mod check;
pub mod cloth;
pub mod curve;
pub mod export_loss;
pub mod hair;
pub mod history;
pub mod io;
pub mod marker;
pub mod material;
pub mod mesh;
pub mod paint;
pub mod rig;
pub mod sculpt;
pub mod smooth;
pub mod tri;
pub mod vector_export;
pub mod visibility;

pub use bake::BakedGeometry;
pub use camera::{
    CameraError, CameraKeyframe, CameraPose, CameraTrack, MAX_CAMERA_DISTANCE, MAX_CAMERA_PITCH,
    MIN_CAMERA_DISTANCE,
};
pub use card::{CardBake, CardSettings, Coverage};
pub use check::CheckReport;
pub use cloth::{ClothOptions, ClothReport};
pub use curve::{
    DEFAULT_SURFACE_CURVE_COLOR, DEFAULT_SURFACE_CURVE_WIDTH, FaceFrame, MAX_SURFACE_CURVE_TIME,
    MAX_SURFACE_CURVE_WIDTH, SURFACE_CURVE_KEY_TIME_EPSILON, SURFACE_CURVE_SEGMENTS, SurfaceCurve,
    SurfaceCurveKey, SurfaceCurveStyle, SurfaceCurveTrack, SurfaceCurves, validate_curve,
};
pub use hair::{
    Falloff, Guide, Hair, HairKeyError, HairKeyframe, HairModel, HairSettings, HairTrack,
    StrokeDab, StrokeOptions, StrokeTool,
};
pub use history::History;
pub use io::DocFile;
pub use marker::{MAX_MARKER_NAME_LEN, MAX_MARKER_TIME, MarkerError, MarkerTrack, TimelineMarker};
pub use material::{MESH_BASE_COLOR, MESH_ROUGHNESS, linear_to_srgb, srgb_to_linear};
pub use mesh::{
    Axis, EdgeId, FaceId, HeId, Mesh, MeshError, Mode, OpError, Polys, Report, Selection, VertId,
    generate, ops, primitives,
};
pub use paint::{
    BlendMode, Channel, Fill, GradientStop, Paint, PaintDab, PaintFillOptions, PaintMeta,
    PaintMode, PaintStrokeOptions, Shape, ShapeInput, ShapeKind, UvLayout, Value, VectorLayer,
    VectorPaint,
};
pub use rig::{
    Animation, AnimationError, AnimationPreset, AutoBoneError, Bone, BoneEditPart, BoneKeyframe,
    BoneMotion, BonePath, BonePose, DEFAULT_DISTANCE_POWER, DEFAULT_WEIGHT_RADIUS,
    DEFAULT_WEIGHT_STRENGTH, Influence, MAIN_BONES, MAX_BONES, MAX_CURVATURE_POINTS,
    MAX_DISTANCE_POWER, MAX_INFLUENCES, MIN_BONE_LENGTH, MIN_CURVATURE_POINTS, MIN_DISTANCE_POWER,
    PRESET_SAMPLE_COUNT, PhaseRole, Pose, PoseError, PresetError, ProceduralAnimation,
    ProceduralError, Rig, RigError, RoundPath, RoundPhase, SWIRL_PINK, SWIRL_RADIUS_RATIO,
    ShufflePath, Skeleton, SkeletonError, SkinWeights, WEIGHT_SUM_TOLERANCE, WeightDab,
    WeightError, WeightPaintError, WeightPaintMode, Wiggle, auto_bone, distance_weights,
    paint_weights,
};
pub use sculpt::{Brush, MaskOptions, SculptDab, SculptOptions, paint_mask, stroke};
pub use smooth::{SubdivTarget, Tessellation, subdivide, subdivide_with_selection};
pub use tri::{TriMesh, grid_lines};
pub use visibility::{PartVisibility, PartVisibilityError, PartVisibilityKey, PartVisibilityPath};
