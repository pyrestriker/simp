//! SIMP command registry.
//!
//! One command list drives the GUI, `simp cmd`, and the MCP server (plan §7).
//! Every command takes JSON params and changes the [`Document`] through the same
//! op the GUI button calls.

#[cfg(not(target_arch = "wasm32"))]
pub mod card_check;
pub mod docs;
#[cfg(not(target_arch = "wasm32"))]
pub use card_check::{CardCheckReport, check_card};

use std::collections::BTreeSet;

use glam::{EulerRot, Quat, Vec3};
use serde::Deserialize;
use serde_json::{Value, json};
use simp_core::generate::{GENERATOR_COLOR_COUNT, GeneratorPattern};
use simp_core::{
    Animation, AnimationPreset, Axis, BlendMode, CameraTrack, Channel, FaceId, Falloff, Hair,
    HairTrack, History, MarkerTrack, Mesh, Mode, OpError, Paint, PaintDab, PaintFillOptions,
    PaintMode, PaintStrokeOptions, PartVisibility, Pose, Rig, Selection, ShapeInput, StrokeDab,
    StrokeOptions, StrokeTool, SubdivTarget, SurfaceCurve, SurfaceCurveStyle, SurfaceCurveTrack,
    SurfaceCurves, Tessellation, WeightDab, WeightPaintMode, cloth, distance_weights, generate,
    ops, paint_weights, primitives, smooth,
};
use std::collections::BTreeMap;

/// Undo depth. Plan §5.4 caps history at 100 steps.
const HISTORY_CAP: usize = 100;

/// Segments around a circle, or along an arc or Bezier curve, when
/// `mesh.draw` is not told.
pub const DRAW_SEGMENTS: u32 = 8;

#[derive(Clone, Debug)]
pub struct DocState {
    mesh: Mesh,
    selection: Selection,
    hair: Hair,
    tessellation: Tessellation,
    mask: Vec<f32>,
    paint: Paint,
    rig: Rig,
    pose: Pose,
    animation: Animation,
    camera: CameraTrack,
    part_visibility: PartVisibility,
    hair_animation: HairTrack,
    markers: MarkerTrack,
    surface_curves: SurfaceCurves,
    surface_curve_animation: SurfaceCurveTrack,
}

/// Document state the commands act on.
#[derive(Clone, Debug)]
pub struct Document {
    pub mesh: Mesh,
    pub selection: Selection,
    pub hair: Hair,
    /// Live Catmull-Clark preview applied above the editable cage.
    pub tessellation: Tessellation,
    /// Per-vertex sculpt mask, one value in 0..=1 per vertex. Empty means the
    /// mesh is unmasked.
    pub mask: Vec<f32>,
    /// Paint UV layout and layer stacks.
    pub paint: Paint,
    /// Skeleton and skin weights for the rig.
    pub rig: Rig,
    /// Local bone pose for preview deformation.
    pub pose: Pose,
    /// Keyframed model-space bone paths.
    pub animation: Animation,
    /// Keyed orbit camera values used by timed shots and playback.
    pub camera: CameraTrack,
    /// Keyed visibility of connected mesh parts.
    pub part_visibility: PartVisibility,
    /// Keyed transforms of the hair layer, applied about each guide root.
    pub hair_animation: HairTrack,
    /// Named timeline markers, for example Start and Stop of animation sections.
    pub markers: MarkerTrack,
    /// Bezier curves stored on one face each, in face-local coordinates.
    pub surface_curves: SurfaceCurves,
    /// Animated style shared by all surface curves.
    pub surface_curve_animation: SurfaceCurveTrack,
    /// Steps to return to, oldest first. The preview, sculpt mask, paint, rig
    /// and pose are part of a step so undo restores them with the mesh.
    pub history: History<DocState>,
    /// Name of the last command that changed the document.
    pub last_command: Option<String>,
    /// Monotonic counter bumped whenever the saved document state changes.
    /// Read-only and no-op commands leave it unchanged.
    revision: u64,
    /// Pending structured report set by the current command. Private and not
    /// part of history; cleared at the start of every run.
    report: Option<Value>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            mesh: Mesh::default(),
            selection: Selection::default(),
            hair: Hair::default(),
            tessellation: Tessellation::default(),
            mask: Vec::new(),
            paint: Paint::default(),
            rig: Rig::new(0),
            pose: Pose::new(0),
            animation: Animation::default(),
            camera: CameraTrack::default(),
            part_visibility: PartVisibility::default(),
            hair_animation: HairTrack::default(),
            markers: MarkerTrack::default(),
            surface_curves: SurfaceCurves::new(),
            surface_curve_animation: SurfaceCurveTrack::default(),
            history: History::new(HISTORY_CAP),
            last_command: None,
            revision: 0,
            report: None,
        }
    }
}

impl Document {
    /// Monotonic counter of saved document changes. Edits, drags, undo, redo
    /// and loads bump it; read-only and no-op commands do not.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Refuse a topology edit while surface curves exist. The message tells
    /// the user to bake the curves first.
    pub fn refuse_surface_curve_edit(&self, action: &str) -> Result<(), String> {
        if self.surface_curves.is_empty() {
            Ok(())
        } else {
            Err(format!("bake the surface curves first before {action}"))
        }
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    fn record_change(&mut self, before: DocState) {
        self.history.record(before);
        self.touch();
    }

    /// Replace the selection and count a real change.
    pub fn set_selection(&mut self, selection: Selection) {
        if self.selection != selection {
            self.selection = selection;
            self.touch();
        }
    }

    /// Change the live tessellation preview and count a real change.
    pub fn set_tessellation_preview(&mut self, tessellation: Tessellation) {
        if self.tessellation != tessellation {
            self.tessellation = tessellation;
            self.touch();
        }
    }

    /// Clear the selection and count it only when it was not empty.
    pub fn clear_selection(&mut self) {
        self.edit_selection(|selection, _mesh| selection.clear());
    }

    /// Run an in-place selection change and count it only when it changes.
    fn edit_selection(&mut self, change: impl FnOnce(&mut Selection, &Mesh)) {
        let before = self.selection.clone();
        change(&mut self.selection, &self.mesh);
        if self.selection != before {
            self.touch();
        }
    }

    /// Store a structured report for the current command.
    pub fn set_report(&mut self, report: Value) {
        self.report = Some(report);
    }

    /// Take the pending report, if any, and leave none pending.
    pub fn take_report(&mut self) -> Option<Value> {
        self.report.take()
    }

    /// The mesh that is drawn and exported: the cage with the live
    /// Catmull-Clark preview applied, or the cage at level 0.
    pub fn effective_mesh(&self) -> Result<Mesh, String> {
        self.tessellation.validate()?;
        if self.tessellation.level == 0 {
            return Ok(self.mesh.clone());
        }
        if self.mesh.is_empty() {
            return Err("there is no mesh to tessellate".into());
        }
        smooth::subdivide(
            &self.mesh,
            &self.selection,
            self.tessellation.target,
            self.tessellation.level,
        )
        .map_err(op_error)
    }

    /// The live preview mesh and its face count, for the viewport and the UI
    /// cost readout. When the preview cannot be built, returns the cage.
    pub fn preview_mesh(&self) -> (Mesh, Option<String>) {
        match self.effective_mesh() {
            Ok(mesh) => (mesh, None),
            Err(error) => (self.mesh.clone(), Some(error)),
        }
    }

    /// Face count after the live preview, or the cage count when it fails.
    pub fn preview_face_count(&self) -> usize {
        self.preview_mesh().0.face_count()
    }

    /// Rebuild the pose from rest and apply all keyed bone paths at `time`.
    pub fn evaluate_animation_at(&mut self, time: f32) -> Result<(), String> {
        apply_animation_from_rest(&self.rig, &mut self.pose, &self.animation, time)
    }

    /// The hair layer at `time`: the saved guides with the keyed hair transform
    /// applied about each guide root. Returns the saved layer when the hair
    /// track has no keys.
    pub fn hair_at(&self, time: f32) -> Hair {
        let Some(key) = self.hair_animation.sample(time) else {
            return self.hair.clone();
        };
        self.hair
            .transformed_about_roots(key.translation, key.rotation, key.scale)
    }

    /// True when the document has bone, hair, camera, part visibility or
    /// surface curve style keys.
    pub fn has_animation_keys(&self) -> bool {
        !self.animation.is_empty()
            || !self.hair_animation.is_empty()
            || !self.camera.is_empty()
            || !self.part_visibility.is_empty()
            || !self.surface_curve_animation.is_empty()
    }

    /// True when the document has surface curve style keys.
    pub fn has_surface_curve_keys(&self) -> bool {
        !self.surface_curve_animation.is_empty()
    }

    /// Surface curve style sampled at `time`.
    pub fn surface_curve_style_at(&self, time: f32) -> SurfaceCurveStyle {
        self.surface_curve_animation.style_at(time)
    }

    /// Effective style for one curve at `time`: the curve's own colour and
    /// width when the style track has no keys, otherwise the sampled
    /// document-wide style.
    pub fn surface_curve_style_for_curve(
        &self,
        curve: &SurfaceCurve,
        time: f32,
    ) -> SurfaceCurveStyle {
        if self.surface_curve_animation.is_empty() {
            SurfaceCurveStyle {
                visible: true,
                opacity: 1.0,
                color: curve.color,
                width: curve.width,
            }
        } else {
            self.surface_curve_animation.style_at(time)
        }
    }

    /// Latest keyed time across the bone, hair, camera, part visibility and
    /// surface curve style tracks, and the last timeline marker.
    pub fn animation_end_time(&self) -> f32 {
        let bones = self
            .animation
            .paths()
            .iter()
            .filter_map(|path| path.keys.last())
            .map(|key| key.time)
            .fold(0.0f32, f32::max);
        bones
            .max(self.hair_animation.end_time())
            .max(self.camera.end_time())
            .max(self.part_visibility.end_time())
            .max(self.surface_curve_animation.end_time())
            .max(self.markers.end_time())
    }

    /// True/false for every cage face at `time`, or `None` when no part has
    /// visibility keys. Hidden parts are skipped by the viewport and shots.
    pub fn visible_faces_at(&self, time: f32) -> Option<Vec<bool>> {
        if self.part_visibility.is_empty() {
            return None;
        }
        let parts = self.mesh.face_parts();
        Some(
            parts
                .into_iter()
                .map(|part| self.part_visibility.is_visible(part as usize, time))
                .collect(),
        )
    }

    /// Visibility flags for a display mesh. `mesh` must be the cage or the
    /// live Catmull-Clark preview of the cage; returns `None` for another mesh
    /// shape such as a bevel preview.
    pub fn visible_faces_for_mesh(&self, mesh: &Mesh, time: f32) -> Option<Vec<bool>> {
        let cage = self.visible_faces_at(time)?;
        if mesh.face_count() == self.mesh.face_count() {
            return Some(cage);
        }
        let levels = self.tessellation.level;
        if levels == 0 {
            return None;
        }
        let selected: BTreeSet<usize> = match self.tessellation.target {
            SubdivTarget::Whole => (0..self.mesh.face_count()).collect(),
            SubdivTarget::Selection => self
                .selection
                .faces
                .iter()
                .map(|face| face.index())
                .filter(|index| *index < self.mesh.face_count())
                .collect(),
        };
        let mut visible = Vec::with_capacity(mesh.face_count());
        for (index, &shown) in cage.iter().enumerate() {
            let count = if selected.contains(&index) {
                let degree = self.mesh.face_degree(FaceId::new(index as u32));
                degree * 4usize.pow(u32::from(levels) - 1)
            } else {
                1
            };
            visible.extend(std::iter::repeat_n(shown, count));
        }
        (visible.len() == mesh.face_count()).then_some(visible)
    }

    /// Rest mesh positions deformed by the current pose. A rest pose returns
    /// the cage positions unchanged.
    pub fn deformed_positions(&self) -> Result<Vec<Vec3>, String> {
        let positions: Vec<Vec3> = self.mesh.positions().collect();
        if self.pose.is_rest() {
            return Ok(positions);
        }
        self.rig
            .deform(&self.pose, &positions)
            .map_err(|error| error.to_string())
    }

    /// Build the saved file record for the current document.
    pub fn file_record(&self) -> simp_core::DocFile {
        simp_core::DocFile::from_parts(&self.mesh, &self.selection, &self.hair)
            .with_tessellation(self.tessellation)
            .with_mask(&self.mask)
            .with_paint(&self.paint)
            .with_rig(&self.rig, &self.pose)
            .with_animation(&self.animation)
            .with_hair_animation(&self.hair_animation)
            .with_camera(&self.camera)
            .with_part_visibility(&self.part_visibility)
            .with_markers(&self.markers)
            .with_surface_curves(&self.surface_curves)
            .with_surface_curve_animation(&self.surface_curve_animation)
    }

    /// Save the document to memory: plain JSON, or a painted ZIP container.
    pub fn to_simp_bytes(&self) -> Result<Vec<u8>, String> {
        self.file_record().to_bytes(&self.paint)
    }

    /// Load a `.simp` document from memory and replace the document.
    pub fn load_simp_bytes(&mut self, bytes: &[u8], label: &str) -> Result<(), String> {
        let (parts, markers) =
            simp_core::DocFile::load_with_paint_and_rig_bytes_and_markers(bytes, label)?;
        let simp_core::io::RiggedParts {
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
        } = parts;
        self.replace(mesh, selection, hair);
        self.tessellation = tessellation;
        self.mask = mask;
        self.paint = paint;
        self.rig = rig;
        self.pose = pose;
        self.animation = animation;
        self.camera = camera;
        self.part_visibility = part_visibility;
        self.hair_animation = hair_animation;
        self.markers = markers;
        self.surface_curves = surface_curves;
        self.surface_curve_animation = surface_curve_animation;
        self.touch();
        Ok(())
    }

    /// Import a GLB model from memory and replace the mesh.
    pub fn import_glb_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mesh = simp_core::io::glb::import(bytes)?;
        self.replace_without_hair(mesh, Selection::default());
        self.tessellation = Tessellation::default();
        self.camera = CameraTrack::default();
        self.part_visibility = PartVisibility::default();
        self.markers.clear();
        self.touch();
        Ok(())
    }

    /// Bevel the selected edges on a copy of the mesh, without changing the
    /// document. The app calls this for the live bevel preview; `mesh.bevel`
    /// runs the same check and op when the user applies it.
    pub fn preview_bevel(
        &self,
        width: f32,
        segments: u32,
        profile: f32,
    ) -> Result<(Mesh, Selection), String> {
        self.refuse_surface_curve_edit("bevel")?;
        let edges = self.selection.edges.clone();
        check_bevel(&edges, profile)?;
        let mut mesh = self.mesh.clone();
        let selection = bevel_checked(&mut mesh, &edges, width, segments, profile)?;
        Ok((mesh, selection))
    }

    /// Auto-mesh the selected pieces on a copy of the mesh, without changing
    /// the document. The app calls this for the live preview; `mesh.auto_mesh`
    /// runs the same check and op when the user applies it.
    pub fn preview_auto_mesh(
        &self,
        bridge_distance: f32,
        smooth: bool,
        smooth_iterations: u32,
        poly: &str,
    ) -> Result<(Mesh, Selection), String> {
        let options = check_auto_mesh_options(bridge_distance, smooth, smooth_iterations, poly)?;
        self.refuse_surface_curve_edit("auto-meshing")?;
        let mut mesh = self.mesh.clone();
        let (selection, _) =
            ops::auto_mesh(&mut mesh, &self.selection, options).map_err(op_error)?;
        Ok((mesh, selection))
    }

    /// Bake every surface curve into the mesh as sampled edges, clear the
    /// curves, and record the whole change as one undo step. Returns the
    /// selected faces after baking.
    pub fn bake_surface_curves(&mut self) -> Result<Selection, String> {
        if self.surface_curves.is_empty() {
            return Err("there are no surface curves to bake".into());
        }
        self.edit_all_with_curves(|mesh, selection, _hair, _rig, _pose, curves, track| {
            *selection = ops::bake_curves(mesh, curves)?;
            curves.clear();
            track.clear();
            Ok(())
        })?;
        Ok(self.selection.clone())
    }

    /// Run a mesh change on a copy, then commit it and record one undo step.
    ///
    /// A command that fails leaves the document exactly as it was, so a bad
    /// script call cannot half-edit the model.
    pub fn edit(
        &mut self,
        change: impl FnOnce(&mut Mesh, &mut Selection) -> Result<(), String>,
    ) -> Result<(), String> {
        self.edit_with_hair(|mesh, selection, _hair| change(mesh, selection))
    }

    /// Run a change that also touches the hair layer, then commit it and record
    /// one undo step.
    fn edit_with_hair(
        &mut self,
        change: impl FnOnce(&mut Mesh, &mut Selection, &mut Hair) -> Result<(), String>,
    ) -> Result<(), String> {
        self.edit_all(|mesh, selection, hair, _rig, _pose| change(mesh, selection, hair))
    }

    /// Run a change that can touch the mesh, selection, hair, rig and pose,
    /// then commit it and record one undo step. A change that keeps the vertex
    /// count keeps the rig, pose and animation: weights are per vertex and
    /// skinning works from the rest bones, so edited rest positions still pose
    /// cleanly; whole-object transforms move the rig in the same closure. A
    /// change to the vertex count leaves the weights stale, so it clears the
    /// rig, pose and animation instead.
    fn edit_all(
        &mut self,
        change: impl FnOnce(
            &mut Mesh,
            &mut Selection,
            &mut Hair,
            &mut Rig,
            &mut Pose,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        self.edit_all_with_curves(|mesh, selection, hair, rig, pose, _curves, _track| {
            change(mesh, selection, hair, rig, pose)
        })
    }

    /// Run a change that can also replace the surface curves. A mesh change
    /// that leaves curves behind is refused unless the curves still validate
    /// on the new mesh; baking clears the curves in the same change.
    fn edit_all_with_curves(
        &mut self,
        change: impl FnOnce(
            &mut Mesh,
            &mut Selection,
            &mut Hair,
            &mut Rig,
            &mut Pose,
            &mut SurfaceCurves,
            &mut SurfaceCurveTrack,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mut mesh,
            mut selection,
            mut hair,
            tessellation,
            mask,
            mut paint,
            mut rig,
            mut pose,
            mut animation,
            camera,
            mut part_visibility,
            hair_animation,
            markers,
            mut surface_curves,
            mut surface_curve_animation,
        } = self.snapshot();
        let old_verts = self.mesh.vert_count();
        let old_faces = self.mesh.face_count();
        let old_parts = (!part_visibility.is_empty()).then(|| self.mesh.face_parts());
        change(
            &mut mesh,
            &mut selection,
            &mut hair,
            &mut rig,
            &mut pose,
            &mut surface_curves,
            &mut surface_curve_animation,
        )?;
        if !surface_curves.is_empty()
            && (mesh.vert_count() != old_verts
                || mesh.face_count() != old_faces
                || surface_curves.validate(&mesh).is_err())
        {
            return Err("bake the surface curves first before editing the mesh".into());
        }
        if rig.weights().vertex_count() != mesh.vert_count() {
            rig = Rig::new(mesh.vert_count());
            pose = Pose::new(0);
            animation = Animation::default();
        }
        if let Some(old_parts) = old_parts
            && (mesh.face_count() != old_parts.len() || mesh.face_parts() != old_parts)
        {
            part_visibility.clear();
        }
        let new_mask = if mask.len() == mesh.vert_count() {
            mask
        } else {
            Vec::new()
        };
        if paint.is_active() && !paint.uv().matches_mesh(&mesh) {
            paint = Paint::mode_only(paint.mode());
        }
        if self.mesh == mesh
            && self.selection == selection
            && self.hair == hair
            && self.mask == new_mask
            && self.paint == paint
            && self.rig == rig
            && self.pose == pose
            && self.animation == animation
            && self.camera == camera
            && self.part_visibility == part_visibility
            && self.hair_animation == hair_animation
            && self.markers == markers
            && self.surface_curves == surface_curves
            && self.surface_curve_animation == surface_curve_animation
        {
            return Ok(());
        }
        let before = DocState {
            mesh: std::mem::replace(&mut self.mesh, mesh),
            selection: std::mem::replace(&mut self.selection, selection),
            hair: std::mem::replace(&mut self.hair, hair),
            tessellation,
            mask: std::mem::replace(&mut self.mask, new_mask),
            paint: std::mem::replace(&mut self.paint, paint),
            rig: std::mem::replace(&mut self.rig, rig),
            pose: std::mem::replace(&mut self.pose, pose),
            animation: std::mem::replace(&mut self.animation, animation),
            camera: std::mem::replace(&mut self.camera, camera),
            part_visibility: std::mem::replace(&mut self.part_visibility, part_visibility),
            hair_animation,
            markers,
            surface_curves: std::mem::replace(&mut self.surface_curves, surface_curves),
            surface_curve_animation: std::mem::replace(
                &mut self.surface_curve_animation,
                surface_curve_animation,
            ),
        };
        self.record_change(before);
        Ok(())
    }

    /// Append geometry that keeps the existing vertices first, so hair, mask,
    /// paint, rig, pose and keyframe paths stay valid. New vertices get mask 0
    /// and, when a rig exists, full weight on the root bone. New faces are
    /// packed into their own free UV atlas cells so old painted faces and
    /// layers stay untouched.
    /// Append generated geometry and optionally change the paint mode and hair
    /// layer (for example to add foliage grown on the new faces), all as one
    /// undo step.
    fn append_generated_with_hair(
        &mut self,
        mesh: Mesh,
        selection: Selection,
        paint_mode: Option<PaintMode>,
        change_paint: impl FnOnce(usize, &Mesh, &mut Paint) -> Result<(), String>,
        change_hair: impl FnOnce(&mut Hair) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mesh: old_mesh,
            selection: _,
            mut hair,
            tessellation,
            mut mask,
            mut paint,
            mut rig,
            mut pose,
            animation,
            camera,
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        let old_vertices = old_mesh.vert_count();
        let new_vertices = mesh.vert_count();
        if new_vertices < old_vertices {
            return Err("a generated addition cannot remove existing vertices".into());
        }
        if let Some(mode) = paint_mode {
            paint.set_mode(mode)?;
        }
        let old_faces = old_mesh.face_count();
        paint.append_faces(&mesh, old_faces)?;
        change_paint(old_faces, &mesh, &mut paint)?;
        paint.validate(&mesh)?;
        if !mask.is_empty() {
            if mask.len() == old_vertices {
                mask.resize(new_vertices, 0.0);
            } else {
                mask.clear();
            }
        }
        if !rig.skeleton().is_empty() {
            rig.extend_vertices_weighted(new_vertices, 0)
                .map_err(|error| error.to_string())?;
            rig.validate(new_vertices)
                .map_err(|error| error.to_string())?;
            if pose.bone_count() != rig.skeleton().bone_count() {
                pose = Pose::new(rig.skeleton().bone_count());
            }
        }
        change_hair(&mut hair)?;
        let before = DocState {
            mesh: std::mem::replace(&mut self.mesh, mesh),
            selection: std::mem::replace(&mut self.selection, selection),
            hair: std::mem::replace(&mut self.hair, hair),
            tessellation,
            mask: std::mem::replace(&mut self.mask, mask),
            paint: std::mem::replace(&mut self.paint, paint),
            rig: std::mem::replace(&mut self.rig, rig),
            pose: std::mem::replace(&mut self.pose, pose),
            animation,
            camera: std::mem::replace(&mut self.camera, camera),
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.tessellation = Tessellation::default();
        self.record_change(before);
        Ok(())
    }

    /// Change the sculpt mask on a snapshot, then record one undo step.
    pub fn edit_mask(
        &mut self,
        change: impl FnOnce(&Mesh, &mut Vec<f32>) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mut mask,
            paint,
            rig,
            pose,
            animation,
            camera,
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mesh, &mut mask)?;
        if self.mask == mask {
            return Ok(());
        }
        let before = DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask: std::mem::replace(&mut self.mask, mask),
            paint,
            rig,
            pose,
            animation,
            camera: std::mem::replace(&mut self.camera, camera),
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the paint state on a snapshot, then record one undo step.
    pub fn edit_paint(
        &mut self,
        change: impl FnOnce(&Mesh, &mut Paint) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            mut paint,
            rig,
            pose,
            animation,
            camera,
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mesh, &mut paint)?;
        paint.validate(&mesh)?;
        if self.paint == paint {
            return Ok(());
        }
        let before = DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            paint: std::mem::replace(&mut self.paint, paint),
            rig,
            pose,
            animation,
            camera: std::mem::replace(&mut self.camera, camera),
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the rig and pose on a snapshot, then record one undo step.
    pub fn edit_rig(
        &mut self,
        change: impl FnOnce(&mut Rig, &mut Pose) -> Result<(), String>,
    ) -> Result<(), String> {
        self.edit_rig_and_animation(|rig, pose, _animation| change(rig, pose))
    }

    /// Change the rig, pose or keyframed paths on a snapshot, then record one
    /// undo step.
    pub fn edit_rig_and_animation(
        &mut self,
        change: impl FnOnce(&mut Rig, &mut Pose, &mut Animation) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            paint,
            mut rig,
            mut pose,
            mut animation,
            camera,
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mut rig, &mut pose, &mut animation)?;
        if pose.bone_count() != rig.skeleton().bone_count() {
            pose = Pose::new(rig.skeleton().bone_count());
        }
        if self.rig == rig && self.pose == pose && self.animation == animation {
            return Ok(());
        }
        let before = DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            paint,
            rig: std::mem::replace(&mut self.rig, rig),
            pose: std::mem::replace(&mut self.pose, pose),
            animation: std::mem::replace(&mut self.animation, animation),
            camera: std::mem::replace(&mut self.camera, camera),
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the named timeline markers on a snapshot, then record one undo
    /// step.
    pub fn edit_markers(
        &mut self,
        change: impl FnOnce(&mut MarkerTrack) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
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
            mut markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mut markers)?;
        if self.markers == markers {
            return Ok(());
        }
        let before = DocState {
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
            markers: std::mem::replace(&mut self.markers, markers),
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the keyed camera track on a snapshot, then record one undo step.
    pub fn edit_camera(
        &mut self,
        change: impl FnOnce(&mut CameraTrack) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            paint,
            rig,
            pose,
            animation,
            mut camera,
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mut camera)?;
        if self.camera == camera {
            return Ok(());
        }
        let before = DocState {
            mesh,
            selection,
            hair,
            tessellation,
            mask,
            paint,
            rig,
            pose,
            animation,
            camera: std::mem::replace(&mut self.camera, camera),
            part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the surface curves and their style track on a snapshot, then
    /// record one undo step. Removing the last curve clears the style keys.
    pub fn edit_curves(
        &mut self,
        change: impl FnOnce(&Mesh, &mut SurfaceCurves, &mut SurfaceCurveTrack) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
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
            markers,
            mut surface_curves,
            mut surface_curve_animation,
        } = self.snapshot();
        change(&mesh, &mut surface_curves, &mut surface_curve_animation)?;
        surface_curves.validate(&mesh)?;
        if surface_curves.is_empty() {
            surface_curve_animation.clear();
        }
        if self.surface_curves == surface_curves
            && self.surface_curve_animation == surface_curve_animation
        {
            return Ok(());
        }
        let before = DocState {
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
            markers,
            surface_curves: std::mem::replace(&mut self.surface_curves, surface_curves),
            surface_curve_animation: std::mem::replace(
                &mut self.surface_curve_animation,
                surface_curve_animation,
            ),
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the animated surface-curve style track on a snapshot, then record
    /// one undo step.
    pub fn edit_surface_curve_animation(
        &mut self,
        change: impl FnOnce(&mut SurfaceCurveTrack) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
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
            markers,
            surface_curves,
            mut surface_curve_animation,
        } = self.snapshot();
        change(&mut surface_curve_animation)?;
        if self.surface_curve_animation == surface_curve_animation {
            return Ok(());
        }
        let before = DocState {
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
            markers,
            surface_curves,
            surface_curve_animation: std::mem::replace(
                &mut self.surface_curve_animation,
                surface_curve_animation,
            ),
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the keyed part visibility track on a snapshot, then record one
    /// undo step.
    pub fn edit_part_visibility(
        &mut self,
        change: impl FnOnce(&mut PartVisibility) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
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
            mut part_visibility,
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mut part_visibility)?;
        if self.part_visibility == part_visibility {
            return Ok(());
        }
        let before = DocState {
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
            part_visibility: std::mem::replace(&mut self.part_visibility, part_visibility),
            hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the keyed hair transform track on a snapshot, then record one
    /// undo step.
    pub fn edit_hair_animation(
        &mut self,
        change: impl FnOnce(&mut HairTrack) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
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
            mut hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mut hair_animation)?;
        if self.hair_animation == hair_animation {
            return Ok(());
        }
        let before = DocState {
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
            hair_animation: std::mem::replace(&mut self.hair_animation, hair_animation),
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Change the hair guides and their keyed transform track together as one
    /// undo step. Used when clearing hair also removes its transform keys.
    fn edit_hair_layer(
        &mut self,
        change: impl FnOnce(&mut Hair, &mut HairTrack) -> Result<(), String>,
    ) -> Result<(), String> {
        let DocState {
            mesh,
            selection,
            mut hair,
            tessellation,
            mask,
            paint,
            rig,
            pose,
            animation,
            camera,
            part_visibility,
            mut hair_animation,
            markers,
            surface_curves,
            surface_curve_animation,
        } = self.snapshot();
        change(&mut hair, &mut hair_animation)?;
        if self.hair == hair && self.hair_animation == hair_animation {
            return Ok(());
        }
        let before = DocState {
            mesh,
            selection,
            hair: std::mem::replace(&mut self.hair, hair),
            tessellation,
            mask,
            paint,
            rig,
            pose,
            animation,
            camera,
            part_visibility,
            hair_animation: std::mem::replace(&mut self.hair_animation, hair_animation),
            markers,
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
        Ok(())
    }

    /// Replace the mesh, selection and hair as one undo step. The rig and pose
    /// reset for the new vertex count.
    fn replace(&mut self, mesh: Mesh, selection: Selection, hair: Hair) {
        self.replace_with_mode(mesh, selection, hair, None, None);
    }

    /// Replace the mesh, selection and hair as one undo step, with an optional
    /// paint mode or a complete generated paint state.
    fn replace_with_mode(
        &mut self,
        mesh: Mesh,
        selection: Selection,
        hair: Hair,
        paint_mode: Option<PaintMode>,
        paint_state: Option<Paint>,
    ) {
        let mode = paint_mode.unwrap_or(self.paint.mode());
        let paint = paint_state.unwrap_or_else(|| Paint::mode_only(mode));
        let rig = Rig::new(mesh.vert_count());
        let pose = Pose::new(0);
        let animation = Animation::default();
        let hair_animation = HairTrack::default();
        let markers = MarkerTrack::default();
        let surface_curves = std::mem::take(&mut self.surface_curves);
        let surface_curve_animation = std::mem::take(&mut self.surface_curve_animation);
        let before = DocState {
            mesh: std::mem::replace(&mut self.mesh, mesh),
            selection: std::mem::replace(&mut self.selection, selection),
            hair: std::mem::replace(&mut self.hair, hair),
            tessellation: self.tessellation,
            mask: std::mem::take(&mut self.mask),
            paint: std::mem::replace(&mut self.paint, paint),
            rig: std::mem::replace(&mut self.rig, rig),
            pose: std::mem::replace(&mut self.pose, pose),
            animation: std::mem::replace(&mut self.animation, animation),
            camera: self.camera.clone(),
            part_visibility: std::mem::take(&mut self.part_visibility),
            hair_animation: std::mem::replace(&mut self.hair_animation, hair_animation),
            markers: std::mem::replace(&mut self.markers, markers),
            surface_curves,
            surface_curve_animation,
        };
        self.record_change(before);
    }

    /// Replace the mesh and selection, keep the hair settings and clear the
    /// guides, as one undo step.
    fn replace_without_hair(&mut self, mesh: Mesh, selection: Selection) {
        let hair = Hair::new(*self.hair.settings());
        self.replace(mesh, selection, hair);
    }

    /// Record the mesh, selection and rig from before a mesh-only drag, with
    /// the current hair layer, as one undo step. Use
    /// [`Self::record_drag_with_hair`] when the drag also changes hair. A drag
    /// only moves vertices, so the pose and animation stay valid and are kept.
    /// Pass the rig from before the drag: a whole-object drag moves the rest
    /// bones, and undo must put them back.
    pub fn record_drag(&mut self, mesh: Mesh, selection: Selection, rig: Rig) {
        let hair = self.hair.clone();
        self.record_drag_state(mesh, selection, hair, rig);
    }

    /// Record the mesh, selection, hair and rig from before a hair-changing
    /// drag, as one undo step. A drag only moves vertices, so the pose and
    /// animation stay valid and are kept. Pass the rig from before the drag:
    /// a whole-object drag moves the rest bones, and undo must put them back.
    pub fn record_drag_with_hair(
        &mut self,
        mesh: Mesh,
        selection: Selection,
        hair: Hair,
        rig: Rig,
    ) {
        self.record_drag_state(mesh, selection, hair, rig);
    }

    /// Push one drag undo step: the given mesh, selection, hair and rig from
    /// before the drag, with the current mask, paint, pose, animation, camera,
    /// visibility, hair animation and markers.
    fn record_drag_state(&mut self, mesh: Mesh, selection: Selection, hair: Hair, rig: Rig) {
        let old_parts = (!self.part_visibility.is_empty()).then(|| self.mesh.face_parts());
        self.record_change(DocState {
            mesh,
            selection,
            hair,
            tessellation: self.tessellation,
            mask: self.mask.clone(),
            paint: self.paint.clone(),
            rig,
            pose: self.pose.clone(),
            animation: self.animation.clone(),
            camera: self.camera.clone(),
            part_visibility: self.part_visibility.clone(),
            hair_animation: self.hair_animation.clone(),
            markers: self.markers.clone(),
            surface_curves: self.surface_curves.clone(),
            surface_curve_animation: self.surface_curve_animation.clone(),
        });
        if let Some(old_parts) = old_parts
            && (self.mesh.face_count() != old_parts.len() || self.mesh.face_parts() != old_parts)
        {
            self.part_visibility.clear();
        }
    }

    /// Record the paint from before a paint drag, with the current mesh, as one
    /// undo step.
    pub fn record_drag_with_paint(&mut self, paint: Paint) {
        self.record_change(DocState {
            mesh: self.mesh.clone(),
            selection: self.selection.clone(),
            hair: self.hair.clone(),
            tessellation: self.tessellation,
            mask: self.mask.clone(),
            paint,
            rig: self.rig.clone(),
            pose: self.pose.clone(),
            animation: self.animation.clone(),
            camera: self.camera.clone(),
            part_visibility: self.part_visibility.clone(),
            hair_animation: self.hair_animation.clone(),
            markers: self.markers.clone(),
            surface_curves: self.surface_curves.clone(),
            surface_curve_animation: self.surface_curve_animation.clone(),
        });
    }

    /// Step back one edit. Returns false when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let previous = self.history.undo(self.snapshot());
        self.restore(previous)
    }

    /// Step forward one edit. Returns false when there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let previous = self.history.redo(self.snapshot());
        self.restore(previous)
    }

    fn snapshot(&self) -> DocState {
        DocState {
            mesh: self.mesh.clone(),
            selection: self.selection.clone(),
            hair: self.hair.clone(),
            tessellation: self.tessellation,
            mask: self.mask.clone(),
            paint: self.paint.clone(),
            rig: self.rig.clone(),
            pose: self.pose.clone(),
            animation: self.animation.clone(),
            camera: self.camera.clone(),
            part_visibility: self.part_visibility.clone(),
            hair_animation: self.hair_animation.clone(),
            markers: self.markers.clone(),
            surface_curves: self.surface_curves.clone(),
            surface_curve_animation: self.surface_curve_animation.clone(),
        }
    }

    fn restore(&mut self, state: Option<DocState>) -> bool {
        let Some(DocState {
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
            markers,
            surface_curves,
            surface_curve_animation,
        }) = state
        else {
            return false;
        };
        self.mesh = mesh;
        self.selection = selection;
        self.hair = hair;
        self.tessellation = tessellation;
        self.mask = mask;
        self.paint = paint;
        self.rig = rig;
        self.pose = pose;
        self.animation = animation;
        self.camera = camera;
        self.part_visibility = part_visibility;
        self.hair_animation = hair_animation;
        self.markers = markers;
        self.surface_curves = surface_curves;
        self.surface_curve_animation = surface_curve_animation;
        self.touch();
        true
    }
}

/// One command: an id, a one-line summary, and a handler.
pub struct Command {
    pub id: &'static str,
    pub summary: &'static str,
    handler: fn(&mut Document, &Value) -> Result<(), String>,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command").field("id", &self.id).finish()
    }
}

/// Every command, in menu order. The GUI, the CLI and MCP all read this list.
pub const COMMANDS: &[Command] = &[
    Command {
        id: "mesh.add_primitive",
        summary: "Replace the mesh and clear the selection with a low-poly or high-poly primitive: cube, plane, cylinder, cone, icosphere or quadsphere",
        handler: add_primitive,
    },
    Command {
        id: "mesh.append_primitive",
        summary: "Add a low-poly or high-poly primitive beside the current mesh (or at translate) and select its new faces",
        handler: append_primitive,
    },
    Command {
        id: "mesh.generate",
        summary: "Add a deterministic low-poly or high-poly procedural shape (plant, tree, creature, platform, rock, tool, building, office, interior or everyday item) beside the current model",
        handler: generate_mesh,
    },
    Command {
        id: "mesh.extrude",
        summary: "Pull the selected faces along their region normal by distance metres (negative pushes in); moved top faces stay selected",
        handler: extrude,
    },
    Command {
        id: "mesh.inset",
        summary: "Inset the selected faces by thickness metres",
        handler: inset,
    },
    Command {
        id: "mesh.auto_mesh",
        summary: "Auto-mesh the selected pieces into one shape across gaps up to bridge distance metres, with optional smoothing and a tris or quads preference",
        handler: auto_mesh,
    },
    Command {
        id: "mesh.bevel",
        summary: "Bevel the selected edges by width metres (needs edge selection), with 1-4 segments and a 0..1 profile",
        handler: bevel,
    },
    Command {
        id: "mesh.loop_cut",
        summary: "Cut the quad ring through the first selected edge, at position 0..1",
        handler: loop_cut,
    },
    Command {
        id: "mesh.tessellate",
        summary: "Catmull-Clark subdivide the mesh or selection at levels 0-3, as a preview or baked",
        handler: tessellate,
    },
    Command {
        id: "mesh.delete",
        summary: "Delete the selected elements",
        handler: delete,
    },
    Command {
        id: "mesh.merge_by_distance",
        summary: "Weld vertices closer than distance metres",
        handler: merge_by_distance,
    },
    Command {
        id: "mesh.mirror",
        summary: "Mirror across the X, Y or Z plane, with or without weld",
        handler: mirror,
    },
    Command {
        id: "mesh.transform",
        summary: "Move, rotate or scale the selection about its pivot; a whole-object edit also moves hair",
        handler: transform,
    },
    Command {
        id: "mesh.draw",
        summary: "Draw a line, rectangle, circle, arc, Bezier curve or polyline on a face and split it; closed shapes select the drawn region",
        handler: draw,
    },
    Command {
        id: "surface.curve.add",
        summary: "Add a cubic Bezier curve on one face in face-local coordinates without splitting the mesh",
        handler: surface_curve_add,
    },
    Command {
        id: "surface.curve.remove",
        summary: "Remove a surface curve by id",
        handler: surface_curve_remove,
    },
    Command {
        id: "surface.curve.set_style",
        summary: "Set a surface curve's own colour and pixel width",
        handler: surface_curve_set_style,
    },
    Command {
        id: "surface.curve.bake",
        summary: "Bake all surface curves into mesh edges and clear them and their style keys, so push/pull and bevel run again",
        handler: surface_curve_bake,
    },
    Command {
        id: "surface.curve.set_key",
        summary: "Set or replace a surface curve style key at a time in seconds: visibility, opacity, colour and pixel width",
        handler: surface_curve_set_key,
    },
    Command {
        id: "surface.curve.remove_key",
        summary: "Remove the surface curve style key nearest a time in seconds",
        handler: surface_curve_remove_key,
    },
    Command {
        id: "surface.curve.move_key",
        summary: "Retime the nearest surface curve style key within 0.05 s of from to to, replacing a key at the target time",
        handler: surface_curve_move_key,
    },
    Command {
        id: "surface.curve.clear_keys",
        summary: "Clear every surface curve style key",
        handler: surface_curve_clear_keys,
    },
    Command {
        id: "mesh.split_face",
        summary: "Split every face a closed loop crosses",
        handler: split_face,
    },
    Command {
        id: "mesh.push_pull",
        summary: "Push or pull the selected faces along their normals",
        handler: push_pull,
    },
    Command {
        id: "mesh.cut",
        summary: "Cut along a path, joined or apart, and keep both sides or one",
        handler: cut,
    },
    Command {
        id: "mesh.slice",
        summary: "Slice with a plane into two closed halves, like a knife",
        handler: slice,
    },
    Command {
        id: "smooth.shade",
        summary: "Set the soft-normal angle threshold in degrees",
        handler: smooth_shade,
    },
    Command {
        id: "smooth.edge",
        summary: "Force the selected edges hard or soft, or clear the override",
        handler: smooth_edge,
    },
    Command {
        id: "smooth.taubin",
        summary: "Taubin smooth the selection or the whole mesh without Laplacian shrink",
        handler: smooth_taubin,
    },
    Command {
        id: "cloth.convert",
        summary: "Convert open shells into a finely divided cloth mesh",
        handler: cloth_convert,
    },
    Command {
        id: "cloth.drop",
        summary: "Let the open cloth shells fall and rest on closed objects",
        handler: cloth_drop,
    },
    Command {
        id: "hair.grow",
        summary: "Grow hair on the selected faces",
        handler: hair_grow,
    },
    Command {
        id: "hair.stroke",
        summary: "Groom hair with a comb, clump or trim brush stroke",
        handler: hair_stroke,
    },
    Command {
        id: "hair.set",
        summary: "Set the hair settings without moving guide roots",
        handler: hair_set,
    },
    Command {
        id: "hair.clear",
        summary: "Clear the hair guides and hair transform keys, and keep the layer settings",
        handler: hair_clear,
    },
    Command {
        id: "hair.set_key",
        summary: "Set or replace a keyframe that translates, rotates or scales hair about each guide root",
        handler: hair_set_key,
    },
    Command {
        id: "hair.remove_key",
        summary: "Remove the hair transform keyframe nearest a time in seconds",
        handler: hair_remove_key,
    },
    Command {
        id: "hair.move_key",
        summary: "Retime a hair transform keyframe near a time to a new time in seconds",
        handler: hair_move_key,
    },
    Command {
        id: "hair.clear_keys",
        summary: "Clear every keyed hair transform",
        handler: hair_clear_keys,
    },
    Command {
        id: "rig.auto_bone",
        summary: "Build a skeleton from the mesh: find the body, place core bones and extend to extremities, with distance weights",
        handler: rig_auto_bone,
    },
    Command {
        id: "rig.add_bone",
        summary: "Add one bone to the skeleton at rest head and tail positions",
        handler: rig_add_bone,
    },
    Command {
        id: "rig.edit_bone",
        summary: "Edit a bone's name, rest head, rest tail or parent",
        handler: rig_edit_bone,
    },
    Command {
        id: "rig.remove_bone",
        summary: "Remove one bone, lift its children and remap weights and paths",
        handler: rig_remove_bone,
    },
    Command {
        id: "rig.set_key",
        summary: "Set or replace a keyframe on a bone's path at a time in seconds",
        handler: rig_set_key,
    },
    Command {
        id: "rig.remove_key",
        summary: "Remove a keyframe from a bone's path near a time in seconds",
        handler: rig_remove_key,
    },
    Command {
        id: "rig.move_key",
        summary: "Retime a keyframe on a bone's path near a time to a new time in seconds",
        handler: rig_move_key,
    },
    Command {
        id: "rig.clear_path",
        summary: "Clear one bone's keyed path, or all paths when no bone is given",
        handler: rig_clear_path,
    },
    Command {
        id: "anim.add_preset",
        summary: "Replace the keyed paths with a looping idle, walk, run, talk or wave preset",
        handler: anim_add_preset,
    },
    Command {
        id: "rig.evaluate",
        summary: "Apply keyframed bone paths at a time in seconds to the current pose",
        handler: rig_evaluate,
    },
    Command {
        id: "rig.distance_weights",
        summary: "Bind every vertex to its nearest bones by inverse-distance falloff",
        handler: rig_distance_weights,
    },
    Command {
        id: "rig.weight_paint",
        summary: "Paint or erase one bone's skin weights with brush dabs",
        handler: rig_weight_paint,
    },
    Command {
        id: "rig.pose",
        summary: "Set one bone's local pose rotation in degrees and/or translation in metres",
        handler: rig_pose,
    },
    Command {
        id: "rig.reset_pose",
        summary: "Return every bone to its rest pose",
        handler: rig_reset_pose,
    },
    Command {
        id: "camera.set_key",
        summary: "Set or replace an orbit camera key with target, distance, yaw and pitch at a time in seconds",
        handler: camera_set_key,
    },
    Command {
        id: "camera.remove_key",
        summary: "Remove the orbit camera key nearest a time in seconds",
        handler: camera_remove_key,
    },
    Command {
        id: "camera.clear",
        summary: "Clear every keyed orbit camera position and zoom",
        handler: camera_clear,
    },
    Command {
        id: "part.set_key",
        summary: "Key a connected mesh part visible or hidden at a time in seconds",
        handler: part_set_key,
    },
    Command {
        id: "part.remove_key",
        summary: "Remove a part visibility key near a time in seconds",
        handler: part_remove_key,
    },
    Command {
        id: "part.clear",
        summary: "Clear visibility keys for one mesh part, or all parts when none is given",
        handler: part_clear,
    },
    Command {
        id: "marker.set",
        summary: "Set or move a named timeline marker at a time in seconds, for animation Start/Stop sections",
        handler: marker_set,
    },
    Command {
        id: "marker.remove",
        summary: "Remove a timeline marker by name, or the nearest marker to a time in seconds",
        handler: marker_remove,
    },
    Command {
        id: "marker.clear",
        summary: "Clear every timeline marker",
        handler: marker_clear,
    },
    Command {
        id: "sculpt.stroke",
        summary: "Sculpt a fixed-topology brush stroke with dabs and falloff",
        handler: sculpt_stroke,
    },
    Command {
        id: "sculpt.mask",
        summary: "Paint, erase or clear the per-vertex sculpt mask",
        handler: sculpt_mask,
    },
    Command {
        id: "paint.mode",
        summary: "Choose Pixel or Vector paint mode when the document has no paint content",
        handler: paint_mode,
    },
    Command {
        id: "paint.unwrap",
        summary: "Auto unwrap the mesh with xatlas and create paint layers in the current or chosen mode",
        handler: paint_unwrap,
    },
    Command {
        id: "paint.set",
        summary: "Set a paint layer name, blend mode or opacity",
        handler: paint_set,
    },
    Command {
        id: "paint.stroke",
        summary: "Paint UV-space brush dabs into a layer",
        handler: paint_stroke,
    },
    Command {
        id: "paint.fill",
        summary: "Fill a layer, or one UV island, with a flat colour or value",
        handler: paint_fill,
    },
    Command {
        id: "paint.shape.add",
        summary: "Add filled Vector shapes to one layer as a batch",
        handler: paint_shape_add,
    },
    Command {
        id: "paint.shape.update",
        summary: "Replace one Vector shape's geometry, fill and opacity",
        handler: paint_shape_update,
    },
    Command {
        id: "paint.shape.remove",
        summary: "Delete one Vector shape by id",
        handler: paint_shape_remove,
    },
    Command {
        id: "paint.shape.pick",
        summary: "Hit-test the topmost Vector shape in one layer at a UV point",
        handler: paint_shape_pick,
    },
    Command {
        id: "paint.clear",
        summary: "Clear one paint layer or every layer",
        handler: paint_clear,
    },
    Command {
        id: "paint.mirror",
        summary: "Mirror one paint layer across the U or V UV axis",
        handler: paint_mirror,
    },
    Command {
        id: "select.all",
        summary: "Select every vertex, edge or face",
        handler: select_all,
    },
    Command {
        id: "select.none",
        summary: "Clear the selection",
        handler: select_none,
    },
    Command {
        id: "select.invert",
        summary: "Invert the selection of the current mode",
        handler: select_invert,
    },
    Command {
        id: "select.faces",
        summary: "Select faces by normal axis or by face index",
        handler: select_faces,
    },
    Command {
        id: "select.grow",
        summary: "Add the neighbours of the selected elements",
        handler: select_grow,
    },
    Command {
        id: "select.shrink",
        summary: "Drop the selected elements that touch the outside",
        handler: select_shrink,
    },
    Command {
        id: "select.linked",
        summary: "Extend the face selection to every connected island",
        handler: select_linked,
    },
    Command {
        id: "select.loop",
        summary: "Extend the edge selection along its loops",
        handler: select_loop,
    },
    Command {
        id: "select.ring",
        summary: "Extend the edge selection along its quad rings",
        handler: select_ring,
    },
    Command {
        id: "io.save",
        summary: "Save the document to a .simp file",
        handler: io_save,
    },
    Command {
        id: "io.load",
        summary: "Load a .simp file and replace the document",
        handler: io_load,
    },
    Command {
        id: "io.import_glb",
        summary: "Import a GLB mesh and replace the mesh",
        handler: import_glb,
    },
    Command {
        id: "io.export",
        summary: "Export mesh triangles and hair ribbons as GLB or OBJ + MTL, baking paint to PNG maps",
        handler: io_export,
    },
    Command {
        id: "io.export_impostor",
        summary: "Bake the mesh and hair into an imposter card atlas",
        handler: io_export_impostor,
    },
    Command {
        id: "io.export_vector_uvs",
        summary: "Export Vector UVs as editable SVG poly shapes and a manifest folder",
        handler: io_export_vector_uvs,
    },
    Command {
        id: "edit.undo",
        summary: "Step back one edit",
        handler: undo,
    },
    Command {
        id: "edit.redo",
        summary: "Step forward one edit",
        handler: redo,
    },
];

pub fn command(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// Error from one command run, with its structured report when the handler set
/// one (for example an export loss report).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandError {
    pub message: String,
    pub report: Option<Value>,
}

impl CommandError {
    fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            report: None,
        }
    }
}

/// One command in a script that set a report.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptReport {
    /// 1-based command index in the script.
    pub index: usize,
    pub id: String,
    pub report: Value,
}

impl ScriptReport {
    /// JSON entry for `simp run --json`.
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "index": self.index,
            "id": self.id,
            "report": self.report,
        })
    }
}

/// Run one command and return the report it set, or `Value::Null`.
/// The pending report is cleared before the handler runs. On failure the
/// handler's report, if any, is returned in [`CommandError::report`].
pub fn run_with_report(
    doc: &mut Document,
    id: &str,
    params: &Value,
) -> Result<Value, CommandError> {
    doc.take_report();
    let Some(cmd) = command(id) else {
        return Err(CommandError::plain(format!("unknown command: {id}")));
    };
    if let Err(message) = (cmd.handler)(doc, params) {
        return Err(CommandError {
            message,
            report: doc.take_report(),
        });
    }
    doc.last_command = Some(cmd.id.to_string());
    Ok(doc.take_report().unwrap_or(Value::Null))
}

/// Run one command from its id and its JSON params.
pub fn run(doc: &mut Document, id: &str, params: &Value) -> Result<(), String> {
    run_with_report(doc, id, params)
        .map(|_| ())
        .map_err(|error| error.message)
}

/// Run one script call and return the report it set, or `Value::Null`.
/// Both `{"id": ..., "params": {...}}` and the flat
/// `{"id": ..., "param": value}` form from the AI docs are accepted.
pub fn run_json_with_report(doc: &mut Document, call: &Value) -> Result<Value, CommandError> {
    doc.take_report();
    let Some(object) = call.as_object() else {
        return Err(CommandError::plain("bad call: expected a JSON object"));
    };
    let Some(id) = object.get("id").and_then(Value::as_str) else {
        return Err(CommandError::plain("bad call: missing id"));
    };
    if let Some(params) = object.get("params") {
        if params.is_null() {
            return run_with_report(doc, id, &serde_json::json!({}));
        }
        return run_with_report(doc, id, params);
    }
    let mut flat = object.clone();
    flat.remove("id");
    let params = Value::Object(flat);
    run_with_report(doc, id, &params)
}

/// Run one script call. Both `{"id": ..., "params": {...}}` and the flat
/// `{"id": ..., "param": value}` form from the AI docs are accepted.
pub fn run_json(doc: &mut Document, call: &Value) -> Result<(), String> {
    run_json_with_report(doc, call)
        .map(|_| ())
        .map_err(|error| error.message)
}

fn script_command_count(script: &Value) -> usize {
    match script {
        Value::Array(calls) => calls.len(),
        Value::Object(object) => match object.get("commands") {
            Some(commands) => commands.as_array().map_or(0, Vec::len),
            None => 1,
        },
        _ => 0,
    }
}

fn run_script_inner(
    doc: &mut Document,
    script: &Value,
) -> Result<(usize, Vec<ScriptReport>), CommandError> {
    doc.take_report();
    let mut run_calls = |calls: &[Value]| -> Result<Vec<ScriptReport>, CommandError> {
        let mut reports = Vec::new();
        for (index, call) in calls.iter().enumerate() {
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            match run_json_with_report(doc, call) {
                Ok(report) => {
                    if !report.is_null() {
                        reports.push(ScriptReport {
                            index: index + 1,
                            id,
                            report,
                        });
                    }
                }
                Err(error) => {
                    return Err(CommandError {
                        message: format!("command {}: {}", index + 1, error.message),
                        report: error.report,
                    });
                }
            }
        }
        Ok(reports)
    };
    match script {
        Value::Array(calls) => {
            let reports = run_calls(calls)?;
            Ok((calls.len(), reports))
        }
        Value::Object(object) => {
            if let Some(commands) = object.get("commands") {
                if let Some(version) = object.get("version")
                    && version.as_u64() != Some(u64::from(docs::TOOLS_VERSION))
                {
                    return Err(CommandError::plain(format!(
                        "unsupported script version: {version}"
                    )));
                }
                let calls = commands
                    .as_array()
                    .ok_or_else(|| CommandError::plain("bad script: commands must be an array"))?;
                let reports = run_calls(calls)?;
                Ok((calls.len(), reports))
            } else {
                let id = object
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let report = run_json_with_report(doc, script)?;
                let mut reports = Vec::new();
                if !report.is_null() {
                    reports.push(ScriptReport {
                        index: 1,
                        id,
                        report,
                    });
                }
                Ok((1, reports))
            }
        }
        _ => Err(CommandError::plain(
            "bad script: expected a JSON object or array",
        )),
    }
}

/// Run a script value and return each command report with its 1-based index.
/// Commands that set no report are skipped.
pub fn run_script_with_reports(
    doc: &mut Document,
    script: &Value,
) -> Result<Vec<ScriptReport>, CommandError> {
    run_script_inner(doc, script).map(|(_, reports)| reports)
}

/// Run a script value: an array of calls, a `{version, commands}` object, or
/// one flat/nested call object. Returns the number of commands that ran.
pub fn run_script(doc: &mut Document, script: &Value) -> Result<usize, String> {
    run_script_inner(doc, script)
        .map(|(count, _)| count.max(script_command_count(script)))
        .map_err(|error| error.message)
}

fn parse<'de, T: Deserialize<'de>>(value: &'de Value) -> Result<T, String> {
    T::deserialize(value).map_err(|e| format!("bad params: {e}"))
}

fn parse_hex_color(text: &str) -> Result<[u8; 3], String> {
    let hex = text
        .strip_prefix('#')
        .ok_or_else(|| "the hair colour must be #rrggbb".to_string())?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("the hair colour must be #rrggbb".to_string());
    }
    let channel = |range: std::ops::Range<usize>| -> Result<u8, String> {
        u8::from_str_radix(&hex[range], 16)
            .map_err(|_| "the hair colour must be #rrggbb".to_string())
    };
    Ok([channel(0..2)?, channel(2..4)?, channel(4..6)?])
}

fn op_error(err: OpError) -> String {
    err.to_string()
}

fn yes() -> bool {
    true
}

/// A command that names one file.
#[derive(Deserialize)]
struct PathParams<'a> {
    #[serde(borrow)]
    path: &'a str,
}

/// A list of world points in metres.
fn points(list: &[[f32; 3]]) -> Vec<Vec3> {
    list.iter().map(|p| Vec3::from_array(*p)).collect()
}

/// Every point must lie on the drawing plane, so a shape cannot bend.
fn on_plane(points: &[Vec3], origin: Vec3, normal: Vec3) -> Result<(), String> {
    match points
        .iter()
        .find(|p| normal.dot(**p - origin).abs() > 1e-4)
    {
        Some(p) => Err(format!("the point {p:?} is not on the drawing plane")),
        None => Ok(()),
    }
}

fn default_size() -> f32 {
    1.0
}

fn default_poly() -> String {
    "low".to_string()
}

fn parse_poly(name: &str) -> Result<generate::PolyCount, String> {
    generate::PolyCount::from_name(name)
        .ok_or_else(|| format!("unknown poly count: {name} (use low or high)"))
}

/// Build a primitive from the shared `primitive`, `size` and `poly` params.
fn primitive_from_params(primitive: &str, size: f32, poly: &str) -> Result<Mesh, String> {
    if !size.is_finite() || size <= 0.0 {
        return Err(format!("size must be greater than zero, got {size}"));
    }
    let poly = parse_poly(poly)?;
    primitives::by_name_with_poly(primitive, size, poly)
        .ok_or_else(|| format!("unknown primitive: {primitive}"))
}

fn add_primitive(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(borrow)]
        primitive: &'a str,
        #[serde(default = "default_size")]
        size: f32,
        #[serde(default = "default_poly")]
        poly: String,
    }

    let p: Params = parse(params)?;
    let mesh = primitive_from_params(p.primitive, p.size, &p.poly)?;
    doc.replace_without_hair(mesh, Selection::default());
    doc.set_tessellation_preview(Tessellation::default());
    Ok(())
}

fn append_primitive(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(borrow)]
        primitive: &'a str,
        #[serde(default = "default_size")]
        size: f32,
        #[serde(default = "default_poly")]
        poly: String,
        translate: Option<[f32; 3]>,
    }

    let p: Params = parse(params)?;
    let mut mesh = primitive_from_params(p.primitive, p.size, &p.poly)?;
    if let Some(translate) = p.translate {
        if translate.iter().any(|value| !value.is_finite()) {
            return Err("translate must be a finite vector".into());
        }
        mesh.translate(Vec3::from_array(translate));
    } else if !doc.mesh.is_empty() {
        let (_, existing_max) = doc.mesh.bounds().ok_or("the current mesh has no bounds")?;
        let (added_min, _) = mesh.bounds().ok_or("the primitive has no bounds")?;
        let gap = (p.size * 0.1).max(0.05);
        mesh.translate(Vec3::new(
            existing_max.x + gap - added_min.x,
            -added_min.y,
            0.0,
        ));
    }
    append_mesh_selecting_new_faces(doc, &mesh)
}

/// Append `added` after the current vertices and faces, and select only the
/// new faces. Shared by `mesh.generate` and `mesh.append_primitive`.
fn append_mesh_selecting_new_faces(doc: &mut Document, added: &Mesh) -> Result<(), String> {
    append_mesh_selecting_new_faces_with_hair(doc, added, None, None, None, None)
}

/// Append a generated mesh and optional procedural hair. Hair is moved by the
/// same `offset` as the mesh. An empty hair layer adopts the generated settings
/// and guides; a populated layer of the same hair model keeps its settings and
/// gains the new guides. A different model is refused so generated hair does
/// not silently change model.
fn append_mesh_selecting_new_faces_with_hair(
    doc: &mut Document,
    added: &Mesh,
    hair: Option<&Hair>,
    offset: Option<Vec3>,
    paint_mode: Option<PaintMode>,
    generated_paint: Option<(&GeneratorPaintJob, &str, &Mesh)>,
) -> Result<(), String> {
    let mut polys = doc.mesh.to_polys();
    let added = added.to_polys();
    let base = polys.positions.len() as u32;
    let old_faces = polys.faces.len();
    polys.positions.extend(added.positions);
    for face in &added.faces {
        polys
            .faces
            .push(face.iter().map(|index| index + base).collect());
    }
    let combined = polys.to_mesh().map_err(|e| e.to_string())?;
    let selection =
        Selection::faces((old_faces..combined.face_count()).map(|index| FaceId::new(index as u32)));
    let change_paint = |old_faces: usize, mesh: &Mesh, paint: &mut Paint| -> Result<(), String> {
        let Some((job, kind, source_mesh)) = generated_paint else {
            return Ok(());
        };
        if !paint.is_active() {
            *paint = Paint::unwrap_mode(mesh, simp_core::paint::DEFAULT_RESOLUTION, job.mode)?;
        }
        paint.paint_generator_faces(source_mesh, old_faces, kind, &job.colors, job.pattern)?;
        Ok(())
    };
    let Some(asset_hair) = hair else {
        return doc.append_generated_with_hair(
            combined,
            selection,
            paint_mode,
            change_paint,
            |_| Ok(()),
        );
    };
    let mut added_hair = asset_hair.clone();
    if let Some(offset) = offset {
        added_hair.transform(Vec3::ZERO, offset, Quat::IDENTITY, Vec3::ONE);
    }
    doc.append_generated_with_hair(combined, selection, paint_mode, change_paint, |target| {
        if target.is_empty() {
            *target = added_hair;
        } else {
            let wanted = added_hair.settings().model;
            let current = target.settings().model;
            if current != wanted {
                return Err(format!(
                    "generated hair needs the {} hair model; the existing hair layer uses {}; clear hair first",
                    wanted.label(),
                    current.label()
                ));
            }
            if target.guide_count() + added_hair.guide_count() > simp_core::hair::MAX_GUIDES {
                return Err("the hair guide cap is 1024; clear some guides first".into());
            }
            target
                .guides_mut()
                .extend(added_hair.guides().iter().cloned());
        }
        Ok(())
    })
}

fn generate_mesh(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(borrow)]
        kind: &'a str,
        #[serde(default)]
        seed: u32,
        #[serde(default = "default_size")]
        size: f32,
        #[serde(default = "default_poly")]
        poly: String,
        paint_mode: Option<String>,
        paint: Option<Value>,
    }

    let p: Params = parse(params)?;
    let poly = parse_poly(&p.poly)?;
    let (paint_mode, paint_job) = parse_generator_paint_job(
        p.kind,
        p.paint.as_ref(),
        p.paint_mode.as_deref(),
        doc.paint.mode(),
        doc.paint.has_content(),
    )?;
    let generate::GeneratedAsset {
        mesh: generated,
        hair,
    } = generate::generate_asset(p.kind, p.seed, p.size, poly)?;
    if doc.mesh.is_empty() {
        let hair = hair.unwrap_or_else(|| Hair::new(*doc.hair.settings()));
        let paint_state = match &paint_job {
            Some(job) => {
                let mut paint =
                    Paint::unwrap_mode(&generated, simp_core::paint::DEFAULT_RESOLUTION, job.mode)?;
                paint.paint_generator_faces(&generated, 0, p.kind, &job.colors, job.pattern)?;
                paint.validate(&generated)?;
                Some(paint)
            }
            None => None,
        };
        doc.replace_with_mode(
            generated,
            Selection::default(),
            hair,
            paint_mode,
            paint_state,
        );
        doc.set_tessellation_preview(Tessellation::default());
        return Ok(());
    }
    let (_, existing_max) = doc.mesh.bounds().ok_or("the current mesh has no bounds")?;
    let (generated_min, _) = generated
        .bounds()
        .ok_or("the generated shape has no bounds")?;
    let gap = (p.size * 0.1).max(0.05);
    let offset = Vec3::new(existing_max.x + gap - generated_min.x, 0.0, 0.0);
    let mut placed = generated.clone();
    placed.translate(offset);
    append_mesh_selecting_new_faces_with_hair(
        doc,
        &placed,
        hair.as_ref(),
        Some(offset),
        paint_mode,
        paint_job.as_ref().map(|job| (job, p.kind, &generated)),
    )
}

fn extrude(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_distance")]
        distance: f32,
    }
    fn default_distance() -> f32 {
        0.1
    }

    let p: Params = parse(params)?;
    let faces = doc.selection.faces.clone();
    if faces.is_empty() {
        return Err("select at least one face".into());
    }
    doc.edit(move |mesh, sel| {
        *sel = ops::extrude(mesh, &faces, p.distance).map_err(op_error)?;
        Ok(())
    })
}

fn inset(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_thickness")]
        thickness: f32,
    }
    fn default_thickness() -> f32 {
        0.1
    }

    let p: Params = parse(params)?;
    let faces = doc.selection.faces.clone();
    if faces.is_empty() {
        return Err("select at least one face".into());
    }
    doc.edit(move |mesh, sel| {
        *sel = ops::inset(mesh, &faces, p.thickness).map_err(op_error)?;
        Ok(())
    })
}

fn check_auto_mesh_options(
    bridge_distance: f32,
    smooth: bool,
    smooth_iterations: u32,
    poly: &str,
) -> Result<ops::AutoMeshOptions, String> {
    if !bridge_distance.is_finite()
        || !(ops::AUTO_MESH_BRIDGE_DISTANCE_MIN..=ops::AUTO_MESH_BRIDGE_DISTANCE_MAX)
            .contains(&bridge_distance)
    {
        return Err(format!(
            "bridge distance must be between {} and {} m",
            ops::AUTO_MESH_BRIDGE_DISTANCE_MIN,
            ops::AUTO_MESH_BRIDGE_DISTANCE_MAX
        ));
    }
    if !(1..=ops::AUTO_MESH_SMOOTH_ITERATIONS_MAX).contains(&smooth_iterations) {
        return Err(format!(
            "smooth iterations must be between 1 and {}",
            ops::AUTO_MESH_SMOOTH_ITERATIONS_MAX
        ));
    }
    let poly = ops::AutoMeshPoly::from_name(poly)
        .ok_or_else(|| format!("unknown poly preference: {poly} (use tris or quads)"))?;
    Ok(ops::AutoMeshOptions {
        bridge_distance,
        smooth,
        smooth_iterations,
        poly,
    })
}

fn auto_mesh(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_bridge_distance")]
        bridge_distance: f32,
        #[serde(default = "yes")]
        smooth: bool,
        #[serde(default = "default_smooth_iterations")]
        smooth_iterations: u32,
        #[serde(default = "default_auto_mesh_poly")]
        poly: String,
    }
    fn default_bridge_distance() -> f32 {
        ops::AUTO_MESH_BRIDGE_DISTANCE_DEFAULT
    }
    fn default_smooth_iterations() -> u32 {
        ops::AUTO_MESH_SMOOTH_ITERATIONS_DEFAULT
    }
    fn default_auto_mesh_poly() -> String {
        "quads".to_string()
    }

    let p: Params = parse(params)?;
    let options =
        check_auto_mesh_options(p.bridge_distance, p.smooth, p.smooth_iterations, &p.poly)?;
    doc.refuse_surface_curve_edit("auto-meshing")?;
    let selection = doc.selection.clone();
    let mut report = None;
    doc.edit(|mesh, sel| {
        let (new_selection, done) = ops::auto_mesh(mesh, &selection, options).map_err(op_error)?;
        *sel = new_selection;
        report = Some(done);
        Ok(())
    })?;
    if let Some(done) = report {
        doc.set_report(json!({
            "pieces": done.pieces,
            "bridges": done.bridges,
            "faces": doc.mesh.face_count(),
            "poly": options.poly.name(),
        }));
    }
    Ok(())
}

fn bevel(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_width")]
        width: f32,
        #[serde(default = "default_segments")]
        segments: u32,
        #[serde(default = "default_profile")]
        profile: f32,
    }
    fn default_width() -> f32 {
        0.02
    }
    fn default_segments() -> u32 {
        1
    }
    fn default_profile() -> f32 {
        ops::BEVEL_PROFILE_DEFAULT
    }

    let p: Params = parse(params)?;
    doc.refuse_surface_curve_edit("bevel")?;
    let edges = doc.selection.edges.clone();
    check_bevel(&edges, p.profile)?;
    doc.edit(move |mesh, sel| {
        *sel = bevel_checked(mesh, &edges, p.width, p.segments, p.profile)?;
        Ok(())
    })
}

/// Check the bevel parameters both `mesh.bevel` and the live preview share.
fn check_bevel(edges: &BTreeSet<simp_core::EdgeId>, profile: f32) -> Result<(), String> {
    if !profile.is_finite() || !(ops::BEVEL_PROFILE_MIN..=ops::BEVEL_PROFILE_MAX).contains(&profile)
    {
        return Err("profile must be between 0 and 1".into());
    }
    if edges.is_empty() {
        return Err("select at least one edge".into());
    }
    Ok(())
}

/// Run the bevel op after the shared checks, so preview and commit match.
fn bevel_checked(
    mesh: &mut Mesh,
    edges: &BTreeSet<simp_core::EdgeId>,
    width: f32,
    segments: u32,
    profile: f32,
) -> Result<Selection, String> {
    check_bevel(edges, profile)?;
    ops::bevel(mesh, edges, width, segments, profile).map_err(op_error)
}

fn loop_cut(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_position")]
        position: f32,
    }
    fn default_position() -> f32 {
        0.5
    }

    let p: Params = parse(params)?;
    let edge = *doc
        .selection
        .edges
        .first()
        .ok_or("select one edge to cut from")?;
    doc.edit(move |mesh, sel| {
        *sel = ops::loop_cut(mesh, edge, p.position).map_err(op_error)?;
        Ok(())
    })
}

fn tessellate(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(default = "default_levels")]
        levels: u8,
        #[serde(default = "default_target", borrow)]
        target: &'a str,
        #[serde(default = "yes")]
        bake: bool,
    }
    fn default_levels() -> u8 {
        1
    }
    fn default_target() -> &'static str {
        "whole"
    }

    let p: Params = parse(params)?;
    if p.levels > smooth::MAX_SUBDIV_LEVEL {
        return Err(format!("levels must be 0 to {}", smooth::MAX_SUBDIV_LEVEL));
    }
    let target = SubdivTarget::from_name(p.target).ok_or_else(|| {
        format!(
            "unknown tessellation target: {} (use whole or selection)",
            p.target
        )
    })?;
    let tessellation = Tessellation::new(p.levels, target)?;
    if !p.bake {
        if tessellation.level > 0 {
            if doc.mesh.is_empty() {
                return Err("there is no mesh to tessellate".into());
            }
            if target == SubdivTarget::Selection && doc.selection.faces.is_empty() {
                return Err("select at least one face to tessellate the selection".into());
            }
        }
        doc.set_tessellation_preview(tessellation);
        return Ok(());
    }
    if p.levels == 0 {
        doc.set_tessellation_preview(Tessellation::default());
        return Ok(());
    }
    if doc.mesh.is_empty() {
        return Err("there is no mesh to tessellate".into());
    }
    if target == SubdivTarget::Selection && doc.selection.faces.is_empty() {
        return Err("select at least one face to tessellate the selection".into());
    }
    doc.edit(move |mesh, selection| {
        let (next, next_selection) =
            smooth::subdivide_with_selection(mesh, selection, target, p.levels)
                .map_err(op_error)?;
        *mesh = next;
        *selection = next_selection;
        Ok(())
    })?;
    doc.set_tessellation_preview(Tessellation::default());
    Ok(())
}

fn smooth_shade(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_angle")]
        angle_deg: f32,
    }
    fn default_angle() -> f32 {
        30.0
    }

    let p: Params = parse(params)?;
    if !p.angle_deg.is_finite() || !(0.0..=180.0).contains(&p.angle_deg) {
        return Err("angle_deg must be between 0 and 180 degrees".into());
    }
    if doc.mesh.is_empty() {
        return Err("the mesh is empty".into());
    }
    doc.edit(move |mesh, _selection| mesh.set_shade_angle_deg(p.angle_deg).map_err(op_error))
}

fn smooth_edge(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(default = "default_state", borrow)]
        state: &'a str,
    }
    fn default_state() -> &'static str {
        "sharp"
    }

    let p: Params = parse(params)?;
    let state = match p.state {
        "auto" => None,
        "sharp" => Some(true),
        "smooth" => Some(false),
        other => {
            return Err(format!(
                "unknown edge state: {other} (use auto, sharp or smooth)"
            ));
        }
    };
    let edges = doc.selection.edges.clone();
    if edges.is_empty() {
        return Err("select at least one edge".into());
    }
    doc.edit(move |mesh, _selection| {
        for edge in &edges {
            mesh.set_edge_override(*edge, state).map_err(op_error)?;
        }
        Ok(())
    })
}

fn smooth_taubin(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_iterations")]
        iterations: u32,
    }
    fn default_iterations() -> u32 {
        1
    }

    let p: Params = parse(params)?;
    if !(1..=20).contains(&p.iterations) {
        return Err("iterations must be between 1 and 20".into());
    }
    if doc.mesh.is_empty() {
        return Err("the mesh is empty".into());
    }
    doc.edit(move |mesh, selection| smooth::taubin(mesh, selection, p.iterations).map_err(op_error))
}

fn delete(doc: &mut Document, _params: &Value) -> Result<(), String> {
    let selection = doc.selection.clone();
    if selection.is_empty() {
        return Err("nothing is selected".into());
    }
    doc.edit(move |mesh, sel| {
        *sel = ops::delete(mesh, &selection).map_err(op_error)?;
        Ok(())
    })
}

fn merge_by_distance(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_distance")]
        distance: f32,
    }
    fn default_distance() -> f32 {
        0.001
    }

    let p: Params = parse(params)?;
    doc.edit(move |mesh, sel| {
        *sel = ops::merge_by_distance(mesh, p.distance).map_err(op_error)?;
        Ok(())
    })
}

fn mirror(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(default = "default_axis", borrow)]
        axis: &'a str,
        #[serde(default = "default_weld")]
        weld: bool,
    }
    fn default_axis() -> &'static str {
        "x"
    }
    fn default_weld() -> bool {
        true
    }

    let p: Params = parse(params)?;
    let axis = match p.axis {
        "x" => Axis::X,
        "y" => Axis::Y,
        "z" => Axis::Z,
        other => return Err(format!("unknown axis: {other}")),
    };
    let weld = p.weld;
    doc.edit(move |mesh, sel| {
        *sel = ops::mirror(mesh, axis, weld).map_err(op_error)?;
        Ok(())
    })
}

fn transform(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default)]
        translate: [f32; 3],
        #[serde(default)]
        rotate: [f32; 3],
        #[serde(default = "unit_scale")]
        scale: f32,
        #[serde(default = "default_pivot")]
        pivot: String,
    }
    fn unit_scale() -> f32 {
        1.0
    }
    fn default_pivot() -> String {
        "selection".to_string()
    }

    let p: Params = parse(params)?;
    if p.translate.iter().any(|v| !v.is_finite()) {
        return Err("translate must be a finite vector".into());
    }
    if p.rotate.iter().any(|v| !v.is_finite()) {
        return Err("rotate must be a finite vector of degrees".into());
    }
    if !p.scale.is_finite() || p.scale <= 0.0 {
        return Err(format!("scale must be greater than zero, got {}", p.scale));
    }
    let verts = doc.selection.verts_of(&doc.mesh);
    if verts.is_empty() {
        return Err("nothing is selected".into());
    }
    let pivot = match p.pivot.as_str() {
        "origin" => Vec3::ZERO,
        "selection" => doc
            .selection
            .centre(&doc.mesh)
            .ok_or("nothing is selected")?,
        other => return Err(format!("unknown pivot: {other}")),
    };
    let offset = Vec3::from_array(p.translate);
    let rotation = Quat::from_euler(
        EulerRot::XYZ,
        p.rotate[0].to_radians(),
        p.rotate[1].to_radians(),
        p.rotate[2].to_radians(),
    );
    let scale = p.scale;
    let whole_mesh = doc.selection.covers_all_vertices(&doc.mesh);
    doc.edit_all(move |mesh, _selection, hair, rig, _pose| {
        if rotation != Quat::IDENTITY {
            mesh.rotate_verts(&verts, pivot, rotation);
        }
        mesh.transform_verts(&verts, pivot, offset, scale);
        if whole_mesh {
            hair.transform(pivot, offset, rotation, Vec3::splat(scale));
            if !rig.skeleton().is_empty() {
                rig.transform_rest(pivot, offset, rotation, scale)
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
}

fn draw(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_shape")]
        shape: String,
        #[serde(default)]
        plane_origin: [f32; 3],
        #[serde(default = "default_normal")]
        plane_normal: [f32; 3],
        points: Vec<[f32; 3]>,
        #[serde(default = "default_segments")]
        segments: u32,
        #[serde(default = "yes")]
        close: bool,
        #[serde(default)]
        separate: bool,
    }
    fn default_shape() -> String {
        "rect".to_string()
    }
    fn default_normal() -> [f32; 3] {
        [0.0, 1.0, 0.0]
    }
    fn default_segments() -> u32 {
        DRAW_SEGMENTS
    }

    let p: Params = parse(params)?;
    let shape =
        ops::Shape::from_name(&p.shape).ok_or_else(|| format!("unknown shape: {}", p.shape))?;
    let normal = Vec3::from_array(p.plane_normal).normalize_or_zero();
    if normal.length_squared() < 0.5 {
        return Err("plane_normal is zero".into());
    }
    let origin = Vec3::from_array(p.plane_origin);
    let path = points(&p.points);
    // A line or a polyline may cross several faces, so it has no one plane.
    // A Bezier curve stays on its drawing plane, like a rectangle or an arc.
    if !matches!(shape, ops::Shape::Line | ops::Shape::Polyline) {
        on_plane(&path, origin, normal)?;
    }

    let draw = ops::Draw {
        shape,
        normal,
        points: path,
        segments: p.segments,
        close: p.close,
        separate: p.separate,
    };
    doc.edit(move |mesh, sel| {
        *sel = ops::draw(mesh, &draw).map_err(op_error)?;
        Ok(())
    })
}

fn surface_curve_add(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        face: u32,
        points: [[f32; 2]; 4],
        #[serde(default)]
        closed: bool,
        color: Option<String>,
        width: Option<f32>,
    }
    let p: Params = parse(params)?;
    let color = match p.color.as_deref() {
        Some(text) => parse_surface_curve_color(text)?,
        None => simp_core::DEFAULT_SURFACE_CURVE_COLOR,
    };
    let width = p.width.unwrap_or(simp_core::DEFAULT_SURFACE_CURVE_WIDTH);
    let mut id = 0;
    doc.edit_curves(|mesh, curves, _track| {
        id = curves.add_with_style(mesh, FaceId::new(p.face), p.points, p.closed, color, width)?;
        Ok(())
    })?;
    doc.set_report(json!({ "id": id }));
    Ok(())
}

fn surface_curve_set_style(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        id: u32,
        color: Option<String>,
        width: Option<f32>,
    }
    let p: Params = parse(params)?;
    let color = match p.color.as_deref() {
        Some(text) => Some(parse_surface_curve_color(text)?),
        None => None,
    };
    doc.edit_curves(|mesh, curves, _track| curves.set_style(mesh, p.id, color, p.width))
}

fn surface_curve_remove(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        id: u32,
    }
    let p: Params = parse(params)?;
    doc.edit_curves(|_mesh, curves, _track| curves.remove(p.id))
}

fn surface_curve_bake(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.bake_surface_curves().map(|_| ())
}

fn parse_surface_curve_color(text: &str) -> Result<[u8; 3], String> {
    let hex = text
        .strip_prefix('#')
        .ok_or_else(|| "surface curve colour must be #rrggbb".to_string())?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("surface curve colour must be #rrggbb".to_string());
    }
    let channel = |range: std::ops::Range<usize>| -> Result<u8, String> {
        u8::from_str_radix(&hex[range], 16)
            .map_err(|_| "surface curve colour must be #rrggbb".to_string())
    };
    Ok([channel(0..2)?, channel(2..4)?, channel(4..6)?])
}

fn surface_curve_set_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
        visible: Option<bool>,
        opacity: Option<f32>,
        color: Option<String>,
        width: Option<f32>,
    }
    let p: Params = parse(params)?;
    if doc.surface_curves.is_empty() {
        return Err("there are no surface curves to key".into());
    }
    let color = match p.color.as_deref() {
        Some(text) => Some(parse_surface_curve_color(text)?),
        None => None,
    };
    doc.edit_surface_curve_animation(|track| {
        let mut style = track.style_at(p.time);
        if let Some(visible) = p.visible {
            style.visible = visible;
        }
        if let Some(opacity) = p.opacity {
            style.opacity = opacity;
        }
        if let Some(color) = color {
            style.color = color;
        }
        if let Some(width) = p.width {
            style.width = width;
        }
        track.set_key(p.time, style)
    })
}

fn surface_curve_remove_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
    }
    let p: Params = parse(params)?;
    doc.edit_surface_curve_animation(|track| {
        if track.remove_key(p.time) {
            Ok(())
        } else {
            Err(format!(
                "no surface curve key within 0.05 s of {} s",
                p.time
            ))
        }
    })
}

fn surface_curve_move_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        from: f32,
        to: f32,
    }
    let p: Params = parse(params)?;
    for (label, value) in [("from", p.from), ("to", p.to)] {
        if !value.is_finite() {
            return Err(format!("surface curve key {label} must be a finite number"));
        }
        if !(0.0..=simp_core::MAX_SURFACE_CURVE_TIME).contains(&value) {
            return Err(format!(
                "surface curve key {label} must be between 0 and 600 s"
            ));
        }
    }
    doc.edit_surface_curve_animation(|track| track.move_key(p.from, p.to))
}

fn surface_curve_clear_keys(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_surface_curve_animation(|track| {
        if track.is_empty() {
            return Err("there are no surface curve keys to clear".into());
        }
        track.clear();
        Ok(())
    })
}

fn split_face(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        points: Vec<[f32; 3]>,
        #[serde(default = "yes")]
        weld: bool,
        #[serde(default)]
        separate: bool,
    }

    let p: Params = parse(params)?;
    let path = points(&p.points);
    if path.len() < 3 {
        return Err("a closed loop needs three points".into());
    }
    let weld = p.weld;
    let separate = p.separate;
    doc.edit(move |mesh, sel| {
        *sel = ops::split(mesh, &path, true, ops::Keep::Both, separate, weld).map_err(op_error)?;
        Ok(())
    })
}

fn push_pull(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_distance")]
        distance: f32,
        #[serde(default = "yes")]
        along_normals: bool,
        #[serde(default = "yes")]
        miter: bool,
    }
    fn default_distance() -> f32 {
        0.1
    }

    let p: Params = parse(params)?;
    doc.refuse_surface_curve_edit("push/pull")?;
    let faces = doc.selection.faces.clone();
    if faces.is_empty() {
        return Err("select at least one face".into());
    }
    doc.edit(move |mesh, sel| {
        *sel =
            ops::push_pull(mesh, &faces, p.distance, p.along_normals, p.miter).map_err(op_error)?;
        Ok(())
    })
}

fn cut(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        points: Vec<[f32; 3]>,
        #[serde(default = "default_normal")]
        plane_normal: [f32; 3],
        #[serde(default = "default_keep")]
        keep: String,
        #[serde(default)]
        separate: bool,
    }
    fn default_normal() -> [f32; 3] {
        [0.0, 1.0, 0.0]
    }
    fn default_keep() -> String {
        "both".to_string()
    }

    let p: Params = parse(params)?;
    let keep = ops::Keep::from_name(&p.keep).ok_or_else(|| format!("unknown side: {}", p.keep))?;
    let normal = Vec3::from_array(p.plane_normal).normalize_or_zero();
    if normal.length_squared() < 0.5 {
        return Err("plane_normal is zero".into());
    }
    let path = points(&p.points);
    if path.len() < 2 {
        return Err("a cut needs two points".into());
    }
    // A cut that keeps both sides may cross several faces. A one-sided cut
    // still needs one plane to say which side is kept.
    if keep != ops::Keep::Both {
        on_plane(&path, path[0], normal)?;
    }

    let separate = p.separate;
    doc.edit(move |mesh, sel| {
        *sel = ops::split(mesh, &path, false, keep, separate, true).map_err(op_error)?;
        Ok(())
    })
}

fn slice(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        point: [f32; 3],
        #[serde(default = "default_normal")]
        plane_normal: [f32; 3],
    }
    fn default_normal() -> [f32; 3] {
        [0.0, 1.0, 0.0]
    }

    let p: Params = parse(params)?;
    let point = Vec3::from_array(p.point);
    let normal = Vec3::from_array(p.plane_normal);
    doc.edit(move |mesh, sel| {
        *sel = ops::slice(mesh, point, normal).map_err(op_error)?;
        Ok(())
    })
}

fn cloth_convert(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_resolution")]
        resolution: f32,
    }
    fn default_resolution() -> f32 {
        cloth::DEFAULT_RESOLUTION
    }

    let p: Params = parse(params)?;
    let resolution = p.resolution;
    doc.edit(move |mesh, sel| {
        *sel = cloth::convert(mesh, sel, resolution).map_err(op_error)?;
        Ok(())
    })
}

fn cloth_drop(doc: &mut Document, _params: &Value) -> Result<(), String> {
    let options = cloth::ClothOptions::default();
    doc.edit(move |mesh, _sel| {
        let report = cloth::settle(mesh, &options).map_err(op_error)?;
        if !report.resting {
            return Err(format!(
                "the cloth did not rest on an object within {:.0} s ({} contacts); add a closed object under it or use a smaller shell",
                options.seconds, report.contacts
            ));
        }
        Ok(())
    })
}

fn hair_grow(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        count: Option<usize>,
    }

    let p: Params = parse(params)?;
    doc.edit_with_hair(|mesh, selection, hair| {
        if let Some(count) = p.count {
            let mut settings = *hair.settings();
            settings.count = count;
            hair.set_settings(settings).map_err(op_error)?;
        }
        hair.grow(mesh, selection).map_err(op_error)?;
        Ok(())
    })
}

fn hair_stroke(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Symmetry {
        Axes {
            #[serde(default, alias = "X")]
            x: bool,
            #[serde(default, alias = "Y")]
            y: bool,
            #[serde(default, alias = "Z")]
            z: bool,
        },
        List([bool; 3]),
    }

    impl Symmetry {
        fn axes(&self) -> [bool; 3] {
            match self {
                Self::Axes { x, y, z } => [*x, *y, *z],
                Self::List(axes) => *axes,
            }
        }
    }

    fn default_symmetry() -> Symmetry {
        Symmetry::List([false; 3])
    }

    #[derive(Deserialize)]
    struct Dab {
        #[serde(alias = "hit")]
        point: [f32; 3],
        #[serde(default)]
        drag: [f32; 3],
        #[serde(alias = "guide_index")]
        guide: usize,
    }

    #[derive(Deserialize)]
    struct Params {
        tool: String,
        #[serde(default = "default_radius")]
        radius: f32,
        #[serde(default = "default_strength")]
        strength: f32,
        #[serde(default = "default_falloff")]
        falloff: String,
        #[serde(default)]
        smooth: bool,
        #[serde(default = "default_symmetry")]
        symmetry: Symmetry,
        dabs: Vec<Dab>,
    }

    fn default_radius() -> f32 {
        simp_core::hair::DEFAULT_STROKE_RADIUS
    }
    fn default_strength() -> f32 {
        simp_core::hair::DEFAULT_STROKE_STRENGTH
    }
    fn default_falloff() -> String {
        "smooth".to_string()
    }

    let p: Params = parse(params)?;
    let tool =
        StrokeTool::from_name(&p.tool).ok_or_else(|| format!("unknown hair brush: {}", p.tool))?;
    let falloff =
        Falloff::from_name(&p.falloff).ok_or_else(|| format!("unknown falloff: {}", p.falloff))?;
    let options = StrokeOptions {
        tool,
        radius: p.radius,
        strength: p.strength,
        falloff,
        smooth: p.smooth,
        symmetry: p.symmetry.axes(),
    };
    options.validate().map_err(op_error)?;
    let dabs: Vec<StrokeDab> = p
        .dabs
        .into_iter()
        .map(|dab| StrokeDab {
            point: Vec3::from_array(dab.point),
            drag: Vec3::from_array(dab.drag),
            guide: dab.guide,
        })
        .collect();
    doc.edit_with_hair(|_mesh, _selection, hair| {
        hair.stroke(&options, &dabs).map_err(op_error)?;
        Ok(())
    })
}

fn hair_set(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        count: Option<usize>,
        length: Option<f32>,
        width: Option<f32>,
        segments: Option<usize>,
        curl: Option<f32>,
        seed: Option<u32>,
        color: Option<String>,
        roughness: Option<f32>,
        model: Option<String>,
        stiffness: Option<f32>,
    }

    let p: Params = parse(params)?;
    let color = p.color.as_deref().map(parse_hex_color).transpose()?;
    let model = p
        .model
        .as_deref()
        .map(|name| {
            simp_core::HairModel::from_name(name)
                .ok_or_else(|| format!("unknown hair model: {name}"))
        })
        .transpose()?;
    doc.edit_with_hair(|_mesh, _selection, hair| {
        let mut next = *hair.settings();
        if let Some(count) = p.count {
            next.count = count;
        }
        if let Some(length) = p.length {
            next.length = length;
        }
        if let Some(width) = p.width {
            next.width = width;
        }
        if let Some(segments) = p.segments {
            next.segments = segments;
        }
        if let Some(curl) = p.curl {
            next.curl = curl;
        }
        if let Some(seed) = p.seed {
            next.seed = seed;
        }
        if let Some(color) = color {
            next.color = color;
        }
        if let Some(roughness) = p.roughness {
            next.roughness = roughness;
        }
        if let Some(model) = model {
            next.model = model;
        }
        if let Some(stiffness) = p.stiffness {
            next.stiffness = stiffness;
        }
        hair.set_settings(next).map_err(op_error)?;
        Ok(())
    })
}

fn hair_clear(doc: &mut Document, _params: &Value) -> Result<(), String> {
    if doc.hair.is_empty() && doc.hair_animation.is_empty() {
        return Err("there is no hair to clear".into());
    }
    doc.edit_hair_layer(|hair, keys| {
        hair.clear();
        keys.clear();
        Ok(())
    })
}

fn check_hair_key_time(label: &str, time: f32) -> Result<(), String> {
    if !time.is_finite() {
        return Err(format!("hair key {label} must be a finite number"));
    }
    if !(0.0..=600.0).contains(&time) {
        return Err(format!("hair key {label} must be between 0 and 600 s"));
    }
    Ok(())
}

fn hair_set_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
        #[serde(alias = "position")]
        translate: Option<[f32; 3]>,
        #[serde(alias = "rotation")]
        rotate: Option<[f32; 3]>,
        scale: Option<ScaleParam>,
    }
    let p: Params = parse(params)?;
    check_hair_key_time("time", p.time)?;
    let base = doc.hair_animation.sample(p.time).unwrap_or_default();
    let translation = p
        .translate
        .map(Vec3::from_array)
        .unwrap_or(base.translation);
    let rotation = match p.rotate {
        Some(degrees) => {
            let radians = Vec3::from_array(degrees) * (std::f32::consts::PI / 180.0);
            Quat::from_euler(EulerRot::XYZ, radians.x, radians.y, radians.z)
        }
        None => base.rotation,
    };
    let scale = p.scale.as_ref().map(ScaleParam::vec3).unwrap_or(base.scale);
    let time = p.time;
    doc.edit_hair_animation(|track| {
        track
            .set_key(time, translation, rotation, scale)
            .map_err(|error| error.to_string())
    })
}

fn hair_remove_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
    }
    let p: Params = parse(params)?;
    check_hair_key_time("time", p.time)?;
    doc.edit_hair_animation(|track| {
        if track.remove_key(p.time) {
            Ok(())
        } else {
            Err(format!("no hair key within 0.05 s of {} s", p.time))
        }
    })
}

fn hair_move_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        from: f32,
        to: f32,
    }
    let p: Params = parse(params)?;
    check_hair_key_time("from", p.from)?;
    check_hair_key_time("to", p.to)?;
    doc.edit_hair_animation(|track| {
        track
            .move_key(p.from, p.to)
            .map_err(|error| error.to_string())
    })
}

fn hair_clear_keys(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_hair_animation(|track| {
        if track.is_empty() {
            return Err("there are no hair transform keys to clear".into());
        }
        track.clear();
        Ok(())
    })
}

fn rig_auto_bone(doc: &mut Document, _params: &Value) -> Result<(), String> {
    if doc.mesh.is_empty() {
        return Err("rig.auto_bone needs a mesh".into());
    }
    let rig = Rig::auto_bone(&doc.mesh).map_err(|error| error.to_string())?;
    let pose = Pose::new(rig.skeleton().bone_count());
    doc.edit_rig_and_animation(|slot, pose_slot, animation| {
        *slot = rig;
        *pose_slot = pose;
        *animation = Animation::default();
        Ok(())
    })
}

fn rig_distance_weights(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        power: Option<f32>,
    }
    let p: Params = parse(params)?;
    if doc.rig.skeleton().is_empty() {
        return Err("there are no bones yet; run rig.auto_bone first".into());
    }
    if doc.rig.weights().vertex_count() != doc.mesh.vert_count() {
        return Err(format!(
            "the rig has {} vertices but the mesh has {}; run rig.auto_bone again",
            doc.rig.weights().vertex_count(),
            doc.mesh.vert_count()
        ));
    }
    let power = p.power.unwrap_or(simp_core::DEFAULT_DISTANCE_POWER);
    let skeleton = doc.rig.skeleton().clone();
    let weights =
        distance_weights(&skeleton, doc.mesh.positions(), power).map_err(|e| e.to_string())?;
    doc.edit_rig(|rig, _pose| {
        *rig = Rig::from_parts(skeleton, weights).map_err(|e| e.to_string())?;
        Ok(())
    })
}

#[derive(Deserialize)]
struct WeightDabParams {
    #[serde(alias = "point", alias = "hit", default)]
    center: Option<[f32; 3]>,
    radius: Option<f32>,
    strength: Option<f32>,
    weight: Option<f32>,
    mode: Option<String>,
}

fn rig_weight_paint(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
        center: Option<[f32; 3]>,
        radius: Option<f32>,
        strength: Option<f32>,
        weight: Option<f32>,
        mode: Option<String>,
        dabs: Option<Vec<WeightDabParams>>,
    }
    fn default_radius() -> f32 {
        simp_core::DEFAULT_WEIGHT_RADIUS
    }
    fn default_strength() -> f32 {
        simp_core::DEFAULT_WEIGHT_STRENGTH
    }

    let p: Params = parse(params)?;
    let radius = p.radius.unwrap_or_else(default_radius);
    let strength = p.strength.unwrap_or_else(default_strength);
    let weight = p.weight.unwrap_or(1.0);
    let mode_name = p.mode.as_deref().unwrap_or("paint");
    let top_mode = WeightPaintMode::from_name(mode_name)
        .ok_or_else(|| format!("unknown weight paint mode: {mode_name} (use paint or erase)"))?;
    let mut dabs = Vec::new();
    let source: Vec<WeightDabParams> = match p.dabs {
        Some(dabs) => dabs,
        None => match p.center {
            Some(center) => vec![WeightDabParams {
                center: Some(center),
                radius: p.radius,
                strength: p.strength,
                weight: p.weight,
                mode: p.mode.clone(),
            }],
            None => {
                return Err("rig.weight_paint needs a center or a dabs list".into());
            }
        },
    };
    if source.is_empty() {
        return Err("rig.weight_paint needs at least one dab".into());
    }
    for (index, dab) in source.into_iter().enumerate() {
        let center = dab
            .center
            .or(p.center)
            .ok_or_else(|| format!("weight dab {index} needs a center [x, y, z]"))?;
        let dab_mode = match dab.mode.as_deref() {
            Some(name) => WeightPaintMode::from_name(name)
                .ok_or_else(|| format!("unknown weight paint mode: {name}"))?,
            None => top_mode,
        };
        dabs.push(WeightDab {
            center: Vec3::from_array(center),
            radius: dab.radius.unwrap_or(radius),
            strength: dab.strength.unwrap_or(strength),
            weight: dab.weight.unwrap_or(weight),
            mode: dab_mode,
        });
    }
    let positions: Vec<Vec3> = doc.mesh.positions().collect();
    let bone = p.bone;
    doc.edit_rig(|rig, _pose| {
        paint_weights(rig, &positions, bone, &dabs).map_err(|error| error.to_string())
    })
}

/// Scale from a command param: one number for uniform scale, or `[x, y, z]`.
#[derive(Deserialize)]
#[serde(untagged)]
enum ScaleParam {
    Uniform(f32),
    PerAxis([f32; 3]),
}

impl ScaleParam {
    fn vec3(&self) -> Vec3 {
        match self {
            Self::Uniform(scale) => Vec3::splat(*scale),
            Self::PerAxis(scale) => Vec3::from_array(*scale),
        }
    }
}

fn rig_pose(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
        rotation: Option<[f32; 3]>,
        translation: Option<[f32; 3]>,
        scale: Option<ScaleParam>,
    }
    let p: Params = parse(params)?;
    if p.rotation.is_none() && p.translation.is_none() && p.scale.is_none() {
        return Err(
            "rig.pose needs rotation [x, y, z] degrees, translation [x, y, z] metres or scale"
                .into(),
        );
    }
    let count = doc.rig.skeleton().bone_count();
    if p.bone >= count {
        return Err(format!(
            "pose bone {} is out of range for {count} bones",
            p.bone
        ));
    }
    let rotation = p.rotation.map(Vec3::from_array);
    let translation = p.translation.map(Vec3::from_array);
    let scale = p.scale.as_ref().map(ScaleParam::vec3);
    let bone = p.bone;
    doc.edit_rig(|_rig, pose| {
        if pose.bone_count() != count {
            *pose = Pose::new(count);
        }
        if let Some(rotation) = rotation {
            pose.set_rotation_degrees(bone, rotation)
                .map_err(|e| e.to_string())?;
        }
        if let Some(translation) = translation {
            pose.set_translation(bone, translation)
                .map_err(|e| e.to_string())?;
        }
        if let Some(scale) = scale {
            pose.set_scale(bone, scale).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

fn rig_reset_pose(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_rig(|_rig, pose| {
        pose.clear();
        Ok(())
    })
}

fn rig_add_bone(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        name: Option<String>,
        parent: Option<usize>,
        head: [f32; 3],
        tail: [f32; 3],
    }
    let p: Params = parse(params)?;
    let head = Vec3::from_array(p.head);
    let tail = Vec3::from_array(p.tail);
    let vertex_count = doc.mesh.vert_count();
    let positions: Vec<Vec3> = doc.mesh.positions().collect();
    let requested_name = p.name.clone();
    let parent = p.parent;
    doc.edit_rig(|rig, _pose| {
        if rig.weights().vertex_count() != vertex_count {
            *rig = Rig::new(vertex_count);
        }
        let existing = rig.skeleton().bone_count();
        if existing > 0 && parent.is_none() {
            return Err(
                "rig.add_bone needs a parent bone when the skeleton already has bones".into(),
            );
        }
        let name = match requested_name.clone() {
            Some(name) => name,
            None => {
                let mut index = existing + 1;
                loop {
                    let candidate = format!("bone_{index}");
                    if rig.skeleton().find(&candidate).is_none() {
                        break candidate;
                    }
                    index += 1;
                }
            }
        };
        rig.add_bone(&name, parent, head, tail)
            .map_err(|error| error.to_string())?;
        if existing == 0 && !positions.is_empty() {
            let weights = distance_weights(
                rig.skeleton(),
                positions.iter().copied(),
                simp_core::DEFAULT_DISTANCE_POWER,
            )
            .map_err(|error| error.to_string())?;
            *rig = Rig::from_parts(rig.skeleton().clone(), weights)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    })
}

fn rig_edit_bone(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
        name: Option<String>,
        head: Option<[f32; 3]>,
        tail: Option<[f32; 3]>,
        parent: Option<usize>,
        connected: Option<bool>,
        part: Option<String>,
    }
    let p: Params = parse(params)?;
    if p.name.is_none() && p.head.is_none() && p.tail.is_none() && p.parent.is_none() {
        return Err("rig.edit_bone needs name, head, tail or parent".into());
    }
    let connected = p.connected.unwrap_or(false);
    let part = match p.part.as_deref() {
        Some("head") => Some(simp_core::BoneEditPart::Head),
        Some("tail") => Some(simp_core::BoneEditPart::Tail),
        Some("whole") => Some(simp_core::BoneEditPart::Whole),
        Some(other) => return Err(format!("unknown bone edit part: {other}")),
        None => None,
    };
    doc.edit_rig(|rig, _pose| {
        let count = rig.skeleton().bone_count();
        if p.bone >= count {
            return Err(format!("bone {} is out of range for {count} bones", p.bone));
        }
        let current = rig.skeleton().bone(p.bone);
        let head = p
            .head
            .map(Vec3::from_array)
            .unwrap_or_else(|| current.head());
        let tail = p
            .tail
            .map(Vec3::from_array)
            .unwrap_or_else(|| current.tail());
        if let Some(name) = p.name.as_deref() {
            rig.rename_bone(p.bone, name).map_err(|e| e.to_string())?;
        }
        if p.head.is_some() || p.tail.is_some() {
            if connected {
                let part = part.unwrap_or_else(|| {
                    if p.head.is_some() && p.tail.is_some() {
                        simp_core::BoneEditPart::Whole
                    } else if p.head.is_some() {
                        simp_core::BoneEditPart::Head
                    } else {
                        simp_core::BoneEditPart::Tail
                    }
                });
                rig.edit_bone_connected(p.bone, part, head, tail)
                    .map_err(|e| e.to_string())?;
            } else {
                rig.set_bone_rest(p.bone, head, tail)
                    .map_err(|e| e.to_string())?;
            }
        }
        if let Some(parent) = p.parent {
            rig.set_parent(p.bone, Some(parent))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

fn rig_remove_bone(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
    }
    let p: Params = parse(params)?;
    let bone = p.bone;
    doc.edit_rig_and_animation(|rig, pose, animation| {
        let count = rig.skeleton().bone_count();
        if bone >= count {
            return Err(format!("bone {} is out of range for {count} bones", bone));
        }
        rig.remove_bone(bone).map_err(|e| e.to_string())?;
        animation.remove_bone(bone);
        *pose = Pose::new(rig.skeleton().bone_count());
        Ok(())
    })
}

/// Rebuild the whole pose from rest and apply every keyed path at `time`.
/// Shared by key edits and evaluation so a removed key cannot leave a child
/// bone with a translation solved under an old parent pose.
fn apply_animation_from_rest(
    rig: &Rig,
    pose: &mut Pose,
    animation: &Animation,
    time: f32,
) -> Result<(), String> {
    *pose = Pose::new(rig.skeleton().bone_count());
    if animation.is_empty() {
        return Ok(());
    }
    animation
        .apply(rig, pose, time)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn rig_set_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
        time: f32,
        position: Option<[f32; 3]>,
        rotation: Option<[f32; 3]>,
        scale: Option<ScaleParam>,
    }
    let p: Params = parse(params)?;
    let count = doc.rig.skeleton().bone_count();
    if p.bone >= count {
        return Err(format!("bone {} is out of range for {count} bones", p.bone));
    }
    let position = match p.position {
        Some(position) => Vec3::from_array(position),
        None => simp_core::rig::posed_bone_head(&doc.rig, &doc.pose, p.bone)
            .ok_or("there is no current bone position")?,
    };
    let rotation = match p.rotation {
        Some(degrees) => {
            let radians = Vec3::from_array(degrees) * (std::f32::consts::PI / 180.0);
            Quat::from_euler(EulerRot::XYZ, radians.x, radians.y, radians.z)
        }
        None => doc
            .pose
            .bone(p.bone)
            .map(|bone| bone.rotation)
            .unwrap_or(Quat::IDENTITY),
    };
    let scale = match p.scale.as_ref() {
        Some(scale) => scale.vec3(),
        None => doc
            .pose
            .bone(p.bone)
            .map(|bone| bone.scale)
            .unwrap_or(Vec3::ONE),
    };
    let bone = p.bone;
    let time = p.time;
    doc.edit_rig_and_animation(|rig, pose, animation| {
        animation
            .set_key_pose_scale(bone, time, position, rotation, scale)
            .map_err(|e| e.to_string())?;
        apply_animation_from_rest(rig, pose, animation, time)
    })
}

fn rig_remove_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
        time: f32,
    }
    let p: Params = parse(params)?;
    let bone = p.bone;
    let time = p.time;
    doc.edit_rig_and_animation(|rig, pose, animation| {
        let count = rig.skeleton().bone_count();
        if bone >= count {
            return Err(format!("bone {} is out of range for {count} bones", bone));
        }
        if !animation.remove_key(bone, time) {
            return Err(format!("no key near {time} s for bone {bone}"));
        }
        apply_animation_from_rest(rig, pose, animation, time)
    })
}

fn rig_move_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: usize,
        from: f32,
        to: f32,
        #[serde(default)]
        time: Option<f32>,
    }
    let p: Params = parse(params)?;
    let preview = p.time.unwrap_or(p.to);
    for (label, value) in [("from", p.from), ("to", p.to), ("time", preview)] {
        if !value.is_finite() {
            return Err(format!("animation key {label} must be a finite number"));
        }
        if !(0.0..=600.0).contains(&value) {
            return Err(format!("animation key {label} must be between 0 and 600 s"));
        }
    }
    let bone = p.bone;
    let from = p.from;
    let to = p.to;
    doc.edit_rig_and_animation(|rig, pose, animation| {
        let count = rig.skeleton().bone_count();
        if bone >= count {
            return Err(format!("bone {bone} is out of range for {count} bones"));
        }
        animation
            .move_key(bone, from, to)
            .map_err(|e| e.to_string())?;
        apply_animation_from_rest(rig, pose, animation, preview)
    })
}

fn rig_clear_path(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        bone: Option<usize>,
        #[serde(default)]
        time: Option<f32>,
    }
    let p: Params = parse(params)?;
    let bone = p.bone;
    let time = p.time.unwrap_or(0.0);
    doc.edit_rig_and_animation(|rig, pose, animation| {
        let count = rig.skeleton().bone_count();
        match bone {
            Some(bone) => {
                if bone >= count {
                    return Err(format!("bone {} is out of range for {count} bones", bone));
                }
                if !animation.clear_path(bone) {
                    return Err(format!("bone {bone} has no keyed path"));
                }
            }
            None => {
                if animation.is_empty() {
                    return Err("there are no keyed paths to clear".into());
                }
                animation.clear();
            }
        }
        apply_animation_from_rest(rig, pose, animation, time)
    })
}

fn anim_add_preset(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        preset: String,
        #[serde(default)]
        time: Option<f32>,
    }
    let p: Params = parse(params)?;
    let preset = AnimationPreset::from_name(&p.preset).ok_or_else(|| {
        format!(
            "unknown animation preset: {} (use idle, walk, run, talk or wave)",
            p.preset
        )
    })?;
    let time = p.time.unwrap_or(0.0);
    if !time.is_finite() {
        return Err("animation preset time must be a finite number".into());
    }
    if time < 0.0 {
        return Err("animation preset time must be zero or greater".into());
    }
    if time > 600.0 {
        return Err("animation preset time must be 600 s or less".into());
    }
    doc.edit_rig_and_animation(|rig, pose, animation| {
        preset
            .replace(rig.skeleton(), animation)
            .map_err(|error| error.to_string())?;
        apply_animation_from_rest(rig, pose, animation, time)
    })
}

fn rig_evaluate(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
    }
    let p: Params = parse(params)?;
    let time = p.time;
    doc.edit_rig_and_animation(|rig, pose, animation| {
        if animation.is_empty() {
            return Err("there are no keyed bone paths".into());
        }
        apply_animation_from_rest(rig, pose, animation, time)
    })
}

fn check_camera_time(time: f32) -> Result<(), String> {
    if !time.is_finite() {
        return Err("camera key time must be a finite number".into());
    }
    if !(0.0..=600.0).contains(&time) {
        return Err("camera key time must be between 0 and 600 s".into());
    }
    Ok(())
}

fn camera_set_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
        target: Option<[f32; 3]>,
        distance: Option<f32>,
        yaw: Option<f32>,
        pitch: Option<f32>,
    }
    let p: Params = parse(params)?;
    check_camera_time(p.time)?;
    doc.edit_camera(|camera| {
        let base = camera.sample(p.time).unwrap_or_default();
        let target = p.target.map(Vec3::from_array).unwrap_or(base.target);
        let distance = p.distance.unwrap_or(base.distance);
        let yaw = p.yaw.unwrap_or(base.yaw);
        let pitch = p.pitch.unwrap_or(base.pitch);
        camera
            .set_key(p.time, target, distance, yaw, pitch)
            .map_err(|e| e.to_string())
    })
}

fn camera_remove_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        time: f32,
    }
    let p: Params = parse(params)?;
    check_camera_time(p.time)?;
    doc.edit_camera(|camera| {
        if camera.remove_key(p.time) {
            Ok(())
        } else {
            Err(format!("no camera key within 0.05 s of {} s", p.time))
        }
    })
}

fn camera_clear(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_camera(|camera| {
        if camera.is_empty() {
            return Err("there are no camera keys to clear".into());
        }
        camera.clear();
        Ok(())
    })
}

fn check_part_time(time: f32) -> Result<(), String> {
    if !time.is_finite() {
        return Err("part visibility key time must be a finite number".into());
    }
    if !(0.0..=600.0).contains(&time) {
        return Err("part visibility key time must be between 0 and 600 s".into());
    }
    Ok(())
}

fn mesh_part_count(doc: &Document) -> usize {
    doc.mesh
        .face_parts()
        .into_iter()
        .max()
        .map_or(0, |part| part as usize + 1)
}

/// Part indices named by `part`, or all parts touched by the current selection
/// when `part` is omitted.
fn resolve_part_targets(doc: &Document, part: Option<usize>) -> Result<Vec<usize>, String> {
    let parts = doc.mesh.face_parts();
    let part_count = parts
        .iter()
        .copied()
        .max()
        .map_or(0, |part| part as usize + 1);
    if let Some(part) = part {
        if part >= part_count {
            return Err(format!(
                "part {part} is out of range for {part_count} parts"
            ));
        }
        return Ok(vec![part]);
    }
    let mut selection = doc.selection.clone();
    selection.convert_mode(&doc.mesh, Mode::Face);
    let mut touched = BTreeSet::new();
    for face in &selection.faces {
        if let Some(&part) = parts.get(face.index()) {
            touched.insert(part as usize);
        }
    }
    if touched.is_empty() {
        return Err("part needs a part index or a selection that touches mesh faces".into());
    }
    Ok(touched.into_iter().collect())
}

fn part_set_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        part: Option<usize>,
        time: f32,
        visible: bool,
    }
    let p: Params = parse(params)?;
    check_part_time(p.time)?;
    let targets = resolve_part_targets(doc, p.part)?;
    let time = p.time;
    let visible = p.visible;
    doc.edit_part_visibility(|track| {
        for part in targets {
            track
                .set_key(part, time, visible)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    })
}

fn part_remove_key(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        part: Option<usize>,
        time: f32,
    }
    let p: Params = parse(params)?;
    check_part_time(p.time)?;
    let targets = resolve_part_targets(doc, p.part)?;
    let time = p.time;
    doc.edit_part_visibility(|track| {
        for part in targets {
            if !track.remove_key(part, time) {
                return Err(format!("no visibility key near {time} s for part {part}"));
            }
        }
        Ok(())
    })
}

fn part_clear(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        part: Option<usize>,
    }
    let p: Params = parse(params)?;
    let part_count = mesh_part_count(doc);
    if let Some(part) = p.part
        && part >= part_count
    {
        return Err(format!(
            "part {part} is out of range for {part_count} parts"
        ));
    }
    doc.edit_part_visibility(|track| match p.part {
        Some(part) => {
            if !track.clear_part(part) {
                return Err(format!("part {part} has no visibility keys"));
            }
            Ok(())
        }
        None => {
            if track.is_empty() {
                return Err("there are no visibility keys to clear".into());
            }
            track.clear();
            Ok(())
        }
    })
}

fn check_marker_time(time: f32) -> Result<(), String> {
    if !time.is_finite() || !(0.0..=simp_core::MAX_MARKER_TIME).contains(&time) {
        return Err("marker time must be a finite number between 0 and 600 s".into());
    }
    Ok(())
}

fn marker_set(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        name: String,
        time: f32,
    }
    let p: Params = parse(params)?;
    doc.edit_markers(|markers| {
        markers
            .set_marker(p.time, &p.name)
            .map_err(|error| error.to_string())
    })
}

fn marker_remove(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        name: Option<String>,
        time: Option<f32>,
    }
    let p: Params = parse(params)?;
    if p.name.is_none() && p.time.is_none() {
        return Err("marker.remove needs a name or a time".into());
    }
    if let Some(time) = p.time {
        check_marker_time(time)?;
    }
    doc.edit_markers(|markers| {
        if let Some(name) = p.name.as_deref() {
            let name = name.trim();
            let Some(marker_time) = markers.marker(name).map(|marker| marker.time) else {
                return Err(format!("no marker named {name:?}"));
            };
            if let Some(time) = p.time
                && (marker_time - time).abs() > 0.05
            {
                return Err(format!(
                    "marker {name:?} is at {marker_time:.2} s, not near {time} s"
                ));
            }
            markers.remove_marker(name);
            Ok(())
        } else {
            let time = p.time.expect("time is present when name is omitted");
            match markers.remove_nearest(time, 0.05) {
                Some(_) => Ok(()),
                None => Err(format!("no marker within 0.05 s of {time} s")),
            }
        }
    })
}

fn marker_clear(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_markers(|markers| {
        if markers.is_empty() {
            return Err("there are no markers to clear".into());
        }
        markers.clear();
        Ok(())
    })
}

/// Symmetry axes accepted by sculpt commands: an object with x/y/z or a list.
#[derive(Deserialize)]
#[serde(untagged)]
enum SculptSymmetry {
    Axes {
        #[serde(default, alias = "X")]
        x: bool,
        #[serde(default, alias = "Y")]
        y: bool,
        #[serde(default, alias = "Z")]
        z: bool,
    },
    List([bool; 3]),
}

impl SculptSymmetry {
    fn axes(&self) -> [bool; 3] {
        match self {
            Self::Axes { x, y, z } => [*x, *y, *z],
            Self::List(axes) => *axes,
        }
    }
}

fn default_sculpt_symmetry() -> SculptSymmetry {
    SculptSymmetry::List([false; 3])
}

#[derive(Deserialize)]
struct SculptDabParams {
    #[serde(alias = "hit")]
    point: [f32; 3],
    #[serde(default)]
    drag: [f32; 3],
    #[serde(default = "default_pressure")]
    pressure: f32,
}

fn default_pressure() -> f32 {
    1.0
}

fn sculpt_dabs(dabs: Vec<SculptDabParams>) -> Vec<simp_core::sculpt::SculptDab> {
    dabs.into_iter()
        .map(|dab| simp_core::sculpt::SculptDab {
            point: Vec3::from_array(dab.point),
            drag: Vec3::from_array(dab.drag),
            pressure: dab.pressure,
        })
        .collect()
}

fn sculpt_stroke(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        brush: String,
        #[serde(default = "default_sculpt_radius")]
        radius: f32,
        #[serde(default = "default_sculpt_strength")]
        strength: f32,
        #[serde(default = "default_falloff")]
        falloff: String,
        #[serde(default = "default_sculpt_symmetry")]
        symmetry: SculptSymmetry,
        #[serde(default)]
        invert: bool,
        dabs: Vec<SculptDabParams>,
    }
    fn default_sculpt_radius() -> f32 {
        simp_core::sculpt::DEFAULT_SCULPT_RADIUS
    }
    fn default_sculpt_strength() -> f32 {
        simp_core::sculpt::DEFAULT_SCULPT_STRENGTH
    }
    fn default_falloff() -> String {
        "smooth".to_string()
    }

    let p: Params = parse(params)?;
    let brush = simp_core::sculpt::Brush::from_name(&p.brush)
        .ok_or_else(|| format!("unknown sculpt brush: {}", p.brush))?;
    let falloff =
        Falloff::from_name(&p.falloff).ok_or_else(|| format!("unknown falloff: {}", p.falloff))?;
    let options = simp_core::sculpt::SculptOptions {
        brush,
        radius: p.radius,
        strength: p.strength,
        falloff,
        symmetry: p.symmetry.axes(),
        invert: p.invert,
    };
    options.validate().map_err(op_error)?;
    let dabs = sculpt_dabs(p.dabs);
    let mask = doc.mask.clone();
    doc.edit(move |mesh, selection| {
        simp_core::sculpt::stroke(mesh, selection, &mask, &options, &dabs).map_err(op_error)?;
        Ok(())
    })
}

fn sculpt_mask(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default)]
        clear: bool,
        #[serde(default = "default_mask_mode")]
        mode: String,
        #[serde(default = "default_sculpt_radius")]
        radius: f32,
        #[serde(default = "default_sculpt_strength")]
        strength: f32,
        #[serde(default = "default_falloff")]
        falloff: String,
        #[serde(default = "default_sculpt_symmetry")]
        symmetry: SculptSymmetry,
        #[serde(default)]
        dabs: Vec<SculptDabParams>,
    }
    fn default_mask_mode() -> String {
        "paint".to_string()
    }
    fn default_sculpt_radius() -> f32 {
        simp_core::sculpt::DEFAULT_SCULPT_RADIUS
    }
    fn default_sculpt_strength() -> f32 {
        simp_core::sculpt::DEFAULT_SCULPT_STRENGTH
    }
    fn default_falloff() -> String {
        "smooth".to_string()
    }

    let p: Params = parse(params)?;
    if p.clear {
        if doc.mesh.is_empty() {
            return Err("there is no mesh to mask".to_string());
        }
        if doc.mask.is_empty() {
            return Ok(());
        }
        return doc.edit_mask(|_mesh, mask| {
            mask.clear();
            Ok(())
        });
    }
    let erase = match p.mode.as_str() {
        "paint" => false,
        "erase" => true,
        other => {
            return Err(format!("unknown mask mode: {other} (use paint or erase)"));
        }
    };
    let falloff =
        Falloff::from_name(&p.falloff).ok_or_else(|| format!("unknown falloff: {}", p.falloff))?;
    let options = simp_core::sculpt::MaskOptions {
        radius: p.radius,
        strength: p.strength,
        falloff,
        symmetry: p.symmetry.axes(),
    };
    options.validate().map_err(op_error)?;
    let dabs = sculpt_dabs(p.dabs);
    doc.edit_mask(|mesh, mask| {
        simp_core::sculpt::paint_mask(mesh, mask, &options, &dabs, erase).map_err(op_error)?;
        Ok(())
    })
}

fn parse_paint_channel(name: &str) -> Result<Channel, String> {
    Channel::from_name(name).ok_or_else(|| {
        format!(
            "unknown paint channel: {name} (use base, roughness, metalness, height, occlusion or emissive)"
        )
    })
}

fn parse_paint_color(text: &str) -> Result<[u8; 3], String> {
    let hex = text
        .strip_prefix('#')
        .ok_or_else(|| "the paint colour must be #rrggbb".to_string())?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("the paint colour must be #rrggbb".to_string());
    }
    let channel = |range: std::ops::Range<usize>| -> Result<u8, String> {
        u8::from_str_radix(&hex[range], 16)
            .map_err(|_| "the paint colour must be #rrggbb".to_string())
    };
    Ok([channel(0..2)?, channel(2..4)?, channel(4..6)?])
}

fn parse_paint_mode(name: &str) -> Result<PaintMode, String> {
    PaintMode::from_name(name)
        .ok_or_else(|| format!("unknown paint mode: {name} (use pixel or vector)"))
}

/// Resolve a generator `paint_mode` before generating. A paint-adding
/// generator needs a requested or existing mode. Changing mode with paint
/// content is locked by the same rule as `paint.mode`.
fn generator_paint_mode(
    current: PaintMode,
    requested: Option<&str>,
    has_content: bool,
    adds_paint: bool,
) -> Result<Option<PaintMode>, String> {
    let requested = requested.map(parse_paint_mode).transpose()?;
    let target = match (current, requested) {
        (PaintMode::Unset, None) if adds_paint => {
            return Err(
                "this generator adds paint; pass paint_mode (pixel or vector) when no paint mode is set"
                    .into(),
            );
        }
        (PaintMode::Unset, None) => return Ok(None),
        (_, Some(mode)) => mode,
        (current, None) => current,
    };
    if target != current && current != PaintMode::Unset && has_content {
        return Err("clear all paint before changing paint mode".into());
    }
    Ok(Some(target))
}

/// Validated generator paint choice: target mode plus colours and pattern.
#[derive(Clone, Debug)]
struct GeneratorPaintJob {
    mode: PaintMode,
    colors: [[u8; 3]; GENERATOR_COLOR_COUNT],
    pattern: GeneratorPattern,
}

#[derive(Deserialize)]
struct GeneratorPaintParams {
    #[serde(default)]
    enabled: Option<bool>,
    mode: Option<String>,
    colors: Option<BTreeMap<String, String>>,
    pattern: Option<String>,
}

/// Parse `paint` (`true`, `false` or an object) and the compatible top-level
/// `paint_mode`. Returns the resolved mode target and, when paint is enabled,
/// the colours and pattern to apply.
fn parse_generator_paint_job(
    kind: &str,
    value: Option<&Value>,
    paint_mode: Option<&str>,
    current: PaintMode,
    has_content: bool,
) -> Result<(Option<PaintMode>, Option<GeneratorPaintJob>), String> {
    let top_mode = paint_mode.map(parse_paint_mode).transpose()?;
    let (enabled, mode, colors, pattern) = match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => (false, None, None, None),
        Some(Value::Bool(true)) => (true, None, None, None),
        Some(value @ Value::Object(_)) => {
            let p: GeneratorPaintParams = parse(value)?;
            (p.enabled.unwrap_or(true), p.mode, p.colors, p.pattern)
        }
        Some(_) => return Err("paint must be true, false or an object".into()),
    };
    let inner_mode = mode.as_deref().map(parse_paint_mode).transpose()?;
    if let (Some(top), Some(inner)) = (top_mode, inner_mode)
        && top != inner
    {
        return Err("paint.mode and paint_mode disagree".into());
    }
    let requested = inner_mode.or(top_mode);
    let target = generator_paint_mode(
        current,
        requested.map(|mode| mode.name()),
        has_content,
        enabled,
    )?;
    if !enabled {
        return Ok((target, None));
    }
    let spec = generate::paint_spec(kind);
    let mut resolved = spec.default_colors();
    if let Some(colors) = colors {
        for (key, text) in colors {
            let index = spec
                .colors
                .iter()
                .position(|color| color.key == key)
                .ok_or_else(|| {
                    format!(
                        "unknown paint colour: {key} (use {})",
                        spec.colors
                            .iter()
                            .map(|color| color.key)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })?;
            resolved[index] = parse_paint_color(&text)?;
        }
    }
    let pattern = match pattern.as_deref() {
        Some(name) => {
            let pattern = GeneratorPattern::from_name(name).ok_or_else(|| {
                let names = GeneratorPattern::ALL
                    .iter()
                    .map(|pattern| pattern.name())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("unknown paint pattern: {name} (use {names})")
            })?;
            if !spec.has_pattern(pattern) {
                return Err(format!(
                    "{kind} does not support paint pattern {name} (use {})",
                    spec.patterns
                        .iter()
                        .map(|pattern| pattern.name())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            pattern
        }
        None => spec.default_pattern(),
    };
    let mode = target.ok_or_else(|| "generator paint needs a paint mode".to_string())?;
    Ok((
        Some(mode),
        Some(GeneratorPaintJob {
            mode,
            colors: resolved,
            pattern,
        }),
    ))
}

fn paint_mode(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        mode: String,
    }
    let p: Params = parse(params)?;
    let mode = parse_paint_mode(&p.mode)?;
    doc.edit_paint(|_mesh, paint| paint.set_mode(mode))
}

fn paint_unwrap(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_paint_resolution")]
        resolution: u32,
        mode: Option<String>,
    }
    fn default_paint_resolution() -> u32 {
        simp_core::paint::DEFAULT_RESOLUTION
    }
    let p: Params = parse(params)?;
    let requested = p.mode.as_deref().map(parse_paint_mode).transpose()?;
    let current = doc.paint.mode();
    let target = match requested {
        Some(mode) => mode,
        None if current != PaintMode::Unset => current,
        None => PaintMode::Pixel,
    };
    if current != PaintMode::Unset && current != target && doc.paint.has_content() {
        return Err("clear all paint before changing paint mode".into());
    }
    doc.edit_paint(|mesh, paint| {
        *paint = Paint::unwrap_mode(mesh, p.resolution, target)?;
        Ok(())
    })
}

fn paint_set(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_paint_channel")]
        channel: String,
        #[serde(default)]
        layer: usize,
        name: Option<String>,
        blend: Option<String>,
        opacity: Option<f32>,
    }
    let p: Params = parse(params)?;
    let channel = parse_paint_channel(&p.channel)?;
    let blend = p
        .blend
        .as_deref()
        .map(|name| {
            BlendMode::from_name(name).ok_or_else(|| {
                format!("unknown blend mode: {name} (use normal, multiply, add, overlay or erase)")
            })
        })
        .transpose()?;
    doc.edit_paint(|_mesh, paint| {
        paint.set_layer(channel, p.layer, p.name.as_deref(), blend, p.opacity)
    })
}

#[derive(Deserialize)]
struct PaintDabParams {
    uv: [f32; 2],
    #[serde(default = "default_paint_pressure")]
    pressure: f32,
}

fn default_paint_pressure() -> f32 {
    1.0
}

fn default_paint_channel() -> String {
    "base".to_string()
}

fn default_paint_color() -> String {
    "#ced7e5".to_string()
}

fn default_paint_one() -> f32 {
    1.0
}

fn default_paint_hardness() -> f32 {
    0.5
}

fn default_paint_radius() -> f32 {
    0.05
}

fn reject_vector_pixel_command(doc: &Document, command: &str) -> Result<(), String> {
    if doc.paint.mode() == PaintMode::Vector {
        return Err(format!("{command}: this command is for Pixel paint only"));
    }
    Ok(())
}

fn paint_stroke(doc: &mut Document, params: &Value) -> Result<(), String> {
    reject_vector_pixel_command(doc, "paint.stroke")?;
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_paint_channel")]
        channel: String,
        #[serde(default)]
        layer: usize,
        #[serde(default = "default_paint_color")]
        color: String,
        #[serde(default = "default_paint_one")]
        value: f32,
        #[serde(default = "default_paint_radius")]
        radius: f32,
        #[serde(default = "default_paint_hardness")]
        hardness: f32,
        #[serde(default = "default_paint_one")]
        flow: f32,
        #[serde(default = "default_paint_one")]
        opacity: f32,
        #[serde(default)]
        erase: bool,
        #[serde(default)]
        invert: bool,
        dabs: Vec<PaintDabParams>,
    }
    let p: Params = parse(params)?;
    let channel = parse_paint_channel(&p.channel)?;
    let color = parse_paint_color(&p.color)?;
    let options = PaintStrokeOptions {
        channel,
        layer: p.layer,
        color,
        value: p.value,
        radius: p.radius,
        hardness: p.hardness,
        flow: p.flow,
        opacity: p.opacity,
        erase: p.erase,
        invert: p.invert,
    };
    options.validate()?;
    let dabs: Vec<PaintDab> = p
        .dabs
        .into_iter()
        .map(|dab| PaintDab {
            uv: dab.uv,
            pressure: dab.pressure,
        })
        .collect();
    doc.edit_paint(|_mesh, paint| paint.stroke(&options, &dabs).map(|_| ()))
}

fn paint_fill(doc: &mut Document, params: &Value) -> Result<(), String> {
    reject_vector_pixel_command(doc, "paint.fill")?;
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_paint_channel")]
        channel: String,
        #[serde(default)]
        layer: usize,
        #[serde(default = "default_paint_color")]
        color: String,
        #[serde(default = "default_paint_one")]
        value: f32,
        #[serde(default)]
        erase: bool,
        #[serde(default)]
        invert: bool,
        uv: Option<[f32; 2]>,
    }
    let p: Params = parse(params)?;
    let channel = parse_paint_channel(&p.channel)?;
    let color = parse_paint_color(&p.color)?;
    let options = PaintFillOptions {
        channel,
        layer: p.layer,
        color,
        value: p.value,
        erase: p.erase,
        invert: p.invert,
        uv: p.uv,
    };
    options.validate()?;
    doc.edit_paint(|_mesh, paint| paint.fill(&options).map(|_| ()))
}

fn paint_shape_add(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_paint_channel")]
        channel: String,
        #[serde(default)]
        layer: usize,
        shapes: Vec<Value>,
    }
    let p: Params = parse(params)?;
    doc.paint.vector()?;
    let channel = parse_paint_channel(&p.channel)?;
    if p.shapes.is_empty() {
        return Err("shapes must list at least one shape".into());
    }
    let mut inputs = Vec::with_capacity(p.shapes.len());
    for (index, shape) in p.shapes.iter().enumerate() {
        inputs.push(
            ShapeInput::from_json(shape, channel)
                .map_err(|error| format!("shape {}: {error}", index + 1))?,
        );
    }
    let mut added = Vec::new();
    doc.edit_paint(|_mesh, paint| {
        added = paint.vector_mut()?.add_shapes(channel, p.layer, &inputs)?;
        Ok(())
    })?;
    doc.set_report(json!({"added": added}));
    Ok(())
}

fn paint_shape_update(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        id: u32,
        shape: Value,
    }
    let p: Params = parse(params)?;
    doc.edit_paint(|_mesh, paint| {
        let vector = paint.vector_mut()?;
        let (channel, _layer, _index) = vector
            .locate(p.id)
            .ok_or_else(|| format!("unknown shape id: {}", p.id))?;
        let input = ShapeInput::from_json(&p.shape, channel)
            .map_err(|error| format!("shape {}: {error}", p.id))?;
        vector.update_shape(p.id, &input)
    })
}

fn paint_shape_remove(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        id: u32,
    }
    let p: Params = parse(params)?;
    doc.edit_paint(|_mesh, paint| paint.vector_mut()?.remove_shape(p.id))
}

fn paint_shape_pick(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        uv: [f32; 2],
        #[serde(default = "default_paint_channel")]
        channel: String,
        #[serde(default)]
        layer: usize,
    }
    let p: Params = parse(params)?;
    let channel = parse_paint_channel(&p.channel)?;
    if p.layer >= simp_core::paint::LAYER_COUNT {
        return Err(format!(
            "layer must be between 0 and {}",
            simp_core::paint::LAYER_COUNT - 1
        ));
    }
    if !p.uv[0].is_finite()
        || !p.uv[1].is_finite()
        || !(0.0..=1.0).contains(&p.uv[0])
        || !(0.0..=1.0).contains(&p.uv[1])
    {
        return Err("uv must be finite and between 0 and 1".into());
    }
    let shape = {
        let vector = doc.paint.vector()?;
        vector.pick(channel, p.layer, p.uv)
    };
    doc.set_report(json!({
        "shape": shape,
        "channel": channel.name(),
        "layer": p.layer,
    }));
    Ok(())
}

fn paint_clear(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        channel: Option<String>,
        #[serde(default)]
        layer: usize,
    }
    let p: Params = parse(params)?;
    match p.channel {
        Some(name) => {
            let channel = parse_paint_channel(&name)?;
            doc.edit_paint(|_mesh, paint| paint.clear_layer(channel, p.layer).map(|_| ()))
        }
        None => doc.edit_paint(|_mesh, paint| {
            if !paint.is_active() {
                return Err("there are no paint layers; run paint.unwrap first".into());
            }
            paint.clear_all();
            Ok(())
        }),
    }
}

fn paint_mirror(doc: &mut Document, params: &Value) -> Result<(), String> {
    reject_vector_pixel_command(doc, "paint.mirror")?;
    #[derive(Deserialize)]
    struct Params {
        #[serde(default = "default_paint_channel")]
        channel: String,
        #[serde(default)]
        layer: usize,
        #[serde(default = "default_mirror_axis")]
        axis: String,
    }
    fn default_mirror_axis() -> String {
        "u".to_string()
    }
    let p: Params = parse(params)?;
    let channel = parse_paint_channel(&p.channel)?;
    let axis_u = match p.axis.to_ascii_lowercase().as_str() {
        "u" | "x" => true,
        "v" | "y" => false,
        other => return Err(format!("unknown mirror axis: {other} (use u or v)")),
    };
    doc.edit_paint(|_mesh, paint| paint.mirror(channel, p.layer, axis_u).map(|_| ()))
}

fn io_save(doc: &mut Document, params: &Value) -> Result<(), String> {
    let p: PathParams = parse(params)?;
    doc.file_record()
        .save_with_paint(std::path::Path::new(p.path), &doc.paint)
}

fn io_load(doc: &mut Document, params: &Value) -> Result<(), String> {
    let p: PathParams = parse(params)?;
    let path = std::path::Path::new(p.path);
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    doc.load_simp_bytes(&bytes, &path.display().to_string())
}

fn import_glb(doc: &mut Document, params: &Value) -> Result<(), String> {
    let p: PathParams = parse(params)?;
    let path = std::path::Path::new(p.path);
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    doc.import_glb_bytes(&bytes)
}

/// Preflight what `target` leaves out for the current document.
pub fn export_loss_report(
    doc: &Document,
    target: simp_core::export_loss::ExportTarget,
) -> Result<simp_core::export_loss::LossReport, String> {
    let content = simp_core::export_loss::ExportContent {
        mesh: &doc.mesh,
        hair: &doc.hair,
        paint: &doc.paint,
        rig: &doc.rig,
        animation: &doc.animation,
        pose: &doc.pose,
    };
    simp_core::export_loss::preflight(target, &content)
}

fn export_file_name(path: &std::path::Path) -> Result<String, String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("bad export path: {}", path.display()))
}

/// Shared export loss gate and receipt. Without `confirm_loss`, a report with
/// lost items stores the loss report on the document and fails before `write`
/// runs. On success it stores the receipt and returns `()`.
fn finish_export(
    doc: &mut Document,
    target: simp_core::export_loss::ExportTarget,
    path: &str,
    confirm_loss: bool,
    report: &simp_core::export_loss::LossReport,
    bake_resolution: Option<u32>,
    write: impl FnOnce(&Hair, &Paint) -> Result<Vec<String>, String>,
) -> Result<(), String> {
    if report.confirm_required() && !confirm_loss {
        doc.set_report(report.to_json());
        return Err(report.plain_text());
    }
    let files = write(&doc.hair, &doc.paint)?;
    let mut receipt = json!({
        "target": target.id(),
        "path": path,
        "files": files,
        "confirmed_loss": report.confirm_required() && confirm_loss,
        "lost": report.to_json()["items"],
    });
    if let Some(resolution) = bake_resolution {
        receipt["bake_resolution"] = json!(resolution);
    }
    doc.set_report(receipt);
    Ok(())
}

/// Export GLB or OBJ + MTL. Both formats include hair ribbons and hair material.
fn io_export(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        path: String,
        #[serde(default = "default_format")]
        format: String,
        bake_resolution: Option<u32>,
        #[serde(default)]
        confirm_loss: bool,
    }
    fn default_format() -> String {
        "glb".to_string()
    }

    let p: Params = parse(params)?;
    let path = std::path::Path::new(&p.path);
    let format = p.format.to_ascii_lowercase();
    let target = match format.as_str() {
        "glb" => simp_core::export_loss::ExportTarget::Glb,
        "obj" => simp_core::export_loss::ExportTarget::Obj,
        other => return Err(format!("unknown export format: {other} (use glb or obj)")),
    };
    let requested_bake = p.bake_resolution;
    if let Some(resolution) = requested_bake {
        if !doc.paint.is_unwrapped_vector() {
            return Err("bake_resolution is only for Vector paint".into());
        }
        let min = simp_core::paint::MIN_RESOLUTION;
        let max = simp_core::paint::VECTOR_MAX_BAKE_RESOLUTION;
        if !(min..=max).contains(&resolution) {
            return Err(format!("bake_resolution must be between {min} and {max}"));
        }
    }
    let mesh = doc.effective_mesh()?;
    let paint_active = doc.paint.is_active();
    if paint_active && !doc.paint.uv().matches_mesh(&mesh) {
        return Err(
            "paint does not match the tessellated preview; set the tessellation preview level to 0 before export (baking the preview clears paint)"
                .into(),
        );
    }
    let report = export_loss_report(doc, target)?;
    let bake_resolution = if paint_active {
        if doc.paint.is_vector() {
            Some(requested_bake.unwrap_or(doc.paint.resolution()))
        } else {
            Some(doc.paint.resolution())
        }
    } else {
        None
    };
    finish_export(
        doc,
        target,
        &p.path,
        p.confirm_loss,
        &report,
        bake_resolution,
        |hair, paint| match target {
            simp_core::export_loss::ExportTarget::Glb => {
                let name = export_file_name(path)?;
                simp_core::io::glb::export_file_with_paint_at(
                    path,
                    &mesh,
                    hair,
                    paint_active.then_some(paint),
                    requested_bake,
                )?;
                Ok(vec![name])
            }
            simp_core::export_loss::ExportTarget::Obj => simp_core::io::obj::write_with_paint_at(
                path,
                &mesh,
                hair,
                paint_active.then_some(paint),
                requested_bake,
            ),
            _ => unreachable!("io.export handles glb and obj only"),
        },
    )
}

/// Bake the imposter card atlas and descriptor from the mesh and hair layer.
fn io_export_impostor(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        path: String,
        #[serde(default = "default_views")]
        views: String,
        #[serde(default = "default_cell")]
        cell: usize,
        #[serde(default = "default_coverage")]
        coverage: String,
        #[serde(default = "default_shader")]
        shader: String,
        #[serde(default)]
        confirm_loss: bool,
    }
    fn default_views() -> String {
        "8x4".to_string()
    }
    fn default_cell() -> usize {
        simp_core::card::DEFAULT_CELL
    }
    fn default_coverage() -> String {
        "hemi".to_string()
    }
    fn default_shader() -> String {
        "bevy".to_string()
    }

    let p: Params = parse(params)?;
    let mut shader = p.shader.to_ascii_lowercase();
    if shader == "wesl" {
        shader = "bevy".to_string();
    }
    if !simp_core::card::SHADERS.contains(&shader.as_str()) {
        return Err(format!(
            "unknown card shader: {} (use bevy, wesl or wgsl)",
            p.shader
        ));
    }
    let (azimuth_views, elevation_views) = simp_core::card::CardSettings::parse_views(&p.views)?;
    let coverage = simp_core::card::Coverage::from_name(&p.coverage)
        .ok_or_else(|| format!("unknown card coverage: {} (use hemi or full)", p.coverage))?;
    let settings = simp_core::card::CardSettings {
        azimuth_views,
        elevation_views,
        cell: p.cell,
        coverage,
    };
    settings.validate()?;
    let mesh = doc.effective_mesh()?;
    let report = export_loss_report(doc, simp_core::export_loss::ExportTarget::ImpostorCard)?;
    let dir = std::path::Path::new(&p.path);
    finish_export(
        doc,
        simp_core::export_loss::ExportTarget::ImpostorCard,
        &p.path,
        p.confirm_loss,
        &report,
        None,
        |hair, _paint| {
            let bake = simp_core::card::bake(&mesh, hair, settings)?;
            bake.write_dir_with_shader(dir, &shader)?;
            Ok(simp_core::card::CARD_OUTPUT_FILES
                .iter()
                .map(|name| name.to_string())
                .collect())
        },
    )
}

/// Export Vector UVs as SVG layers, a manifest and a preview folder.
fn io_export_vector_uvs(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params {
        path: String,
        #[serde(default)]
        confirm_loss: bool,
    }
    let p: Params = parse(params)?;
    simp_core::export_loss::vector_uvs_available(&doc.paint)?;
    let mesh = doc.effective_mesh()?;
    if !doc.paint.uv().matches_mesh(&mesh) {
        return Err(
            "paint does not match the tessellated preview; set the tessellation preview level to 0 before export (baking the preview clears paint)"
                .into(),
        );
    }
    let report = export_loss_report(doc, simp_core::export_loss::ExportTarget::VectorUvs)?;
    let dir = std::path::Path::new(&p.path);
    finish_export(
        doc,
        simp_core::export_loss::ExportTarget::VectorUvs,
        &p.path,
        p.confirm_loss,
        &report,
        None,
        |_hair, paint| simp_core::vector_export::write_folder(dir, &mesh, paint),
    )
}

/// Check a document: topology, planarity, winding, closed-shell orientation,
/// loose vertices, hair counts, rig bones and weights, finite values and
/// triangle areas.
pub fn check_document(doc: &Document) -> simp_core::CheckReport {
    let rig = (!doc.rig.skeleton().is_empty()).then_some(&doc.rig);
    match doc.effective_mesh() {
        Ok(mesh) => {
            simp_core::check::check_with_rig_on(&mesh, &doc.hair, Some(&doc.paint), &doc.mesh, rig)
        }
        Err(error) => {
            let mut report = simp_core::check::check_with_rig_on(
                &doc.mesh,
                &doc.hair,
                Some(&doc.paint),
                &doc.mesh,
                rig,
            );
            report.ok = false;
            report
                .problems
                .push(format!("tessellation preview failed: {error}"));
            report
        }
    }
}

fn select_all(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(default = "default_mode", borrow)]
        mode: &'a str,
    }
    fn default_mode() -> &'static str {
        "face"
    }

    let p: Params = parse(params)?;
    let mode = Mode::from_name(p.mode).ok_or_else(|| format!("unknown mode: {}", p.mode))?;
    let selection = Selection::all(&doc.mesh, mode);
    doc.set_selection(selection);
    Ok(())
}

fn select_none(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_selection(|selection, _mesh| selection.clear());
    Ok(())
}

fn select_axis(name: &str) -> Result<Vec3, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "x" | "+x" => Ok(Vec3::X),
        "-x" => Ok(Vec3::NEG_X),
        "y" | "+y" => Ok(Vec3::Y),
        "-y" => Ok(Vec3::NEG_Y),
        "z" | "+z" => Ok(Vec3::Z),
        "-z" => Ok(Vec3::NEG_Z),
        other => Err(format!(
            "unknown axis: {other} (use +X, -X, +Y, -Y, +Z or -Z)"
        )),
    }
}

fn select_faces(doc: &mut Document, params: &Value) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(borrow, default = "default_by")]
        by: &'a str,
        #[serde(borrow, default = "default_axis")]
        axis: &'a str,
        #[serde(default = "default_tolerance")]
        tolerance_deg: f32,
        #[serde(default)]
        indices: Vec<u32>,
        #[serde(default)]
        extend: bool,
    }
    fn default_by() -> &'static str {
        "normal"
    }
    fn default_axis() -> &'static str {
        "+Y"
    }
    fn default_tolerance() -> f32 {
        10.0
    }

    let p: Params = parse(params)?;
    let face_count = doc.mesh.face_count();
    let mut faces: BTreeSet<FaceId> = BTreeSet::new();
    if p.extend {
        faces.extend(doc.selection.faces.iter().copied());
    }
    match p.by.to_ascii_lowercase().as_str() {
        "normal" => {
            let axis = select_axis(p.axis)?;
            if !p.tolerance_deg.is_finite() || !(0.0..=90.0).contains(&p.tolerance_deg) {
                return Err("tolerance_deg must be between 0 and 90".into());
            }
            let limit = p.tolerance_deg.to_radians().cos() - 1e-6;
            for index in 0..face_count {
                let face = FaceId::new(index as u32);
                let normal = doc.mesh.face_normal(face);
                if normal.length_squared() > 1e-10 && normal.normalize().dot(axis) >= limit {
                    faces.insert(face);
                }
            }
            if faces.is_empty() {
                return Err(format!(
                    "no face has a normal within {} deg of {}",
                    p.tolerance_deg, p.axis
                ));
            }
        }
        "index" => {
            if p.indices.is_empty() {
                return Err("indices must list at least one face".into());
            }
            for &index in &p.indices {
                if index as usize >= face_count {
                    return Err(format!(
                        "face {index} is out of range for {face_count} faces"
                    ));
                }
                faces.insert(FaceId::new(index));
            }
        }
        other => {
            return Err(format!(
                "unknown select.faces mode: {other} (use normal or index)"
            ));
        }
    }
    doc.set_selection(Selection {
        mode: Mode::Face,
        faces,
        ..Selection::default()
    });
    Ok(())
}

fn select_invert(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_selection(|selection, mesh| selection.invert(mesh));
    Ok(())
}

fn select_grow(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_selection(|selection, mesh| selection.grow(mesh));
    Ok(())
}

fn select_shrink(doc: &mut Document, _params: &Value) -> Result<(), String> {
    doc.edit_selection(|selection, mesh| selection.shrink(mesh));
    Ok(())
}

fn select_linked(doc: &mut Document, _params: &Value) -> Result<(), String> {
    if doc.selection.faces.is_empty() {
        return Err("select at least one face".into());
    }
    doc.edit_selection(|selection, mesh| selection.select_link(mesh));
    Ok(())
}

/// Every selected edge grows into its loops, or into its rings.
fn extend_edges(
    doc: &mut Document,
    step: fn(&simp_core::Mesh, simp_core::EdgeId) -> BTreeSet<simp_core::EdgeId>,
) -> Result<(), String> {
    if doc.selection.edges.is_empty() {
        return Err("select at least one edge".into());
    }
    let mut edges = BTreeSet::new();
    for edge in &doc.selection.edges {
        edges.extend(step(&doc.mesh, *edge));
    }
    doc.set_selection(Selection {
        mode: Mode::Edge,
        edges,
        ..Selection::default()
    });
    Ok(())
}

fn select_loop(doc: &mut Document, _params: &Value) -> Result<(), String> {
    extend_edges(doc, Selection::edge_loop)
}

fn select_ring(doc: &mut Document, _params: &Value) -> Result<(), String> {
    extend_edges(doc, Selection::edge_ring)
}

fn undo(doc: &mut Document, _params: &Value) -> Result<(), String> {
    if doc.undo() {
        Ok(())
    } else {
        Err("nothing to undo".into())
    }
}

fn redo(doc: &mut Document, _params: &Value) -> Result<(), String> {
    if doc.redo() {
        Ok(())
    } else {
        Err("nothing to redo".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use simp_core::{FaceId, VertId, mesh::validate};

    fn call(doc: &mut Document, id: &str, params: Value) {
        run_json(doc, &json!({ "id": id, "params": params })).expect(id);
    }

    fn cube() -> Document {
        let mut doc = Document::default();
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        doc
    }

    #[test]
    fn every_primitive_builds_a_valid_mesh() {
        for name in [
            "cube",
            "plane",
            "cylinder",
            "cone",
            "icosphere",
            "quadsphere",
        ] {
            let mut doc = Document::default();
            call(&mut doc, "mesh.add_primitive", json!({"primitive": name}));
            assert!(!doc.mesh.is_empty(), "{name} is empty");
            assert!(validate::check(&doc.mesh).is_ok(), "{name} is invalid");
            assert_eq!(doc.last_command.as_deref(), Some("mesh.add_primitive"));
        }
        let mut doc = Document::default();
        assert!(
            run(
                &mut doc,
                "mesh.add_primitive",
                &json!({"primitive": "torus"})
            )
            .is_err()
        );
    }

    #[test]
    fn every_generator_kind_builds_a_check_clean_mesh() {
        for kind in simp_core::generate::KINDS {
            let mut doc = Document::default();
            call(
                &mut doc,
                "mesh.generate",
                json!({"kind": kind, "seed": 7, "size": 1.0}),
            );
            assert!(!doc.mesh.is_empty(), "{kind} is empty");
            assert_eq!(doc.last_command.as_deref(), Some("mesh.generate"));
            let report = check_document(&doc);
            assert!(report.ok, "{kind} must pass check: {:?}", report.problems);
            assert_eq!(report.boundary_edges, 0, "{kind} has a hole");
            assert_eq!(report.non_manifold_edges, 0, "{kind} is non-manifold");
            assert_eq!(report.flipped_edges, 0, "{kind} has flipped edges");
            assert_eq!(report.non_planar_faces, 0, "{kind} has a non-planar face");
            assert_eq!(report.inside_out_components, 0, "{kind} is inside out");
            assert_eq!(report.zero_volume_components, 0, "{kind} has zero volume");
            assert_eq!(report.loose_verts, 0, "{kind} has loose vertices");
            assert_eq!(
                report.zero_area_triangles, 0,
                "{kind} has zero-area triangles"
            );
        }
    }

    #[test]
    fn append_primitive_builds_a_multi_part_chair() {
        let mut doc = Document::default();
        // Seat: 0.5 m cube lifted so its top is at y = 0.66 m.
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube", "size": 0.5, "translate": [0.0, 0.41, 0.0]}),
        );
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.selection.faces.len(), 6, "new seat faces are selected");

        // Four separate legs, tucked into the seat corners.
        for (x, z) in [(-0.15, -0.15), (0.15, -0.15), (-0.15, 0.15), (0.15, 0.15)] {
            call(
                &mut doc,
                "mesh.append_primitive",
                json!({
                    "primitive": "cube",
                    "size": 0.18,
                    "translate": [x, 0.09, z]
                }),
            );
            assert_eq!(doc.selection.faces.len(), 6, "new leg faces are selected");
        }
        // Backrest: a 0.5 m cube behind the seat.
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({
                "primitive": "cube",
                "size": 0.5,
                "translate": [0.0, 0.91, -0.5]
            }),
        );
        assert_eq!(doc.mesh.face_count(), 36, "six separate cubes");
        assert_eq!(doc.mesh.vert_count(), 48);
        assert_eq!(
            doc.selection.faces.len(),
            6,
            "new backrest faces are selected"
        );
        assert_eq!(doc.last_command.as_deref(), Some("mesh.append_primitive"));

        let report = check_document(&doc);
        assert!(
            report.ok,
            "multi-part chair must pass check: {:?}",
            report.problems
        );
        assert_eq!(report.boundary_edges, 0);
        assert_eq!(report.non_manifold_edges, 0);
        assert_eq!(
            report.mesh_triangles, 72,
            "six cubes, twelve triangles each"
        );
        let near = |actual: Option<[f32; 3]>, expected: [f32; 3], what: &str| {
            let actual = actual.unwrap_or_else(|| panic!("missing bounds for {what}"));
            assert!(
                actual
                    .iter()
                    .zip(expected)
                    .all(|(actual, expected)| (actual - expected).abs() < 1e-5),
                "{what}: expected {expected:?}, got {actual:?}"
            );
        };
        near(report.bounds_min, [-0.25, 0.0, -0.75], "chair min");
        near(report.bounds_max, [0.25, 1.16, 0.25], "chair max");

        // The new faces stay selected, so transform moves only the new part.
        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": [0.0, 0.0, -0.1]}),
        );
        let report = check_document(&doc);
        assert!(report.ok, "moved part stays clean: {:?}", report.problems);
        near(report.bounds_min, [-0.25, 0.0, -0.85], "moved backrest min");
        near(
            report.bounds_max,
            [0.25, 1.16, 0.25],
            "other parts stay put",
        );
    }

    #[test]
    fn append_primitive_places_beside_the_mesh_when_translate_is_omitted() {
        let mut doc = Document::default();
        call(
            &mut doc,
            "mesh.add_primitive",
            json!({"primitive": "cube", "size": 1.0}),
        );
        call(&mut doc, "select.all", json!({"mode": "face"}));
        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": [0.0, 0.5, 0.0]}),
        );
        // The grounded 1 m cube spans x, z = -0.5..0.5, y = 0..1.
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube", "size": 0.5, "poly": "low"}),
        );
        assert_eq!(doc.mesh.face_count(), 12, "two cubes in one mesh");
        assert_eq!(doc.selection.faces.len(), 6, "new faces are selected");
        let report = check_document(&doc);
        assert!(
            report.ok,
            "appended cube must pass check: {:?}",
            report.problems
        );
        assert_eq!(report.bounds_min, Some([-0.5, 0.0, -0.5]));
        assert_eq!(report.bounds_max, Some([1.05, 1.0, 0.5]));

        // Centred shapes such as spheres also land on y = 0 in auto mode.
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "icosphere", "size": 0.5}),
        );
        let report = check_document(&doc);
        assert!(
            report.ok,
            "appended sphere must pass check: {:?}",
            report.problems
        );
        let new_verts: Vec<Vec3> = doc
            .selection
            .verts_of(&doc.mesh)
            .into_iter()
            .map(|vert| doc.mesh.position(vert))
            .collect();
        let min_y = new_verts
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        assert!(
            min_y.abs() < 1e-5,
            "auto-placed sphere sits on y = 0: {min_y}"
        );
        assert!(
            (report.bounds_max.expect("bounds")[0] - 1.6).abs() < 1e-5,
            "sphere is right of the cubes: {:?}",
            report.bounds_max
        );

        let faces = doc.mesh.face_count();
        let error = run(
            &mut doc,
            "mesh.append_primitive",
            &json!({"primitive": "torus"}),
        )
        .expect_err("unknown primitive");
        assert!(error.contains("unknown primitive"), "{error}");
        for size in [0.0, -1.0] {
            let error = run(
                &mut doc,
                "mesh.append_primitive",
                &json!({"primitive": "cube", "size": size}),
            )
            .expect_err("size must be positive");
            assert!(error.contains("size must be greater than zero"), "{error}");
        }
        assert_eq!(doc.mesh.face_count(), faces, "refused calls change nothing");
    }

    #[test]
    fn append_primitive_keeps_paint_hair_and_rig() {
        let mut doc = cube();
        call(&mut doc, "rig.auto_bone", json!({}));
        call(&mut doc, "select.all", json!({"mode": "face"}));
        call(&mut doc, "hair.grow", json!({"count": 8}));
        call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "base", "layer": 0, "color": "#cc3322"}),
        );
        let old_hair = doc.hair.clone();
        let old_faces = doc.mesh.face_count();
        let old_verts = doc.mesh.vert_count();
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube", "size": 0.25, "translate": [1.0, 0.125, 0.0]}),
        );
        assert_eq!(doc.hair, old_hair, "hair guides and settings stay");
        assert_eq!(doc.mesh.face_count(), old_faces + 6);
        assert_eq!(doc.mesh.vert_count(), old_verts + 8);
        assert_eq!(
            doc.paint.uv().faces.len(),
            doc.mesh.face_count(),
            "new faces get paint UV cells"
        );
        let report = check_document(&doc);
        assert!(
            report.ok,
            "painted, haired, rigged append passes check: {:?}",
            report.problems
        );
        assert_eq!(report.paint_uv_problems, 0);
        assert_eq!(report.rig_problems, 0);
        assert_eq!(report.rig_unweighted_vertices, 0);
        assert_eq!(report.rig_bones, 4);
    }

    #[test]
    fn append_primitive_supports_high_poly_and_plane() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "icosphere", "size": 0.5, "poly": "high", "translate": [1.0, 0.25, 0.0]}),
        );
        let report = check_document(&doc);
        assert!(
            report.ok,
            "high-poly append passes check: {:?}",
            report.problems
        );
        assert!(
            report.mesh_triangles > 300,
            "high sphere adds 320 triangles"
        );
        assert_eq!(report.boundary_edges, 0);

        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "plane", "size": 0.2, "translate": [2.0, 0.0, 0.0]}),
        );
        let report = check_document(&doc);
        assert!(
            report.ok,
            "open plane append is valid: {:?}",
            report.problems
        );
        assert_eq!(report.boundary_edges, 4, "the appended plane stays open");
    }

    #[test]
    fn every_primitive_has_a_check_clean_high_poly_budget() {
        for name in [
            "cube",
            "plane",
            "cylinder",
            "cone",
            "icosphere",
            "quadsphere",
        ] {
            let mut low = Document::default();
            call(&mut low, "mesh.add_primitive", json!({"primitive": name}));
            let mut high = Document::default();
            call(
                &mut high,
                "mesh.add_primitive",
                json!({"primitive": name, "poly": "high"}),
            );
            assert_eq!(high.last_command.as_deref(), Some("mesh.add_primitive"));
            let report = check_document(&high);
            assert!(
                report.ok,
                "{name} high must pass check: {:?}",
                report.problems
            );
            if name == "plane" {
                assert!(report.boundary_edges > 0, "an open plane keeps its border");
            } else {
                assert_eq!(report.boundary_edges, 0, "{name} high has a hole");
            }
            assert_eq!(report.non_manifold_edges, 0, "{name} high is non-manifold");
            if name == "cube" {
                assert_eq!(high.mesh.triangle_count(), low.mesh.triangle_count());
            } else {
                assert!(
                    high.mesh.triangle_count() > low.mesh.triangle_count(),
                    "{name} high must have more triangles than low"
                );
            }
        }
        let mut doc = Document::default();
        let error = run(
            &mut doc,
            "mesh.add_primitive",
            &json!({"primitive": "cube", "poly": "ultra"}),
        )
        .expect_err("unknown poly budget");
        assert!(error.contains("unknown poly count"), "{error}");
        assert!(doc.mesh.is_empty());
    }

    #[test]
    fn high_poly_generator_option_is_check_clean_and_default_stays_low() {
        for kind in simp_core::generate::KINDS {
            let mut hash = Document::default();
            call(
                &mut hash,
                "mesh.generate",
                json!({"kind": kind, "seed": 7, "size": 1.0}),
            );
            let mut explicit_low = Document::default();
            call(
                &mut explicit_low,
                "mesh.generate",
                json!({"kind": kind, "seed": 7, "size": 1.0, "poly": "low"}),
            );
            assert_eq!(hash.mesh, explicit_low.mesh, "{kind}: default is low");
            let mut high = Document::default();
            call(
                &mut high,
                "mesh.generate",
                json!({"kind": kind, "seed": 7, "size": 1.0, "poly": "high"}),
            );
            assert!(
                high.mesh.triangle_count() > explicit_low.mesh.triangle_count(),
                "{kind}: high poly must have more triangles"
            );
            let report = check_document(&high);
            assert!(
                report.ok,
                "{kind} high must pass check: {:?}",
                report.problems
            );
            assert_eq!(report.non_manifold_edges, 0, "{kind} high is non-manifold");
        }
        let mut doc = Document::default();
        let error = run(
            &mut doc,
            "mesh.generate",
            &json!({"kind": "tree", "poly": "ultra"}),
        )
        .expect_err("unknown poly budget");
        assert!(error.contains("unknown poly count"), "{error}");
        assert!(doc.mesh.is_empty());
    }

    #[test]
    fn select_faces_picks_by_normal_axis_and_by_index() {
        let mut doc = cube();
        call(
            &mut doc,
            "select.faces",
            json!({"by": "normal", "axis": "+Y"}),
        );
        assert_eq!(doc.selection.faces.len(), 1);
        let top = *doc.selection.faces.iter().next().expect("top face");
        assert!(doc.mesh.face_normal(top).y > 0.99);
        call(
            &mut doc,
            "select.faces",
            json!({"by": "normal", "axis": "-Y", "extend": true}),
        );
        assert_eq!(doc.selection.faces.len(), 2);
        assert!(
            doc.selection
                .faces
                .iter()
                .all(|face| doc.mesh.face_normal(*face).y.abs() > 0.99)
        );
        call(
            &mut doc,
            "select.faces",
            json!({"by": "index", "indices": [0, 2]}),
        );
        let ids: Vec<u32> = doc.selection.faces.iter().map(|face| face.raw()).collect();
        assert_eq!(ids, vec![0, 2]);
        let before = doc.selection.clone();
        assert!(
            run(
                &mut doc,
                "select.faces",
                &json!({"by": "index", "indices": [99]})
            )
            .is_err()
        );
        assert_eq!(
            doc.selection, before,
            "a refused selection keeps the old one"
        );
        assert!(
            run(
                &mut doc,
                "select.faces",
                &json!({"by": "normal", "axis": "+Y", "tolerance_deg": 400.0})
            )
            .is_err()
        );
        assert!(
            run(
                &mut doc,
                "select.faces",
                &json!({"by": "normal", "axis": "sideways"})
            )
            .is_err()
        );
        assert!(run(&mut doc, "select.faces", &json!({"by": "color"})).is_err());
    }

    #[test]
    fn generator_paint_mode_requires_a_mode_for_paint_adding_generators() {
        let error = generator_paint_mode(PaintMode::Unset, None, false, true)
            .expect_err("a paint-adding generator needs a mode");
        assert!(error.contains("pass paint_mode"), "{error}");
        assert_eq!(
            generator_paint_mode(PaintMode::Unset, None, false, false).unwrap(),
            None,
            "generators without paint may keep the mode unset"
        );
        assert_eq!(
            generator_paint_mode(PaintMode::Unset, Some("pixel"), false, true).unwrap(),
            Some(PaintMode::Pixel)
        );
        assert_eq!(
            generator_paint_mode(PaintMode::Vector, None, false, true).unwrap(),
            Some(PaintMode::Vector),
            "a paint-adding generator uses the current mode"
        );
        assert_eq!(
            generator_paint_mode(PaintMode::Pixel, Some("vector"), true, true).unwrap_err(),
            "clear all paint before changing paint mode"
        );
        assert_eq!(
            generator_paint_mode(PaintMode::Pixel, Some("vector"), false, true).unwrap(),
            Some(PaintMode::Vector),
            "empty paint may switch mode"
        );
        let error = generator_paint_mode(PaintMode::Unset, Some("unset"), false, false)
            .expect_err("unset is not a command mode");
        assert!(error.contains("unknown paint mode: unset"), "{error}");
    }

    #[test]
    fn generator_is_deterministic_and_one_undo_step() {
        let mut first = Document::default();
        call(
            &mut first,
            "mesh.generate",
            json!({"kind": "tree", "seed": 7}),
        );
        let mut second = Document::default();
        call(
            &mut second,
            "mesh.generate",
            json!({"kind": "tree", "seed": 7}),
        );
        assert_eq!(first.mesh, second.mesh);
        let before = first.mesh.clone();
        call(
            &mut first,
            "mesh.generate",
            json!({"kind": "tree", "seed": 8}),
        );
        assert_ne!(first.mesh, before);
        call(&mut first, "edit.undo", json!({}));
        assert_eq!(first.mesh, before);
    }

    #[test]
    fn generator_refuses_unknown_kinds_without_changing_the_document() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let error = run(
            &mut doc,
            "mesh.generate",
            &json!({"kind": "dragon", "seed": 1}),
        )
        .expect_err("unknown kind must fail");
        assert!(error.contains("unknown generator kind"), "{error}");
        assert_eq!(doc.mesh, before);
        assert_eq!(doc.last_command.as_deref(), Some("mesh.add_primitive"));
    }

    #[test]
    fn generator_keeps_hair_mask_paint_rig_paths_and_preview_for_undo() {
        let mut doc = cube();
        call(&mut doc, "rig.auto_bone", json!({}));
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.5, "position": [0.0, 0.5, 0.0]}),
        );
        call(&mut doc, "hair.grow", json!({"count": 8}));
        call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "base", "layer": 0, "color": "#cc3322"}),
        );
        doc.mask = vec![0.5; doc.mesh.vert_count()];
        doc.tessellation = Tessellation::new(1, SubdivTarget::Whole).expect("preview");
        let old_hair = doc.hair.clone();
        let old_mask = doc.mask.clone();
        let old_paint = doc.paint.clone();
        let old_rig = doc.rig.clone();
        let old_pose = doc.pose.clone();
        let old_animation = doc.animation.clone();
        let old_tessellation = doc.tessellation;
        let old_vertices = doc.mesh.vert_count();
        let old_faces = doc.mesh.face_count();
        let old_weights: Vec<Vec<simp_core::Influence>> = (0..old_vertices)
            .map(|vertex| doc.rig.weights().weights(vertex).to_vec())
            .collect();
        assert!(old_hair.guide_count() > 0);
        assert!(old_paint.is_active());
        assert!(!old_rig.skeleton().is_empty());
        assert!(!old_animation.is_empty());
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "mushroom", "seed": 3}),
        );
        assert!(doc.mesh.face_count() > old_faces, "the new shape was added");
        assert_eq!(
            doc.hair, old_hair,
            "additive generation keeps existing hair guides and settings"
        );
        assert_eq!(
            &doc.mask[..old_vertices],
            old_mask.as_slice(),
            "old mask values stay"
        );
        assert!(
            doc.mask[old_vertices..].iter().all(|value| *value == 0.0),
            "new vertices start unmasked"
        );
        assert_eq!(doc.rig.skeleton(), old_rig.skeleton(), "the skeleton stays");
        for (vertex, expected) in old_weights.iter().enumerate() {
            assert_eq!(
                doc.rig.weights().weights(vertex),
                expected.as_slice(),
                "old weights stay on vertex {vertex}"
            );
        }
        for vertex in old_vertices..doc.mesh.vert_count() {
            assert_eq!(
                doc.rig.weights().weights(vertex),
                &[simp_core::Influence::new(0, 1.0)],
                "new vertex {vertex} follows the root bone"
            );
        }
        assert!(doc.rig.validate(doc.mesh.vert_count()).is_ok());
        assert_eq!(doc.pose, old_pose, "the pose stays");
        assert_eq!(doc.animation, old_animation, "keyframe paths stay");
        assert!(doc.paint.is_active(), "paint stays active");
        assert_eq!(
            &doc.paint.uv().faces[..old_faces],
            &old_paint.uv().faces[..],
            "old face UVs stay"
        );
        for (texel, old) in old_paint.coverage().iter().enumerate() {
            if *old != 0 {
                assert_ne!(
                    doc.paint.coverage()[texel],
                    0,
                    "old covered texel {texel} stays covered"
                );
            }
        }
        let old_coverage_count = old_paint
            .coverage()
            .iter()
            .filter(|value| **value != 0)
            .count();
        let new_coverage_count = doc
            .paint
            .coverage()
            .iter()
            .filter(|value| **value != 0)
            .count();
        assert!(
            new_coverage_count > old_coverage_count,
            "new faces add their own atlas coverage"
        );
        for channel in simp_core::Channel::ALL {
            for layer in 0..simp_core::paint::LAYER_COUNT {
                assert_eq!(
                    doc.paint.layer(channel, layer),
                    old_paint.layer(channel, layer),
                    "old {channel:?} layer {layer} stays"
                );
            }
        }
        let old_composite = old_paint.composite(simp_core::Channel::Base);
        let new_composite = doc.paint.composite(simp_core::Channel::Base);
        for (texel, old) in old_paint.coverage().iter().enumerate() {
            if *old != 0 {
                let at = texel * 4;
                assert_eq!(
                    &new_composite[at..at + 4],
                    &old_composite[at..at + 4],
                    "old painted composite texel {texel} stays"
                );
            }
        }
        for index in old_faces..doc.mesh.face_count() {
            let uvs = &doc.paint.uv().faces[index];
            assert!(
                old_paint.uv().faces.iter().all(|old| old != uvs),
                "new face {index} does not reuse an old face's UVs"
            );
        }
        assert!(doc.paint.validate(&doc.mesh).is_ok());
        assert_eq!(doc.tessellation, Tessellation::default());
        let (_min, max) = doc.mesh.bounds().expect("combined bounds");
        assert!(
            max.x > 0.5,
            "the generated shape sits to the right of the old cube"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), old_faces);
        assert_eq!(doc.hair, old_hair);
        assert_eq!(doc.mask, old_mask);
        assert_eq!(doc.paint, old_paint);
        assert_eq!(doc.rig, old_rig);
        assert_eq!(doc.pose, old_pose);
        assert_eq!(doc.animation, old_animation);
        assert_eq!(doc.tessellation, old_tessellation);
        call(&mut doc, "edit.redo", json!({}));
        assert!(doc.mesh.face_count() > old_faces);
        assert!(doc.paint.is_active());
        assert!(doc.rig.validate(doc.mesh.vert_count()).is_ok());
    }

    #[test]
    fn generated_painted_addition_round_trips_through_save_and_load() {
        let mut doc = cube();
        call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "base", "layer": 0, "color": "#2a7f44"}),
        );
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "tree", "seed": 7, "size": 1.0}),
        );
        let expected_mesh = doc.mesh.clone();
        let expected_paint = doc.paint.clone();
        assert!(expected_mesh.face_count() > 6);
        let dir =
            std::env::temp_dir().join(format!("simp-tools-generated-paint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("generated.simp");
        call(&mut doc, "io.save", json!({"path": path.to_string_lossy()}));
        let mut loaded = Document::default();
        call(
            &mut loaded,
            "io.load",
            json!({"path": path.to_string_lossy()}),
        );
        assert_eq!(loaded.mesh, expected_mesh);
        assert_eq!(loaded.paint, expected_paint);
        assert!(loaded.paint.validate(&loaded.mesh).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_generate_on_full_small_atlas_leaves_document_unchanged() {
        let mut doc = Document::default();
        call(
            &mut doc,
            "mesh.add_primitive",
            json!({"primitive": "plane"}),
        );
        call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "base", "layer": 0, "color": "#2a7f44"}),
        );
        doc.selection = Selection::faces([FaceId::new(0)]);
        doc.tessellation = Tessellation::new(1, SubdivTarget::Whole).expect("preview");
        let before_mesh = doc.mesh.clone();
        let before_selection = doc.selection.clone();
        let before_hair = doc.hair.clone();
        let before_mask = doc.mask.clone();
        let before_paint = doc.paint.clone();
        let before_rig = doc.rig.clone();
        let before_pose = doc.pose.clone();
        let before_animation = doc.animation.clone();
        let before_tessellation = doc.tessellation;
        let before_depth = doc.history.depth();
        let error = run_json(
            &mut doc,
            &json!({
                "id": "mesh.generate",
                "params": {"kind": "fern", "seed": 7, "size": 1.0}
            }),
        )
        .expect_err("a full 64 px atlas has no room for a fern");
        assert!(error.contains("no free texels"), "{error}");
        assert_eq!(doc.mesh, before_mesh);
        assert_eq!(doc.selection, before_selection);
        assert_eq!(doc.hair, before_hair);
        assert_eq!(doc.mask, before_mask);
        assert_eq!(doc.paint, before_paint);
        assert_eq!(doc.rig, before_rig);
        assert_eq!(doc.pose, before_pose);
        assert_eq!(doc.animation, before_animation);
        assert_eq!(doc.tessellation, before_tessellation);
        assert_eq!(doc.history.depth(), before_depth);
    }

    #[test]
    fn extrude_then_undo_restores_the_cube() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "mesh.extrude", json!({"distance": 0.5}));
        assert_eq!(doc.mesh.face_count(), 10);
        assert!(validate::check(&doc.mesh).is_ok());

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, before);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.mesh.face_count(), 10);
    }

    #[test]
    fn ops_run_through_the_registry() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "mesh.inset", json!({"thickness": 0.1}));
        assert_eq!(doc.mesh.face_count(), 10);

        let mut doc = cube();
        doc.selection.edges.insert(simp_core::EdgeId::new(0));
        call(&mut doc, "mesh.bevel", json!({"width": 0.05}));
        assert!(doc.mesh.face_count() > 6);

        let mut doc = cube();
        doc.selection.edges.insert(simp_core::EdgeId::new(0));
        call(
            &mut doc,
            "mesh.bevel",
            json!({"width": 0.05, "segments": 2, "profile": 0.25}),
        );
        assert!(validate::check(&doc.mesh).is_ok());

        let mut doc = cube();
        doc.selection.edges.insert(simp_core::EdgeId::new(0));
        let before = doc.mesh.clone();
        let selection = doc.selection.clone();
        let last = doc.last_command.clone();
        let depth = doc.history.depth();
        let (preview, preview_selection) = doc
            .preview_bevel(0.05, 2, 0.25)
            .expect("the live bevel preview");
        assert!(preview.face_count() > before.face_count());
        assert!(validate::check(&preview).is_ok());
        assert_eq!(doc.mesh, before, "the preview leaves the cage alone");
        assert_eq!(doc.selection, selection, "the preview keeps the selection");
        assert_eq!(doc.history.depth(), depth, "the preview adds no history");
        assert_eq!(doc.last_command, last, "the preview runs no command");
        call(
            &mut doc,
            "mesh.bevel",
            json!({"width": 0.05, "segments": 2, "profile": 0.25}),
        );
        assert_eq!(doc.mesh, preview, "applying gives the previewed mesh");
        assert_eq!(doc.selection, preview_selection);
        assert_eq!(doc.history.depth(), depth + 1);
        assert!(
            doc.preview_bevel(0.05, 2, 1.5)
                .expect_err("out of range")
                .contains("profile must be between 0 and 1")
        );
        doc.selection.edges.clear();
        assert!(
            doc.preview_bevel(0.05, 2, 0.5)
                .expect_err("no edges")
                .contains("select at least one edge")
        );

        let mut doc = cube();
        doc.selection.mode = simp_core::Mode::Edge;
        doc.selection.edges = (0..doc.mesh.edge_count())
            .map(|edge| simp_core::EdgeId::new(edge as u32))
            .collect();
        call(
            &mut doc,
            "mesh.bevel",
            json!({"width": 0.02, "segments": 2, "profile": 0.5}),
        );
        let report = simp_core::check::check(&doc.mesh, &simp_core::Hair::default());
        assert!(report.ok, "{}", report.problems.join("; "));

        let mut doc = cube();
        doc.selection.edges.insert(simp_core::EdgeId::new(0));
        call(&mut doc, "mesh.loop_cut", json!({"position": 0.5}));
        assert_eq!(doc.mesh.face_count(), 10);

        let mut doc = cube();
        call(&mut doc, "mesh.mirror", json!({"axis": "y", "weld": false}));
        assert_eq!(doc.mesh.face_count(), 12);

        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "mesh.delete", json!({}));
        assert_eq!(doc.mesh.face_count(), 5);

        let mut doc = cube();
        call(
            &mut doc,
            "mesh.merge_by_distance",
            json!({"distance": 0.0001}),
        );
        assert_eq!(doc.mesh.face_count(), 6);
        assert!(validate::check(&doc.mesh).is_ok());
    }

    #[test]
    fn transform_moves_the_selection_about_its_centre() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        let face = FaceId::new(0);
        let before = doc.mesh.face_centroid(face);
        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": [0.0, 0.5, 0.0]}),
        );
        let after = doc.mesh.face_centroid(face);
        assert!((after - before - glam::Vec3::Y * 0.5).length() < 1e-5);
        assert!(validate::check(&doc.mesh).is_ok());

        call(&mut doc, "edit.undo", json!({}));
        assert!((doc.mesh.face_centroid(face) - before).length() < 1e-5);
    }

    #[test]
    fn transform_scales_about_the_selection_and_refuses_bad_input() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        let centre = doc.selection.centre(&doc.mesh).expect("centre");
        call(&mut doc, "mesh.transform", json!({"scale": 2.0}));
        let new_centre = doc.selection.centre(&doc.mesh).expect("centre");
        assert!(
            (new_centre - centre).length() < 1e-5,
            "the centre stays put"
        );
        let (min, max) = doc.mesh.bounds().expect("bounds");
        assert!(max.x - min.x > 1.0, "the face grew past the cube");

        let mut doc = cube();
        assert!(run(&mut doc, "mesh.transform", &json!({})).is_err());
        doc.selection = Selection::faces([FaceId::new(0)]);
        assert!(run(&mut doc, "mesh.transform", &json!({"scale": 0.0})).is_err());
        assert!(
            run(&mut doc, "mesh.transform", &json!({"pivot": "world"})).is_err(),
            "unknown pivot"
        );
        assert_eq!(
            doc.mesh.face_count(),
            6,
            "a refused transform changes nothing"
        );
    }

    #[test]
    fn transform_rotates_the_selection_about_its_centre() {
        let mut doc = cube();
        let top = FaceId::new(4);
        doc.selection = Selection::faces([top]);
        let centre = doc.selection.centre(&doc.mesh).expect("centre");
        let before: Vec<Vec3> = doc
            .mesh
            .face_verts(top)
            .into_iter()
            .map(|v| doc.mesh.position(v))
            .collect();
        call(
            &mut doc,
            "mesh.transform",
            json!({"rotate": [0.0, 90.0, 0.0]}),
        );
        let after_centre = doc.selection.centre(&doc.mesh).expect("centre");
        assert!(
            (after_centre - centre).length() < 1e-5,
            "the centre stays put"
        );
        let expected: Vec<Vec3> = before
            .iter()
            .map(|p| centre + Quat::from_rotation_y(90_f32.to_radians()) * (*p - centre))
            .collect();
        for point in &expected {
            assert!(
                doc.mesh
                    .face_verts(top)
                    .into_iter()
                    .any(|v| doc.mesh.position(v).distance(*point) < 1e-4),
                "a corner did not rotate to its new place"
            );
        }
        assert!(validate::check(&doc.mesh).is_ok());
        call(&mut doc, "edit.undo", json!({}));
        let restored: Vec<Vec3> = doc
            .mesh
            .face_verts(top)
            .into_iter()
            .map(|v| doc.mesh.position(v))
            .collect();
        for (a, b) in restored.iter().zip(before.iter()) {
            assert!(a.distance(*b) < 1e-5, "undo restores the corners");
        }

        let mut doc = cube();
        doc.selection = Selection::faces([top]);
        assert!(
            run(
                &mut doc,
                "mesh.transform",
                &json!({"rotate": [0.0, null, 0.0]})
            )
            .is_err(),
            "bad rotation input is refused"
        );
    }

    #[test]
    fn a_drawn_rectangle_pushes_out_through_the_registry() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.draw",
            json!({
                "shape": "rect",
                "plane_origin": [0.0, 0.5, 0.0],
                "points": [[-0.15, 0.5, -0.15], [0.15, 0.5, 0.15]],
            }),
        );
        assert_eq!(doc.mesh.face_count(), 8, "the top face becomes three");
        assert_eq!(doc.selection.faces.len(), 1, "the drawn region is selected");
        assert!(validate::check(&doc.mesh).is_ok());

        call(&mut doc, "mesh.push_pull", json!({"distance": 0.5}));
        assert!(doc.mesh.boundary_edges().is_empty(), "the pull left a hole");
        assert!(validate::check(&doc.mesh).is_ok());
        let top = *doc.selection.faces.iter().next().expect("a face");
        assert!((doc.mesh.face_centroid(top).y - 1.0).abs() < 1e-4);

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 8, "one undo step for the pull");
    }

    #[test]
    fn a_bezier_draw_works_through_the_registry() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.draw",
            json!({
                "shape": "bezier",
                "plane_origin": [0.0, 0.5, 0.0],
                "plane_normal": [0.0, 1.0, 0.0],
                "points": [
                    [-0.2, 0.5, -0.2],
                    [-0.2, 0.5, 0.3],
                    [0.2, 0.5, 0.3],
                    [0.2, 0.5, -0.2]
                ]
            }),
        );
        assert_eq!(doc.mesh.face_count(), 8, "the curve splits the top face");
        assert_eq!(doc.selection.faces.len(), 1, "the region is selected");
        assert!(
            doc.mesh.boundary_edges().is_empty(),
            "the body stays closed"
        );
        assert!(validate::check(&doc.mesh).is_ok());

        let mut bad = cube();
        let before = bad.mesh.clone();
        assert!(
            run(
                &mut bad,
                "mesh.draw",
                &json!({
                    "shape": "bezier",
                    "plane_origin": [0.0, 0.5, 0.0],
                    "plane_normal": [0.0, 1.0, 0.0],
                    "points": [[0.0, 0.5, 0.0], [0.1, 0.5, 0.1]]
                })
            )
            .is_err(),
            "a curve needs four points"
        );
        assert_eq!(bad.mesh, before, "a refused Bezier draw changes nothing");
    }

    #[test]
    fn a_rectangle_across_two_faces_pulls_through_the_registry() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.draw",
            json!({
                "shape": "polyline",
                "close": true,
                "plane_origin": [0.2, 0.5, -0.15],
                "plane_normal": [0.0, 1.0, 0.0],
                "points": [
                    [0.2, 0.5, -0.15],
                    [0.5, 0.5, -0.15],
                    [0.5, 0.2, -0.15],
                    [0.5, 0.2, 0.15],
                    [0.5, 0.5, 0.15],
                    [0.2, 0.5, 0.15],
                ],
            }),
        );
        assert_eq!(doc.mesh.face_count(), 8, "each crossed face splits in two");
        assert_eq!(doc.selection.faces.len(), 2, "the bent region is selected");
        assert!(doc.mesh.boundary_edges().is_empty(), "the draw left a hole");
        assert!(validate::check(&doc.mesh).is_ok());

        call(&mut doc, "mesh.push_pull", json!({"distance": 0.2}));
        let mesh = &doc.mesh;
        assert_eq!(mesh.face_count(), 14, "two moved faces and six walls");
        assert!(mesh.boundary_edges().is_empty(), "the pull left a hole");
        let report = validate::check(mesh);
        assert!(report.is_ok(), "{}", report.summary());

        // The top and side faces still meet along the moved crease edge.
        let lo = Vec3::new(0.7, 0.7, -0.15);
        let hi = Vec3::new(0.7, 0.7, 0.15);
        let crease = (0..mesh.edge_count())
            .map(|e| simp_core::EdgeId::new(e as u32))
            .find(|e| {
                let (a, b) = mesh.edge_verts(*e);
                let (a, b) = (mesh.position(a), mesh.position(b));
                (a.distance(lo) < 1e-4 && b.distance(hi) < 1e-4)
                    || (a.distance(hi) < 1e-4 && b.distance(lo) < 1e-4)
            })
            .expect("the moved crease edge is there");
        let (a, b) = mesh.edge_faces(crease);
        let a = mesh.face_normal(a);
        let b = mesh.face_normal(b.expect("two faces on the crease"));
        for axis in [Vec3::Y, Vec3::X] {
            assert!(
                (a - axis).length() < 1e-4 || (b - axis).length() < 1e-4,
                "the crease keeps its top and side faces: {a:?}, {b:?}"
            );
        }

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 8, "one undo step for the pull");
    }

    #[test]
    fn split_face_and_cut_run_through_the_registry() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.split_face",
            json!({
                "points": [
                    [-0.2, 0.5, -0.2],
                    [0.2, 0.5, -0.2],
                    [0.2, 0.5, 0.2],
                    [-0.2, 0.5, 0.2],
                ],
            }),
        );
        assert_eq!(doc.mesh.face_count(), 8);

        let straight = json!({"points": [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]]});
        let mut doc = cube();
        call(&mut doc, "mesh.cut", straight.clone());
        assert_eq!(doc.mesh.face_count(), 7, "two halves, both kept");

        let mut doc = cube();
        call(
            &mut doc,
            "mesh.cut",
            json!({"keep": "left", "points": [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]]}),
        );
        assert_eq!(doc.mesh.face_count(), 6, "one half is gone");
        assert!(!doc.mesh.boundary_edges().is_empty());

        let mut doc = cube();
        call(
            &mut doc,
            "mesh.split_face",
            json!({"points": [
                [0.2, 0.5, -0.15],
                [0.5, 0.5, -0.15],
                [0.5, 0.2, -0.15],
                [0.5, 0.2, 0.15],
                [0.5, 0.5, 0.15],
                [0.2, 0.5, 0.15],
            ]}),
        );
        assert_eq!(doc.mesh.face_count(), 8, "the loop crossed two faces");
        assert_eq!(doc.selection.faces.len(), 2, "the bent region is selected");
        assert!(doc.mesh.boundary_edges().is_empty());
        assert!(validate::check(&doc.mesh).is_ok());

        let mut doc = cube();
        call(
            &mut doc,
            "mesh.cut",
            json!({"points": [[-0.5, 0.5, 0.2], [0.5, 0.5, 0.2], [0.5, -0.5, 0.2]]}),
        );
        assert_eq!(doc.mesh.face_count(), 8, "two faces become two each");
        assert!(doc.mesh.boundary_edges().is_empty());
        assert!(validate::check(&doc.mesh).is_ok());
    }

    #[test]
    fn slice_makes_two_closed_halves_through_the_registry() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.slice",
            json!({"point": [0.0, 0.0, 0.0], "plane_normal": [0.0, 1.0, 0.0]}),
        );
        assert_eq!(doc.mesh.face_count(), 12, "four sides cut, plus two caps");
        assert_eq!(doc.mesh.vert_count(), 16, "each half keeps its own seam");
        assert!(
            doc.mesh.boundary_edges().is_empty(),
            "both halves are closed"
        );
        assert!(validate::check(&doc.mesh).is_ok());
        assert_eq!(doc.selection.faces.len(), 6, "the upper half is selected");

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 6, "one undo step for one slice");
    }

    #[test]
    fn a_drawn_belt_stays_joined_unless_it_is_told_to_separate() {
        let belt = |separate: bool| {
            json!({
                "shape": "polyline",
                "close": true,
                "separate": separate,
                "plane_origin": [0.0, 0.0, 0.0],
                "points": [
                    [0.5, 0.0, 0.5],
                    [0.5, 0.0, -0.5],
                    [-0.5, 0.0, -0.5],
                    [-0.5, 0.0, 0.5],
                ],
            })
        };

        let mut doc = cube();
        call(&mut doc, "mesh.draw", belt(false));
        assert_eq!(doc.mesh.face_count(), 10, "every side face is cut");
        assert_eq!(doc.mesh.vert_count(), 12, "one seam, shared by both sides");
        assert!(
            doc.mesh.boundary_edges().is_empty(),
            "the sides stay joined"
        );

        let mut doc = cube();
        call(&mut doc, "mesh.draw", belt(true));
        assert_eq!(doc.mesh.vert_count(), 16, "each side keeps its own seam");
        assert_eq!(doc.mesh.boundary_edges().len(), 8, "the sides come apart");
        assert!(validate::check(&doc.mesh).is_ok());
    }

    #[test]
    fn a_draw_that_leaves_the_surface_is_refused() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        assert!(
            run(
                &mut doc,
                "mesh.draw",
                &json!({"points": [[0.0, 2.0, 0.0], [0.5, 2.0, 0.5]]})
            )
            .is_err(),
            "a shape off the mesh is refused"
        );
        assert!(
            run(
                &mut doc,
                "mesh.draw",
                &json!({"shape": "circle", "points": [[0.0, 2.0, 0.0], [0.2, 2.0, 0.0]]})
            )
            .is_err()
        );
        assert!(
            run(&mut doc, "mesh.draw", &json!({"shape": "blob"})).is_err(),
            "an unknown shape is refused"
        );
        assert!(
            run(
                &mut doc,
                "mesh.draw",
                &json!({"points": [[0.0, 0.5, 0.0], [0.2, 0.5, 0.2]], "plane_origin": [0.0, 0.0, 0.0]})
            )
            .is_err(),
            "a point off the drawing plane is refused"
        );
        assert_eq!(doc.mesh, before, "a refused draw changes nothing");
        assert!(run(&mut doc, "mesh.push_pull", &json!({"distance": 0.2})).is_err());
    }

    #[test]
    fn a_document_saves_and_loads_through_the_registry() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(3)]);
        let path = std::env::temp_dir().join(format!("simp-tools-{}.simp", std::process::id()));
        call(
            &mut doc,
            "io.save",
            json!({"path": path.to_str().expect("utf8")}),
        );

        // Change the document, then load the file back over it.
        call(&mut doc, "mesh.delete", json!({}));
        assert_eq!(doc.mesh.face_count(), 5);
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "hair.grow", json!({}));
        assert!(!doc.hair.is_empty());
        call(
            &mut doc,
            "io.load",
            json!({"path": path.to_str().expect("utf8")}),
        );
        assert_eq!(doc.mesh.face_count(), 6);
        assert!(doc.selection.faces.contains(&FaceId::new(3)));
        assert!(
            doc.hair.is_empty(),
            "the load restores the empty hair layer saved in the file"
        );
        assert!(validate::check(&doc.mesh).is_ok());
        assert!(
            run(&mut doc, "io.load", &json!({"path": "/nope/none.simp"})).is_err(),
            "a missing file is an error, not a crash"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn whole_mesh_transform_moves_hair_and_partial_transform_keeps_it_fixed() {
        let mut doc = cube();
        doc.hair.settings_mut().count = 8;
        doc.hair.settings_mut().segments = 3;
        doc.selection = Selection::faces([FaceId::new(4)]);
        call(&mut doc, "hair.grow", json!({}));
        let mesh_before = doc.mesh.clone();
        let hair_before = doc.hair.clone();
        let depth = doc.history.depth();

        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": [0.0, 0.5, 0.0]}),
        );
        assert_eq!(doc.hair, hair_before, "a face edit leaves hair alone");
        assert_eq!(doc.history.depth(), depth + 1);
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, mesh_before);
        assert_eq!(doc.hair, hair_before);

        doc.selection = Selection::all(&doc.mesh, Mode::Face);
        assert_eq!(doc.selection.verts_of(&doc.mesh).len(), 8);
        let offset = Vec3::new(-0.4, 0.2, 0.1);
        let rotation = Quat::from_rotation_x(90_f32.to_radians());
        let scale = 2.0f32;
        let depth = doc.history.depth();
        call(
            &mut doc,
            "mesh.transform",
            json!({
                "rotate": [90.0, 0.0, 0.0],
                "translate": offset.to_array(),
                "scale": scale,
                "pivot": "origin",
            }),
        );
        assert_eq!(
            doc.history.depth(),
            depth + 1,
            "one undo step for the transform"
        );
        assert_eq!(doc.hair.guide_count(), hair_before.guide_count());
        assert_eq!(*doc.hair.settings(), *hair_before.settings());
        for (before, after) in hair_before.guides().iter().zip(doc.hair.guides()) {
            for (p0, p1) in before.points.iter().zip(&after.points) {
                let expected = (rotation * *p0) * scale + offset;
                assert!(p1.distance(expected) < 1e-4, "hair points follow the mesh");
            }
            let expected_normal = (rotation * before.root_normal).normalize();
            assert!(
                after.root_normal.distance(expected_normal) < 1e-4,
                "root normals rotate with the mesh"
            );
            assert!((after.root_normal.length() - 1.0).abs() < 1e-4);
        }

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, mesh_before, "undo restores the mesh");
        assert_eq!(
            doc.hair, hair_before,
            "undo restores the hair in the same step"
        );
        call(&mut doc, "edit.redo", json!({}));
        assert_ne!(doc.hair, hair_before, "redo transforms the hair again");

        // A vertex-mode selection also counts when it covers every vertex.
        doc.selection = Selection::all(&doc.mesh, Mode::Vert);
        let before_vertex = doc.hair.clone();
        let offset = Vec3::new(0.0, 0.25, 0.0);
        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": offset.to_array()}),
        );
        for (before, after) in before_vertex.guides().iter().zip(doc.hair.guides()) {
            for (p0, p1) in before.points.iter().zip(&after.points) {
                assert!(p1.distance(*p0 + offset) < 1e-4, "all-vertex selection");
            }
            assert!(after.root_normal.distance(before.root_normal) < 1e-4);
        }
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair, before_vertex);

        // One missing vertex makes the edit partial, so hair stays fixed.
        let mut partial = Selection::all(&doc.mesh, Mode::Vert);
        partial.verts.remove(&VertId::new(0));
        doc.selection = partial;
        let mesh_before_partial = doc.mesh.clone();
        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": offset.to_array()}),
        );
        assert_eq!(
            doc.hair, before_vertex,
            "one missing vertex keeps hair fixed"
        );
        assert_ne!(
            doc.mesh, mesh_before_partial,
            "the partial edit moved the mesh"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair, before_vertex);

        let hair_after = doc.hair.clone();
        assert!(
            run(&mut doc, "mesh.transform", &json!({"scale": 0.0})).is_err(),
            "bad scale is refused"
        );
        assert_eq!(
            doc.hair, hair_after,
            "a refused transform leaves hair alone"
        );
    }

    #[test]
    fn hair_survives_save_and_load_through_the_registry() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(4)]);
        {
            let settings = doc.hair.settings_mut();
            settings.count = 8;
            settings.segments = 3;
            settings.length = 0.35;
            settings.width = 0.012;
            settings.curl = 0.4;
            settings.seed = 99;
            settings.color = [12, 34, 56];
            settings.roughness = 0.3;
        }
        call(&mut doc, "hair.grow", json!({}));
        let hair = doc.hair.clone();
        assert_eq!(hair.guide_count(), 8);
        let path =
            std::env::temp_dir().join(format!("simp-tools-hair-{}.simp", std::process::id()));
        let path_text = path.to_str().expect("utf8");
        call(&mut doc, "io.save", json!({"path": path_text}));

        let file = simp_core::DocFile::from_json(
            &std::fs::read_to_string(&path).expect("read saved file"),
        )
        .expect("parse saved file");
        assert_eq!(file.version, 1, "files with hair use version 1");
        assert!(file.hair.is_some());

        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        assert!(doc.hair.is_empty(), "a new primitive clears the hair");
        call(&mut doc, "io.load", json!({"path": path_text}));
        assert_eq!(doc.hair, hair, "the saved hair layer comes back");
        assert_eq!(doc.hair.settings().color, [12, 34, 56]);
        assert!(doc.selection.faces.contains(&FaceId::new(4)));

        call(&mut doc, "edit.undo", json!({}));
        assert!(doc.hair.is_empty(), "undo reverses the load");
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.hair, hair, "redo restores the loaded hair");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_glb_imports_through_the_registry() {
        use simp_core::io::glb::write_container;
        let json = r#"{
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"componentType": 5126, "count": 3, "type": "VEC3", "bufferView": 0}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}]
        }"#;
        let bin: Vec<u8> = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let path = std::env::temp_dir().join(format!("simp-tools-{}.glb", std::process::id()));
        std::fs::write(&path, write_container(json, &bin)).expect("write glb");

        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "hair.grow", json!({}));
        call(
            &mut doc,
            "io.import_glb",
            json!({"path": path.to_str().expect("utf8")}),
        );
        assert_eq!(doc.mesh.face_count(), 1, "the file replaces the mesh");
        assert!(doc.selection.is_empty());
        assert!(doc.hair.is_empty(), "an import clears the hair");
        assert!(validate::check(&doc.mesh).is_ok());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn selection_commands_work_on_the_mode() {
        let mut doc = cube();
        call(&mut doc, "select.all", json!({"mode": "face"}));
        assert_eq!(doc.selection.faces.len(), 6);
        call(&mut doc, "select.invert", json!({}));
        assert!(doc.selection.faces.is_empty());
        call(&mut doc, "select.all", json!({"mode": "edge"}));
        assert_eq!(doc.selection.edges.len(), 12);
        call(&mut doc, "select.none", json!({}));
        assert!(doc.selection.is_empty());
        assert!(run(&mut doc, "select.all", &json!({"mode": "nope"})).is_err());

        call(&mut doc, "select.all", json!({}));
        doc.selection.faces = [FaceId::new(0)].into_iter().collect();
        call(&mut doc, "select.linked", json!({}));
        assert_eq!(doc.selection.faces.len(), 6, "one island, the whole cube");
    }

    #[test]
    fn loop_and_ring_commands_extend_an_edge_selection() {
        for (command_id, expected) in [("select.loop", 4), ("select.ring", 4)] {
            let mut doc = cube();
            doc.selection.edges.insert(simp_core::EdgeId::new(0));
            call(&mut doc, command_id, json!({}));
            assert_eq!(doc.selection.edges.len(), expected, "{command_id}");
            assert_eq!(doc.selection.mode, simp_core::Mode::Edge);
        }
        let mut doc = cube();
        assert!(run(&mut doc, "select.loop", &json!({})).is_err());
    }

    #[test]
    fn a_failed_command_changes_nothing() {
        let mut doc = cube();
        doc.selection.clear();
        let before = doc.mesh.clone();
        assert!(run(&mut doc, "mesh.extrude", &json!({})).is_err());
        assert_eq!(doc.mesh, before);
        assert_eq!(doc.history.depth(), 1, "only the primitive is in history");
        assert!(run(&mut doc, "edit.undo", &json!({})).is_ok());
        assert!(doc.mesh.is_empty(), "undo goes back past the primitive");
        assert!(run(&mut doc, "edit.undo", &json!({})).is_err());
    }

    #[test]
    fn unknown_command_and_bad_params_are_errors() {
        let mut doc = Document::default();
        assert!(run_json(&mut doc, &json!({"id": "mesh.nope"})).is_err());
        assert!(run_json(&mut doc, &json!({"nope": 1})).is_err());
        assert!(run(&mut doc, "mesh.bevel", &json!({"width": "wide"})).is_err());

        let mut doc = cube();
        doc.selection.edges.insert(simp_core::EdgeId::new(0));
        let before = doc.mesh.clone();
        for profile in [-0.1, 1.1] {
            let result = run(
                &mut doc,
                "mesh.bevel",
                &json!({"width": 0.05, "profile": profile}),
            );
            assert!(result.is_err(), "profile {profile} must fail");
            assert_eq!(doc.mesh, before);
        }
    }

    fn cut_cube_shell() -> Mesh {
        let mut mesh = primitives::cube(1.0);
        let bottom = (0..mesh.face_count())
            .map(|i| FaceId::new(i as u32))
            .find(|f| mesh.face_normal(*f).dot(Vec3::NEG_Y) > 0.9)
            .expect("bottom face");
        ops::delete(&mut mesh, &Selection::faces([bottom])).expect("delete bottom");
        for (normal, centre) in [
            (Vec3::X, Vec3::new(0.5, 0.0, 0.0)),
            (Vec3::NEG_X, Vec3::new(-0.5, 0.0, 0.0)),
        ] {
            let draw = ops::Draw {
                shape: ops::Shape::Circle,
                normal,
                points: vec![centre, centre + Vec3::Y * 0.25],
                segments: 8,
                close: true,
                separate: false,
            };
            let region = ops::draw(&mut mesh, &draw).expect("draw circle");
            ops::delete(&mut mesh, &region).expect("delete circle");
        }
        mesh
    }

    fn combine(a: &Mesh, b: &Mesh) -> Mesh {
        let mut polys = a.to_polys();
        let other = b.to_polys();
        let base = polys.positions.len() as u32;
        polys.positions.extend(other.positions);
        polys.faces.extend(
            other
                .faces
                .iter()
                .map(|f| f.iter().map(|v| v + base).collect()),
        );
        polys.to_mesh().expect("combined mesh")
    }

    #[test]
    fn cloth_commands_convert_and_drop_the_cut_cube_on_a_sphere() {
        let mut shell = cut_cube_shell();
        shell.translate(Vec3::Y * 1.1);
        let start = shell.bounds().unwrap().1.y;
        let sphere = primitives::icosphere(0.35, 2);
        let mut doc = Document {
            mesh: combine(&shell, &sphere),
            ..Default::default()
        };
        call(&mut doc, "cloth.convert", json!({}));
        assert!(validate::check(&doc.mesh).is_ok());
        let converted_faces = doc.mesh.face_count();
        assert!(converted_faces > 3000, "the shell is divided for cloth");
        assert!(
            !doc.selection.faces.is_empty(),
            "the cloth faces are selected"
        );

        call(&mut doc, "cloth.drop", json!({}));
        assert!(validate::check(&doc.mesh).is_ok());
        assert_eq!(doc.mesh.face_count(), converted_faces);
        assert_eq!(doc.last_command.as_deref(), Some("cloth.drop"));
        let (min, max) = doc.mesh.bounds().unwrap();
        assert!(max.y < start, "the cloth fell");
        assert!(min.y < 0.0, "the cloth hangs around the sphere");

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), converted_faces);
        assert!(
            doc.mesh.bounds().unwrap().1.y > start - 1e-3,
            "undo raises the cloth"
        );

        let mut cube_doc = cube();
        let before = cube_doc.mesh.clone();
        assert!(run(&mut cube_doc, "cloth.convert", &json!({})).is_err());
        assert_eq!(cube_doc.mesh, before);
        assert!(run(&mut cube_doc, "cloth.drop", &json!({})).is_err());
        assert_eq!(cube_doc.mesh, before);

        let mut free = Document {
            mesh: cut_cube_shell(),
            ..Default::default()
        };
        let before = free.mesh.clone();
        let error = run(&mut free, "cloth.drop", &json!({})).expect_err("no object to rest on");
        assert!(error.contains("did not rest"), "{error}");
        assert_eq!(
            free.mesh, before,
            "a drop that does not rest changes nothing"
        );
        assert_eq!(free.history.depth(), 0);
    }

    fn point_on_face(mesh: &Mesh, point: Vec3, face: FaceId) -> bool {
        let normal = mesh.face_normal(face);
        let centre = mesh.face_centroid(face);
        if normal.dot(point - centre).abs() > 1e-4 {
            return false;
        }
        let u = if normal.x.abs() < 0.9 {
            Vec3::X
        } else {
            Vec3::Y
        }
        .cross(normal)
        .normalize_or_zero();
        let v = normal.cross(u);
        let poly: Vec<glam::Vec2> = mesh
            .face_positions(face)
            .iter()
            .map(|q| glam::Vec2::new((*q - centre).dot(u), (*q - centre).dot(v)))
            .collect();
        let p = glam::Vec2::new((point - centre).dot(u), (point - centre).dot(v));
        let mut inside = false;
        for (i, a) in poly.iter().enumerate() {
            let b = poly[(i + 1) % poly.len()];
            if ((a.y > p.y) != (b.y > p.y)) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }

    #[test]
    fn hair_grow_uses_the_selected_face_and_undoes() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        let depth = doc.history.depth();
        call(&mut doc, "hair.grow", json!({}));
        assert_eq!(doc.hair.guide_count(), simp_core::hair::DEFAULT_COUNT);
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("hair.grow"));

        call(&mut doc, "edit.undo", json!({}));
        assert!(doc.hair.is_empty());
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.hair.guide_count(), simp_core::hair::DEFAULT_COUNT);

        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        assert!(doc.hair.is_empty(), "a new mesh clears the hair");
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair.guide_count(), simp_core::hair::DEFAULT_COUNT);
    }

    #[test]
    fn hair_grow_without_a_selection_uses_every_face_and_empty_mesh_is_refused() {
        let mut doc = cube();
        let depth = doc.history.depth();
        call(&mut doc, "hair.grow", json!({"count": 6}));
        assert_eq!(doc.hair.guide_count(), 6);
        assert_eq!(doc.history.depth(), depth + 1);
        let faces: std::collections::BTreeSet<FaceId> = (0..doc.mesh.face_count())
            .map(|i| FaceId::new(i as u32))
            .collect();
        for face in faces {
            assert!(
                doc.hair
                    .guides()
                    .iter()
                    .any(|guide| point_on_face(&doc.mesh, guide.root(), face)),
                "face {face:?} got no root"
            );
        }

        let mut empty = Document::default();
        let depth = empty.history.depth();
        let before = empty.hair.clone();
        assert!(run(&mut empty, "hair.grow", &json!({})).is_err());
        assert_eq!(empty.hair, before);
        assert_eq!(empty.history.depth(), depth);
    }

    fn two_guide_hair(segments: usize, length: f32) -> simp_core::Hair {
        let mut hair = simp_core::Hair::new(simp_core::HairSettings {
            count: 2,
            segments,
            length,
            ..simp_core::HairSettings::default()
        });
        for root in [Vec3::ZERO, Vec3::new(0.2, 0.0, 0.0)] {
            hair.guides_mut().push(simp_core::Guide {
                points: (0..=segments)
                    .map(|i| root + Vec3::Y * (length * i as f32 / segments as f32))
                    .collect(),
                root_normal: Vec3::Y,
            });
        }
        hair
    }

    #[test]
    fn hair_grow_count_param_sets_the_count_and_refuses_bad_counts() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        let depth = doc.history.depth();
        call(&mut doc, "hair.grow", json!({"count": 6}));
        assert_eq!(doc.hair.guide_count(), 6);
        assert_eq!(doc.hair.settings().count, 6);
        assert_eq!(doc.history.depth(), depth + 1);

        call(&mut doc, "hair.grow", json!({}));
        assert_eq!(
            doc.hair.guide_count(),
            12,
            "the saved count applies to the next Grow"
        );
        let before = doc.hair.clone();
        let depth = doc.history.depth();
        assert!(run(&mut doc, "hair.grow", &json!({"count": 0})).is_err());
        assert!(run(&mut doc, "hair.grow", &json!({"count": 1025})).is_err());
        assert_eq!(doc.hair, before);
        assert_eq!(doc.history.depth(), depth);
    }

    #[test]
    fn hair_set_resamples_scales_and_keeps_roots_fixed() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "hair.grow", json!({"count": 4}));
        let before = doc.hair.clone();
        let roots: Vec<Vec3> = before.guides().iter().map(|g| g.root()).collect();
        let depth = doc.history.depth();

        call(
            &mut doc,
            "hair.set",
            json!({
                "length": 0.4,
                "width": 0.01,
                "segments": 3,
                "curl": 0.25,
                "seed": 7,
                "color": "#112233",
                "roughness": 0.35
            }),
        );
        let after = doc.hair.clone();
        assert_eq!(after.settings().count, 4, "the grow count is kept");
        assert_eq!(after.settings().length, 0.4);
        assert_eq!(after.settings().width, 0.01);
        assert_eq!(after.settings().segments, 3);
        assert_eq!(after.settings().curl, 0.25);
        assert_eq!(after.settings().seed, 7);
        assert_eq!(after.settings().color, [0x11, 0x22, 0x33]);
        assert_eq!(after.settings().roughness, 0.35);
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("hair.set"));
        for (guide, root) in after.guides().iter().zip(&roots) {
            assert_eq!(guide.points.len(), 4, "segments + 1 points");
            assert_eq!(guide.root(), *root, "the root stays fixed");
            assert!(
                (guide.tip().distance(guide.root()) - 0.4).abs() < 1e-4,
                "the length scales from the root"
            );
        }
        assert_eq!(after.triangle_count(), 24);

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair, before, "undo restores the old hair layer");
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.hair, after, "redo restores the set settings");
    }

    #[test]
    fn hair_set_works_on_an_empty_layer_and_refuses_bad_values() {
        let mut doc = cube();
        let depth = doc.history.depth();
        call(&mut doc, "hair.set", json!({"length": 0.5}));
        assert_eq!(doc.hair.settings().length, 0.5);
        assert!(doc.hair.is_empty());
        assert_eq!(doc.history.depth(), depth + 1);

        let before = doc.hair.clone();
        let depth = doc.history.depth();
        for bad in [
            json!({"color": "ff0000"}),
            json!({"color": "#12345"}),
            json!({"color": "#gg0000"}),
            json!({"length": 0.0}),
            json!({"width": 0.5}),
            json!({"segments": 1}),
            json!({"curl": 1.5}),
            json!({"roughness": 1.5}),
            json!({"count": 0}),
            json!({"seed": "many"}),
        ] {
            assert!(
                run(&mut doc, "hair.set", &bad).is_err(),
                "bad hair.set must be refused: {bad}"
            );
        }
        assert_eq!(doc.hair, before, "bad settings change nothing");
        assert_eq!(doc.history.depth(), depth, "bad settings add no undo step");

        call(&mut doc, "hair.set", json!({"color": "#AABBCC"}));
        assert_eq!(doc.hair.settings().color, [0xaa, 0xbb, 0xcc]);
        assert_eq!(
            doc.hair.settings().length,
            0.5,
            "omitted hair.set fields keep their previous values"
        );
    }

    #[test]
    fn hair_clear_keeps_settings_and_undoes() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "hair.grow", json!({"count": 3}));
        call(&mut doc, "hair.set", json!({"color": "#ff0000", "seed": 9}));
        let hair = doc.hair.clone();
        let depth = doc.history.depth();
        call(&mut doc, "hair.clear", json!({}));
        assert!(doc.hair.is_empty());
        assert_eq!(*doc.hair.settings(), *hair.settings());
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("hair.clear"));

        let depth = doc.history.depth();
        assert!(run(&mut doc, "hair.clear", &json!({})).is_err());
        assert_eq!(
            doc.history.depth(),
            depth,
            "an empty layer adds no undo step"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair, hair);
        call(&mut doc, "edit.redo", json!({}));
        assert!(doc.hair.is_empty());
    }

    #[test]
    fn hair_stroke_combines_multiple_dabs_into_one_undo_step() {
        let mut doc = cube();
        doc.hair = two_guide_hair(4, 0.2);
        let before = doc.hair.clone();
        let roots: Vec<Vec3> = before.guides().iter().map(|g| g.root()).collect();
        let tip0 = before.guides()[0].tip();
        let tip1 = before.guides()[1].tip();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "hair.stroke",
            json!({
                "tool": "comb",
                "radius": 0.02,
                "strength": 1.0,
                "falloff": "constant",
                "dabs": [
                    {"point": tip0.to_array(), "drag": [0.1, 0.0, 0.0], "guide": 0},
                    {"point": tip1.to_array(), "drag": [0.0, 0.0, 0.1], "guide": 1}
                ]
            }),
        );
        assert_eq!(doc.history.depth(), depth + 1, "one stroke, one undo step");
        assert_eq!(doc.last_command.as_deref(), Some("hair.stroke"));
        let after = doc.hair.clone();
        for (guide, root) in after.guides().iter().zip(&roots) {
            assert_eq!(guide.root(), *root);
        }
        assert!((after.guides()[0].tip().x - 0.1).abs() < 1e-5);
        assert!((after.guides()[1].tip().z - 0.1).abs() < 1e-5);
        assert_eq!(after.triangle_count(), before.triangle_count());

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair, before);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.hair, after);
    }

    #[test]
    fn hair_stroke_clump_trim_and_symmetry_work_through_the_registry() {
        let mut doc = cube();
        doc.hair = two_guide_hair(4, 0.2);
        let target = doc.hair.guides()[0].tip();
        let hit = doc.hair.guides()[1].tip();
        let root = doc.hair.guides()[1].root();
        call(
            &mut doc,
            "hair.stroke",
            json!({
                "tool": "clump",
                "radius": 0.02,
                "strength": 1.0,
                "falloff": "sphere",
                "symmetry": {"x": false, "y": false, "z": false},
                "dabs": [{"point": hit.to_array(), "drag": [0.0, 0.0, 0.0], "guide": 0}]
            }),
        );
        assert!(doc.hair.guides()[1].tip().distance(target) < 1e-5);
        assert_eq!(doc.hair.guides()[1].root(), root);

        let mut doc = cube();
        doc.hair = two_guide_hair(4, 0.2);
        let root = doc.hair.guides()[0].root();
        let hit = Vec3::new(0.0, 0.15, 0.0);
        call(
            &mut doc,
            "hair.stroke",
            json!({
                "tool": "trim",
                "radius": 0.02,
                "dabs": [{"point": hit.to_array(), "guide": 0}]
            }),
        );
        let trimmed = &doc.hair.guides()[0];
        assert_eq!(trimmed.points.len(), 5);
        assert_eq!(trimmed.root(), root);
        assert!((trimmed.tip().y - 0.15).abs() < 1e-4);
        assert_eq!(
            doc.hair.triangle_count(),
            16,
            "both guides keep 2 * segments triangles"
        );

        let mut doc = cube();
        doc.hair = simp_core::Hair::new(simp_core::HairSettings {
            count: 2,
            segments: 4,
            length: 0.2,
            ..simp_core::HairSettings::default()
        });
        for x in [0.2f32, -0.2] {
            doc.hair.guides_mut().push(simp_core::Guide {
                points: (0..=4)
                    .map(|i| Vec3::new(x, 0.0, 0.0) + Vec3::Y * (0.05 * i as f32))
                    .collect(),
                root_normal: Vec3::Y,
            });
        }
        let tip = doc.hair.guides()[0].tip();
        call(
            &mut doc,
            "hair.stroke",
            json!({
                "tool": "comb",
                "radius": 0.02,
                "strength": 1.0,
                "falloff": "constant",
                "symmetry": [true, false, false],
                "dabs": [{"point": tip.to_array(), "drag": [0.05, 0.1, 0.0], "guide": 0}]
            }),
        );
        let right = doc.hair.guides()[0].tip();
        let left = doc.hair.guides()[1].tip();
        assert!((right.x - 0.25).abs() < 1e-5);
        assert!((left.x + 0.25).abs() < 1e-5);
        assert!((left.y - 0.3).abs() < 1e-5);
    }

    #[test]
    fn hair_stroke_refuses_bad_options_and_empty_layers_without_a_change() {
        let mut doc = cube();
        let depth = doc.history.depth();
        let before = doc.hair.clone();
        let dab = json!({"point": [0.0, 0.0, 0.0], "drag": [0.1, 0.0, 0.0], "guide": 0});
        assert!(
            run(
                &mut doc,
                "hair.stroke",
                &json!({"tool": "comb", "dabs": [dab]})
            )
            .is_err()
        );
        assert_eq!(doc.hair, before);
        assert_eq!(doc.history.depth(), depth);

        doc.hair = two_guide_hair(4, 0.2);
        let before = doc.hair.clone();
        let depth = doc.history.depth();
        let bad_calls = [
            json!({"tool": "comb", "dabs": []}),
            json!({"tool": "cut", "dabs": [dab]}),
            json!({"tool": "comb", "radius": 0.001, "dabs": [dab]}),
            json!({"tool": "comb", "radius": 1.5, "dabs": [dab]}),
            json!({"tool": "comb", "strength": -0.1, "dabs": [dab]}),
            json!({"tool": "comb", "strength": 1.5, "dabs": [dab]}),
            json!({"tool": "comb", "falloff": "flat", "dabs": [dab]}),
            json!({"tool": "comb", "dabs": [{"point": [0.0, 0.0, 0.0], "drag": [0.0, 0.0, 0.0], "guide": 9}]}),
            json!({"tool": "comb"}),
        ];
        for bad in &bad_calls {
            assert!(
                run(&mut doc, "hair.stroke", bad).is_err(),
                "bad hair.stroke must be refused: {bad}"
            );
        }
        assert_eq!(
            doc.hair, before,
            "a refused stroke leaves the hair unchanged"
        );
        assert_eq!(doc.history.depth(), depth);
    }

    #[test]
    fn export_commands_write_hair_to_glb_obj_and_card() {
        let mut doc = cube();
        doc.hair.settings_mut().count = 8;
        doc.hair.settings_mut().segments = 3;
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "hair.grow", json!({}));
        let depth = doc.history.depth();
        let before = doc.clone();

        let dir = std::env::temp_dir().join(format!("simp-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let glb_path = dir.join("model.glb");
        let obj_path = dir.join("model.obj");
        let card_dir = dir.join("card");
        call(
            &mut doc,
            "io.export",
            json!({"path": glb_path.to_str().unwrap(), "format": "glb"}),
        );
        let glb = std::fs::read(&glb_path).expect("glb written");
        assert_eq!(&glb[..4], b"glTF");
        call(
            &mut doc,
            "io.export",
            json!({"path": obj_path.to_str().unwrap(), "format": "obj"}),
        );
        let obj = std::fs::read_to_string(&obj_path).expect("obj written");
        let mtl = std::fs::read_to_string(dir.join("model.mtl")).expect("mtl written");
        assert!(obj.contains("usemtl Hair\n"), "{obj}");
        assert!(mtl.contains("newmtl Hair\n"), "{mtl}");
        let obj_faces = obj.lines().filter(|line| line.starts_with("f ")).count();
        assert_eq!(
            obj_faces,
            doc.mesh.triangle_count() + doc.hair.triangle_count()
        );

        call(
            &mut doc,
            "io.export_impostor",
            json!({
                "path": card_dir.to_str().unwrap(),
                "views": "4x2",
                "cell": 128,
                "coverage": "hemi",
                "confirm_loss": true
            }),
        );
        for name in ["albedo.png", "normal_depth.png", "impostor.json"] {
            assert!(card_dir.join(name).exists(), "{name} written");
        }
        let descriptor: Value = serde_json::from_str(
            &std::fs::read_to_string(card_dir.join("impostor.json")).expect("json"),
        )
        .expect("parse descriptor");
        assert_eq!(descriptor["hair_triangles"], doc.hair.triangle_count());
        assert_eq!(descriptor["mesh_triangles"], doc.mesh.triangle_count());

        let report = check_document(&doc);
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.hair_triangles, doc.hair.triangle_count());
        assert_eq!(
            report.total_triangles,
            doc.mesh.triangle_count() + doc.hair.triangle_count()
        );

        assert_eq!(doc.mesh, before.mesh, "export does not change the mesh");
        assert_eq!(doc.hair, before.hair, "export does not change the hair");
        assert_eq!(doc.history.depth(), depth, "export adds no undo step");

        let untouched = doc.clone();
        assert!(
            run(
                &mut doc,
                "io.export",
                &json!({"path": dir.join("x.stl").to_str().unwrap(), "format": "stl"})
            )
            .is_err()
        );
        assert!(
            run(
                &mut doc,
                "io.export_impostor",
                &json!({"path": card_dir.to_str().unwrap(), "coverage": "side"})
            )
            .is_err()
        );
        assert_eq!(doc.mesh, untouched.mesh);
        assert_eq!(doc.hair, untouched.hair);
        assert_eq!(doc.history.depth(), depth);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn smooth_shade_and_edge_overrides_work_through_the_registry() {
        let mut doc = cube();
        let depth = doc.history.depth();
        call(&mut doc, "smooth.shade", json!({"angle_deg": 65}));
        assert_eq!(doc.mesh.shade_angle_deg(), 65.0);
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("smooth.shade"));
        for bad in [json!({"angle_deg": -1}), json!({"angle_deg": 181})] {
            let error = run(&mut doc, "smooth.shade", &bad).expect_err("bad angle");
            assert!(error.contains("angle_deg"), "{error}");
        }
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.shade_angle_deg(), 30.0);

        let edge = simp_core::EdgeId::new(0);
        doc.selection = Selection {
            mode: Mode::Edge,
            edges: [edge].into_iter().collect(),
            ..Selection::default()
        };
        call(&mut doc, "smooth.edge", json!({"state": "smooth"}));
        assert_eq!(doc.mesh.edge_override(edge), Some(false));
        call(&mut doc, "smooth.edge", json!({"state": "sharp"}));
        assert_eq!(doc.mesh.edge_override(edge), Some(true));
        call(&mut doc, "smooth.edge", json!({"state": "auto"}));
        assert_eq!(doc.mesh.edge_override(edge), None);
        assert!(run(&mut doc, "smooth.edge", &json!({"state": "sideways"})).is_err());
        doc.selection.clear();
        assert!(run(&mut doc, "smooth.edge", &json!({"state": "sharp"})).is_err());
    }

    #[test]
    fn smooth_taubin_smooths_all_or_selected_corners_and_undoes() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let before_bounds = before.bounds().expect("bounds");
        call(&mut doc, "smooth.taubin", json!({"iterations": 2}));
        assert_ne!(doc.mesh, before);
        let after_bounds = doc.mesh.bounds().expect("bounds");
        assert!(after_bounds.1.x < before_bounds.1.x, "the corner rounded");
        assert!(validate::check(&doc.mesh).is_ok());
        assert_eq!(doc.last_command.as_deref(), Some("smooth.taubin"));
        let depth = doc.history.depth();
        assert!(run(&mut doc, "smooth.taubin", &json!({"iterations": 0})).is_err());
        assert!(run(&mut doc, "smooth.taubin", &json!({"iterations": 21})).is_err());
        assert_eq!(
            doc.history.depth(),
            depth,
            "bad iterations add no undo step"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, before);

        let moved = VertId::new(0);
        doc.selection.mode = Mode::Vert;
        doc.selection.verts.insert(moved);
        let before: Vec<Vec3> = doc.mesh.positions().collect();
        call(&mut doc, "smooth.taubin", json!({"iterations": 1}));
        for (index, old) in before.iter().enumerate() {
            let now = doc.mesh.position(VertId::new(index as u32));
            if index == moved.index() {
                assert!(now.distance(*old) > 1e-5, "the selected corner moved");
            } else {
                assert!(now.distance(*old) < 1e-7, "other corners stayed put");
            }
        }
    }

    #[test]
    fn tessellate_bakes_a_cube_at_level_two_to_96_quads() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 2, "target": "whole", "bake": true}),
        );
        assert_eq!(doc.mesh.face_count(), 96);
        assert_eq!(doc.selection.faces.len(), 96);
        assert!(validate::check(&doc.mesh).is_ok());
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("mesh.tessellate"));
        assert_eq!(doc.tessellation.level, 0, "the bake clears the preview");
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, before);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.mesh.face_count(), 96);
    }

    #[test]
    fn bake_undo_restores_the_live_preview_and_a_new_primitive_clears_it() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 2, "target": "whole", "bake": false}),
        );
        assert_eq!(doc.effective_mesh().expect("preview").face_count(), 96);
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 2, "target": "whole", "bake": true}),
        );
        assert_eq!(doc.mesh.face_count(), 96);
        assert_eq!(doc.tessellation.level, 0);
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.tessellation.level, 2, "undo brings the preview back");
        assert_eq!(doc.effective_mesh().expect("preview").face_count(), 96);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.mesh.face_count(), 96);
        assert_eq!(doc.tessellation.level, 0);
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.tessellation.level, 2);

        call(
            &mut doc,
            "mesh.add_primitive",
            json!({"primitive": "plane"}),
        );
        assert_eq!(doc.mesh.face_count(), 1);
        assert_eq!(
            doc.tessellation.level, 0,
            "a new primitive starts without a preview"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.tessellation.level, 2, "undo restores the older preview");
    }

    #[test]
    fn tessellate_preview_bakes_on_export_and_round_trips() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 2, "target": "whole", "bake": false}),
        );
        assert_eq!(doc.mesh.face_count(), 6, "the cage stays editable");
        assert_eq!(doc.tessellation.level, 2);
        assert_eq!(doc.effective_mesh().expect("preview").face_count(), 96);
        assert_eq!(check_document(&doc).faces, 96);

        let dir = std::env::temp_dir().join(format!("simp-m3-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let obj_path = dir.join("model.obj");
        call(
            &mut doc,
            "io.export",
            json!({"path": obj_path.to_str().unwrap(), "format": "obj"}),
        );
        let obj = std::fs::read_to_string(&obj_path).expect("obj written");
        assert_eq!(
            obj.lines().filter(|line| line.starts_with("f ")).count(),
            96 * 2,
            "subdivided quads export as 192 triangles"
        );
        let glb_path = dir.join("model.glb");
        call(
            &mut doc,
            "io.export",
            json!({"path": glb_path.to_str().unwrap(), "format": "glb"}),
        );
        let imported = simp_core::io::glb::import_file(&glb_path).expect("import glb");
        assert_eq!(
            imported.triangle_count(),
            192,
            "the exported GLB has the baked faces"
        );
        assert_eq!(doc.mesh.face_count(), 6, "export did not bake the cage");

        let save_path = dir.join("model.simp");
        call(
            &mut doc,
            "io.save",
            json!({"path": save_path.to_str().unwrap()}),
        );
        call(
            &mut doc,
            "mesh.add_primitive",
            json!({"primitive": "plane"}),
        );
        call(
            &mut doc,
            "io.load",
            json!({"path": save_path.to_str().unwrap()}),
        );
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.tessellation.level, 2);
        assert_eq!(doc.effective_mesh().expect("preview").face_count(), 96);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tessellate_selection_and_bad_inputs() {
        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 1, "target": "selection"}),
        );
        assert_eq!(doc.mesh.face_count(), 9);
        assert_eq!(doc.selection.faces.len(), 4);
        assert!(validate::check(&doc.mesh).is_ok());
        let report = simp_core::check::check(&doc.mesh, &doc.hair);
        assert!(
            report.ok,
            "partial subdivision passes check: {:?}",
            report.problems
        );
        assert_eq!(report.zero_area_triangles, 0);
        let baked = simp_core::bake::bake(&doc.mesh, &doc.hair).expect("partial selection bakes");
        assert!(baked.mesh.triangle_count() > 0);

        let mut doc = cube();
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 2, "target": "selection", "bake": false}),
        );
        assert_eq!(doc.mesh.face_count(), 6, "the cage stays editable");
        assert_eq!(
            doc.effective_mesh().expect("preview").face_count(),
            21,
            "one selected face at level 2"
        );
        let report = check_document(&doc);
        assert!(
            report.ok,
            "level 2 selection preview passes check: {:?}",
            report.problems
        );
        assert_eq!(report.zero_area_triangles, 0);
        let dir = std::env::temp_dir().join(format!("simp-m3-partial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let obj_path = dir.join("partial.obj");
        call(
            &mut doc,
            "io.export",
            json!({"path": obj_path.to_str().unwrap(), "format": "obj"}),
        );
        let obj = std::fs::read_to_string(&obj_path).expect("obj written");
        assert!(obj.lines().any(|line| line.starts_with("f ")));
        let _ = std::fs::remove_dir_all(&dir);

        let mut doc = cube();
        let before = doc.mesh.clone();
        let depth = doc.history.depth();
        assert!(run(&mut doc, "mesh.tessellate", &json!({"levels": 4})).is_err());
        assert!(
            run(
                &mut doc,
                "mesh.tessellate",
                &json!({"levels": 1, "target": "selection"})
            )
            .is_err(),
            "selection target needs selected faces"
        );
        assert_eq!(doc.mesh, before);
        assert_eq!(doc.history.depth(), depth);
        call(&mut doc, "mesh.tessellate", json!({"levels": 0}));
        assert_eq!(doc.mesh, before);
    }

    fn subdivided_cube() -> Document {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 1, "bake": true}),
        );
        doc
    }

    #[test]
    fn sculpt_commands_apply_all_brushes_keep_topology_and_undo_one_step() {
        for brush in ["draw", "grab", "smooth", "flatten", "pinch", "crease"] {
            let mut doc = subdivided_cube();
            let before = doc.mesh.clone();
            let counts = (
                doc.mesh.vert_count(),
                doc.mesh.edge_count(),
                doc.mesh.face_count(),
            );
            let point = doc.mesh.position(VertId::new(0)).to_array();
            let depth = doc.history.depth();
            call(
                &mut doc,
                "sculpt.stroke",
                json!({
                    "brush": brush,
                    "radius": 0.8,
                    "strength": 0.8,
                    "falloff": "smooth",
                    "dabs": [{"point": point, "drag": [0.05, 0.05, 0.05], "pressure": 1.0}]
                }),
            );
            assert_ne!(doc.mesh, before, "{brush} must change the mesh");
            assert_eq!(
                (
                    doc.mesh.vert_count(),
                    doc.mesh.edge_count(),
                    doc.mesh.face_count()
                ),
                counts,
                "{brush} must keep the polygon count"
            );
            assert!(validate::check(&doc.mesh).is_ok(), "{brush} mesh");
            assert_eq!(doc.history.depth(), depth + 1, "{brush} one step");
            assert_eq!(doc.last_command.as_deref(), Some("sculpt.stroke"));
            call(&mut doc, "edit.undo", json!({}));
            assert_eq!(doc.mesh, before, "{brush} undo restores the mesh");
        }
    }

    #[test]
    fn sculpt_mask_blocks_sculpt_erases_clears_and_round_trips() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "sculpt.mask",
            json!({
                "radius": 2.0,
                "strength": 1.0,
                "falloff": "constant",
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        assert_eq!(doc.mask.len(), doc.mesh.vert_count());
        assert!(
            doc.mask.iter().all(|value| (*value - 1.0).abs() < 1e-6),
            "every corner is masked: {:?}",
            doc.mask
        );
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("sculpt.mask"));
        let masked_mesh = doc.mesh.clone();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "sculpt.stroke",
            json!({
                "brush": "draw",
                "radius": 2.0,
                "strength": 1.0,
                "falloff": "constant",
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        assert_eq!(doc.mesh, masked_mesh, "a full mask blocks the brush");
        assert_eq!(
            doc.history.depth(),
            depth,
            "a stroke that changes nothing adds no undo step"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, before);
        assert!(doc.mask.is_empty(), "undo restores the empty mask");

        let mut doc = cube();
        call(
            &mut doc,
            "sculpt.mask",
            json!({
                "radius": 0.45,
                "strength": 0.8,
                "falloff": "smooth",
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        assert!(doc.mask.iter().any(|value| *value > 0.5));
        assert!(doc.mask.contains(&0.0));
        let depth = doc.history.depth();
        call(&mut doc, "sculpt.mask", json!({"clear": true}));
        assert!(doc.mask.is_empty());
        assert_eq!(doc.history.depth(), depth + 1);
        assert_eq!(doc.last_command.as_deref(), Some("sculpt.mask"));

        let dir = std::env::temp_dir().join(format!("simp-m4-mask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let saved_mesh = doc.mesh.clone();
        let path = dir.join("masked.simp");
        call(
            &mut doc,
            "sculpt.mask",
            json!({
                "radius": 0.45,
                "strength": 0.7,
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        let painted = doc.mask.clone();
        assert!(painted.iter().any(|value| *value > 0.5));
        call(&mut doc, "io.save", json!({"path": path.to_str().unwrap()}));
        call(
            &mut doc,
            "mesh.add_primitive",
            json!({"primitive": "plane"}),
        );
        assert!(doc.mask.is_empty(), "topology changes clear the mask");
        call(&mut doc, "io.load", json!({"path": path.to_str().unwrap()}));
        assert_eq!(doc.mesh, saved_mesh);
        assert_eq!(doc.mask, painted, "save and load keep the mask");

        let mut doc = cube();
        call(
            &mut doc,
            "sculpt.mask",
            json!({
                "radius": 0.45,
                "strength": 0.5,
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        call(
            &mut doc,
            "sculpt.mask",
            json!({
                "mode": "erase",
                "radius": 0.45,
                "strength": 0.5,
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        assert!(
            doc.mask.iter().all(|value| *value < 1e-6),
            "erase clears paint"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn noop_sculpt_strokes_add_no_history_and_keep_the_mask_empty() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "sculpt.stroke",
            json!({
                "brush": "draw",
                "radius": 0.25,
                "dabs": [{"point": [9.0, 9.0, 9.0]}]
            }),
        );
        assert_eq!(doc.mesh, before, "a dab in empty space changes nothing");
        assert_eq!(doc.history.depth(), depth);
        call(
            &mut doc,
            "sculpt.stroke",
            json!({
                "brush": "draw",
                "radius": 2.0,
                "strength": 1.0,
                "falloff": "constant",
                "dabs": [{"point": [0.5, 0.5, 0.5], "pressure": 0.0}]
            }),
        );
        assert_eq!(doc.mesh, before, "zero pressure changes nothing");
        assert_eq!(doc.history.depth(), depth);
        call(
            &mut doc,
            "sculpt.mask",
            json!({
                "radius": 2.0,
                "strength": 1.0,
                "falloff": "constant",
                "dabs": [{"point": [0.5, 0.5, 0.5], "pressure": 0.0}]
            }),
        );
        assert!(doc.mask.is_empty(), "zero pressure leaves the mask empty");
        assert_eq!(doc.history.depth(), depth);
    }

    #[test]
    fn sculpt_bad_inputs_are_refused_without_a_change_or_history() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let depth = doc.history.depth();
        let last = doc.last_command.clone();
        let dab = json!([{"point": [0.5, 0.5, 0.5]}]);
        let bad = [
            (
                "sculpt.stroke",
                json!({"brush": "nope", "dabs": dab.clone()}),
            ),
            (
                "sculpt.stroke",
                json!({"brush": "draw", "radius": 0.001, "dabs": dab.clone()}),
            ),
            (
                "sculpt.stroke",
                json!({"brush": "draw", "strength": 1.5, "dabs": dab.clone()}),
            ),
            (
                "sculpt.stroke",
                json!({"brush": "draw", "falloff": "wobbly", "dabs": dab.clone()}),
            ),
            ("sculpt.stroke", json!({"brush": "draw", "dabs": []})),
            (
                "sculpt.stroke",
                json!({"brush": "draw", "dabs": [{"point": [0.5, 0.5, 0.5], "pressure": 1.5}]}),
            ),
            ("sculpt.mask", json!({"mode": "stamp", "dabs": dab.clone()})),
            ("sculpt.mask", json!({"mode": "paint", "dabs": []})),
            ("sculpt.mask", json!({"radius": 5.0, "dabs": dab.clone()})),
            (
                "sculpt.mask",
                json!({"dabs": [{"point": [0.5, 0.5, 0.5], "pressure": -0.1}]}),
            ),
        ];
        for (id, params) in bad {
            assert!(
                run(&mut doc, id, &params).is_err(),
                "{id} should refuse {params}"
            );
            assert_eq!(doc.mesh, before, "{id} must not change the mesh");
            assert!(doc.mask.is_empty(), "{id} must not change the mask");
            assert_eq!(doc.history.depth(), depth, "{id} must not add history");
            assert_eq!(doc.last_command, last, "{id} must not change last_command");
        }
        let mut empty = Document::default();
        assert!(
            run(
                &mut empty,
                "sculpt.stroke",
                &json!({"brush": "draw", "dabs": dab.clone()})
            )
            .is_err()
        );
        assert!(run(&mut empty, "sculpt.mask", &json!({"dabs": dab.clone()})).is_err());
        assert_eq!(empty.history.depth(), 0);
        assert!(empty.mask.is_empty());
    }

    #[test]
    fn sculpt_command_symmetry_and_soft_selection_work_through_the_registry() {
        let mut doc = cube();
        let before = doc.mesh.clone();
        let find = |mesh: &Mesh, point: Vec3| {
            (0..mesh.vert_count())
                .map(|index| VertId::new(index as u32))
                .find(|vert| mesh.position(*vert).distance(point) < 1e-5)
                .expect("corner")
        };
        let right = find(&doc.mesh, Vec3::new(0.5, 0.5, 0.5));
        let left = find(&doc.mesh, Vec3::new(-0.5, 0.5, 0.5));
        call(
            &mut doc,
            "sculpt.stroke",
            json!({
                "brush": "draw",
                "radius": 0.35,
                "strength": 1.0,
                "symmetry": {"x": true},
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        let right_move = doc.mesh.position(right) - before.position(right);
        let left_move = doc.mesh.position(left) - before.position(left);
        assert!(right_move.length() > 0.01);
        assert!((right_move.x + left_move.x).abs() < 1e-4);
        assert!((right_move.y - left_move.y).abs() < 1e-4);
        assert!((right_move.z - left_move.z).abs() < 1e-4);

        let mut selected = cube();
        let near = find(&selected.mesh, Vec3::new(0.5, 0.5, 0.5));
        let neighbour = find(&selected.mesh, Vec3::new(0.5, -0.5, 0.5));
        let original = selected.mesh.clone();
        selected.selection = Selection {
            mode: Mode::Vert,
            verts: [near].into_iter().collect(),
            ..Selection::default()
        };
        call(
            &mut selected,
            "sculpt.stroke",
            json!({
                "brush": "draw",
                "radius": 1.5,
                "strength": 1.0,
                "falloff": "sharp",
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        let ring = (selected.mesh.position(neighbour) - original.position(neighbour)).length();
        let mut open = cube();
        call(
            &mut open,
            "sculpt.stroke",
            json!({
                "brush": "draw",
                "radius": 1.5,
                "strength": 1.0,
                "falloff": "sharp",
                "dabs": [{"point": [0.5, 0.5, 0.5]}]
            }),
        );
        let full = (open.mesh.position(neighbour) - original.position(neighbour)).length();
        assert!(
            ring > 0.0 && ring < full * 0.25,
            "soft selection ring {ring} vs {full}"
        );
    }

    #[test]
    fn sculpt_turns_a_cube_blob_into_a_rock_with_fixed_topology_and_step_undo() {
        let mut doc = subdivided_cube();
        let counts = (
            doc.mesh.vert_count(),
            doc.mesh.edge_count(),
            doc.mesh.face_count(),
        );
        let commands = [
            (
                "sculpt.stroke",
                json!({
                    "brush": "draw",
                    "radius": 0.7,
                    "strength": 0.8,
                    "falloff": "smooth",
                    "symmetry": {"z": true},
                    "dabs": [{"point": [0.25, 0.5, 0.25]}, {"point": [0.2, 0.45, 0.35]}]
                }),
            ),
            (
                "sculpt.stroke",
                json!({
                    "brush": "grab",
                    "radius": 0.8,
                    "strength": 0.9,
                    "dabs": [{"point": [0.5, 0.0, 0.0], "drag": [0.12, 0.04, -0.03]}]
                }),
            ),
            (
                "sculpt.stroke",
                json!({
                    "brush": "flatten",
                    "radius": 0.8,
                    "strength": 0.7,
                    "falloff": "sphere",
                    "dabs": [{"point": [0.0, 0.4, 0.4]}]
                }),
            ),
            (
                "sculpt.stroke",
                json!({
                    "brush": "pinch",
                    "radius": 0.8,
                    "strength": 0.8,
                    "falloff": "sharp",
                    "dabs": [{"point": [0.35, 0.35, 0.35]}]
                }),
            ),
            (
                "sculpt.stroke",
                json!({
                    "brush": "crease",
                    "radius": 0.7,
                    "strength": 0.8,
                    "falloff": "linear",
                    "dabs": [{"point": [0.0, 0.0, 0.5]}]
                }),
            ),
            (
                "sculpt.stroke",
                json!({
                    "brush": "smooth",
                    "radius": 0.8,
                    "strength": 0.5,
                    "dabs": [{"point": [0.3, 0.3, 0.4]}]
                }),
            ),
            (
                "sculpt.mask",
                json!({
                    "radius": 0.6,
                    "strength": 0.8,
                    "falloff": "smooth",
                    "dabs": [{"point": [0.0, 0.0, 0.5]}]
                }),
            ),
            (
                "sculpt.stroke",
                json!({
                    "brush": "draw",
                    "radius": 0.6,
                    "strength": 0.8,
                    "dabs": [{"point": [0.0, 0.0, 0.5]}]
                }),
            ),
            ("sculpt.mask", json!({"clear": true})),
        ];
        let mut states = Vec::new();
        for (id, params) in commands {
            let before_mesh = doc.mesh.clone();
            let before_mask = doc.mask.clone();
            let depth = doc.history.depth();
            call(&mut doc, id, params);
            assert_ne!(
                (&doc.mesh, &doc.mask),
                (&before_mesh, &before_mask),
                "{id} changes the blob"
            );
            assert_eq!(doc.history.depth(), depth + 1, "{id} is one undo step");
            assert_eq!(
                (
                    doc.mesh.vert_count(),
                    doc.mesh.edge_count(),
                    doc.mesh.face_count()
                ),
                counts,
                "{id} never changes the polygon count"
            );
            assert!(
                validate::check(&doc.mesh).is_ok(),
                "{id} keeps a valid mesh"
            );
            states.push((before_mesh, before_mask));
        }
        assert_ne!(doc.mesh, subdivided_cube().mesh, "the blob became a rock");
        assert!(doc.mask.is_empty());
        for (mesh, mask) in states.into_iter().rev() {
            call(&mut doc, "edit.undo", json!({}));
            assert_eq!(doc.mesh, mesh);
            assert_eq!(doc.mask, mask);
        }
        assert_eq!(doc.mesh, subdivided_cube().mesh);
    }

    #[test]
    fn paint_commands_paint_edit_undo_and_refuse_bad_input() {
        let mut doc = Document::default();
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
        assert_eq!(doc.paint.resolution(), 64);
        let res = doc.paint.resolution() as usize;
        let uv = (0..res * res)
            .find(|index| doc.paint.coverage()[*index] != 0)
            .map(|index| {
                [
                    ((index % res) as f32 + 0.5) / res as f32,
                    ((index / res) as f32 + 0.5) / res as f32,
                ]
            })
            .expect("covered texel");
        let depth = doc.history.depth();
        call(
            &mut doc,
            "paint.stroke",
            json!({
                "channel": "base",
                "layer": 0,
                "color": "#ff2010",
                "radius": 0.12,
                "dabs": [{"uv": [uv[0], uv[1]], "pressure": 1.0}]
            }),
        );
        assert!(doc.paint.painted_texels(Channel::Base, 0) > 0);
        assert_eq!(
            doc.history.depth(),
            depth + 1,
            "one stroke is one undo step"
        );
        let painted = doc.paint.clone();
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.paint.painted_texels(Channel::Base, 0), 0);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.paint, painted);

        call(
            &mut doc,
            "paint.set",
            json!({"channel": "base", "layer": 0, "name": "Red", "blend": "multiply", "opacity": 0.5}),
        );
        let layer = doc.paint.layer(Channel::Base, 0).expect("layer");
        assert_eq!(layer.name, "Red");
        assert_eq!(layer.blend, BlendMode::Multiply);
        assert_eq!(layer.opacity, 0.5);

        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "height", "layer": 1, "value": 1.0}),
        );
        assert!(doc.paint.painted_texels(Channel::Height, 1) > 0);
        let before_mirror = doc.paint.painted_texels(Channel::Height, 1);
        call(
            &mut doc,
            "paint.mirror",
            json!({"channel": "height", "layer": 1, "axis": "u"}),
        );
        assert!(doc.paint.painted_texels(Channel::Height, 1) >= before_mirror);

        let before_fail = doc.paint.clone();
        let before_depth = doc.history.depth();
        for (id, params) in [
            (
                "paint.stroke",
                json!({"channel": "nope", "dabs": [{"uv": [0.5, 0.5]}]}),
            ),
            (
                "paint.stroke",
                json!({"color": "red", "layer": 0, "dabs": [{"uv": [0.5, 0.5]}]}),
            ),
            ("paint.set", json!({"channel": "base", "layer": 4})),
            (
                "paint.fill",
                json!({"channel": "base", "layer": 0, "uv": [0.0, 0.0]}),
            ),
            (
                "paint.stroke",
                json!({"channel": "base", "layer": 0, "dabs": []}),
            ),
        ] {
            assert!(run(&mut doc, id, &params).is_err(), "{id} {params}");
            assert_eq!(doc.paint, before_fail, "{id} refused");
            assert_eq!(doc.history.depth(), before_depth, "{id} adds no history");
        }
        call(
            &mut doc,
            "paint.clear",
            json!({"channel": "height", "layer": 1}),
        );
        assert_eq!(doc.paint.painted_texels(Channel::Height, 1), 0);
        call(&mut doc, "paint.clear", json!({}));
        assert!(!doc.paint.clear_all(), "all layers are empty");
        call(
            &mut doc,
            "mesh.add_primitive",
            json!({"primitive": "plane"}),
        );
        assert!(!doc.paint.is_active(), "a new mesh clears stale paint");
    }

    #[test]
    fn painted_documents_save_load_export_and_check() {
        let mut doc = Document::default();
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
        let res = doc.paint.resolution() as usize;
        let uv = (0..res * res)
            .find(|index| doc.paint.coverage()[*index] != 0)
            .map(|index| {
                [
                    ((index % res) as f32 + 0.5) / res as f32,
                    ((index / res) as f32 + 0.5) / res as f32,
                ]
            })
            .expect("covered texel");
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "base", "layer": 0, "color": "#2040c0"}),
        );
        call(
            &mut doc,
            "paint.stroke",
            json!({
                "channel": "height",
                "layer": 0,
                "value": 1.0,
                "radius": 0.1,
                "dabs": [{"uv": [uv[0], uv[1]]}]
            }),
        );
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "occlusion", "layer": 0, "value": 0.5}),
        );
        call(
            &mut doc,
            "paint.fill",
            json!({"channel": "emissive", "layer": 0, "color": "#ff8020"}),
        );
        let error = run(
            &mut doc,
            "paint.fill",
            &json!({"channel": "glow", "value": 1.0}),
        )
        .expect_err("unknown paint channel");
        assert!(error.contains("occlusion or emissive"), "{error}");
        let report = check_document(&doc);
        assert!(report.ok, "{:?}", report.problems);
        assert_eq!(report.paint_resolution, 64);
        assert_eq!(report.paint_layers, 4);
        assert_eq!(report.paint_uv_problems, 0);

        let dir = std::env::temp_dir().join(format!("simp-tools-paint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("painted.simp");
        call(&mut doc, "io.save", json!({"path": path.to_string_lossy()}));
        let mut loaded = Document::default();
        call(
            &mut loaded,
            "io.load",
            json!({"path": path.to_string_lossy()}),
        );
        assert_eq!(loaded.paint, doc.paint);
        assert_eq!(loaded.mesh, doc.mesh);

        let glb = dir.join("painted.glb");
        call(
            &mut loaded,
            "io.export",
            json!({"path": glb.to_string_lossy(), "format": "glb"}),
        );
        let bytes = std::fs::read(&glb).expect("glb written");
        assert!(
            bytes.windows(8).any(|w| w == b"\x89PNG\r\n\x1a\n"),
            "GLB embeds PNG maps"
        );
        let glb_json = String::from_utf8_lossy(&bytes);
        assert!(glb_json.contains("\"occlusionTexture\""));
        assert!(glb_json.contains("\"emissiveTexture\""));
        assert!(glb_json.contains("\"emissiveFactor\""));
        let obj = dir.join("painted.obj");
        call(
            &mut loaded,
            "io.export",
            json!({"path": obj.to_string_lossy(), "format": "obj", "confirm_loss": true}),
        );
        let obj_text = std::fs::read_to_string(&obj).expect("obj written");
        assert!(obj_text.contains("vt "), "OBJ has UVs");
        assert!(obj_text.contains("/") && obj_text.contains("f "));
        let mtl_text = std::fs::read_to_string(dir.join("painted.mtl")).expect("mtl written");
        assert!(mtl_text.contains("map_Kd painted_base_color.png"));
        assert!(mtl_text.contains("norm painted_normal.png"));
        assert!(mtl_text.contains("map_Ke painted_emissive.png"));
        for name in [
            "painted_base_color.png",
            "painted_normal.png",
            "painted_roughness.png",
            "painted_metalness.png",
            "painted_emissive.png",
        ] {
            assert!(dir.join(name).exists(), "missing {name}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rig_commands_auto_bind_paint_pose_and_undo() {
        let mut doc = cube();
        assert!(
            run(&mut doc, "rig.distance_weights", &json!({})).is_err(),
            "needs bones first"
        );
        call(&mut doc, "rig.auto_bone", json!({}));
        assert_eq!(doc.rig.skeleton().bone_count(), 4);
        assert_eq!(doc.pose.bone_count(), 4);
        doc.rig.validate(doc.mesh.vert_count()).expect("bound rig");
        assert_eq!(doc.last_command.as_deref(), Some("rig.auto_bone"));
        let auto_weights = doc.rig.weights().clone();
        call(&mut doc, "rig.distance_weights", json!({"power": 2.0}));
        assert_ne!(doc.rig.weights(), &auto_weights);
        doc.rig.validate(doc.mesh.vert_count()).expect("rebound");

        let point = doc.mesh.positions().next().expect("vertex");
        call(
            &mut doc,
            "rig.weight_paint",
            json!({
                "bone": 0,
                "dabs": [{"center": point.to_array(), "radius": 0.5, "strength": 1.0, "weight": 1.0}]
            }),
        );
        assert!((doc.rig.weights().weight_for(0, 0) - 1.0).abs() < 1e-5);
        doc.rig.validate(doc.mesh.vert_count()).expect("painted");
        call(
            &mut doc,
            "rig.weight_paint",
            json!({
                "bone": 0,
                "mode": "erase",
                "center": point.to_array(),
                "radius": 0.5,
                "strength": 1.0
            }),
        );
        assert_eq!(
            doc.rig.weights().weight_for(0, 0),
            1.0,
            "erasing keeps a vertex's last bone"
        );
        assert!(run(&mut doc, "rig.weight_paint", &json!({"bone": 0})).is_err());
        assert!(
            run(
                &mut doc,
                "rig.weight_paint",
                &json!({"bone": 0, "center": [0, 0, 0], "mode": "smear"})
            )
            .is_err()
        );
        assert!(
            run(
                &mut doc,
                "rig.weight_paint",
                &json!({"bone": 9, "center": [0, 0, 0]})
            )
            .is_err()
        );

        let rest = doc.deformed_positions().expect("rest positions");
        assert_eq!(rest, doc.mesh.positions().collect::<Vec<_>>());
        call(
            &mut doc,
            "rig.pose",
            json!({"bone": 0, "rotation": [0.0, 90.0, 0.0], "translation": [0.2, 0.0, 0.0]}),
        );
        assert!(!doc.pose.is_rest());
        assert!((doc.pose.bone(0).unwrap().translation.x - 0.2).abs() < 1e-5);
        let deformed = doc.deformed_positions().expect("deformed");
        assert_ne!(deformed, rest);
        assert!(run(&mut doc, "rig.pose", &json!({"bone": 0})).is_err());
        assert!(
            run(
                &mut doc,
                "rig.pose",
                &json!({"bone": 99, "rotation": [0, 0, 0]})
            )
            .is_err()
        );
        call(&mut doc, "rig.reset_pose", json!({}));
        assert!(doc.pose.is_rest());
        assert_eq!(doc.deformed_positions().expect("rest again"), rest);
        call(&mut doc, "edit.undo", json!({}));
        assert!(!doc.pose.is_rest(), "undo restores the pose");
        call(&mut doc, "edit.undo", json!({}));
        assert!(doc.pose.is_rest(), "undo returns to the rest pose");
        assert_eq!(doc.rig.weights().weight_for(0, 0), 1.0);
        call(&mut doc, "edit.undo", json!({}));
        assert_ne!(
            doc.rig.weights().weight_for(0, 0),
            1.0,
            "undo removes the weight-paint step"
        );

        // Save and load keep the rig and pose.
        call(
            &mut doc,
            "rig.pose",
            json!({"bone": 0, "rotation": [0.0, 30.0, 0.0], "translation": [0.1, 0.2, 0.3]}),
        );
        let path = std::env::temp_dir().join(format!(
            "simp-rig-round-trip-{}-{}.simp",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        call(&mut doc, "io.save", json!({"path": path.to_string_lossy()}));
        let mut loaded = Document::default();
        call(
            &mut loaded,
            "io.load",
            json!({"path": path.to_string_lossy()}),
        );
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.rig, doc.rig);
        assert_eq!(loaded.pose, doc.pose);
        loaded
            .rig
            .validate(loaded.mesh.vert_count())
            .expect("loaded rig");
        let report = check_document(&loaded);
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.rig_bones, 4);
        assert_eq!(report.rig_weighted_vertices, loaded.mesh.vert_count());
        assert_eq!(report.rig_unweighted_vertices, 0);
        assert_eq!(report.rig_bad_weight_sums, 0);
        assert_eq!(report.rig_problems, 0);

        let mut empty = Document::default();
        assert!(run(&mut empty, "rig.auto_bone", &json!({})).is_err());
        call(
            &mut empty,
            "mesh.add_primitive",
            json!({"primitive": "cube"}),
        );
        call(&mut empty, "rig.auto_bone", json!({}));
        call(
            &mut empty,
            "mesh.add_primitive",
            json!({"primitive": "plane"}),
        );
        assert_eq!(
            empty.rig.skeleton().bone_count(),
            0,
            "replacing the mesh resets the rig and pose"
        );
        assert_eq!(empty.pose.bone_count(), 0);
    }

    #[test]
    fn whole_transform_moves_the_rig_and_a_partial_transform_keeps_it() {
        let mut doc = cube();
        run(&mut doc, "rig.auto_bone", &json!({})).expect("auto bone");
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.5, "position": [0.0, 0.5, 0.0], "rotation": [20.0, 0.0, 0.0]}),
        );
        let weights = doc.rig.weights().clone();
        let bones = doc.rig.skeleton().bone_count();
        let head = doc.rig.skeleton().bone(0).head();
        let keys = doc.animation.paths().len();
        assert!(keys > 0, "a keyframe path exists before the edit");
        assert!(!doc.pose.is_rest(), "the pose follows the key");
        run(&mut doc, "select.all", &json!({})).expect("select all");
        run(
            &mut doc,
            "mesh.transform",
            &json!({"translate": [2.0, 1.0, 0.0]}),
        )
        .expect("whole transform");
        assert!(
            doc.rig
                .skeleton()
                .bone(0)
                .head()
                .distance(head + Vec3::new(2.0, 1.0, 0.0))
                < 1e-4
        );
        assert_eq!(doc.rig.weights(), &weights, "weights follow a rigid move");
        doc.rig
            .validate(doc.mesh.vert_count())
            .expect("moved rig valid");

        // A partial move keeps the vertex count: weights are per vertex and
        // skinning works from the rest bones, so the rig, pose and keys stay
        // valid on the edited shape and are kept.
        doc.selection = Selection::faces([FaceId::new(0)]);
        let before: Vec<Vec3> = doc.mesh.positions().collect();
        run(
            &mut doc,
            "mesh.transform",
            &json!({"translate": [0.0, 0.5, 0.0]}),
        )
        .expect("partial transform");
        let moved: Vec<Vec3> = doc.mesh.positions().collect();
        assert_ne!(before, moved, "the partial transform moved vertices");
        assert_eq!(doc.rig.skeleton().bone_count(), bones, "the rig is kept");
        assert_eq!(doc.rig.weights(), &weights, "the weights are kept");
        assert!(!doc.pose.is_rest(), "the pose is kept");
        assert_eq!(doc.animation.paths().len(), keys, "the key paths are kept");
        doc.rig
            .validate(doc.mesh.vert_count())
            .expect("kept rig valid");
        let posed = doc.deformed_positions().expect("posed positions");
        assert_eq!(posed.len(), moved.len());
        assert_ne!(posed, moved, "the kept pose still deforms the moved shape");

        // A topology change no longer fits the weights and clears the rig.
        doc.selection = Selection::faces([FaceId::new(0)]);
        call(&mut doc, "mesh.extrude", json!({"distance": 0.5}));
        assert!(doc.rig.skeleton().is_empty(), "extrude clears the rig");
        assert!(doc.pose.is_rest());
        assert!(doc.animation.is_empty(), "extrude clears the key paths");

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.rig.weights(), &weights);
        assert!(!doc.rig.skeleton().is_empty());
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.rig.weights(), &weights);
        assert!(!doc.rig.skeleton().is_empty());
    }

    #[test]
    fn rig_tools_add_edit_and_remove_bones_with_valid_weights() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        assert_eq!(doc.rig.skeleton().bone_count(), 1);
        assert_eq!(doc.rig.skeleton().bone(0).name(), "root");
        let report = check_document(&doc);
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.rig_unweighted_vertices, 0);

        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "top", "parent": 0, "head": [0.0, 1.0, 0.0], "tail": [0.0, 2.0, 0.0]}),
        );
        assert_eq!(doc.rig.skeleton().bone_count(), 2);
        assert_eq!(doc.rig.skeleton().bone(1).parent(), Some(0));

        call(
            &mut doc,
            "rig.edit_bone",
            json!({"bone": 1, "name": "head", "head": [0.0, 1.2, 0.0], "tail": [0.0, 2.2, 0.0]}),
        );
        assert_eq!(doc.rig.skeleton().bone(1).name(), "head");
        assert!(
            doc.rig
                .skeleton()
                .bone(1)
                .head()
                .distance(Vec3::new(0.0, 1.2, 0.0))
                < 1e-5
        );
        assert!(run(&mut doc, "rig.edit_bone", &json!({"bone": 1})).is_err());
        assert!(run(&mut doc, "rig.remove_bone", &json!({"bone": 9})).is_err());

        let depth = doc.history.depth();
        call(&mut doc, "rig.remove_bone", json!({"bone": 1}));
        assert_eq!(doc.rig.skeleton().bone_count(), 1);
        assert_eq!(doc.history.depth(), depth + 1, "remove is one undo step");
        let report = check_document(&doc);
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.rig_unweighted_vertices, 0);
        doc.rig.validate(doc.mesh.vert_count()).expect("rig valid");
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.rig.skeleton().bone(1).name(), "head");
    }

    #[test]
    fn rig_connected_edit_and_rotation_keys_save_and_load() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "child", "parent": 0, "head": [0.0, 1.0, 0.0], "tail": [0.0, 2.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.edit_bone",
            json!({
                "bone": 0,
                "tail": [0.5, 1.0, 0.0],
                "connected": true,
                "part": "tail"
            }),
        );
        assert_eq!(doc.rig.skeleton().bone(0).tail(), Vec3::new(0.5, 1.0, 0.0));
        assert_eq!(doc.rig.skeleton().bone(1).head(), Vec3::new(0.5, 1.0, 0.0));
        assert!(doc.rig.skeleton().is_connected(1));

        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 2.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 90.0]}),
        );
        assert_eq!(doc.animation.keys(0).len(), 2);
        assert!(
            doc.animation.keys(0)[1]
                .rotation
                .angle_between(Quat::IDENTITY)
                > 1.0,
            "the rotation key is stored"
        );
        call(&mut doc, "rig.evaluate", json!({"time": 1.0}));
        let turned = doc.pose.bone(0).expect("root pose").rotation;
        let expected = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
        assert!(
            turned.angle_between(expected) < 0.02,
            "mid-way pose is 45 degrees: {turned:?}"
        );

        let bytes = doc.to_simp_bytes().expect("save rotated animation");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "rotation.simp")
            .expect("load rotated animation");
        assert_eq!(loaded.animation, doc.animation);
        assert_eq!(loaded.rig, doc.rig);
        assert_eq!(loaded.pose, doc.pose);

        call(&mut doc, "rig.clear_path", json!({"bone": 0}));
        let cleared = doc.pose.bone(0).expect("root pose");
        assert!(cleared.rotation.angle_between(Quat::IDENTITY) < 1e-4);
        assert_eq!(cleared.translation, Vec3::ZERO);
    }

    #[test]
    fn rig_move_key_retimes_evaluates_persists_and_undoes() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 2.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 90.0]}),
        );
        let before_animation = doc.animation.clone();
        let before_pose = doc.pose.clone();
        let depth = doc.history.depth();

        call(
            &mut doc,
            "rig.move_key",
            json!({"bone": 0, "from": 2.0, "to": 1.5, "time": 1.0}),
        );
        assert_eq!(doc.last_command.as_deref(), Some("rig.move_key"));
        assert_eq!(doc.history.depth(), depth + 1, "move key is one undo step");
        let keys = doc.animation.keys(0);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[1].time, 1.5);
        let turned = doc.pose.bone(0).expect("root pose").rotation;
        let expected = Quat::from_rotation_z(std::f32::consts::PI / 3.0);
        assert!(
            turned.angle_between(expected) < 0.02,
            "moving the 90 degree key to 1.5 s makes 1.0 s pose 60 degrees: {turned:?}"
        );

        let bytes = doc.to_simp_bytes().expect("save moved key");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "moved.simp")
            .expect("load moved key");
        assert_eq!(loaded.animation, doc.animation);
        assert_eq!(loaded.pose, doc.pose);

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.animation, before_animation);
        assert_eq!(doc.pose, before_pose);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.animation.keys(0)[1].time, 1.5);

        let before = doc.animation.clone();
        for (params, needle) in [
            (json!({"bone": 0, "from": 5.0, "to": 1.0}), "no key near"),
            (
                json!({"bone": 0, "from": 1.5, "to": 601.0}),
                "between 0 and 600 s",
            ),
            (json!({"bone": 3, "from": 1.5, "to": 1.0}), "out of range"),
        ] {
            let error = run(&mut doc, "rig.move_key", &params).expect_err("bad move must fail");
            assert!(error.contains(needle), "{error}");
            assert_eq!(doc.animation, before);
        }
    }

    #[test]
    fn rig_clear_path_reevaluates_remaining_paths_at_time() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "child", "parent": 0, "head": [0.0, 1.0, 0.0], "tail": [0.0, 2.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 2.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 90.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 1, "time": 0.0, "position": [0.0, 1.0, 0.0], "rotation": [0.0, 0.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 1, "time": 2.0, "position": [0.0, 1.0, 0.0], "rotation": [0.0, 0.0, 0.0]}),
        );
        call(&mut doc, "rig.evaluate", json!({"time": 1.0}));
        let child_key = Vec3::new(0.0, 1.0, 0.0);
        let child_head =
            simp_core::rig::posed_bone_head(&doc.rig, &doc.pose, 1).expect("posed child head");
        assert!(child_head.distance(child_key) < 1e-3);

        // Clearing the parent path resets the parent and re-applies the child
        // path from rest at the same time, so the child stays on its key.
        call(&mut doc, "rig.clear_path", json!({"bone": 0, "time": 1.0}));
        let root = doc.pose.bone(0).expect("root pose");
        assert!(root.rotation.angle_between(Quat::IDENTITY) < 1e-4);
        assert_eq!(root.translation, Vec3::ZERO);
        let child_head = simp_core::rig::posed_bone_head(&doc.rig, &doc.pose, 1)
            .expect("posed child head after clear");
        assert!(
            child_head.distance(child_key) < 1e-3,
            "child stayed on its keyed model position: {child_head:?}"
        );

        call(&mut doc, "rig.clear_path", json!({"bone": 1, "time": 1.0}));
        assert!(doc.animation.is_empty());
        assert!(doc.pose.is_rest());
    }

    #[test]
    fn anim_presets_replace_keyed_paths_evaluate_persist_and_undo() {
        let mut doc = cube();
        call(&mut doc, "rig.auto_bone", json!({}));
        let bones = doc.rig.skeleton().bone_count();
        assert!(bones >= 4);
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, -0.5, 0.0], "rotation": [0.0, 0.0, 15.0]}),
        );
        let old_animation = doc.animation.clone();
        let old_pose = doc.pose.clone();
        let depth = doc.history.depth();

        call(
            &mut doc,
            "anim.add_preset",
            json!({"preset": "walk", "time": 0.25}),
        );
        assert_eq!(doc.last_command.as_deref(), Some("anim.add_preset"));
        assert_eq!(doc.history.depth(), depth + 1, "preset is one undo step");
        assert_ne!(doc.animation, old_animation, "preset replaces old keys");
        doc.animation.validate(bones).expect("valid preset paths");
        assert!(!doc.animation.is_empty());
        let mut paths = doc.animation.paths().len();
        assert!(paths >= 2, "preset keys several core bones");
        for path in doc.animation.paths() {
            assert!(path.bone < bones);
            assert_eq!(path.keys.len(), 9);
            let first = path.keys[0];
            let last = path.keys[path.keys.len() - 1];
            assert!(first.time.abs() < 1e-6);
            assert!((last.time - AnimationPreset::Walk.duration()).abs() < 1e-5);
            assert!(first.position.distance(last.position) < 1e-5);
            assert!(first.rotation.angle_between(last.rotation) < 1e-5);
        }
        let rest_head = doc.rig.skeleton().bone(0).head();
        let posed_head =
            simp_core::rig::posed_bone_head(&doc.rig, &doc.pose, 0).expect("posed root head");
        assert!(
            posed_head.distance(rest_head) > 0.01,
            "walk evaluates its root bob at 0.25 s: {posed_head:?} vs {rest_head:?}"
        );

        let bytes = doc.to_simp_bytes().expect("save preset");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "preset.simp")
            .expect("load preset");
        assert_eq!(loaded.animation, doc.animation);
        assert_eq!(loaded.pose, doc.pose);

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.animation, old_animation, "undo restores old paths");
        assert_eq!(doc.pose, old_pose, "undo restores old pose");

        let before = doc.animation.clone();
        let error = run(&mut doc, "anim.add_preset", &json!({"preset": "dance"}))
            .expect_err("unknown preset must fail");
        assert!(error.contains("unknown animation preset"), "{error}");
        assert_eq!(doc.animation, before);
        let error = run(
            &mut doc,
            "anim.add_preset",
            &json!({"preset": "walk", "time": 600.1}),
        )
        .expect_err("time above the schema maximum must fail");
        assert!(error.contains("600 s or less"), "{error}");
        assert_eq!(doc.animation, before);

        for preset in AnimationPreset::ALL {
            call(
                &mut doc,
                "anim.add_preset",
                json!({"preset": preset.name()}),
            );
            assert_eq!(doc.last_command.as_deref(), Some("anim.add_preset"));
            assert!(!doc.animation.is_empty(), "{} keys paths", preset.name());
            doc.animation.validate(bones).expect("valid preset");
            paths = doc.animation.paths().len();
            assert!(paths >= 1);
        }

        let mut empty = Document::default();
        let error = run(&mut empty, "anim.add_preset", &json!({"preset": "idle"}))
            .expect_err("an empty rig has no preset bones");
        assert!(error.contains("skeleton"), "{error}");
    }

    #[test]
    fn keyframe_without_rotation_loads_as_identity() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 90.0]}),
        );
        let bytes = doc.to_simp_bytes().expect("save rotation key");
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        let key = &mut value["animation"]["paths"][0]["keys"][0];
        key.as_object_mut().expect("key object").remove("rotation");
        let legacy = serde_json::to_vec(&value).expect("legacy json");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&legacy, "legacy.simp")
            .expect("load old keyframe without rotation");
        let keys = loaded.animation.keys(0);
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].rotation, Quat::IDENTITY);
        assert_eq!(keys[0].position, Vec3::ZERO);
        call(&mut loaded, "rig.evaluate", json!({"time": 0.0}));
        assert!(
            loaded.pose.is_rest(),
            "a legacy key without rotation evaluates as rest"
        );
    }

    #[test]
    fn rig_keyframes_evaluate_persist_and_clear() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "child", "parent": 0, "head": [0.0, 1.0, 0.0], "tail": [0.0, 2.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, 0.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 2.0, "position": [2.0, 0.0, 0.0]}),
        );
        assert_eq!(doc.animation.keys(0).len(), 2);
        let head = simp_core::rig::posed_bone_head(&doc.rig, &doc.pose, 0).expect("posed head");
        assert!(head.distance(Vec3::new(2.0, 0.0, 0.0)) < 1e-4);

        call(&mut doc, "rig.evaluate", json!({"time": 1.0}));
        let head = simp_core::rig::posed_bone_head(&doc.rig, &doc.pose, 0).expect("posed head");
        assert!(
            head.distance(Vec3::X) < 1e-4,
            "mid-path head is at {head:?}"
        );

        // Save and load keep the rig, pose and keyed paths.
        let bytes = doc.to_simp_bytes().expect("save animated doc");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "animated.simp")
            .expect("load animated doc");
        assert_eq!(loaded.animation, doc.animation);
        assert_eq!(loaded.pose, doc.pose);
        assert_eq!(loaded.rig, doc.rig);
        loaded
            .rig
            .validate(loaded.mesh.vert_count())
            .expect("loaded rig valid");

        // Add a second path, then removing the root shifts the child path.
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 1, "time": 0.0, "position": [0.0, 1.0, 0.0]}),
        );
        call(&mut doc, "rig.remove_bone", json!({"bone": 0}));
        assert!(doc.animation.has_path(0), "child path shifted to bone 0");
        assert_eq!(doc.animation.key_count(), 1);
        call(&mut doc, "rig.clear_path", json!({"bone": 0}));
        assert!(doc.animation.is_empty());
        assert!(run(&mut doc, "rig.clear_path", &json!({"bone": 0})).is_err());
        assert!(run(&mut doc, "rig.remove_key", &json!({"bone": 0, "time": 0.0})).is_err());
        assert!(run(&mut doc, "rig.evaluate", &json!({"time": 0.0})).is_err());
    }

    #[test]
    fn hair_set_model_and_stiffness_validate_and_affect_growth() {
        let mut doc = cube();
        call(
            &mut doc,
            "hair.set",
            json!({"model": "leaves", "stiffness": 0.25}),
        );
        assert_eq!(doc.hair.settings().model, simp_core::HairModel::Leaves);
        assert!((doc.hair.settings().stiffness - 0.25).abs() < 1e-6);
        call(&mut doc, "hair.grow", json!({"count": 8}));
        assert_eq!(doc.hair.guide_count(), 8);
        assert!(doc.hair.ribbon_problem().is_none());
        for bad in [json!({"model": "wire"}), json!({"stiffness": 2.0})] {
            assert!(
                run(&mut doc, "hair.set", &bad).is_err(),
                "bad hair.set must fail: {bad}"
            );
        }
        assert_eq!(doc.hair.settings().model, simp_core::HairModel::Leaves);
    }

    #[test]
    fn camera_commands_key_sample_persist_and_undo() {
        let mut doc = cube();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "camera.set_key",
            json!({"time": 0.0, "target": [0.0, 0.0, 0.0], "distance": 3.0, "yaw": 0.7, "pitch": 0.5}),
        );
        assert_eq!(doc.last_command.as_deref(), Some("camera.set_key"));
        assert_eq!(
            doc.history.depth(),
            depth + 1,
            "camera key is one undo step"
        );
        call(
            &mut doc,
            "camera.set_key",
            json!({"time": 2.0, "target": [0.0, 2.0, 0.0], "distance": 5.0, "yaw": 1.0, "pitch": 0.2}),
        );
        assert_eq!(doc.camera.key_count(), 2);
        let middle = doc.camera.sample(1.0).expect("sampled camera");
        assert!(middle.target.distance(Vec3::new(0.0, 1.0, 0.0)) < 1e-5);
        assert!((middle.distance - 4.0).abs() < 1e-5);
        assert!((middle.yaw - 0.85).abs() < 1e-5);
        assert!((middle.pitch - 0.35).abs() < 1e-5);

        // Omitted fields keep the sampled values at the new key time.
        call(
            &mut doc,
            "camera.set_key",
            json!({"time": 1.0, "target": [0.0, 1.0, 0.0]}),
        );
        let key = doc
            .camera
            .keys()
            .iter()
            .find(|key| (key.time - 1.0).abs() < 1e-6)
            .expect("key at 1 s");
        assert!(key.target.distance(Vec3::new(0.0, 1.0, 0.0)) < 1e-5);
        assert!((key.distance - 4.0).abs() < 1e-5);
        assert!((key.yaw - 0.85).abs() < 1e-5);
        assert!((key.pitch - 0.35).abs() < 1e-5);
        assert_eq!(doc.camera.key_count(), 3);

        let bytes = doc.to_simp_bytes().expect("save camera keys");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "camera.simp")
            .expect("load camera keys");
        assert_eq!(loaded.camera, doc.camera);

        let before = doc.camera.clone();
        for (params, needle) in [
            (json!({"time": 601.0}), "between 0 and 600 s"),
            (json!({"time": 3.0, "distance": 0.1}), "between 0.2 and 200"),
            (json!({"time": 3.0, "pitch": 2.0}), "pitch"),
        ] {
            let error = run(&mut doc, "camera.set_key", &params).expect_err("bad camera key");
            assert!(error.contains(needle), "{error}");
            assert_eq!(doc.camera, before);
        }

        call(&mut doc, "camera.remove_key", json!({"time": 1.03}));
        assert_eq!(doc.camera.key_count(), 2);
        let error = run(&mut doc, "camera.remove_key", &json!({"time": 1.5}))
            .expect_err("no key near 1.5 s");
        assert!(error.contains("no camera key"), "{error}");
        call(&mut doc, "camera.clear", json!({}));
        assert!(doc.camera.is_empty());
        let error = run(&mut doc, "camera.clear", &json!({})).expect_err("already clear");
        assert!(error.contains("no camera keys"), "{error}");

        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.camera.key_count(), 2, "undo restores cleared keys");
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.camera.key_count(), 3, "undo restores removed key");
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.camera.key_count(), 2);
    }

    #[test]
    fn part_visibility_commands_key_selection_persist_and_undo() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube"}),
        );
        assert_eq!(doc.mesh.face_count(), 12);
        assert_eq!(
            doc.mesh.face_parts(),
            vec![0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1]
        );
        let depth = doc.history.depth();
        // The appended part is selected, so part can be omitted.
        call(
            &mut doc,
            "part.set_key",
            json!({"time": 0.5, "visible": false}),
        );
        assert_eq!(doc.last_command.as_deref(), Some("part.set_key"));
        assert_eq!(
            doc.history.depth(),
            depth + 1,
            "visibility key is one undo step"
        );
        assert!(doc.part_visibility.is_visible(0, 0.5));
        assert!(
            doc.part_visibility.is_visible(1, 0.0),
            "visible before first key"
        );
        assert!(!doc.part_visibility.is_visible(1, 0.5));
        let faces = doc.visible_faces_at(0.5).expect("visible mask");
        assert!(faces[..6].iter().all(|visible| *visible));
        assert!(faces[6..].iter().all(|visible| !*visible));
        assert!(doc.visible_faces_at(0.0).unwrap().iter().all(|v| *v));

        // Appending a third part keeps existing keys; the new part is visible.
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube"}),
        );
        assert_eq!(doc.mesh.face_count(), 18);
        assert_eq!(doc.part_visibility.key_count(), 1);
        let faces = doc.visible_faces_at(0.5).unwrap();
        assert!(faces[..6].iter().all(|v| *v));
        assert!(faces[6..12].iter().all(|v| !*v));
        assert!(faces[12..].iter().all(|v| *v));

        // Transform keeps the keys; a key on part 0 hides it from 0 s.
        call(&mut doc, "select.all", json!({"mode": "face"}));
        call(
            &mut doc,
            "mesh.transform",
            json!({"translate": [0.0, 0.25, 0.0]}),
        );
        assert_eq!(doc.part_visibility.key_count(), 1);
        call(
            &mut doc,
            "part.set_key",
            json!({"part": 0, "time": 0.0, "visible": false}),
        );
        let faces = doc.visible_faces_at(0.0).unwrap();
        assert!(!faces[0]);
        assert!(faces[6], "part 1 is visible before its 0.5 s key");
        call(
            &mut doc,
            "part.remove_key",
            json!({"part": 0, "time": 0.02}),
        );
        assert!(!doc.part_visibility.has_keys(0));

        let bytes = doc.to_simp_bytes().expect("save visibility keys");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "visibility.simp")
            .expect("load visibility keys");
        assert_eq!(loaded.part_visibility, doc.part_visibility);
        assert_eq!(loaded.visible_faces_at(0.5), doc.visible_faces_at(0.5));

        call(&mut doc, "part.clear", json!({}));
        assert!(doc.part_visibility.is_empty());
        let error = run(&mut doc, "part.clear", &json!({})).expect_err("already clear");
        assert!(error.contains("no visibility keys"), "{error}");
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.part_visibility.key_count(), 1, "undo restores keys");

        let before = doc.part_visibility.clone();
        for (params, needle) in [
            (
                json!({"part": 9, "time": 0.0, "visible": false}),
                "out of range",
            ),
            (
                json!({"part": 0, "time": 601.0, "visible": false}),
                "between 0 and 600",
            ),
            (
                json!({"part": 0, "time": 0.5, "visible": false}),
                "needs a part index",
            ),
        ] {
            let result = if params["part"] == 0 && params["time"] == 0.5 {
                doc.selection.clear();
                run(
                    &mut doc,
                    "part.set_key",
                    &json!({"time": 0.5, "visible": false}),
                )
            } else {
                run(&mut doc, "part.set_key", &params)
            };
            let error = result.expect_err("bad visibility key must fail");
            assert!(error.contains(needle), "{error}");
            assert_eq!(doc.part_visibility, before);
        }
        // Only 2 parts exist for key targeting; part 2 after adding a third
        // was removed by undo before this check, so use the current count.
        let error = run(
            &mut doc,
            "part.remove_key",
            &json!({"part": 0, "time": 0.5}),
        )
        .expect_err("no key near 0.5 s for part 0");
        assert!(error.contains("no visibility key"), "{error}");

        // A topology change clears stale part indices, and undo restores them.
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        assert!(doc.part_visibility.is_empty());
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.part_visibility, before);
    }

    #[test]
    fn marker_commands_set_move_remove_clear_persist_and_undo() {
        let mut doc = cube();
        let depth = doc.history.depth();
        call(
            &mut doc,
            "marker.set",
            json!({"name": "Start", "time": 0.0}),
        );
        assert_eq!(doc.last_command.as_deref(), Some("marker.set"));
        assert_eq!(
            doc.history.depth(),
            depth + 1,
            "marker set is one undo step"
        );
        call(
            &mut doc,
            "marker.set",
            json!({"name": " Stop ", "time": 1.25}),
        );
        call(&mut doc, "marker.set", json!({"name": "walk", "time": 0.0}));
        assert_eq!(doc.markers.markers().len(), 3);
        let names: Vec<&str> = doc
            .markers
            .markers()
            .iter()
            .map(|marker| marker.name.as_str())
            .collect();
        assert_eq!(names, ["Start", "walk", "Stop"]);

        // Setting an existing name moves that marker.
        call(&mut doc, "marker.set", json!({"name": "Stop", "time": 0.5}));
        assert_eq!(doc.markers.markers().len(), 3);
        assert_eq!(doc.markers.marker("Stop").expect("stop").time, 0.5);
        assert!(
            !doc.has_animation_keys(),
            "markers alone do not make a playable clip"
        );
        assert!((doc.animation_end_time() - 0.5).abs() < 1e-6);

        // Markers survive save and load, plain and painted.
        let bytes = doc.to_simp_bytes().expect("save markers");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "markers.simp")
            .expect("load markers");
        assert_eq!(loaded.markers, doc.markers);

        call(&mut doc, "marker.remove", json!({"name": "walk"}));
        assert_eq!(doc.markers.markers().len(), 2);
        let before = doc.markers.clone();
        for (params, needle) in [
            (json!({}), "needs a name or a time"),
            (json!({"name": "missing"}), "no marker named"),
            (json!({"name": "Stop", "time": 1.0}), "not near"),
            (json!({"time": 2.0}), "no marker within"),
        ] {
            let error = run(&mut doc, "marker.remove", &params).expect_err("bad remove");
            assert!(error.contains(needle), "{error}");
            assert_eq!(doc.markers, before, "failed remove leaves markers alone");
        }

        // Removing by time takes the nearest marker within 0.05 s.
        call(&mut doc, "marker.remove", json!({"time": 0.53}));
        assert_eq!(doc.markers.markers().len(), 1);
        assert_eq!(doc.markers.marker("Start").expect("start").time, 0.0);

        let before = doc.markers.clone();
        for (params, needle) in [
            (json!({"name": "Late", "time": 601.0}), "at most 600 s"),
            (json!({"name": "Late", "time": -1.0}), "zero or greater"),
            (json!({"name": "  ", "time": 1.0}), "must not be empty"),
            (json!({"name": "x".repeat(65), "time": 1.0}), "at most 64"),
        ] {
            let error = run(&mut doc, "marker.set", &params).expect_err("bad set");
            assert!(error.contains(needle), "{error}");
            assert_eq!(doc.markers, before, "failed set leaves markers alone");
        }

        call(&mut doc, "marker.clear", json!({}));
        assert!(doc.markers.is_empty());
        let error = run(&mut doc, "marker.clear", &json!({})).expect_err("already clear");
        assert!(error.contains("no markers"), "{error}");
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(
            doc.markers.markers().len(),
            1,
            "undo restores cleared marker"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(
            doc.markers.markers().len(),
            2,
            "undo restores removed marker"
        );
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.markers.markers().len(), 1);

        // Replacing the mesh clears markers like the animation, and undo keeps
        // them recoverable.
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        assert!(doc.markers.is_empty());
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.markers.markers().len(), 1);
    }

    #[test]
    fn rig_scale_keys_pose_interpolate_deform_save_and_undo() {
        let mut doc = cube();
        call(
            &mut doc,
            "rig.add_bone",
            json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 0.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "scale": 1.0}),
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 2.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "scale": 2.0}),
        );
        assert_eq!(doc.animation.keys(0)[1].scale, Vec3::splat(2.0));
        call(&mut doc, "rig.evaluate", json!({"time": 1.0}));
        let scale = doc.pose.bone(0).expect("root pose").scale;
        assert!((scale.x - 1.5).abs() < 1e-5, "mid scale {scale:?}");
        let positions = doc.deformed_positions().expect("deformed");
        let top = positions
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((top - 0.75).abs() < 1e-4, "scaled cube top is {top}");

        // An omitted scale inherits the current pose scale.
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 3.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0]}),
        );
        let inherited = doc.animation.keys(0)[2].scale;
        assert!(
            (inherited.x - 1.5).abs() < 1e-5,
            "inherited scale {inherited:?}"
        );
        call(
            &mut doc,
            "rig.set_key",
            json!({"bone": 0, "time": 4.0, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 3.0, 1.0]}),
        );
        assert_eq!(doc.animation.keys(0)[3].scale, Vec3::new(1.0, 3.0, 1.0));

        let pose_before_rig_pose = doc.pose.clone();
        call(&mut doc, "rig.pose", json!({"bone": 0, "scale": 2.5}));
        assert_eq!(doc.pose.bone(0).expect("root pose").scale, Vec3::splat(2.5));
        let bytes = doc.to_simp_bytes().expect("save scale keys");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("\"scale\""), "scale saved");
        let mut loaded = Document::default();
        loaded
            .load_simp_bytes(&bytes, "scale.simp")
            .expect("load scale keys");
        assert_eq!(loaded.animation, doc.animation);
        assert_eq!(loaded.pose, doc.pose);

        let before_animation = doc.animation.clone();
        for (params, needle) in [
            (json!({"bone": 0, "time": 0.0, "scale": 0.0}), "scale"),
            (json!({"bone": 0, "time": 0.0, "scale": -1.0}), "scale"),
            (
                json!({"bone": 0, "time": 0.0, "scale": [1.0, 0.0, 1.0]}),
                "scale",
            ),
        ] {
            let error = run(&mut doc, "rig.set_key", &params).expect_err("bad scale key");
            assert!(error.contains(needle), "{error}");
            assert_eq!(doc.animation, before_animation);
        }
        let before_pose = doc.pose.clone();
        let error = run(&mut doc, "rig.pose", &json!({"bone": 0, "scale": 0.0}))
            .expect_err("bad pose scale");
        assert!(error.contains("scale"), "{error}");
        assert_eq!(doc.pose, before_pose);
        let depth = doc.history.depth();
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.pose, pose_before_rig_pose, "undo restores pose scale");
        assert_eq!(doc.history.depth(), depth - 1);
    }

    #[test]
    fn visible_faces_follow_live_tessellation_preview() {
        let mut doc = cube();
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube"}),
        );
        call(
            &mut doc,
            "part.set_key",
            json!({"part": 1, "time": 0.0, "visible": false}),
        );
        call(
            &mut doc,
            "mesh.tessellate",
            json!({"levels": 1, "target": "whole", "bake": false}),
        );
        assert_eq!(doc.tessellation.level, 1);
        let preview = doc.effective_mesh().expect("preview mesh");
        assert_eq!(preview.face_count(), 48);
        let mask = doc
            .visible_faces_for_mesh(&preview, 0.0)
            .expect("mapped visibility mask");
        assert_eq!(mask.len(), 48);
        assert!(mask[..24].iter().all(|visible| *visible));
        assert!(mask[24..].iter().all(|visible| !*visible));
        let triangles = preview.to_triangles_visible(Some(&mask));
        assert_eq!(
            triangles.triangle_count(),
            48,
            "half the preview faces draw"
        );
        let (_, max) = triangles.bounds().expect("visible bounds");
        assert!(
            max.x <= 0.6,
            "hidden preview part is outside bounds: {max:?}"
        );
    }

    #[test]
    fn hair_transform_keys_scale_rotate_and_translate_about_roots() {
        let mut doc = cube();
        call(&mut doc, "hair.grow", json!({"count": 8}));
        let original = doc.hair.clone();
        let root = original.guides()[0].root();
        let tip = original.guides()[0].tip();

        call(&mut doc, "hair.set_key", json!({"time": 0.0, "scale": 0.5}));
        call(
            &mut doc,
            "hair.set_key",
            json!({
                "time": 1.0,
                "translate": [0.0, 0.2, 0.0],
                "rotate": [0.0, 0.0, 90.0],
                "scale": [1.0, 2.0, 1.0]
            }),
        );
        assert!(doc.has_animation_keys());
        assert_eq!(doc.animation_end_time(), 1.0);
        assert_eq!(doc.hair, original, "keys leave the saved hair layer alone");

        let start = doc.hair_at(0.0);
        assert!((start.settings().width - original.settings().width * 0.5).abs() < 1e-7);
        assert!(start.guides()[0].root().distance(root) < 1e-5);
        assert!((start.guides()[0].tip() - root).length() < (tip - root).length() * 0.5 + 1e-5);
        assert!((start.guides()[0].tip() - root).length() > (tip - root).length() * 0.5 - 1e-5);

        let half = doc.hair_at(0.5);
        assert!((half.guides()[0].root() - (root + Vec3::new(0.0, 0.1, 0.0))).length() < 1e-4);

        let end = doc.hair_at(1.0);
        assert!(
            (end.settings().width - original.settings().width * 2.0f32.cbrt()).abs() < 1e-5,
            "non-uniform keys scale the ribbon width by the geometric mean"
        );
        let expected_root = root + Vec3::new(0.0, 0.2, 0.0);
        assert!(end.guides()[0].root().distance(expected_root) < 1e-5);
        let rotation = Quat::from_euler(EulerRot::XYZ, 0.0, 0.0, std::f32::consts::FRAC_PI_2);
        let expected_tip = expected_root + (rotation * (tip - root)) * Vec3::new(1.0, 2.0, 1.0);
        assert!(end.guides()[0].tip().distance(expected_tip) < 1e-4);

        let depth = doc.history.depth();
        call(
            &mut doc,
            "hair.set_key",
            json!({"time": 1.0, "scale": [2.0, 2.0, 2.0]}),
        );
        let moved_scale = doc.hair_at(1.0).guides()[0].tip();
        assert!(
            moved_scale.distance(expected_root) > end.guides()[0].tip().distance(expected_root),
            "replacing a key updates its scale"
        );
        call(&mut doc, "hair.move_key", json!({"from": 1.0, "to": 2.0}));
        assert_eq!(doc.animation_end_time(), 2.0);
        call(&mut doc, "hair.remove_key", json!({"time": 2.0}));
        assert_eq!(doc.hair_animation.key_count(), 1);
        assert!(run(&mut doc, "hair.remove_key", &json!({"time": 2.0})).is_err());
        assert_eq!(
            doc.history.depth(),
            depth + 3,
            "each key edit is one undo step"
        );

        let keys_before_clear = doc.hair_animation.clone();
        let before_clear_depth = doc.history.depth();
        call(&mut doc, "hair.clear", json!({}));
        assert!(doc.hair.is_empty());
        assert!(doc.hair_animation.is_empty());
        assert_eq!(
            doc.history.depth(),
            before_clear_depth + 1,
            "hair.clear was one undo step"
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.hair, original, "undo restores the guides");
        assert_eq!(
            doc.hair_animation, keys_before_clear,
            "undo restores keys too"
        );
        assert_eq!(doc.history.depth(), before_clear_depth);
        call(&mut doc, "hair.clear_keys", json!({}));
        assert!(doc.hair_animation.is_empty());
        assert!(!doc.hair.is_empty(), "clearing keys keeps the guides");
        assert!(run(&mut doc, "hair.clear_keys", &json!({})).is_err());
        assert!(run(&mut doc, "hair.set_key", &json!({"time": -1.0})).is_err());
        assert!(run(&mut doc, "hair.set_key", &json!({"time": 601.0})).is_err());
        assert!(
            run(
                &mut doc,
                "hair.set_key",
                &json!({"time": 0.0, "scale": 0.0})
            )
            .is_err()
        );
    }

    #[test]
    fn surface_curves_save_load_and_block_topology_edits() {
        let mut doc = cube();
        let faces = doc.mesh.face_count();
        let verts = doc.mesh.vert_count();
        let report = run_with_report(
            &mut doc,
            "surface.curve.add",
            &json!({
                "face": 4,
                "points": [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]],
                "closed": false
            }),
        )
        .expect("add surface curve");
        assert_eq!(doc.mesh.face_count(), faces, "no face was added");
        assert_eq!(doc.mesh.vert_count(), verts, "no vertex was added");
        assert_eq!(doc.surface_curves.len(), 1);
        let id = doc.surface_curves.curves()[0].id;
        assert_eq!(doc.surface_curves.curves()[0].face, FaceId::new(4));
        assert_eq!(report, json!({"id": id}));

        let depth = doc.history.depth();
        call(&mut doc, "edit.undo", json!({}));
        assert!(doc.surface_curves.is_empty(), "undo removes the curve");
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.surface_curves.len(), 1, "redo puts it back");
        assert_eq!(doc.history.depth(), depth);

        call(&mut doc, "select.all", json!({"mode": "face"}));
        let error = run_json(
            &mut doc,
            &json!({"id": "mesh.push_pull", "params": {"distance": 0.2}}),
        )
        .expect_err("push/pull must ask to bake first");
        assert!(error.contains("bake"), "{error}");
        let error = run_json(&mut doc, &json!({"id": "mesh.bevel", "params": {}}))
            .expect_err("bevel must ask to bake first");
        assert!(error.contains("bake"), "{error}");
        let error = doc
            .preview_bevel(0.02, 1, simp_core::mesh::ops::BEVEL_PROFILE_DEFAULT)
            .expect_err("bevel preview must ask to bake first");
        assert!(error.contains("bake"), "{error}");
        assert_eq!(doc.mesh.face_count(), faces);
        assert_eq!(doc.surface_curves.len(), 1);

        call(
            &mut doc,
            "surface.curve.add",
            json!({
                "face": 5,
                "points": [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]]
            }),
        );
        let second = doc.surface_curves.curves()[1].id;
        call(&mut doc, "surface.curve.remove", json!({"id": id}));

        call(
            &mut doc,
            "surface.curve.set_key",
            json!({
                "time": 0.0,
                "visible": false,
                "opacity": 0.0,
                "color": "#102030",
                "width": 0.0
            }),
        );
        call(
            &mut doc,
            "surface.curve.set_key",
            json!({
                "time": 1.0,
                "visible": true,
                "opacity": 1.0,
                "width": 10.0
            }),
        );
        assert_eq!(doc.surface_curve_animation.key_count(), 2);
        assert!(doc.has_animation_keys());
        assert_eq!(doc.animation_end_time(), 1.0);
        let hidden = doc.surface_curve_style_at(0.0);
        assert!(!hidden.visible);
        assert_eq!(hidden.color, [16, 32, 48]);
        let middle = doc.surface_curve_style_at(0.5);
        assert!(!middle.visible, "visibility holds until the next key");
        assert!((middle.opacity - 0.5).abs() < 1e-6);
        assert!((middle.width - 5.0).abs() < 1e-6);
        let shown = doc.surface_curve_style_at(1.0);
        assert!(shown.visible);
        assert_eq!(
            shown.color,
            [16, 32, 48],
            "omitted color keeps sampled value"
        );
        assert_eq!(shown.width, 10.0);
        assert!(
            run(
                &mut doc,
                "surface.curve.set_key",
                &json!({"time": 1.0, "opacity": 1.5})
            )
            .is_err()
        );
        assert!(
            run(
                &mut doc,
                "surface.curve.set_key",
                &json!({"time": 1.0, "color": "red"})
            )
            .is_err()
        );
        assert!(run(&mut doc, "surface.curve.remove_key", &json!({"time": 5.0})).is_err());

        let path = std::env::temp_dir().join(format!(
            "simp-tools-surface-curves-{}.simp",
            std::process::id()
        ));
        call(
            &mut doc,
            "io.save",
            json!({"path": path.to_str().expect("utf8")}),
        );
        let mut loaded = Document::default();
        call(
            &mut loaded,
            "io.load",
            json!({"path": path.to_str().expect("utf8")}),
        );
        assert_eq!(loaded.surface_curves, doc.surface_curves);
        assert_eq!(loaded.surface_curve_animation, doc.surface_curve_animation);
        assert_eq!(loaded.surface_curves.curves()[0].id, second);
        assert_eq!(loaded.mesh.face_count(), faces);
        let _ = std::fs::remove_file(&path);

        let depth = loaded.history.depth();
        call(
            &mut loaded,
            "surface.curve.move_key",
            json!({"from": 1.0, "to": 0.5}),
        );
        assert_eq!(loaded.surface_curve_animation.key_count(), 2);
        assert_eq!(loaded.surface_curve_animation.keys()[1].time, 0.5);
        assert!(loaded.surface_curve_animation.keys()[1].visible);
        assert_eq!(loaded.surface_curve_animation.keys()[1].width, 10.0);
        assert_eq!(
            loaded.history.depth(),
            depth + 1,
            "move_key is one undo step"
        );
        call(&mut loaded, "edit.undo", json!({}));
        assert_eq!(loaded.surface_curve_animation, doc.surface_curve_animation);
        let error = run(
            &mut loaded,
            "surface.curve.move_key",
            &json!({"from": 5.0, "to": 4.0}),
        )
        .expect_err("missing key");
        assert!(error.contains("0.05 s"), "{error}");
        assert!(
            run(
                &mut loaded,
                "surface.curve.move_key",
                &json!({"from": 0.0, "to": 601.0})
            )
            .is_err()
        );

        call(
            &mut loaded,
            "surface.curve.remove_key",
            json!({"time": 1.0}),
        );
        assert_eq!(loaded.surface_curve_animation.key_count(), 1);
        call(&mut loaded, "surface.curve.clear_keys", json!({}));
        assert!(loaded.surface_curve_animation.is_empty());
        assert!(
            run(&mut loaded, "surface.curve.clear_keys", &json!({})).is_err(),
            "clearing an empty track is refused"
        );

        call(&mut loaded, "surface.curve.remove", json!({"id": second}));
        assert!(loaded.surface_curves.is_empty());
        assert!(loaded.surface_curve_animation.is_empty());
        let error = run(
            &mut loaded,
            "surface.curve.set_key",
            &json!({"time": 0.0, "visible": true}),
        )
        .expect_err("keying needs a curve");
        assert!(error.contains("no surface curves"), "{error}");
    }

    #[test]
    fn surface_curves_store_and_style_their_own_color_and_width() {
        let mut doc = cube();
        let report = run_with_report(
            &mut doc,
            "surface.curve.add",
            &json!({
                "face": 4,
                "points": [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]],
                "color": "#102030",
                "width": 9.5
            }),
        )
        .expect("add styled curve");
        let first = report["id"].as_u64().expect("curve id") as u32;
        let curve = doc.surface_curves.get(first).expect("first curve");
        assert_eq!(curve.color, [16, 32, 48]);
        assert!((curve.width - 9.5).abs() < 1e-6);

        call(
            &mut doc,
            "surface.curve.add",
            json!({
                "face": 4,
                "points": [[-0.3, 0.1], [-0.1, 0.3], [0.1, -0.3], [0.3, 0.1]]
            }),
        );
        let second = doc.surface_curves.curves()[1].id;
        let default = doc.surface_curves.get(second).expect("second curve");
        assert_eq!(default.color, simp_core::DEFAULT_SURFACE_CURVE_COLOR);
        assert_eq!(default.width, 4.0);

        call(
            &mut doc,
            "surface.curve.set_style",
            json!({"id": first, "width": 2.5}),
        );
        let curve = doc.surface_curves.get(first).expect("first curve");
        assert_eq!(curve.color, [16, 32, 48], "omitted color stays unchanged");
        assert!((curve.width - 2.5).abs() < 1e-6);
        assert_eq!(doc.surface_curves.get(second).expect("second").width, 4.0);
        call(
            &mut doc,
            "surface.curve.set_style",
            json!({"id": second, "color": "#00ff00"}),
        );
        let curve = doc.surface_curves.get(second).expect("second curve");
        assert_eq!(curve.color, [0, 255, 0]);
        assert_eq!(curve.width, 4.0, "omitted width stays unchanged");

        let before = doc.surface_curves.clone();
        for (params, expected) in [
            (json!({"id": first, "width": 2000.0}), "width"),
            (json!({"id": 99, "color": "#ffffff"}), "unknown"),
            (json!({"id": first, "color": "red"}), "#rrggbb"),
        ] {
            let error = run(&mut doc, "surface.curve.set_style", &params).expect_err("bad style");
            assert!(error.contains(expected), "{error}");
        }
        assert_eq!(doc.surface_curves, before, "failed edits change nothing");

        let depth = doc.history.depth();
        call(
            &mut doc,
            "surface.curve.set_style",
            json!({"id": first, "color": "#ff00aa"}),
        );
        assert_eq!(doc.history.depth(), depth + 1, "set_style is one undo step");
        assert_eq!(
            doc.surface_curves.get(first).expect("first").color,
            [255, 0, 170]
        );
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.surface_curves, before);
        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(
            doc.surface_curves.get(first).expect("first").color,
            [255, 0, 170]
        );

        let curve = doc.surface_curves.get(first).expect("first curve");
        let own = doc.surface_curve_style_for_curve(curve, 0.0);
        assert_eq!(
            own,
            simp_core::SurfaceCurveStyle {
                visible: true,
                opacity: 1.0,
                color: [255, 0, 170],
                width: 2.5,
            }
        );
        call(
            &mut doc,
            "surface.curve.set_key",
            json!({
                "time": 0.0,
                "visible": true,
                "opacity": 1.0,
                "color": "#0000ff",
                "width": 6.0
            }),
        );
        let curve = doc.surface_curves.get(first).expect("first curve");
        let keyed = doc.surface_curve_style_for_curve(curve, 0.0);
        assert_eq!(keyed.color, [0, 0, 255], "style keys override own colour");
        assert_eq!(keyed.width, 6.0, "style keys override own width");

        let path = std::env::temp_dir().join(format!(
            "simp-tools-surface-styles-{}.simp",
            std::process::id()
        ));
        call(
            &mut doc,
            "io.save",
            json!({"path": path.to_str().expect("utf8")}),
        );
        let mut loaded = Document::default();
        call(
            &mut loaded,
            "io.load",
            json!({"path": path.to_str().expect("utf8")}),
        );
        assert_eq!(loaded.surface_curves, doc.surface_curves);
        assert_eq!(loaded.surface_curve_animation, doc.surface_curve_animation);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn surface_curves_bake_into_the_mesh_and_release_push_pull_and_bevel() {
        let mut doc = cube();
        let error = run(&mut doc, "surface.curve.bake", &json!({})).expect_err("nothing to bake");
        assert!(error.contains("no surface curves"), "{error}");
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.history.depth(), 1, "a refused bake adds no undo step");

        call(
            &mut doc,
            "surface.curve.add",
            json!({
                "face": 4,
                "points": [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]],
                "closed": false
            }),
        );
        let curve_world = {
            let curve = &doc.surface_curves.curves()[0];
            let frame = simp_core::FaceFrame::of(&doc.mesh, curve.face).expect("frame");
            curve.world_samples(frame, simp_core::SURFACE_CURVE_SEGMENTS)
        };
        call(&mut doc, "select.all", json!({"mode": "face"}));
        let error = run(&mut doc, "mesh.push_pull", &json!({"distance": 0.2}))
            .expect_err("push/pull refuses before baking");
        assert!(error.contains("bake"), "{error}");
        let error = run(&mut doc, "mesh.bevel", &json!({})).expect_err("bevel refuses");
        assert!(error.contains("bake"), "{error}");
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.surface_curves.len(), 1);
        call(
            &mut doc,
            "surface.curve.set_key",
            json!({"time": 0.0, "visible": true, "width": 4.0}),
        );
        assert_eq!(doc.surface_curve_animation.key_count(), 1);

        let depth = doc.history.depth();
        call(&mut doc, "surface.curve.bake", json!({}));
        assert!(doc.surface_curves.is_empty(), "baking clears the curves");
        assert!(
            doc.surface_curve_animation.is_empty(),
            "baking clears the curve style keys in the same undo step"
        );
        assert_eq!(doc.mesh.face_count(), 7, "the curve splits the top face");
        assert_eq!(doc.mesh.boundary_edges().len(), 0, "the body stays closed");
        assert!(validate::check(&doc.mesh).is_ok());
        assert_eq!(doc.selection.faces.len(), 2, "the cut faces are selected");
        for point in &curve_world {
            assert!(
                doc.mesh.positions().any(|p| p.distance(*point) < 1e-4),
                "the baked mesh keeps the curve point {point:?}"
            );
        }
        assert_eq!(doc.history.depth(), depth + 1, "bake is one undo step");

        // Bevel runs on the baked mesh; undo returns to the baked state.
        doc.selection.edges.insert(simp_core::EdgeId::new(0));
        let faces = doc.mesh.face_count();
        call(&mut doc, "mesh.bevel", json!({"width": 0.02}));
        assert!(doc.mesh.face_count() > faces, "bevel runs after baking");
        assert!(validate::check(&doc.mesh).is_ok());
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 7, "undo keeps the baked mesh");
        assert!(doc.surface_curves.is_empty());

        // Push/pull runs on a baked face.
        let face = *doc.selection.faces.iter().next().expect("a baked face");
        doc.selection = Selection::faces([face]);
        let faces = doc.mesh.face_count();
        call(&mut doc, "mesh.push_pull", json!({"distance": 0.2}));
        assert!(doc.mesh.face_count() > faces, "push/pull runs after baking");
        assert_eq!(doc.mesh.boundary_edges().len(), 0, "the pull left no hole");
        assert!(validate::check(&doc.mesh).is_ok());
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 7, "undo returns to the baked mesh");

        // Undoing the bake restores the curves and the refusal path.
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh.face_count(), 6, "undo removes the baked cut");
        assert_eq!(doc.surface_curves.len(), 1, "undo restores the curve");
        assert_eq!(
            doc.surface_curve_animation.key_count(),
            1,
            "undo restores the curve style keys"
        );
        let error = run(&mut doc, "mesh.push_pull", &json!({"distance": 0.2}))
            .expect_err("push/pull refuses again after undo");
        assert!(error.contains("bake"), "{error}");
        let error = run(&mut doc, "mesh.bevel", &json!({})).expect_err("bevel refuses again");
        assert!(error.contains("bake"), "{error}");

        call(&mut doc, "edit.redo", json!({}));
        assert_eq!(doc.mesh.face_count(), 7, "redo bakes the curves again");
        assert!(
            doc.surface_curves.is_empty(),
            "redo keeps the curves cleared"
        );
        assert!(validate::check(&doc.mesh).is_ok());
    }

    #[test]
    fn a_failed_bake_leaves_the_mesh_curves_and_history_unchanged() {
        let mut doc = cube();
        call(
            &mut doc,
            "surface.curve.add",
            json!({
                "face": 4,
                "points": [[-0.5, 0.5], [-0.2, 0.5], [0.2, 0.5], [0.5, 0.5]],
                "closed": false
            }),
        );
        let mesh = doc.mesh.clone();
        let curves = doc.surface_curves.clone();
        let selection = doc.selection.clone();
        let depth = doc.history.depth();
        let last = doc.last_command.clone();
        let revision = doc.revision();
        let error = run(&mut doc, "surface.curve.bake", &json!({}))
            .expect_err("a curve along the face border cannot divide the face");
        assert!(error.contains("divide a face"), "{error}");
        assert_eq!(doc.mesh, mesh, "a failed bake keeps the mesh");
        assert_eq!(doc.surface_curves, curves, "a failed bake keeps the curves");
        assert_eq!(
            doc.selection, selection,
            "a failed bake keeps the selection"
        );
        assert_eq!(
            doc.history.depth(),
            depth,
            "a failed bake adds no undo step"
        );
        assert_eq!(
            doc.last_command, last,
            "a failed bake keeps the last command"
        );
        assert_eq!(doc.revision(), revision, "a failed bake bumps no revision");
    }

    #[test]
    fn hair_transform_keys_save_and_load_through_the_registry() {
        let mut doc = cube();
        call(&mut doc, "hair.grow", json!({"count": 8}));
        call(
            &mut doc,
            "hair.set_key",
            json!({"time": 0.0, "scale": 0.001}),
        );
        call(
            &mut doc,
            "hair.set_key",
            json!({"time": 1.25, "rotate": [10.0, 20.0, 30.0], "scale": 1.0}),
        );
        let saved_hair = doc.hair.clone();
        let saved_keys = doc.hair_animation.clone();
        let path =
            std::env::temp_dir().join(format!("simp-tools-hair-keys-{}.simp", std::process::id()));
        call(
            &mut doc,
            "io.save",
            json!({"path": path.to_str().expect("utf8")}),
        );
        let mut loaded = Document::default();
        call(
            &mut loaded,
            "io.load",
            json!({"path": path.to_str().expect("utf8")}),
        );
        assert_eq!(loaded.hair, saved_hair);
        assert_eq!(loaded.hair_animation, saved_keys);
        assert_eq!(loaded.animation_end_time(), 1.25);
        let root = loaded.hair.guides()[0].root();
        let full = loaded.hair.guides()[0].tip().distance(root);
        let small = loaded.hair_at(0.0).guides()[0].tip().distance(root);
        assert!(
            (small - full * 0.001).abs() < 1e-4,
            "saved key still scales the loaded hair: {small} vs {full}"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn leafy_tree_generator_installs_grows_and_offsets_leaf_hair() {
        let mut doc = Document::default();
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "leafy_tree", "seed": 7, "size": 1.0, "poly": "low"}),
        );
        assert_eq!(doc.hair.settings().model, simp_core::HairModel::Leaves);
        assert_eq!(doc.hair.guide_count(), 96);
        let report = check_document(&doc);
        assert!(report.ok, "leafy tree passes check: {:?}", report.problems);
        assert!(report.hair_triangles > 0);
        let first_mesh = doc.mesh.clone();
        let first_hair = doc.hair.clone();
        let (_, first_max) = first_mesh.bounds().expect("first bounds");

        let depth = doc.history.depth();
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "leafy_tree", "seed": 7, "size": 1.0, "poly": "low"}),
        );
        assert_eq!(doc.mesh.face_count(), first_mesh.face_count() * 2);
        assert_eq!(doc.hair.guide_count(), 192);
        assert_eq!(*doc.hair.settings(), *first_hair.settings());
        let (min, _) = doc.mesh.bounds().expect("combined bounds");
        assert!(min.x < first_max.x);
        let moved_roots: Vec<Vec3> = doc.hair.guides()[96..]
            .iter()
            .map(|guide| guide.root())
            .collect();
        assert!(
            moved_roots.iter().all(|root| root.x > first_max.x),
            "the appended foliage moves with its mesh"
        );
        assert!(check_document(&doc).ok);
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(
            doc.history.depth(),
            depth,
            "generation and foliage undo once"
        );
        assert_eq!(doc.mesh, first_mesh);
        assert_eq!(doc.hair, first_hair);

        // A populated layer of another model is refused so leaf foliage cannot
        // pretend to use the Leaves model; the document and history stay put.
        let mut strands = Document::default();
        call(
            &mut strands,
            "mesh.generate",
            json!({"kind": "bushy_tree", "seed": 7, "size": 1.0}),
        );
        call(&mut strands, "hair.grow", json!({"count": 8}));
        let before_mesh = strands.mesh.clone();
        let before_hair = strands.hair.clone();
        let history = strands.history.depth();
        let error = run(
            &mut strands,
            "mesh.generate",
            &json!({"kind": "leafy_tree", "seed": 7, "size": 1.0}),
        )
        .expect_err("Strands hair cannot hold generated Leaves foliage");
        assert!(error.contains("Leaves hair model"), "{error}");
        assert_eq!(strands.mesh, before_mesh);
        assert_eq!(strands.hair, before_hair);
        assert_eq!(strands.history.depth(), history);

        // A populated Leaves layer keeps its settings and gains the new guides.
        let mut leaves = Document::default();
        call(
            &mut leaves,
            "mesh.generate",
            json!({"kind": "bushy_tree", "seed": 7, "size": 1.0}),
        );
        call(&mut leaves, "hair.grow", json!({"count": 8}));
        call(&mut leaves, "hair.set", json!({"model": "leaves"}));
        let settings = *leaves.hair.settings();
        let (_, old_max) = leaves.mesh.bounds().expect("existing bounds");
        call(
            &mut leaves,
            "mesh.generate",
            json!({"kind": "leafy_tree", "seed": 7, "size": 1.0}),
        );
        assert_eq!(*leaves.hair.settings(), settings);
        assert_eq!(leaves.hair.settings().model, simp_core::HairModel::Leaves);
        assert_eq!(leaves.hair.guide_count(), 8 + 96);
        assert!(
            leaves.hair.guides()[8..]
                .iter()
                .all(|guide| guide.root().x > old_max.x),
            "the new foliage follows its offset mesh"
        );
        assert!(check_document(&leaves).ok);

        let mut alias = Document::default();
        call(
            &mut alias,
            "mesh.generate",
            json!({"kind": "tree", "seed": 7}),
        );
        let mut renamed = Document::default();
        call(
            &mut renamed,
            "mesh.generate",
            json!({"kind": "bushy_tree", "seed": 7}),
        );
        assert_eq!(alias.mesh, renamed.mesh, "tree remains a bushy_tree alias");
    }

    #[test]
    fn fur_generators_install_coat_and_carpet_hair() {
        for kind in ["dog", "bear", "koala", "biped_sasquatch", "carpet"] {
            let mut doc = Document::default();
            call(
                &mut doc,
                "mesh.generate",
                json!({"kind": kind, "seed": 7, "size": 1.0, "poly": "low"}),
            );
            assert_eq!(
                doc.hair.settings().model,
                simp_core::HairModel::Fur,
                "{kind}"
            );
            assert!(
                doc.hair.guide_count() >= 300,
                "{kind} fur count {}",
                doc.hair.guide_count()
            );
            let report = check_document(&doc);
            assert!(report.ok, "{kind} passes check: {:?}", report.problems);
            assert!(report.hair_triangles > 0);
        }

        // A second dog adds its fur beside the first and moves the roots with it.
        let mut doc = Document::default();
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "dog", "seed": 7, "size": 1.0}),
        );
        let first_mesh = doc.mesh.clone();
        let first_hair = doc.hair.clone();
        let (_, first_max) = first_mesh.bounds().expect("bounds");
        let depth = doc.history.depth();
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "dog", "seed": 7, "size": 1.0}),
        );
        assert_eq!(doc.hair.guide_count(), first_hair.guide_count() * 2);
        assert!(
            doc.hair.guides()[first_hair.guide_count()..]
                .iter()
                .all(|guide| guide.root().x > first_max.x),
            "the appended fur follows its moved mesh"
        );
        assert!(check_document(&doc).ok);
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.history.depth(), depth, "generation and fur undo once");
        assert_eq!(doc.mesh, first_mesh);
        assert_eq!(doc.hair, first_hair);

        // Strands hair cannot hold generated fur; the document stays put.
        let mut strands = Document::default();
        call(
            &mut strands,
            "mesh.generate",
            json!({"kind": "bushy_tree", "seed": 7, "size": 1.0}),
        );
        call(&mut strands, "hair.grow", json!({"count": 8}));
        let before_mesh = strands.mesh.clone();
        let before_hair = strands.hair.clone();
        let error = run(
            &mut strands,
            "mesh.generate",
            &json!({"kind": "dog", "seed": 7, "size": 1.0}),
        )
        .expect_err("Strands hair cannot hold generated fur");
        assert!(error.contains("Fur hair model"), "{error}");
        assert_eq!(strands.mesh, before_mesh);
        assert_eq!(strands.hair, before_hair);

        // A populated Fur layer keeps its settings and gains the new guides.
        let mut fur = Document::default();
        call(
            &mut fur,
            "mesh.generate",
            json!({"kind": "bushy_tree", "seed": 7, "size": 1.0}),
        );
        call(&mut fur, "hair.grow", json!({"count": 8}));
        call(&mut fur, "hair.set", json!({"model": "fur"}));
        let settings = *fur.hair.settings();
        call(
            &mut fur,
            "mesh.generate",
            json!({"kind": "carpet", "seed": 7, "size": 1.0}),
        );
        assert_eq!(*fur.hair.settings(), settings);
        assert_eq!(fur.hair.settings().model, simp_core::HairModel::Fur);
        assert_eq!(fur.hair.guide_count(), 8 + 480);
        assert!(check_document(&fur).ok);

        let mut doc = Document::default();
        call(
            &mut doc,
            "mesh.generate",
            json!({"kind": "bushy_tree", "seed": 7, "size": 1.0}),
        );
        call(&mut doc, "hair.set", json!({"model": "fur"}));
        assert_eq!(doc.hair.settings().model, simp_core::HairModel::Fur);
        assert!(run(&mut doc, "hair.set", &json!({"model": "wool"})).is_err());
    }

    #[test]
    fn document_revision_tracks_only_real_document_changes() {
        let mut doc = Document::default();
        assert_eq!(doc.revision(), 0);
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        let cube = doc.revision();
        assert!(cube > 0);

        call(&mut doc, "select.none", json!({}));
        assert_eq!(doc.revision(), cube, "select.none on an empty selection");
        call(&mut doc, "hair.set", json!({}));
        assert_eq!(doc.revision(), cube, "hair.set with no changes");

        call(&mut doc, "select.all", json!({"mode": "face"}));
        let selected = doc.revision();
        assert!(selected > cube);
        call(&mut doc, "select.all", json!({"mode": "face"}));
        assert_eq!(doc.revision(), selected, "same selection");

        let preview = json!({"levels": 1, "target": "whole", "bake": false});
        call(&mut doc, "mesh.tessellate", preview.clone());
        let preview_rev = doc.revision();
        assert!(preview_rev > selected);
        call(&mut doc, "mesh.tessellate", preview);
        assert_eq!(doc.revision(), preview_rev, "same tessellation preview");

        call(&mut doc, "edit.undo", json!({}));
        let undone = doc.revision();
        assert!(undone > preview_rev, "undo bumps the revision");
        call(&mut doc, "edit.redo", json!({}));
        assert!(doc.revision() > undone, "redo bumps the revision");
        let bytes = doc.to_simp_bytes().expect("save bytes");
        let loaded = doc.revision();
        doc.load_simp_bytes(&bytes, "revision.simp")
            .expect("load bytes");
        assert!(doc.revision() > loaded, "load bumps the revision");
    }

    #[test]
    fn auto_mesh_preview_and_commit_merge_selected_pieces() {
        let mut doc = Document::default();
        call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
        call(
            &mut doc,
            "mesh.append_primitive",
            json!({"primitive": "cube", "size": 1.0}),
        );
        call(&mut doc, "select.all", json!({"mode": "object"}));
        assert_eq!(
            doc.mesh.face_parts().iter().collect::<BTreeSet<_>>().len(),
            2
        );
        let before_mesh = doc.mesh.clone();
        let before_selection = doc.selection.clone();
        let (preview, preview_selection) = doc
            .preview_auto_mesh(0.25, true, 2, "quads")
            .expect("preview");
        assert_eq!(doc.mesh, before_mesh, "preview leaves the document alone");
        assert_eq!(doc.selection, before_selection);
        assert_eq!(
            preview.face_parts().iter().collect::<BTreeSet<_>>().len(),
            1
        );
        assert_eq!(preview_selection.mode, Mode::Object);
        assert_eq!(preview_selection.faces.len(), preview.face_count());

        let receipt = run_with_report(
            &mut doc,
            "mesh.auto_mesh",
            &json!({"bridge_distance": 0.25, "smooth": true, "smooth_iterations": 2, "poly": "quads"}),
        )
        .expect("auto-mesh");
        assert_eq!(receipt["pieces"], 2);
        assert_eq!(receipt["bridges"], 1);
        assert_eq!(receipt["poly"], "quads");
        assert_eq!(doc.selection.mode, Mode::Object);
        assert_eq!(
            doc.mesh.face_parts().iter().collect::<BTreeSet<_>>().len(),
            1
        );
        let report = check_document(&doc);
        assert!(report.ok, "auto-mesh check: {:?}", report.problems);
        assert_eq!(report.boundary_edges, 0);
        assert_eq!(report.non_planar_faces, 0);
        call(&mut doc, "edit.undo", json!({}));
        assert_eq!(doc.mesh, before_mesh);
        assert_eq!(doc.selection, before_selection);
    }

    #[test]
    fn auto_mesh_poly_preference_and_errors_are_checked() {
        let mut single = Document::default();
        call(
            &mut single,
            "mesh.add_primitive",
            json!({"primitive": "cube"}),
        );
        call(&mut single, "select.all", json!({"mode": "object"}));
        let error = run(&mut single, "mesh.auto_mesh", &json!({})).expect_err("one piece");
        assert!(error.contains("two separate pieces"), "{error}");

        let mut tris = Document::default();
        call(
            &mut tris,
            "mesh.add_primitive",
            json!({"primitive": "cube"}),
        );
        call(
            &mut tris,
            "mesh.append_primitive",
            json!({"primitive": "cube", "size": 1.0}),
        );
        call(&mut tris, "select.all", json!({"mode": "object"}));
        call(
            &mut tris,
            "mesh.auto_mesh",
            json!({"smooth": false, "poly": "tris"}),
        );
        assert!(
            tris.selection
                .faces
                .iter()
                .all(|face| tris.mesh.face_degree(*face) == 3)
        );
        assert!(check_document(&tris).ok);

        let mut bad = Document::default();
        call(&mut bad, "mesh.add_primitive", json!({"primitive": "cube"}));
        call(
            &mut bad,
            "mesh.append_primitive",
            json!({"primitive": "cube", "size": 1.0}),
        );
        call(&mut bad, "select.all", json!({"mode": "object"}));
        assert!(run(&mut bad, "mesh.auto_mesh", &json!({"poly": "hex"})).is_err());
        assert!(run(&mut bad, "mesh.auto_mesh", &json!({"bridge_distance": 0.0})).is_err());
        assert!(
            run(
                &mut bad,
                "mesh.auto_mesh",
                &json!({"bridge_distance": 0.05})
            )
            .expect_err("gap too large")
            .contains("bridge distance")
        );
    }

    #[test]
    fn every_command_has_a_unique_id() {
        for (i, c) in COMMANDS.iter().enumerate() {
            assert_eq!(command(c.id).unwrap().id, c.id);
            assert!(
                COMMANDS[..i].iter().all(|other| other.id != c.id),
                "duplicate id"
            );
        }
    }
}
