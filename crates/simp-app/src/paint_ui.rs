//! M5 Paint UI: tools, shelf and panel controls, drag state and live GPU sync.

use eframe::egui;
use egui::{Color32, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use glam::Vec3;
use serde_json::json;
use simp_core::paint::{
    CHANNEL_COUNT, Fill, GradientStop, LAYER_COUNT, PaintMode, ShapeInput, ShapeKind, Value,
    VectorChange, color_text,
};
use simp_core::{BlendMode, Channel, FaceId, Mesh, Paint, PaintDab, PaintStrokeOptions};

use crate::settings::ShortcutAction;
use crate::{App, Mode, hover_hint, menu_hint, ndc_of, screen_of, with_shortcut};

/// Largest texel rectangle the viewport recomposites for a live Vector drag
/// frame. Larger edits skip the live viewport update until the drag ends, so
/// every drag frame stays cheap even when a big shape moves. `sync_uv_preview`
/// is frozen for the same reason, and release syncs the full paint once.
const VECTOR_LIVE_MAX_REGION_TEXELS: u64 = 64 * 1024;

/// The Paint-mode tools, in rail order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaintTool {
    Brush,
    Fill,
    Erase,
    Pick,
}

impl PaintTool {
    const ALL: [Self; 4] = [Self::Brush, Self::Fill, Self::Erase, Self::Pick];

    fn name(self) -> &'static str {
        match self {
            Self::Brush => "Brush",
            Self::Fill => "Fill",
            Self::Erase => "Erase",
            Self::Pick => "Pick",
        }
    }

    /// Hit name of the rail button.
    fn hit(self) -> &'static str {
        match self {
            Self::Brush => "Paint Brush",
            Self::Fill => "Paint Fill",
            Self::Erase => "Paint Erase",
            Self::Pick => "Paint Pick",
        }
    }

    /// Whether the tool paints a stroke by dragging on the model.
    fn drags_stroke(self) -> bool {
        matches!(self, Self::Brush | Self::Erase)
    }

    fn status(self) -> &'static str {
        match self {
            Self::Brush => "paint: drag on the model or UV Editor to paint",
            Self::Fill => "paint: click a UV island to fill it",
            Self::Erase => "paint: drag on the model or UV Editor to erase paint",
            Self::Pick => "paint: click the model or UV Editor to pick its colour or value",
        }
    }

    /// The shortcut action for this Paint tool.
    fn action(self) -> ShortcutAction {
        match self {
            Self::Brush => ShortcutAction::PaintBrush,
            Self::Fill => ShortcutAction::PaintFill,
            Self::Erase => ShortcutAction::PaintErase,
            Self::Pick => ShortcutAction::PaintPick,
        }
    }

    /// The plain-language hover hint for this Paint tool.
    fn hint(self) -> &'static str {
        match self {
            Self::Brush => {
                "Paint on the model or in the UV Editor with the brush. Hold Ctrl to erase paint instead."
            }
            Self::Fill => {
                "Fill one UV island with the current colour or value where you click on the model or in the UV Editor. Use Fill layer in the right panel to fill the whole layer."
            }
            Self::Erase => "Remove paint from the model or the UV Editor where you drag.",
            Self::Pick => {
                "Pick the colour or value under the pointer on the model or in the UV Editor and make it the current paint."
            }
        }
    }
}

/// The Vector-mode tools, in rail order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VectorTool {
    Shape,
    Brush,
    Gradient,
    Select,
    Erase,
    Pick,
}

impl VectorTool {
    const ALL: [Self; 6] = [
        Self::Shape,
        Self::Brush,
        Self::Gradient,
        Self::Select,
        Self::Erase,
        Self::Pick,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Shape => "Shape",
            Self::Brush => "Brush",
            Self::Gradient => "Gradient",
            Self::Select => "Select",
            Self::Erase => "Erase",
            Self::Pick => "Pick",
        }
    }

    fn hit(self) -> &'static str {
        match self {
            Self::Shape => "Vector Shape",
            Self::Brush => "Vector Brush",
            Self::Gradient => "Vector Gradient",
            Self::Select => "Vector Select",
            Self::Erase => "Vector Erase",
            Self::Pick => "Vector Pick",
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::Shape => "vector: click the model or UV Editor to place a shape",
            Self::Brush => "vector: drag on the model or UV Editor to stamp shapes",
            Self::Gradient => {
                "vector: click or drag on the model or UV Editor to place a gradient shape"
            }
            Self::Select => "vector: click a shape to select it, then drag to move it",
            Self::Erase => "vector: click a shape to remove it",
            Self::Pick => "vector: click the model or UV Editor to pick its colour or value",
        }
    }

    fn action(self) -> Option<ShortcutAction> {
        match self {
            Self::Brush => Some(ShortcutAction::PaintBrush),
            Self::Gradient => Some(ShortcutAction::PaintFill),
            Self::Erase => Some(ShortcutAction::PaintErase),
            Self::Pick => Some(ShortcutAction::PaintPick),
            _ => None,
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Shape => {
                "Place one solid shape of the current kind and size where you click on the model or in the UV Editor. Shapes stay sharp at any bake size."
            }
            Self::Brush => {
                "Drag on the model or in the UV Editor to place separate filled shape stamps. Release adds all the stamps of one drag as one undo step; Esc cancels the drag."
            }
            Self::Gradient => {
                "Click for a default gradient, or drag to set the gradient direction or radius. The shape uses the current kind, size and two gradient colours or values."
            }
            Self::Select => {
                "Click a shape on the active layer to select it, then drag it to move it. Release keeps the move as one undo step; Esc cancels the drag."
            }
            Self::Erase => {
                "Click the top shape under the pointer on the active layer to delete it. Erase removes whole shapes, not parts of them."
            }
            Self::Pick => {
                "Read the colour or value under the pointer on the model or in the UV Editor and make it the current paint."
            }
        }
    }

    fn drags(self) -> bool {
        matches!(self, Self::Brush | Self::Gradient | Self::Select)
    }
}

/// Shape kind for the Vector tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VectorShapeKind {
    Circle,
    Ellipse,
    Rect,
    Polygon,
}

impl VectorShapeKind {
    const ALL: [Self; 4] = [Self::Circle, Self::Ellipse, Self::Rect, Self::Polygon];

    fn label(self) -> &'static str {
        match self {
            Self::Circle => "Circle",
            Self::Ellipse => "Ellipse",
            Self::Rect => "Rect",
            Self::Polygon => "Polygon",
        }
    }

    fn hit(self) -> &'static str {
        match self {
            Self::Circle => "Vector shape circle",
            Self::Ellipse => "Vector shape ellipse",
            Self::Rect => "Vector shape rect",
            Self::Polygon => "Vector shape polygon",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Circle => "Place round shapes. Size is the radius.",
            Self::Ellipse => {
                "Place oval shapes. Size is the width radius and aspect sets the height."
            }
            Self::Rect => {
                "Place rectangles. Size is the half width and aspect sets the half height."
            }
            Self::Polygon => {
                "Place regular many-sided shapes. Size is the outer radius and sides sets the count."
            }
        }
    }
}

/// Gradient fill kind for the Vector Gradient tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VectorGradientKind {
    Linear,
    Radial,
}

impl VectorGradientKind {
    const ALL: [Self; 2] = [Self::Linear, Self::Radial];

    fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Radial => "Radial",
        }
    }

    fn hit(self) -> &'static str {
        match self {
            Self::Linear => "Vector gradient linear",
            Self::Radial => "Vector gradient radial",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Linear => {
                "Blend from the first colour or value to the second along a straight line. Drag to set that line."
            }
            Self::Radial => {
                "Blend from the first colour or value at the centre to the second at the edge. Drag to set the radius."
            }
        }
    }
}

/// Live Vector drag state; the document stays unchanged until release sends
/// one command, and Escape drops the drag without history.
pub(super) enum VectorDrag {
    Brush {
        last_uv: [f32; 2],
        spacing: f32,
        capacity: usize,
        shapes: Vec<ShapeInput>,
        from_uv_panel: bool,
    },
    Gradient {
        start_uv: [f32; 2],
        last_uv: [f32; 2],
        from_uv_panel: bool,
    },
    Move {
        id: u32,
        start_uv: [f32; 2],
        input: ShapeInput,
        original: ShapeInput,
        from_uv_panel: bool,
    },
}

impl VectorDrag {
    fn is_uv_panel(&self) -> bool {
        match self {
            Self::Brush { from_uv_panel, .. }
            | Self::Gradient { from_uv_panel, .. }
            | Self::Move { from_uv_panel, .. } => *from_uv_panel,
        }
    }
}

/// Status when Vector paint has no UV layout that matches the mesh.
const VECTOR_NOT_READY_STATUS: &str = "vector paint: click Auto unwrap in the right panel first";

/// Hover hint shared by the shelf and panel Auto unwrap buttons.
const UNWRAP_HINT: &str = "Create UV coordinates for painting and reset the six channels to three empty layers each. This replaces current paint as one undo step.";

/// Hover hint on the browser demo, which uses box projection.
const UNWRAP_WEB_HINT: &str = "Create UV coordinates for painting and reset the six channels to three empty layers each. This replaces current paint as one undo step. This browser demo uses box projection; full unwrap is only in the Release version.";

/// Right-panel Paint reminder on the browser demo.
const UNWRAP_WEB_NOTE: &str =
    "Browser demo: Auto unwrap uses box projection. Full unwrap is only in the Release version.";

fn unwrap_hint() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        UNWRAP_WEB_HINT
    } else {
        UNWRAP_HINT
    }
}

/// Hover hint shared by the shelf and panel Height view checkboxes.
const HEIGHT_VIEW_HINT: &str =
    "Show only the height channel as grayscale instead of the painted colour.";

/// Hover hint for the UV Editor panel.
const UV_MAP_HINT: &str = "Paint on the model or in the UV Editor, or hover an island here to mark that spot on the model. A dashed ring marks a hidden spot.";

/// The plain-language hover hint for a Paint channel button.
fn channel_hint(channel: Channel) -> &'static str {
    match channel {
        Channel::Base => "Paint the main colour of the surface.",
        Channel::Roughness => "Paint how shiny or dull the surface looks.",
        Channel::Metalness => "Paint which parts look like metal.",
        Channel::Height => "Paint raised and lowered surface detail.",
        Channel::Occlusion => {
            "Paint how much ambient light reaches the surface. Darker paint makes small shadows."
        }
        Channel::Emissive => "Paint light that the surface gives off, such as glowing details.",
    }
}

/// Whether paint is active and its UV layout matches the mesh.
fn paint_matches(paint: &Paint, mesh: &Mesh) -> bool {
    paint.is_active() && paint.uv().matches_mesh(mesh)
}

/// Status when paint has no UV layout that matches the mesh.
const NOT_READY_STATUS: &str = "paint: click Auto unwrap in the right panel first";

/// Status when the pointer is not over the model.
const NO_SURFACE_STATUS: &str = "paint: no surface under pointer";

/// Status when the pointer is not over a UV island in the UV Editor.
const NO_ISLAND_STATUS: &str = "paint: no UV island under pointer";

/// Hit name of a paint layer chip.
fn layer_hit(index: usize) -> &'static str {
    match index {
        0 => "Paint layer 1",
        1 => "Paint layer 2",
        _ => "Paint layer 3",
    }
}

/// The shelf label of a Paint channel.
fn paint_channel_label(channel: Channel) -> &'static str {
    match channel {
        Channel::Base => "Base",
        Channel::Roughness => "Rough",
        Channel::Metalness => "Metal",
        Channel::Height => "Height",
        Channel::Occlusion => "Occlusion",
        Channel::Emissive => "Emissive",
    }
}

/// The shelf label of a layer blend mode.
fn blend_label(blend: BlendMode) -> &'static str {
    match blend {
        BlendMode::Normal => "Normal",
        BlendMode::Multiply => "Multiply",
        BlendMode::Add => "Add",
        BlendMode::Overlay => "Overlay",
        BlendMode::Erase => "Erase",
    }
}

/// The plain-language hover hint for a layer blend mode.
fn blend_hint(blend: BlendMode) -> &'static str {
    match blend {
        BlendMode::Normal => "Cover the layers below with this layer's paint.",
        BlendMode::Multiply => "Darken the layers below by multiplying the colours.",
        BlendMode::Add => "Brighten the layers below by adding the colours.",
        BlendMode::Overlay => "Add contrast: light paint brightens and dark paint darkens.",
        BlendMode::Erase => "Cut away the layers below, showing the channel default.",
    }
}

/// One Paint brush or erase stroke, from press to release. Dabs stay in the
/// drag while the GPU draws the live preview; release commits them through one
/// `paint.stroke` command and one undo step.
pub(super) struct PaintDrag {
    dabs: Vec<PaintDab>,
    last_uv: [f32; 2],
    last_pointer: Pos2,
    options: PaintStrokeOptions,
    from_uv_panel: bool,
}

/// Cheap fingerprint of one layer for UV Editor preview invalidation.
#[derive(Clone, Copy, PartialEq, Eq)]
struct UvLayerKey {
    pixels: usize,
    len: usize,
    opacity: u32,
    blend: u8,
}

/// Clamp a UV point to the 0..=1 square.
fn unit_point(point: [f32; 2]) -> [f32; 2] {
    [point[0].clamp(0.0, 1.0), point[1].clamp(0.0, 1.0)]
}

fn point_distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    (dx * dx + dy * dy).sqrt()
}

/// Fingerprint of the paint state shown in the UV Editor preview. Layer
/// pointers and lengths cover document edits; `live_dabs` covers edits to the
/// active stroke copy, which keeps the same layer buffer after its first dab.
/// `vector_hash` covers shape edits, which never touch pixel layer buffers.
#[derive(Clone, PartialEq, Eq)]
struct UvPreviewKey {
    channel: Channel,
    side: u32,
    uv_hash: u64,
    live_dabs: usize,
    mode: u8,
    vector_hash: u64,
    layers: [UvLayerKey; CHANNEL_COUNT * LAYER_COUNT],
}

/// Cached image of one paint channel for the UV Editor.
struct UvPreview {
    key: UvPreviewKey,
    texture: TextureHandle,
    #[cfg(test)]
    pixels: Vec<u8>,
}

/// M5 Paint UI state: tool, channel, brush settings, active drag and demo
/// timing.
pub(super) struct PaintUi {
    // State set or read by the app shell and tests.
    pub(super) tool: PaintTool,
    /// Brush colour for the Base channel.
    pub(super) color: [u8; 3],
    /// Brush colour for the Emissive channel.
    pub(super) emissive_color: [u8; 3],
    pub(super) radius: f32,
    pub(super) height_view: bool,
    pub(super) resolution: u32,
    pub(super) drag: Option<PaintDrag>,
    // Settings and demo state used only inside this module.
    /// Scripted live paint strokes and their timing, for `--demo-paint`.
    demo: bool,
    live_frames: u32,
    live_dt: f32,
    pub(super) channel: Channel,
    pub(super) value: f32,
    hardness: f32,
    flow: f32,
    opacity: f32,
    pub(super) layer: usize,
    invert: bool,
    /// Paint from before a live layer-opacity drag.
    opacity_before: Option<Paint>,
    /// Model point under the pointer when it rests on a UV island.
    uv_hover: Option<Vec3>,
    /// Paint with the active live stroke applied, for the UV Editor preview.
    uv_live: Option<Paint>,
    /// Cached active-channel texture drawn in the UV Editor.
    uv_preview: Option<UvPreview>,
    /// Vector tool selected in the rail.
    pub(super) vector_tool: VectorTool,
    pub(super) vector_shape: VectorShapeKind,
    pub(super) vector_fill: VectorGradientKind,
    pub(super) vector_size: f32,
    pub(super) vector_aspect: f32,
    pub(super) vector_sides: u32,
    /// Shape rotation in degrees for Ellipse and Rect.
    pub(super) vector_rotation: f32,
    pub(super) vector_opacity: f32,
    pub(super) vector_end_color: [u8; 3],
    pub(super) vector_end_value: f32,
    /// Last shape selected with the Vector Select or Erase tool.
    pub(super) vector_selected: Option<u32>,
    /// True while the first-open Pixel/Vector chooser is shown.
    pub(super) chooser_open: bool,
    /// Live Vector drag; the document changes only on release.
    vector_drag: Option<VectorDrag>,
    chooser_focus_set: bool,
    demo_step: u32,
}

impl PaintUi {
    /// New Paint UI state; `demo` scripts live strokes for `--demo-paint`.
    pub(super) fn new(demo: bool) -> Self {
        Self {
            demo,
            ..Self::default()
        }
    }

    /// Brush colour for the active colour channel.
    pub(super) fn active_color(&self) -> [u8; 3] {
        match self.channel {
            Channel::Emissive => self.emissive_color,
            _ => self.color,
        }
    }

    /// Set the brush colour for the active colour channel.
    pub(super) fn set_active_color(&mut self, color: [u8; 3]) {
        match self.channel {
            Channel::Emissive => self.emissive_color = color,
            _ => self.color = color,
        }
    }

    /// Whether a live paint stroke, Vector drag or layer-opacity drag is active.
    pub(super) fn has_live_edit(&self) -> bool {
        self.drag.is_some() || self.vector_drag.is_some() || self.opacity_before.is_some()
    }

    /// Number of shapes in the live Vector preview, when one is active.
    #[cfg(test)]
    pub(super) fn vector_live_shapes(&self) -> Option<usize> {
        self.uv_live
            .as_ref()
            .map(|paint| paint.vector_shape_count())
    }

    /// Whether `--demo-paint` scripts live strokes.
    pub(super) fn is_demo(&self) -> bool {
        self.demo
    }

    /// Add one frame to the `--demo-paint` live timing while a stroke is active.
    pub(super) fn record_live_frame(&mut self, dt: f32) {
        if self.demo && self.drag.is_some() {
            self.live_frames += 1;
            self.live_dt += dt;
        }
    }

    /// Mean live frame time for `--demo-paint`, when any live frames ran.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn live_mean(&self) -> Option<(u32, f32)> {
        (self.live_frames > 0).then(|| (self.live_frames, self.live_dt / self.live_frames as f32))
    }

    /// Painted texels in the live UV Editor preview of layer 0.
    #[cfg(test)]
    pub(super) fn uv_live_texels(&self, channel: Channel) -> Option<usize> {
        self.uv_live
            .as_ref()
            .map(|paint| paint.painted_texels(channel, 0))
    }

    /// Texture id of the cached UV Editor image, when one exists.
    #[cfg(test)]
    pub(super) fn uv_preview_id(&self) -> Option<egui::TextureId> {
        self.uv_preview.as_ref().map(|preview| preview.texture.id())
    }

    /// Cached UV Editor preview pixels in test builds.
    #[cfg(test)]
    pub(super) fn uv_preview_rgba(&self) -> Option<&[u8]> {
        self.uv_preview
            .as_ref()
            .map(|preview| preview.pixels.as_slice())
    }
}

impl Default for PaintUi {
    fn default() -> Self {
        Self {
            tool: PaintTool::Brush,
            channel: Channel::Base,
            color: simp_core::paint::default_base_color(),
            emissive_color: [0, 0, 0],
            value: 1.0,
            radius: 0.05,
            hardness: 0.5,
            flow: 1.0,
            opacity: 1.0,
            layer: 0,
            invert: false,
            height_view: false,
            resolution: simp_core::paint::DEFAULT_RESOLUTION,
            drag: None,
            opacity_before: None,
            uv_hover: None,
            uv_live: None,
            uv_preview: None,
            vector_tool: VectorTool::Shape,
            vector_shape: VectorShapeKind::Circle,
            vector_fill: VectorGradientKind::Linear,
            vector_size: 0.05,
            vector_aspect: 1.0,
            vector_sides: 6,
            vector_rotation: 0.0,
            vector_opacity: 1.0,
            vector_end_color: [255, 255, 255],
            vector_end_value: 0.0,
            vector_selected: None,
            chooser_open: false,
            vector_drag: None,
            chooser_focus_set: false,
            demo: false,
            demo_step: 0,
            live_frames: 0,
            live_dt: 0.0,
        }
    }
}

/// GPU-side paint sync state: the paint the viewport textures were built from
/// and whether live GPU dabs changed them without a matching document change.
pub(super) struct PaintGpuSync {
    uploaded: Paint,
    matches_shown: bool,
    live: bool,
}

impl PaintGpuSync {
    pub(super) fn new(paint: &Paint, mesh: &Mesh) -> Self {
        Self {
            uploaded: paint.clone(),
            matches_shown: paint_matches(paint, mesh),
            live: false,
        }
    }

    /// True when the viewport shows the exact current paint and no live GPU
    /// edit is pending.
    #[cfg(test)]
    pub(super) fn synced_with(&self, paint: &Paint) -> bool {
        self.matches_shown && !self.live && self.uploaded.snapshot_matches(paint)
    }
}

impl App {
    /// Names of the three layers of the current paint channel.
    fn paint_layer_names(&self) -> [String; simp_core::paint::LAYER_COUNT] {
        std::array::from_fn(|index| {
            self.doc
                .paint
                .layer(self.paint.channel, index)
                .map(|layer| layer.name.clone())
                .unwrap_or_else(|| simp_core::paint::LAYER_NAMES[index].to_string())
        })
    }

    /// Pick a Pixel Paint tool from the left rail and describe it in the status bar.
    pub(super) fn select_paint_tool(&mut self, tool: PaintTool) {
        self.clear_generator_focus();
        self.cancel_paint_edit();
        self.paint.tool = tool;
        self.status = tool.status().to_string();
    }

    /// Pick a Vector Paint tool from the left rail and describe it in the
    /// status bar. A live drag is cancelled first.
    pub(super) fn select_vector_tool(&mut self, tool: VectorTool) {
        self.clear_generator_focus();
        self.cancel_paint_edit();
        self.paint.vector_tool = tool;
        self.status = tool.status().to_string();
    }

    /// Switch modes from a tab or shortcut. The first open of Paint with an
    /// unset, empty paint state asks Pixel or Vector first.
    pub(super) fn request_mode(&mut self, mode: Mode) {
        if mode == Mode::Paint
            && self.doc.paint.mode() == PaintMode::Unset
            && !self.doc.paint.has_content()
        {
            self.cancel_pointer_edit();
            self.paint.chooser_open = true;
            self.paint.chooser_focus_set = false;
            self.status = "paint: choose Pixel or Vector paint".to_string();
            return;
        }
        if mode != Mode::Paint {
            self.paint.chooser_open = false;
        }
        self.set_mode(mode);
    }

    /// Discard the first-open chooser and keep the current mode.
    pub(super) fn cancel_paint_chooser(&mut self) {
        if self.paint.chooser_open {
            self.paint.chooser_open = false;
            self.paint.chooser_focus_set = false;
            self.status = "paint mode cancelled; the paint mode stays unset".to_string();
        }
    }

    /// Set the chosen paint mode and enter Paint mode.
    fn choose_paint_mode(&mut self, mode: PaintMode) {
        self.paint.chooser_open = false;
        self.paint.chooser_focus_set = false;
        self.run("paint.mode", json!({"mode": mode.name()}));
        self.set_mode(Mode::Paint);
        self.status = match mode {
            PaintMode::Vector => {
                "paint: Vector mode chosen; click Auto unwrap to start".to_string()
            }
            _ => "paint: Pixel mode chosen; click Auto unwrap to start".to_string(),
        };
    }

    /// Modal first-open chooser for Pixel or Vector paint.
    pub(super) fn paint_chooser_ui(&mut self, ctx: &egui::Context) {
        if !self.paint.chooser_open {
            return;
        }
        let max_width = (ctx.content_rect().width() - 48.0).clamp(240.0, 460.0);
        let needs_focus = !self.paint.chooser_focus_set;
        let mut choice: Option<PaintMode> = None;
        let mut cancel = false;
        let mut cancel_id = None;
        let mut pixel_id = None;
        let mut vector_id = None;
        let modal = egui::Modal::new(egui::Id::unique("paint mode chooser")).show(ctx, |ui| {
            ui.set_width(max_width);
            ui.heading("Choose paint mode");
            ui.add(
                egui::Label::new(
                    "Pixel paint stores image layers and brush strokes. Vector paint stores filled shapes and gradients that stay sharp at any bake size.",
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    "Cancel leaves the mode unset and stays out of Paint mode.",
                )
                .wrap(),
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let response = hover_hint(
                    ui.button("Cancel"),
                    "Cancel and stay in the current mode. The paint mode stays unset.",
                );
                if needs_focus {
                    response.request_focus();
                }
                cancel_id = Some(response.id);
                self.hits.push(("Paint mode Cancel", response.rect));
                if response.clicked() {
                    cancel = true;
                }
                let response = hover_hint(
                    ui.button("Pixel paint"),
                    "Start Pixel paint: image layers with brush, fill, erase and pick tools.",
                );
                pixel_id = Some(response.id);
                self.hits.push(("Paint mode Pixel", response.rect));
                if response.clicked() {
                    choice = Some(PaintMode::Pixel);
                }
                let response = hover_hint(
                    ui.button("Vector paint"),
                    "Start Vector paint: editable filled shapes and gradients with shape, brush, gradient, select, erase and pick tools.",
                );
                vector_id = Some(response.id);
                self.hits.push(("Paint mode Vector", response.rect));
                if response.clicked() {
                    choice = Some(PaintMode::Vector);
                }
            });
        });
        if needs_focus {
            self.paint.chooser_focus_set = true;
        }
        let activate = ctx.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });
        if activate {
            let focused = ctx.memory(|memory| memory.focused());
            if focused == pixel_id {
                choice = Some(PaintMode::Pixel);
            } else if focused == vector_id {
                choice = Some(PaintMode::Vector);
            } else if focused == cancel_id || focused.is_none() {
                cancel = true;
            }
        }
        let should_close = modal.should_close();
        if cancel || should_close {
            self.cancel_paint_chooser();
        } else if let Some(mode) = choice {
            self.choose_paint_mode(mode);
        }
    }

    /// Height view checkbox shared by the shelf and the right panel.
    fn paint_height_view_checkbox(&mut self, ui: &mut egui::Ui, hit: &'static str) {
        let mut height_view = self.paint.height_view;
        let response = hover_hint(
            ui.checkbox(&mut height_view, "Height view"),
            HEIGHT_VIEW_HINT,
        );
        self.hits.push((hit, response.rect));
        if response.changed() {
            self.set_paint_height_view(height_view);
        }
    }

    /// Auto unwrap button shared by the shelf and the right panel.
    fn paint_unwrap_button(&mut self, ui: &mut egui::Ui, hit: &'static str) {
        let response = hover_hint(
            ui.add_enabled(!self.doc.mesh.is_empty(), egui::Button::new("Auto unwrap")),
            unwrap_hint(),
        );
        self.hits.push((hit, response.rect));
        if response.clicked() {
            let mut params = json!({"resolution": self.paint.resolution});
            let mode = self.doc.paint.mode();
            if mode != PaintMode::Unset {
                params["mode"] = json!(mode.name());
            }
            self.run("paint.unwrap", params);
            self.paint.vector_selected = None;
        }
    }

    /// Toggle the height-only viewport view. It only applies in Paint mode.
    pub(super) fn set_paint_height_view(&mut self, enabled: bool) {
        self.paint.height_view = enabled;
        if let Some(gpu) = &mut self.gpu {
            gpu.viewport
                .set_height_view(self.mode == Mode::Paint && enabled);
        }
    }

    /// Paint controls in the shelf, split by the document paint mode.
    pub(super) fn paint_shelf(&mut self, ui: &mut egui::Ui) {
        if self.doc.paint.is_vector() {
            self.vector_shelf(ui);
        } else {
            self.pixel_shelf(ui);
        }
    }

    /// Channel buttons shared by the Pixel and Vector shelves.
    fn paint_channel_buttons(&mut self, ui: &mut egui::Ui) {
        for channel in Channel::ALL {
            let label = paint_channel_label(channel);
            let response = hover_hint(
                ui.selectable_label(self.paint.channel == channel, label),
                channel_hint(channel),
            );
            self.hits.push((
                match channel {
                    Channel::Base => "Paint Base",
                    Channel::Roughness => "Paint Rough",
                    Channel::Metalness => "Paint Metal",
                    Channel::Height => "Paint Height",
                    Channel::Occlusion => "Paint Occlusion",
                    Channel::Emissive => "Paint Emissive",
                },
                response.rect,
            ));
            if response.clicked() {
                self.paint.channel = channel;
                self.status = format!("paint channel: {}", channel.name());
            }
        }
    }

    /// Active-channel colour or scalar value control shared by both shelves.
    fn paint_value_control(&mut self, ui: &mut egui::Ui, subject: &str) {
        if self.paint.channel.is_color() {
            ui.label("colour");
            let mut color = self.paint.active_color();
            let hint = match self.paint.channel {
                Channel::Emissive => {
                    format!("Choose the colour the {subject} paints on the emissive channel.")
                }
                _ => format!("Choose the colour the {subject} paints on the base channel."),
            };
            let response = hover_hint(ui.color_edit_button_srgb(&mut color), &hint);
            self.hits.push(("Paint colour", response.rect));
            if response.changed() {
                self.paint.set_active_color(color);
            }
        } else {
            ui.label("value");
            let hint = format!(
                "Value the {subject} paints on this channel. For height, 1 raises and 0 lowers the surface. For occlusion, 1 is open and 0 is shadowed."
            );
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.value)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                &hint,
            );
            self.hits.push(("Paint value", response.rect));
        }
    }

    /// Active-channel layer combo shared by both shelves.
    fn paint_layer_combo(&mut self, ui: &mut egui::Ui, hint: &str) {
        let names = self.paint_layer_names();
        ui.label("layer");
        let mut chosen_layer = self.paint.layer;
        let response = hover_hint(
            egui::ComboBox::from_id_salt("paint_layer_shelf")
                .selected_text(format!("{}: {}", chosen_layer + 1, names[chosen_layer]))
                .show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        let response = menu_hint(
                            ui.selectable_value(
                                &mut chosen_layer,
                                index,
                                format!("{}: {name}", index + 1),
                            ),
                            "Paint on this layer. Layers blend over each other.",
                        );
                        self.hits.push((layer_hit(index), response.rect));
                    }
                })
                .response,
            hint,
        );
        self.hits.push(("Paint layer", response.rect));
        if chosen_layer != self.paint.layer {
            self.paint.layer = chosen_layer;
            self.paint.vector_selected = None;
        }
    }

    /// Pixel channel, brush settings, layer and unwrap controls in the shelf.
    fn pixel_shelf(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            self.paint_channel_buttons(ui);
            ui.separator();
            self.paint_value_control(ui, "brush");
            ui.label("size");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.radius)
                        .range(0.001..=0.5)
                        .speed(0.002)
                        .fixed_decimals(3),
                ),
                "Size of the paint brush in UV units. A bigger size paints a wider area.",
            );
            self.hits.push(("Paint size", response.rect));
            ui.label("hardness");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.hardness)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "How sharp the brush edge is: 1 paints a hard edge, 0 fades softly from the centre.",
            );
            self.hits.push(("Paint hardness", response.rect));
            ui.label("flow");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.flow)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "How much paint each dab adds, from 0 (none) to 1 (full). Low flow builds up slowly.",
            );
            self.hits.push(("Paint flow", response.rect));
            ui.label("opacity");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.opacity)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "How strongly this stroke shows on its layer, from 0 (clear) to 1 (solid).",
            );
            self.hits.push(("Paint opacity", response.rect));
            let response = hover_hint(
                ui.add_enabled(
                    self.paint.channel == Channel::Height,
                    egui::Checkbox::new(&mut self.paint.invert, "Down"),
                ),
                "On the height channel, paint lowered detail instead of raised detail. Other channels ignore this.",
            );
            self.hits.push(("Paint invert", response.rect));
            ui.separator();
            self.paint_layer_combo(
                ui,
                "Choose which of the three layers of this channel the brush paints on.",
            );
            self.paint_height_view_checkbox(ui, "Paint height view");
            self.paint_unwrap_button(ui, "Paint unwrap");
        });
    }

    /// Vector channel, shape, fill, layer and unwrap controls in the shelf.
    fn vector_shelf(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            self.paint_channel_buttons(ui);
            ui.separator();
            self.paint_value_control(ui, "shape");
            ui.separator();
            ui.label("shape");
            let mut shape = self.paint.vector_shape;
            let response = hover_hint(
                egui::ComboBox::from_id_salt("vector_shape_kind")
                    .selected_text(shape.label())
                    .show_ui(ui, |ui| {
                        for candidate in VectorShapeKind::ALL {
                            let response = menu_hint(
                                ui.selectable_value(&mut shape, candidate, candidate.label()),
                                candidate.hint(),
                            );
                            self.hits.push((candidate.hit(), response.rect));
                        }
                    })
                    .response,
                "Choose the shape that the Vector tools place.",
            );
            self.hits.push(("Vector shape", response.rect));
            self.paint.vector_shape = shape;
            ui.label("size");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.vector_size)
                        .range(0.001..=0.25)
                        .speed(0.002)
                        .fixed_decimals(3),
                ),
                "Size of the vector shape in UV units. It sets the radius or half width of the shape.",
            );
            self.hits.push(("Vector size", response.rect));
            if matches!(
                shape,
                VectorShapeKind::Ellipse | VectorShapeKind::Rect
            ) {
                ui.label("aspect");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.paint.vector_aspect)
                            .range(0.1..=1.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    ),
                    "Height compared with width for an ellipse or rectangle. 1 is as tall as it is wide.",
                );
                self.hits.push(("Vector aspect", response.rect));
                ui.label("turn");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.paint.vector_rotation)
                            .range(-180.0..=180.0)
                            .speed(1.0)
                            .suffix("°"),
                    ),
                    "Turn an ellipse or rectangle in degrees around its centre.",
                );
                self.hits.push(("Vector rotation", response.rect));
            }
            if shape == VectorShapeKind::Polygon {
                ui.label("sides");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.paint.vector_sides)
                            .range(3..=12)
                            .speed(1.0),
                    ),
                    "Number of sides for a polygon shape, from 3 to 12.",
                );
                self.hits.push(("Vector sides", response.rect));
            }
            ui.label("opacity");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.paint.vector_opacity)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "How strongly this shape shows on its layer, from 0 (clear) to 1 (solid).",
            );
            self.hits.push(("Vector opacity", response.rect));
            if self.paint.vector_tool == VectorTool::Gradient {
                ui.separator();
                ui.label("gradient");
                let mut gradient = self.paint.vector_fill;
                let response = hover_hint(
                    egui::ComboBox::from_id_salt("vector_gradient_kind")
                        .selected_text(gradient.label())
                        .show_ui(ui, |ui| {
                            for candidate in VectorGradientKind::ALL {
                                let response = menu_hint(
                                    ui.selectable_value(
                                        &mut gradient,
                                        candidate,
                                        candidate.label(),
                                    ),
                                    candidate.hint(),
                                );
                                self.hits.push((candidate.hit(), response.rect));
                            }
                        })
                        .response,
                    "Choose a straight or round gradient for the Gradient tool.",
                );
                self.hits.push(("Vector gradient", response.rect));
                self.paint.vector_fill = gradient;
                ui.label("end");
                if self.paint.channel.is_color() {
                    let hint = "Choose the second colour at the far end of the gradient.";
                    let response = hover_hint(
                        ui.color_edit_button_srgb(&mut self.paint.vector_end_color),
                        hint,
                    );
                    self.hits.push(("Vector end colour", response.rect));
                } else {
                    let hint = "Choose the second value at the far end of the gradient.";
                    let response = hover_hint(
                        ui.add(
                            egui::DragValue::new(&mut self.paint.vector_end_value)
                                .range(0.0..=1.0)
                                .speed(0.01)
                                .fixed_decimals(2),
                        ),
                        hint,
                    );
                    self.hits.push(("Vector end value", response.rect));
                }
            }
            ui.separator();
            self.paint_layer_combo(
                ui,
                "Choose which of the three layers of this channel the shape paints on.",
            );
            self.paint_height_view_checkbox(ui, "Paint height view");
            self.paint_unwrap_button(ui, "Paint unwrap");
        });
    }

    /// One tool button in the Paint rail; returns true when clicked.
    fn rail_tool_button(
        &mut self,
        ui: &mut egui::Ui,
        hit: &'static str,
        label: &'static str,
        hint: &'static str,
        shortcut: Option<char>,
        selected: bool,
    ) -> bool {
        let size = crate::rail_button_size(ui.ctx());
        let display = with_shortcut(label, shortcut);
        let hint = with_shortcut(hint, shortcut);
        let response = hover_hint(
            ui.add_sized(size, egui::Button::new(display).selected(selected)),
            &hint,
        );
        self.hits.push((hit, response.rect));
        response.clicked()
    }

    /// Paint tool buttons in the left rail. Returns the clicked tool.
    pub(super) fn paint_rail(&mut self, ui: &mut egui::Ui) -> Option<PaintTool> {
        let mut chosen = None;
        for candidate in PaintTool::ALL {
            let shortcut = self.settings.shortcut(candidate.action());
            if self.rail_tool_button(
                ui,
                candidate.hit(),
                candidate.name(),
                candidate.hint(),
                shortcut,
                self.paint.tool == candidate,
            ) {
                chosen = Some(candidate);
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Ctrl erases").small());
        chosen
    }

    /// Vector tool buttons in the left rail. Returns the clicked tool.
    pub(super) fn vector_rail(&mut self, ui: &mut egui::Ui) -> Option<VectorTool> {
        let mut chosen = None;
        for candidate in VectorTool::ALL {
            let shortcut = candidate
                .action()
                .and_then(|action| self.settings.shortcut(action));
            if self.rail_tool_button(
                ui,
                candidate.hit(),
                candidate.name(),
                candidate.hint(),
                shortcut,
                self.paint.vector_tool == candidate,
            ) {
                chosen = Some(candidate);
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Esc cancels a drag").small());
        chosen
    }

    /// Layer opacity control: live GPU composite during a drag, one undo step
    /// on release.
    fn paint_layer_opacity_control(&mut self, ui: &mut egui::Ui, current_opacity: f32) {
        ui.horizontal(|ui| {
            ui.label("opacity");
            let mut opacity = current_opacity;
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut opacity)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "How strongly this layer shows over the layers below it, from 0 (hidden) to 1 (solid).",
            );
            self.hits.push(("Paint layer opacity", response.rect));
            if response.drag_started() {
                self.paint.opacity_before = Some(self.doc.paint.clone());
            }
            if response.changed() && opacity != current_opacity {
                if self.paint.opacity_before.is_some() {
                    if let Err(error) = self.doc.paint.set_layer(
                        self.paint.channel,
                        self.paint.layer,
                        None,
                        None,
                        Some(opacity),
                    ) {
                        self.status = error;
                    } else {
                        self.update_paint_composite_live();
                    }
                } else {
                    self.run(
                        "paint.set",
                        json!({
                            "channel": self.paint.channel.name(),
                            "layer": self.paint.layer,
                            "opacity": opacity,
                        }),
                    );
                }
            }
            if response.drag_stopped()
                && let Some(before) = self.paint.opacity_before.take()
            {
                if self.doc.paint != before {
                    self.doc.record_drag_with_paint(before);
                    self.dirty = true;
                    self.status = format!("paint layer opacity set to {opacity:.2}");
                }
                // One exact CPU composite sync at the end of the drag.
                self.upload_paint();
            }
        });
    }

    /// UV Editor panel for the unwrapped UVs. It shows the active channel
    /// texture, marks the hovered island on the model, and takes the same
    /// Paint tools as the viewport.
    pub(super) fn paint_uv_panel(&mut self, ui: &mut egui::Ui) {
        let narrow = crate::narrow_shell(ui.ctx());
        let compact = crate::compact_shell(ui.ctx());
        if narrow {
            let content_height = ui.ctx().content_rect().height();
            // The right-panel sheet is taller while Generator paint colours
            // are shown. Keep the UV Editor sheet compact then so the model
            // viewport and the UV map stay usable above it.
            let generator_paint = self.show_panel && self.generator.paint_enabled;
            let sheet_height = if generator_paint {
                (content_height * 0.17).clamp(120.0, 160.0)
            } else {
                (content_height * 0.28).clamp(160.0, 220.0)
            };
            egui::Panel::bottom("paint_uv_sheet")
                .default_size(sheet_height)
                .min_size(120.0)
                .max_size((content_height * 0.45).clamp(140.0, 260.0))
                .resizable(true)
                .show(ui, |ui| self.paint_uv_contents(ui));
        } else {
            egui::Panel::right("paint_uv")
                .default_size(if compact { 180.0 } else { 220.0 })
                .resizable(true)
                .show(ui, |ui| self.paint_uv_contents(ui));
        }
    }

    /// Contents of the UV Editor, shared by its side panel and narrow bottom
    /// sheet.
    fn paint_uv_contents(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("UV Editor").strong());
            ui.label(
                egui::RichText::new(format!("· {}", paint_channel_label(self.paint.channel)))
                    .weak(),
            );
        });
        if !self.paint_ready() {
            self.paint.uv_hover = None;
            self.paint.uv_live = None;
            self.paint.uv_preview = None;
            ui.label("Auto unwrap to see the UV layout.");
            return;
        }
        let ctx = ui.ctx().clone();
        let (rect, response) = {
            let side = ui.available_width().min(ui.available_height()).max(64.0);
            ui.allocate_exact_size(Vec2::splat(side), egui::Sense::click_and_drag())
        };
        let response = hover_hint(response, UV_MAP_HINT);
        self.hits.push(("UV Editor", rect));
        let primary = egui::PointerButton::Primary;
        let pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
        let hovered = pointer
            .filter(|pointer| rect.contains(*pointer))
            .and_then(|pointer| {
                let uv = Self::uv_panel_point(rect, pointer)?;
                self.doc
                    .paint
                    .point_at_uv(&self.doc.mesh, uv)
                    .map(|(_, point)| (uv, pointer, point))
            });
        self.paint.uv_hover = hovered.map(|(_, _, point)| point);
        // Handle UV Editor input before drawing so the texture below
        // already shows fresh paint.
        if self.doc.paint.is_vector() {
            if response.drag_started_by(primary) && self.paint.vector_tool.drags() {
                let pressed = ctx.input(|i| i.pointer.press_origin()).or(pointer);
                if let Some(pressed) = pressed {
                    self.vector_start_drag(rect, pressed, true);
                }
            }
            let uv_vector_drag = self
                .paint
                .vector_drag
                .as_ref()
                .is_some_and(|drag| drag.is_uv_panel());
            if uv_vector_drag
                && response.dragged_by(primary)
                && let Some(pointer) = pointer
            {
                self.vector_drag_to(rect, pointer, true);
            }
            if response.drag_stopped_by(primary) && uv_vector_drag {
                self.end_vector_drag();
            }
            if response.clicked_by(primary)
                && self.paint.vector_drag.is_none()
                && let Some(pointer) = pointer
                && rect.contains(pointer)
            {
                self.vector_click(rect, pointer, true);
            }
        } else {
            if response.drag_started_by(primary) && self.paint.tool.drags_stroke() {
                let pressed = ctx.input(|i| i.pointer.press_origin()).or(pointer);
                if let Some(pressed) = pressed {
                    self.start_paint_stroke(rect, pressed, &ctx, true);
                }
            }
            let uv_drag = self
                .paint
                .drag
                .as_ref()
                .is_some_and(|drag| drag.from_uv_panel);
            if uv_drag
                && response.dragged_by(primary)
                && let Some(pointer) = pointer
            {
                self.paint_drag_to(rect, pointer);
            }
            if response.drag_stopped_by(primary) && uv_drag {
                self.end_paint_drag();
            }
            if response.clicked_by(primary)
                && self.paint.drag.is_none()
                && let Some(pointer) = pointer
                && rect.contains(pointer)
            {
                self.paint_click(rect, pointer, &ctx, true);
            }
        }
        let preview_side = (rect.width().ceil().max(1.0) as u32)
            .next_power_of_two()
            .clamp(64, self.doc.paint.resolution());
        self.sync_uv_preview(&ctx, preview_side);
        let hidden = self.paint_uv_hidden(self.view_rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 25, 33));
        if let Some(preview) = &self.paint.uv_preview {
            painter.image(
                preview.texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        for step in 1..4 {
            let t = step as f32 / 4.0;
            let colour = Color32::from_rgba_unmultiplied(255, 255, 255, 24);
            let x = rect.left() + rect.width() * t;
            let y = rect.top() + rect.height() * t;
            let stroke = egui::Stroke::new(1.0, colour);
            painter.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                stroke,
            );
        }
        let edge = egui::Stroke::new(1.2, Color32::from_rgb(150, 200, 255));
        for face in &self.doc.paint.uv().faces {
            if face.len() < 3 {
                continue;
            }
            let mut points: Vec<Pos2> = face
                .iter()
                .map(|uv| {
                    Pos2::new(
                        rect.left() + uv[0] * rect.width(),
                        rect.top() + uv[1] * rect.height(),
                    )
                })
                .collect();
            if let Some(first) = points.first().copied() {
                points.push(first);
            }
            painter.add(egui::Shape::line(points, edge));
        }
        if self.doc.paint.is_vector()
            && let Some(bounds) = self.vector_selected_bounds()
        {
            let selected_rect = Rect::from_min_max(
                Pos2::new(
                    rect.left() + bounds[0] * rect.width(),
                    rect.top() + bounds[1] * rect.height(),
                ),
                Pos2::new(
                    rect.left() + bounds[2] * rect.width(),
                    rect.top() + bounds[3] * rect.height(),
                ),
            );
            painter.rect_stroke(
                selected_rect,
                0.0,
                egui::Stroke::new(2.0, Color32::from_rgb(255, 225, 135)),
                egui::StrokeKind::Outside,
            );
        }
        if let Some(pointer) = pointer.filter(|pointer| rect.contains(*pointer)) {
            if self.doc.paint.is_vector() {
                if matches!(
                    self.paint.vector_tool,
                    VectorTool::Shape | VectorTool::Brush | VectorTool::Gradient
                ) {
                    let radius = (self.paint.vector_size * rect.width()).clamp(2.0, rect.width());
                    let color = match self.paint.vector_tool {
                        VectorTool::Gradient => Color32::from_rgb(210, 160, 255),
                        _ => Color32::from_rgb(110, 220, 230),
                    };
                    painter.circle_stroke(pointer, radius, egui::Stroke::new(1.5, color));
                } else if hovered.is_some() {
                    let pointer_ink = if hidden {
                        Color32::from_rgb(175, 190, 210)
                    } else {
                        Color32::from_rgb(255, 225, 135)
                    };
                    painter.circle_stroke(pointer, 5.0, egui::Stroke::new(1.5, pointer_ink));
                }
            } else if self.paint.tool.drags_stroke() {
                let radius = (self.paint.radius * rect.width()).clamp(2.0, rect.width());
                let erasing = self.paint.tool == PaintTool::Erase
                    || (self.paint.tool == PaintTool::Brush && ctx.input(|i| i.modifiers.ctrl));
                let color = if erasing {
                    Color32::from_rgb(255, 150, 90)
                } else {
                    Color32::from_rgb(110, 220, 230)
                };
                painter.circle_stroke(pointer, radius, egui::Stroke::new(1.5, color));
            } else if hovered.is_some() {
                let pointer_ink = if hidden {
                    Color32::from_rgb(175, 190, 210)
                } else {
                    Color32::from_rgb(255, 225, 135)
                };
                painter.circle_stroke(pointer, 5.0, egui::Stroke::new(1.5, pointer_ink));
            }
        }
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, Color32::from_rgb(86, 94, 112)),
            egui::StrokeKind::Inside,
        );
        if let Some((uv, _, _)) = hovered {
            if hidden {
                ui.label(format!("u {:.2}  v {:.2} · hidden", uv[0], uv[1]));
            } else {
                ui.label(format!("u {:.2}  v {:.2}", uv[0], uv[1]));
            }
        } else if self.doc.paint.is_vector() {
            ui.label("Click or drag on an island to add shapes, or hover to mark the model.");
        } else {
            ui.label("Drag on an island to paint, or hover to mark the model.");
        }
    }

    /// Paint resolution, unwrap, layer stack and layer actions in the right
    /// panel.
    pub(super) fn paint_controls(&mut self, ui: &mut egui::Ui) {
        if !self.paint_ready() {
            self.paint.opacity_before = None;
        }
        ui.label("Paint");
        ui.label(
            egui::RichText::new(format!(
                "mode: {}",
                match self.doc.paint.mode() {
                    PaintMode::Unset => "not set",
                    PaintMode::Pixel => "Pixel",
                    PaintMode::Vector => "Vector",
                }
            ))
            .weak(),
        );
        ui.horizontal(|ui| {
            ui.label("resolution");
            let mut resolution = self.paint.resolution;
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut resolution)
                        .range(
                            simp_core::paint::MIN_RESOLUTION
                                ..=simp_core::paint::MAX_RESOLUTION,
                        )
                        .speed(16.0),
                ),
                "Texture size in pixels on each side. 1024 is the default and 2048 is the largest. Auto unwrap uses this size.",
            );
            self.hits.push(("Paint resolution", response.rect));
            self.paint.resolution = resolution;
        });
        self.paint_unwrap_button(ui, "Paint unwrap panel");
        if cfg!(target_arch = "wasm32") {
            ui.label(egui::RichText::new(UNWRAP_WEB_NOTE).small().weak());
        }
        if !self.doc.paint.is_active() {
            ui.label("No paint layers yet. Auto unwrap to start.");
            return;
        }
        let res = self.doc.paint.resolution();
        if self.doc.paint.is_vector() {
            ui.label(format!(
                "{res} px · {} shapes",
                self.doc.paint.vector_shape_count()
            ));
        } else {
            let painted: usize = Channel::ALL
                .iter()
                .map(|channel| {
                    (0..simp_core::paint::LAYER_COUNT)
                        .map(|layer| self.doc.paint.painted_texels(*channel, layer))
                        .sum::<usize>()
                })
                .sum();
            ui.label(format!("{res} px · {painted} painted texels"));
        }
        ui.label(format!(
            "channel: {} · layer {}",
            paint_channel_label(self.paint.channel),
            self.paint.layer + 1
        ));
        let names = self.paint_layer_names();
        ui.horizontal_wrapped(|ui| {
            for (index, name) in names.iter().enumerate() {
                let label = format!("{}: {name}", index + 1);
                let hint = format!(
                    "Paint on layer {} ({name}). Layers blend over each other.",
                    index + 1
                );
                let response =
                    hover_hint(ui.selectable_label(self.paint.layer == index, label), &hint);
                self.hits.push((layer_hit(index), response.rect));
                if response.clicked() {
                    if self.paint.layer != index {
                        self.paint.vector_selected = None;
                    }
                    self.paint.layer = index;
                }
            }
        });
        let Some(layer) = self.doc.paint.layer(self.paint.channel, self.paint.layer) else {
            self.paint.opacity_before = None;
            return;
        };
        let current_blend = layer.blend;
        let current_opacity = layer.opacity;
        let mut chosen_blend = current_blend;
        ui.horizontal(|ui| {
            ui.label("blend");
            let response = hover_hint(
                egui::ComboBox::from_id_salt("paint_blend")
                    .selected_text(blend_label(chosen_blend))
                    .show_ui(ui, |ui| {
                        for blend in BlendMode::ALL {
                            let response = menu_hint(
                                ui.selectable_value(&mut chosen_blend, blend, blend_label(blend)),
                                blend_hint(blend),
                            );
                            self.hits.push((
                                match blend {
                                    BlendMode::Normal => "Paint blend normal",
                                    BlendMode::Multiply => "Paint blend multiply",
                                    BlendMode::Add => "Paint blend add",
                                    BlendMode::Overlay => "Paint blend overlay",
                                    BlendMode::Erase => "Paint blend erase",
                                },
                                response.rect,
                            ));
                        }
                    })
                    .response,
                "How this layer combines with the layers below it.",
            );
            self.hits.push(("Paint blend", response.rect));
            if chosen_blend != current_blend {
                self.run(
                    "paint.set",
                    json!({
                        "channel": self.paint.channel.name(),
                        "layer": self.paint.layer,
                        "blend": chosen_blend.name(),
                    }),
                );
            }
        });
        self.paint_layer_opacity_control(ui, current_opacity);
        let channel = self.paint.channel.name();
        let layer_index = self.paint.layer;
        let vector = self.doc.paint.is_vector();
        let mut fill_layer = false;
        let mut clear_layer = false;
        let mut clear_all = false;
        let mut mirror_u = false;
        let mut mirror_v = false;
        ui.horizontal_wrapped(|ui| {
            let mut buttons: Vec<(&str, &str, &str, &mut bool)> = Vec::new();
            if vector {
                buttons.push((
                    "Clear layer",
                    "Remove all shapes from this layer.",
                    "Paint clear layer",
                    &mut clear_layer,
                ));
                buttons.push((
                    "Clear all",
                    "Remove all shapes from every layer of every channel.",
                    "Paint clear all",
                    &mut clear_all,
                ));
            } else {
                buttons.push((
                    "Fill layer",
                    "Fill this whole layer with the current paint colour or value.",
                    "Paint fill layer",
                    &mut fill_layer,
                ));
                buttons.push((
                    "Clear layer",
                    "Remove all paint from this layer.",
                    "Paint clear layer",
                    &mut clear_layer,
                ));
                buttons.push((
                    "Clear all",
                    "Remove all paint from every layer of every channel.",
                    "Paint clear all",
                    &mut clear_all,
                ));
                buttons.push((
                    "Mirror U",
                    "Copy this layer across the U centre line of the UV map, keeping the original.",
                    "Paint mirror U",
                    &mut mirror_u,
                ));
                buttons.push((
                    "Mirror V",
                    "Copy this layer across the V centre line of the UV map, keeping the original.",
                    "Paint mirror V",
                    &mut mirror_v,
                ));
            }
            for (label, hint, hit, flag) in buttons {
                let response = hover_hint(ui.button(label), hint);
                self.hits.push((hit, response.rect));
                if response.clicked() {
                    *flag = true;
                }
            }
        });
        self.paint_height_view_checkbox(ui, "Paint height view panel");
        if fill_layer {
            let color = color_text(self.paint.active_color());
            let value = self.paint.value;
            self.run(
                "paint.fill",
                json!({
                    "channel": channel,
                    "layer": layer_index,
                    "color": color,
                    "value": value,
                    "erase": false,
                    "invert": self.paint.invert
                }),
            );
        }
        if clear_layer {
            self.run(
                "paint.clear",
                json!({"channel": channel, "layer": layer_index}),
            );
            self.paint.vector_selected = None;
        }
        if clear_all {
            self.run("paint.clear", json!({}));
            self.paint.vector_selected = None;
        }
        if mirror_u {
            self.run(
                "paint.mirror",
                json!({"channel": channel, "layer": layer_index, "axis": "u"}),
            );
        }
        if mirror_v {
            self.run(
                "paint.mirror",
                json!({"channel": channel, "layer": layer_index, "axis": "v"}),
            );
        }
    }

    /// Whether paint is active and its UV layout matches the mesh.
    pub(super) fn paint_ready(&self) -> bool {
        paint_matches(&self.doc.paint, &self.doc.mesh)
    }

    /// Check paint readiness and set the status when it is not ready.
    fn paint_ready_or_status(&mut self) -> bool {
        if self.paint_ready() {
            true
        } else {
            self.status = NOT_READY_STATUS.to_string();
            false
        }
    }

    /// Ray hit on the cage under the pointer, with the camera distance when
    /// there is no hit.
    fn paint_ray_hit(&self, rect: Rect, pointer: Pos2) -> (Option<FaceId>, Vec3, f32) {
        let aspect = self.aspect(rect);
        let ndc = ndc_of(rect, pointer);
        let (origin, direction) = self.camera.ray(ndc, aspect);
        match self.ray_hit(ndc, aspect) {
            Some((face, distance)) => (Some(face), origin + direction * distance, distance),
            None => {
                let depth = self.camera.distance.max(0.05);
                (None, origin + direction * depth, depth)
            }
        }
    }

    /// UV point on the cage under the pointer. Callers check paint readiness.
    fn paint_uv_at(&self, rect: Rect, pointer: Pos2) -> Option<[f32; 2]> {
        let (Some(face), point, _) = self.paint_ray_hit(rect, pointer) else {
            return None;
        };
        self.doc.paint.uv_at_point(&self.doc.mesh, face, point)
    }

    /// UV point under the pointer, or set the no-surface status.
    fn paint_surface_uv(&mut self, rect: Rect, pointer: Pos2) -> Option<[f32; 2]> {
        let Some(uv) = self.paint_uv_at(rect, pointer) else {
            self.status = NO_SURFACE_STATUS.to_string();
            return None;
        };
        Some(uv)
    }

    /// Build brush options from the current Paint shelf settings.
    fn paint_options(&self, erase: bool) -> PaintStrokeOptions {
        PaintStrokeOptions {
            channel: self.paint.channel,
            layer: self.paint.layer,
            color: self.paint.active_color(),
            value: self.paint.value,
            radius: self.paint.radius,
            hardness: self.paint.hardness,
            flow: self.paint.flow,
            opacity: self.paint.opacity,
            erase,
            invert: self.paint.invert,
        }
    }

    /// Screen position of the UV hover marker in the viewport.
    pub(super) fn paint_uv_marker(&self, rect: Rect) -> Option<Pos2> {
        screen_of(&self.camera, rect, self.paint.uv_hover?)
    }

    /// Whether the UV hover point lies behind nearer geometry from the view.
    pub(super) fn paint_uv_hidden(&self, rect: Rect) -> bool {
        let Some(point) = self.paint.uv_hover else {
            return false;
        };
        let aspect = self.aspect(rect);
        let Some(ndc) = self.camera.project(point, aspect) else {
            return true;
        };
        let (origin, direction) = self.camera.ray(ndc, aspect);
        let depth = (point - origin).dot(direction);
        let tolerance = (self.camera.distance * 1e-4).max(1e-4);
        let visible = self
            .ray_hit(ndc, aspect)
            .is_some_and(|(_, nearest)| nearest >= depth - tolerance);
        !visible
    }

    /// Draw the round marker on the model for the UV point under the pointer
    /// in the UV map panel. Visible points get a solid amber ring and dot;
    /// points hidden behind the model get a dashed, muted ring.
    pub(super) fn draw_paint_uv_hover(&self, ui: &egui::Ui, rect: Rect) {
        if self.mode != Mode::Paint {
            return;
        }
        let Some(at) = self.paint_uv_marker(rect) else {
            return;
        };
        let painter = ui.painter_at(rect);
        if self.paint_uv_hidden(rect) {
            let halo = Color32::from_rgba_unmultiplied(15, 18, 26, 170);
            let ink = Color32::from_rgb(175, 190, 210);
            painter.circle_stroke(at, 11.0, egui::Stroke::new(3.0, halo));
            let dashes = 8;
            for dash in 0..dashes {
                let start = dash as f32 * std::f32::consts::TAU / dashes as f32;
                let end = start + std::f32::consts::TAU / dashes as f32 * 0.62;
                let points: Vec<Pos2> = (0..=6)
                    .map(|step| {
                        let angle = start + (end - start) * step as f32 / 6.0;
                        at + Vec2::new(angle.cos(), angle.sin()) * 10.0
                    })
                    .collect();
                painter.add(egui::Shape::line(points, egui::Stroke::new(2.0, ink)));
            }
        } else {
            let halo = Color32::from_rgba_unmultiplied(15, 18, 26, 220);
            let ink = Color32::from_rgb(255, 225, 135);
            painter.circle_stroke(at, 11.0, egui::Stroke::new(4.0, halo));
            painter.circle_stroke(at, 10.0, egui::Stroke::new(2.0, ink));
            painter.circle_filled(at, 2.5, ink);
        }
    }

    /// Convert a pointer inside the UV Editor square to a UV point.
    fn uv_panel_point(rect: Rect, pointer: Pos2) -> Option<[f32; 2]> {
        if rect.width() <= 0.0 || rect.height() <= 0.0 || !rect.contains(pointer) {
            return None;
        }
        let u = (pointer.x - rect.left()) / rect.width();
        let v = (pointer.y - rect.top()) / rect.height();
        ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some([u, v])
    }

    /// Clamp a UV Editor pointer to its square, for drag samples past the edge.
    fn uv_panel_point_clamped(rect: Rect, pointer: Pos2) -> [f32; 2] {
        let u = ((pointer.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let v = ((pointer.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        [u, v]
    }

    /// UV point on a UV island in the UV Editor under the pointer.
    fn paint_uv_panel_surface(&self, rect: Rect, pointer: Pos2) -> Option<[f32; 2]> {
        let uv = Self::uv_panel_point(rect, pointer)?;
        self.doc
            .paint
            .point_at_uv(&self.doc.mesh, uv)
            .map(|(_, _)| uv)
    }

    /// Draw the paint brush ring at the pointer.
    fn draw_paint_ring(&self, ui: &egui::Ui, rect: Rect, pointer: Pos2) {
        let (_, hit, depth) = self.paint_ray_hit(rect, pointer);
        let centre = screen_of(&self.camera, rect, hit).unwrap_or(pointer);
        let diagonal = self
            .doc
            .mesh
            .bounds()
            .map(|(min, max)| (max - min).length())
            .unwrap_or(1.0);
        let world_radius = (self.paint.radius * diagonal * 0.5).max(0.002);
        let ring = world_radius * rect.height() * 0.5 / (depth * (self.camera.fov_y * 0.5).tan());
        let ring = ring.clamp(2.0, rect.width().max(rect.height()));
        let color = if self.paint.tool == PaintTool::Erase {
            Color32::from_rgb(255, 150, 90)
        } else {
            Color32::from_rgb(110, 220, 230)
        };
        ui.painter_at(rect)
            .circle_stroke(centre, ring, egui::Stroke::new(1.5, color));
    }

    /// Validate the brush settings and report whether this stroke erases.
    fn paint_stroke_options(
        &self,
        ctx: &egui::Context,
    ) -> Result<(PaintStrokeOptions, bool), String> {
        let modifiers = ctx.input(|i| i.modifiers);
        let erase = self.paint.tool == PaintTool::Erase
            || (self.paint.tool == PaintTool::Brush && modifiers.ctrl);
        let options = self.paint_options(erase);
        options.validate()?;
        Ok((options, erase))
    }

    /// Begin a live stroke at a UV point, from the model or the UV Editor.
    fn begin_paint_stroke(
        &mut self,
        uv: [f32; 2],
        pointer: Pos2,
        options: PaintStrokeOptions,
        erase: bool,
        from_uv_panel: bool,
    ) {
        let pressure = self.sculpt_pressure;
        let dab = PaintDab { uv, pressure };
        // The live stroke draws on the GPU and in the UV Editor preview; the
        // document keeps the paint from press time until release commits the
        // whole stroke as one command.
        self.paint_live_dabs(&options, &[dab]);
        self.paint.drag = Some(PaintDrag {
            dabs: vec![dab],
            last_uv: uv,
            last_pointer: pointer,
            options,
            from_uv_panel,
        });
        self.status = if from_uv_panel {
            if erase {
                "paint: drag in the UV Editor to erase".to_string()
            } else {
                "paint: drag in the UV Editor to paint".to_string()
            }
        } else if erase {
            "paint: drag to erase".to_string()
        } else {
            "paint: drag to paint".to_string()
        };
    }

    /// Map a pointer over the model or UV Editor to a paintable UV point.
    fn paint_uv_at_pointer(
        &mut self,
        rect: Rect,
        pointer: Pos2,
        from_uv_panel: bool,
    ) -> Option<[f32; 2]> {
        if from_uv_panel {
            let Some(uv) = self.paint_uv_panel_surface(rect, pointer) else {
                self.status = NO_ISLAND_STATUS.to_string();
                return None;
            };
            Some(uv)
        } else {
            self.paint_surface_uv(rect, pointer)
        }
    }

    /// Start a brush or erase stroke on the model or in the UV Editor.
    fn start_paint_stroke(
        &mut self,
        rect: Rect,
        pointer: Pos2,
        ctx: &egui::Context,
        from_uv_panel: bool,
    ) {
        if !self.paint_ready_or_status() {
            return;
        }
        let (options, erase) = match self.paint_stroke_options(ctx) {
            Ok(stroke) => stroke,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        let Some(uv) = self.paint_uv_at_pointer(rect, pointer, from_uv_panel) else {
            return;
        };
        self.begin_paint_stroke(uv, pointer, options, erase, from_uv_panel);
    }

    /// Extend the live paint stroke to the pointer position.
    fn paint_drag_to(&mut self, rect: Rect, pointer: Pos2) {
        let Some(mut drag) = self.paint.drag.take() else {
            return;
        };
        if !self.paint_ready() {
            self.paint.drag = Some(drag);
            return;
        }
        let from = drag.last_pointer;
        let travel = pointer - from;
        let steps = ((travel.length() / 2.0).ceil() as usize).max(1);
        let spacing = (drag.options.radius * 0.25).max(0.001);
        let pressure = self.sculpt_pressure;
        let options = drag.options;
        let mut fresh = Vec::new();
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let sample = from + travel * t;
            let uv = if drag.from_uv_panel {
                Some(Self::uv_panel_point_clamped(rect, sample))
            } else {
                self.paint_uv_at(rect, sample)
            };
            let Some(uv) = uv else {
                continue;
            };
            let du = uv[0] - drag.last_uv[0];
            let dv = uv[1] - drag.last_uv[1];
            if (du * du + dv * dv).sqrt() < spacing {
                continue;
            }
            fresh.push(PaintDab { uv, pressure });
            drag.last_uv = uv;
        }
        drag.last_pointer = pointer;
        if !fresh.is_empty() {
            self.paint_live_dabs(&options, &fresh);
            drag.dabs.extend(fresh);
        }
        self.paint.drag = Some(drag);
    }

    /// Update the viewport's layer blend/opacity composite on the GPU for a
    /// live layer-opacity drag, without a CPU composite or full texture
    /// upload. Release syncs the exact CPU composite once. Vector paint uses
    /// the CPU vector composite instead of the pixel layer composite pass.
    fn update_paint_composite_live(&mut self) {
        if self.doc.paint.is_vector() {
            // A full-resolution Vector composite costs too much for every
            // dragged frame. The UV Editor preview follows the live opacity,
            // and the viewport syncs once when the drag ends.
            return;
        }
        let applied = match &mut self.gpu {
            Some(gpu) => {
                let changed = gpu.paint_sync.matches_shown
                    && gpu.viewport.update_paint_composite(
                        &gpu.state.device,
                        &gpu.state.queue,
                        &self.doc.paint,
                    );
                if changed {
                    gpu.paint_sync.live = true;
                }
                changed
            }
            None => false,
        };
        if !applied {
            self.upload_paint();
        }
    }

    /// Draw a batch of live dabs in the UV Editor preview and on the GPU
    /// viewport layers. The preview works without a GPU, so headless tests
    /// still show live paint and commit the stroke on release.
    fn paint_live_dabs(&mut self, options: &PaintStrokeOptions, dabs: &[PaintDab]) {
        if let Some(preview) = &mut self.paint.uv_live {
            if let Err(error) = preview.stroke(options, dabs) {
                self.status = error;
                return;
            }
        } else {
            let mut preview = self.doc.paint.clone();
            if let Err(error) = preview.stroke(options, dabs) {
                self.status = error;
                return;
            }
            self.paint.uv_live = Some(preview);
        }
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if gpu
            .viewport
            .paint_dabs(&gpu.state.device, &gpu.state.queue, options, dabs)
        {
            gpu.paint_sync.live = true;
        }
    }

    /// Finish a live paint stroke through the command registry: one undo step
    /// for the whole gesture. The live GPU layers are replaced by the committed
    /// CPU paint, or restored to the old state if the command is refused.
    fn end_paint_drag(&mut self) {
        let Some(drag) = self.paint.drag.take() else {
            return;
        };
        self.paint.uv_live = None;
        if drag.dabs.is_empty() {
            self.upload_paint();
            return;
        }
        let dabs: Vec<serde_json::Value> = drag
            .dabs
            .iter()
            .map(|dab| {
                json!({
                    "uv": [dab.uv[0], dab.uv[1]],
                    "pressure": dab.pressure
                })
            })
            .collect();
        let options = drag.options;
        self.run(
            "paint.stroke",
            json!({
                "channel": options.channel.name(),
                "layer": options.layer,
                "color": color_text(options.color),
                "value": options.value,
                "radius": options.radius,
                "hardness": options.hardness,
                "flow": options.flow,
                "opacity": options.opacity,
                "erase": options.erase,
                "invert": options.invert,
                "dabs": dabs
            }),
        );
        // A no-op commit leaves the document paint unchanged, so force the
        // viewport back to the document state after any live GPU dabs.
        self.upload_paint();
    }

    /// Fill one UV island at a UV point through the command registry.
    fn paint_fill_at_uv(&mut self, uv: [f32; 2]) {
        self.run(
            "paint.fill",
            json!({
                "channel": self.paint.channel.name(),
                "layer": self.paint.layer,
                "color": color_text(self.paint.active_color()),
                "value": self.paint.value,
                "erase": false,
                "invert": self.paint.invert,
                "uv": [uv[0], uv[1]]
            }),
        );
    }

    /// Pick the composite colour or value at a UV point.
    fn paint_pick_at_uv(&mut self, uv: [f32; 2]) {
        let Some(rgb) = self.doc.paint.texel_rgb(self.paint.channel, uv) else {
            return;
        };
        if self.paint.channel.is_color() {
            self.paint.set_active_color(rgb);
            self.status = format!("picked {}", color_text(self.paint.active_color()));
        } else {
            self.paint.value = rgb[0] as f32 / 255.0;
            self.status = format!(
                "picked {} {:.2}",
                self.paint.channel.name(),
                self.paint.value
            );
        }
    }

    /// Handle one click for a Paint tool on the model or in the UV Editor.
    fn paint_click(&mut self, rect: Rect, pointer: Pos2, ctx: &egui::Context, from_uv_panel: bool) {
        match self.paint.tool {
            PaintTool::Brush | PaintTool::Erase => {
                self.start_paint_stroke(rect, pointer, ctx, from_uv_panel);
                self.end_paint_drag();
            }
            PaintTool::Fill | PaintTool::Pick => {
                if !self.paint_ready_or_status() {
                    return;
                }
                let Some(uv) = self.paint_uv_at_pointer(rect, pointer, from_uv_panel) else {
                    return;
                };
                if self.paint.tool == PaintTool::Fill {
                    self.paint_fill_at_uv(uv);
                } else {
                    self.paint_pick_at_uv(uv);
                }
            }
        }
    }

    /// Check Vector readiness and set the Vector status when it is not ready.
    fn vector_ready_or_status(&mut self) -> bool {
        if self.paint_ready() {
            true
        } else {
            self.status = VECTOR_NOT_READY_STATUS.to_string();
            false
        }
    }

    /// Clamp a centre with `delta` applied so its geometry stays in the UV square.
    fn vector_clamped_point(center: [f32; 2], delta: [f32; 2], extent: [f32; 2]) -> [f32; 2] {
        let margin = 1e-4;
        let ex = (extent[0] + margin).min(0.5);
        let ey = (extent[1] + margin).min(0.5);
        [
            (center[0] + delta[0]).clamp(ex, 1.0 - ex),
            (center[1] + delta[1]).clamp(ey, 1.0 - ey),
        ]
    }

    /// Clamp a shape centre so its geometry stays inside the UV square.
    fn vector_clamped_center(&self, center: [f32; 2]) -> [f32; 2] {
        let extent = match self.paint.vector_shape {
            // Odd-sided polygons have asymmetric bounds, so keep the full
            // radius clear of the edge instead of using half-bounds.
            VectorShapeKind::Circle | VectorShapeKind::Polygon => {
                let size = self.paint.vector_size.clamp(0.001, 0.25);
                [size, size]
            }
            _ => {
                let bounds = self.vector_kind([0.5, 0.5]).bounds();
                [(bounds[2] - bounds[0]) * 0.5, (bounds[3] - bounds[1]) * 0.5]
            }
        };
        Self::vector_clamped_point(center, [0.0, 0.0], extent)
    }

    /// Shape kind for the current shelf settings at a clamped centre.
    fn vector_kind(&self, center: [f32; 2]) -> ShapeKind {
        let size = self.paint.vector_size.clamp(0.001, 0.25);
        let aspect = self.paint.vector_aspect.clamp(0.1, 1.0);
        let rotation = self.paint.vector_rotation.clamp(-180.0, 180.0).to_radians();
        match self.paint.vector_shape {
            VectorShapeKind::Circle => ShapeKind::Circle {
                center,
                radius: size,
            },
            VectorShapeKind::Ellipse => ShapeKind::Ellipse {
                center,
                radii: [size, size * aspect],
                rotation,
            },
            VectorShapeKind::Rect => ShapeKind::Rect {
                center,
                half_size: [size, size * aspect],
                rotation,
            },
            VectorShapeKind::Polygon => {
                let sides = self.paint.vector_sides.clamp(3, 12) as usize;
                let points = (0..sides)
                    .map(|index| {
                        let angle = -std::f32::consts::FRAC_PI_2
                            + index as f32 * std::f32::consts::TAU / sides as f32;
                        unit_point([
                            center[0] + size * angle.cos(),
                            center[1] + size * angle.sin(),
                        ])
                    })
                    .collect();
                ShapeKind::Polygon { points }
            }
        }
    }

    /// Solid fill for the active channel and colour or value.
    fn vector_solid_fill(&self) -> Fill {
        let value = if self.paint.channel.is_color() {
            Value::Color(self.paint.active_color())
        } else {
            Value::Scalar(self.paint.value)
        };
        Fill::Solid(value)
    }

    /// Default straight gradient line through a shape centre along its rotation.
    fn vector_linear_default(&self, center: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let angle = self.paint.vector_rotation.clamp(-180.0, 180.0).to_radians();
        let (sin, cos) = angle.sin_cos();
        let span = self.paint.vector_size.clamp(0.001, 0.25);
        let from = unit_point([center[0] - cos * span, center[1] - sin * span]);
        let to = unit_point([center[0] + cos * span, center[1] + sin * span]);
        if point_distance(from, to) >= 0.0002 {
            (from, to)
        } else {
            ([0.0, 0.5], [1.0, 0.5])
        }
    }

    /// Gradient fill for the current settings; `drag` sets the endpoints or
    /// radius, otherwise the defaults use the clamped shape `center`.
    fn vector_gradient_fill(&self, center: [f32; 2], drag: Option<([f32; 2], [f32; 2])>) -> Fill {
        let (first, second) = if self.paint.channel.is_color() {
            (
                Value::Color(self.paint.active_color()),
                Value::Color(self.paint.vector_end_color),
            )
        } else {
            (
                Value::Scalar(self.paint.value),
                Value::Scalar(self.paint.vector_end_value),
            )
        };
        let stops = vec![
            GradientStop {
                at: 0.0,
                value: first,
            },
            GradientStop {
                at: 1.0,
                value: second,
            },
        ];
        match self.paint.vector_fill {
            VectorGradientKind::Linear => {
                let (from, to) = match drag {
                    Some((start, end)) => {
                        let from = unit_point(start);
                        let to = unit_point(end);
                        if point_distance(from, to) >= 0.0002 {
                            (from, to)
                        } else {
                            self.vector_linear_default(center)
                        }
                    }
                    None => self.vector_linear_default(center),
                };
                Fill::Linear { from, to, stops }
            }
            VectorGradientKind::Radial => {
                let (radial_center, radius) = match drag {
                    Some((start, end)) => (
                        unit_point(start),
                        point_distance(start, end).clamp(0.0002, 1.0),
                    ),
                    None => (center, self.paint.vector_size.clamp(0.0002, 1.0)),
                };
                Fill::Radial {
                    center: radial_center,
                    radius,
                    stops,
                }
            }
        }
    }

    /// Validated shape input for the current shelf settings at a clamped centre.
    fn vector_shape_input(&self, center: [f32; 2], fill: Fill) -> Option<ShapeInput> {
        let input = ShapeInput {
            kind: self.vector_kind(center),
            fill,
            opacity: self.paint.vector_opacity.clamp(0.0, 1.0),
        };
        input.validate(self.paint.channel).ok()?;
        Some(input)
    }

    /// Solid shape at `uv`, or `None` when the settings fail validation.
    fn vector_solid_shape(&self, uv: [f32; 2]) -> Option<ShapeInput> {
        let center = self.vector_clamped_center(uv);
        let fill = self.vector_solid_fill();
        self.vector_shape_input(center, fill)
    }

    /// Gradient shape at `uv`, or `None` when the settings fail validation.
    fn vector_gradient_shape(
        &self,
        start_uv: [f32; 2],
        drag: Option<([f32; 2], [f32; 2])>,
    ) -> Option<ShapeInput> {
        let center = self.vector_clamped_center(start_uv);
        let fill = self.vector_gradient_fill(center, drag);
        self.vector_shape_input(center, fill)
    }

    /// Shift a shape input by a UV delta, clamped to stay valid inside the UV
    /// square. Gradient coordinates move with the shape.
    fn vector_shifted_input(
        original: &ShapeInput,
        delta: [f32; 2],
        channel: Channel,
    ) -> Option<ShapeInput> {
        let bounds_extent = |kind: &ShapeKind| {
            let bounds = kind.bounds();
            [(bounds[2] - bounds[0]) * 0.5, (bounds[3] - bounds[1]) * 0.5]
        };
        let (kind, applied) = match &original.kind {
            ShapeKind::Circle { center, radius } => {
                let moved = Self::vector_clamped_point(*center, delta, [*radius, *radius]);
                (
                    ShapeKind::Circle {
                        center: moved,
                        radius: *radius,
                    },
                    [moved[0] - center[0], moved[1] - center[1]],
                )
            }
            ShapeKind::Ellipse {
                center,
                radii,
                rotation,
            } => {
                let extent = bounds_extent(&original.kind);
                let moved = Self::vector_clamped_point(*center, delta, extent);
                (
                    ShapeKind::Ellipse {
                        center: moved,
                        radii: *radii,
                        rotation: *rotation,
                    },
                    [moved[0] - center[0], moved[1] - center[1]],
                )
            }
            ShapeKind::Rect {
                center,
                half_size,
                rotation,
            } => {
                let extent = bounds_extent(&original.kind);
                let moved = Self::vector_clamped_point(*center, delta, extent);
                (
                    ShapeKind::Rect {
                        center: moved,
                        half_size: *half_size,
                        rotation: *rotation,
                    },
                    [moved[0] - center[0], moved[1] - center[1]],
                )
            }
            ShapeKind::Polygon { points } => {
                let bounds = original.kind.bounds();
                let du = delta[0].clamp(-bounds[0], 1.0 - bounds[2]);
                let dv = delta[1].clamp(-bounds[1], 1.0 - bounds[3]);
                let moved = points
                    .iter()
                    .map(|point| unit_point([point[0] + du, point[1] + dv]))
                    .collect();
                (ShapeKind::Polygon { points: moved }, [du, dv])
            }
        };
        let shift = |point: [f32; 2]| unit_point([point[0] + applied[0], point[1] + applied[1]]);
        let fill = match &original.fill {
            Fill::Solid(value) => Fill::Solid(*value),
            Fill::Linear { from, to, stops } => Fill::Linear {
                from: shift(*from),
                to: shift(*to),
                stops: stops.clone(),
            },
            Fill::Radial {
                center,
                radius,
                stops,
            } => Fill::Radial {
                center: shift(*center),
                radius: *radius,
                stops: stops.clone(),
            },
        };
        let moved = ShapeInput {
            kind,
            fill,
            opacity: original.opacity,
        };
        moved.validate(channel).ok()?;
        Some(moved)
    }

    /// Axis-aligned UV bounds of the selected Vector shape for the active
    /// channel and layer. A live Select drag reads the preview shape so the
    /// selection outline follows the pointer.
    pub(super) fn vector_selected_bounds(&self) -> Option<[f32; 4]> {
        let source = self.paint.uv_live.as_ref().unwrap_or(&self.doc.paint);
        let id = self.paint.vector_selected?;
        let vector = source.vector_source();
        let (channel, layer, index) = vector.locate(id)?;
        if channel != self.paint.channel || layer != self.paint.layer {
            return None;
        }
        vector
            .layer(channel, layer)?
            .shapes
            .get(index)
            .map(|shape| shape.kind.bounds())
    }

    /// Top shape id under a UV point in the active channel and layer.
    fn vector_pick_id(&self, uv: [f32; 2]) -> Option<u32> {
        self.doc
            .paint
            .vector_source()
            .pick(self.paint.channel, self.paint.layer, uv)
    }

    /// Send the read-only `paint.shape.pick` command for a UV point.
    fn vector_pick_command(&mut self, uv: [f32; 2]) {
        self.run(
            "paint.shape.pick",
            json!({
                "uv": uv,
                "channel": self.paint.channel.name(),
                "layer": self.paint.layer
            }),
        );
    }

    /// Room for more shapes on the active layer and document.
    fn vector_brush_capacity(&self) -> usize {
        let layer_shapes = self
            .doc
            .paint
            .vector_source()
            .layer(self.paint.channel, self.paint.layer)
            .map_or(0, |layer| layer.shapes.len());
        let layer_room =
            simp_core::paint::vector::MAX_SHAPES_PER_LAYER.saturating_sub(layer_shapes);
        let document_room = simp_core::paint::vector::MAX_SHAPES_PER_DOCUMENT
            .saturating_sub(self.doc.paint.vector_shape_count());
        layer_room.min(document_room)
    }

    /// Map a drag pointer to a UV point. With `on_surface`, Brush and Select
    /// samples must stay on a UV island so hidden shapes are never made; UV
    /// Editor gradient samples clamp to the square.
    fn vector_pointer_uv(
        &self,
        rect: Rect,
        pointer: Pos2,
        from_uv_panel: bool,
        on_surface: bool,
    ) -> Option<[f32; 2]> {
        if from_uv_panel {
            if on_surface {
                self.paint_uv_panel_surface(rect, pointer)
            } else {
                Some(Self::uv_panel_point_clamped(rect, pointer))
            }
        } else {
            let uv = self.paint_uv_at(rect, pointer)?;
            (!on_surface || self.doc.paint.point_at_uv(&self.doc.mesh, uv).is_some()).then_some(uv)
        }
    }

    /// Upload the live Vector preview to the GPU at document resolution. The
    /// viewport compares it with the paint it already shows and recomposites
    /// only the texels around the shapes that changed, so a drag frame stays
    /// cheap. `upload_paint` restores the document paint later.
    fn upload_vector_live_preview(&mut self) {
        let Some(preview) = self.paint.uv_live.as_ref() else {
            return;
        };
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        // A large region costs too much to recomposite on every drag frame;
        // the viewport keeps its last image and release syncs the new paint.
        if let VectorChange::Region(_, bounds) = preview.vector_change(&self.doc.paint) {
            let (_, _, width, height) = preview.vector_region_rect(bounds);
            if u64::from(width) * u64::from(height) > VECTOR_LIVE_MAX_REGION_TEXELS {
                return;
            }
        }
        gpu.viewport
            .set_paint(&gpu.state.device, &gpu.state.queue, Some(preview));
        gpu.paint_sync.live = true;
    }

    /// Start a live preview for a newly placed shape, or set the error status
    /// and return `None`.
    fn vector_live_start(&mut self, shape: Option<ShapeInput>) -> Option<ShapeInput> {
        let Some(shape) = shape else {
            self.status = "vector: shape is outside the UV square".to_string();
            return None;
        };
        self.paint.uv_live = None;
        if self.vector_live_add(&shape) {
            Some(shape)
        } else {
            self.status = "vector: shape could not be added".to_string();
            None
        }
    }

    /// Show a fresh live preview with one shape. Brush start, Gradient start,
    /// Gradient drag samples and Gradient release each replace the preview.
    fn vector_live_add(&mut self, input: &ShapeInput) -> bool {
        let channel = self.paint.channel;
        let layer = self.paint.layer;
        let mut preview = self.doc.paint.clone();
        let added = preview
            .vector_mut()
            .and_then(|vector| vector.add_shapes(channel, layer, std::slice::from_ref(input)));
        if added.is_err() {
            return false;
        }
        self.paint.uv_live = Some(preview);
        self.upload_vector_live_preview();
        true
    }

    /// Append one shape to the live Brush preview.
    fn vector_live_append(&mut self, input: &ShapeInput) -> bool {
        let channel = self.paint.channel;
        let layer = self.paint.layer;
        let Some(preview) = self.paint.uv_live.as_mut() else {
            return false;
        };
        let Ok(vector) = preview.vector_mut() else {
            return false;
        };
        vector
            .add_shapes(channel, layer, std::slice::from_ref(input))
            .is_ok()
    }

    /// Replace one shape in the live preview paint for Select/Edit drags.
    fn vector_live_update(&mut self, id: u32, input: &ShapeInput) -> bool {
        let mut preview = self.doc.paint.clone();
        let updated = preview
            .vector_mut()
            .and_then(|vector| vector.update_shape(id, input));
        if updated.is_err() {
            return false;
        }
        self.paint.uv_live = Some(preview);
        self.upload_vector_live_preview();
        true
    }

    /// Send one `paint.shape.add` command with a batch of shapes.
    fn vector_add_shapes(&mut self, shapes: &[ShapeInput]) {
        let channel = self.paint.channel.name();
        let layer = self.paint.layer;
        let count = shapes.len();
        let shapes: Vec<serde_json::Value> = shapes.iter().map(ShapeInput::to_json).collect();
        self.run(
            "paint.shape.add",
            json!({"channel": channel, "layer": layer, "shapes": shapes}),
        );
        self.paint.uv_live = None;
        self.upload_paint();
        if self.status == "vector shape added" {
            self.status = if count == 1 {
                "vector: added 1 shape".to_string()
            } else {
                format!("vector: added {count} shapes")
            };
        }
    }

    /// Start a live Vector drag for Brush, Gradient or Select at the press point.
    fn vector_start_drag(&mut self, rect: Rect, pressed: Pos2, from_uv_panel: bool) {
        if !self.vector_ready_or_status() {
            return;
        }
        let Some(uv) = self.paint_uv_at_pointer(rect, pressed, from_uv_panel) else {
            return;
        };
        match self.paint.vector_tool {
            VectorTool::Brush => {
                let capacity = self.vector_brush_capacity();
                if capacity == 0 {
                    self.status =
                        "vector: no room for more shapes on this layer or document".to_string();
                    return;
                }
                let spacing = (self.paint.vector_size * 0.75).max(0.005);
                let solid = self.vector_solid_shape(uv);
                let Some(shape) = self.vector_live_start(solid) else {
                    return;
                };
                self.paint.vector_drag = Some(VectorDrag::Brush {
                    last_uv: uv,
                    spacing,
                    capacity,
                    shapes: vec![shape],
                    from_uv_panel,
                });
                self.status = if from_uv_panel {
                    "vector: drag in the UV Editor to stamp shapes".to_string()
                } else {
                    "vector: drag to stamp shapes".to_string()
                };
            }
            VectorTool::Gradient => {
                let gradient = self.vector_gradient_shape(uv, None);
                if self.vector_live_start(gradient).is_none() {
                    return;
                }
                self.paint.vector_drag = Some(VectorDrag::Gradient {
                    start_uv: uv,
                    last_uv: uv,
                    from_uv_panel,
                });
                self.status = if from_uv_panel {
                    "vector: drag in the UV Editor to set the gradient".to_string()
                } else {
                    "vector: drag to set the gradient".to_string()
                };
            }
            VectorTool::Select => {
                let Some(id) = self.vector_pick_id(uv) else {
                    self.paint.vector_selected = None;
                    self.status = "vector: no shape under pointer".to_string();
                    return;
                };
                self.vector_pick_command(uv);
                let Some((channel, layer, index)) = self.doc.paint.vector_source().locate(id)
                else {
                    return;
                };
                let Some(shape) = self
                    .doc
                    .paint
                    .vector_source()
                    .layer(channel, layer)
                    .and_then(|record| record.shapes.get(index))
                else {
                    return;
                };
                let original = shape.input();
                self.paint.vector_selected = Some(id);
                self.paint.vector_drag = Some(VectorDrag::Move {
                    id,
                    start_uv: uv,
                    input: original.clone(),
                    original,
                    from_uv_panel,
                });
                self.status = format!("vector: drag to move shape #{id}");
            }
            _ => {}
        }
    }

    /// Extend a live Vector drag to the pointer position.
    fn vector_drag_to(&mut self, rect: Rect, pointer: Pos2, from_uv_panel: bool) {
        let Some(mut drag) = self.paint.vector_drag.take() else {
            return;
        };
        let on_surface = matches!(drag, VectorDrag::Brush { .. } | VectorDrag::Move { .. });
        let uv = self.vector_pointer_uv(rect, pointer, from_uv_panel, on_surface);
        match &mut drag {
            VectorDrag::Brush {
                last_uv,
                spacing,
                capacity,
                shapes,
                ..
            } => {
                if let Some(uv) = uv {
                    let mut remaining = point_distance(*last_uv, uv);
                    let step = spacing.max(0.001);
                    let mut added = false;
                    if remaining > 0.0 {
                        let direction = [
                            (uv[0] - last_uv[0]) / remaining,
                            (uv[1] - last_uv[1]) / remaining,
                        ];
                        while remaining >= step && shapes.len() < *capacity {
                            *last_uv = [
                                last_uv[0] + direction[0] * step,
                                last_uv[1] + direction[1] * step,
                            ];
                            remaining -= step;
                            let center = self.vector_clamped_center(*last_uv);
                            if self.doc.paint.point_at_uv(&self.doc.mesh, center).is_none() {
                                continue;
                            }
                            let fill = self.vector_solid_fill();
                            let Some(shape) = self.vector_shape_input(center, fill) else {
                                continue;
                            };
                            if !self.vector_live_append(&shape) {
                                break;
                            }
                            shapes.push(shape);
                            added = true;
                        }
                    }
                    if added {
                        self.upload_vector_live_preview();
                    }
                }
            }
            VectorDrag::Gradient {
                start_uv, last_uv, ..
            } => {
                if let Some(uv) = uv {
                    *last_uv = uv;
                    if let Some(shape) =
                        self.vector_gradient_shape(*start_uv, Some((*start_uv, uv)))
                    {
                        self.vector_live_add(&shape);
                    }
                }
            }
            VectorDrag::Move {
                id,
                start_uv,
                input,
                original,
                ..
            } => {
                if let Some(uv) = uv {
                    let delta = [uv[0] - start_uv[0], uv[1] - start_uv[1]];
                    if let Some(moved) =
                        Self::vector_shifted_input(original, delta, self.paint.channel)
                    {
                        *input = moved;
                        self.vector_live_update(*id, input);
                    }
                }
            }
        }
        self.paint.vector_drag = Some(drag);
    }

    /// Finish a live Vector drag: Brush and Gradient add shapes, Select/Edit
    /// updates the moved shape. Refused or unchanged drags add no history.
    fn end_vector_drag(&mut self) {
        let Some(drag) = self.paint.vector_drag.take() else {
            return;
        };
        match drag {
            VectorDrag::Brush { shapes, .. } => {
                if shapes.is_empty() {
                    self.paint.uv_live = None;
                    self.upload_paint();
                    return;
                }
                self.vector_add_shapes(&shapes);
            }
            VectorDrag::Gradient {
                start_uv, last_uv, ..
            } => {
                if let Some(shape) = self.vector_gradient_shape(start_uv, Some((start_uv, last_uv)))
                {
                    self.vector_add_shapes(&[shape]);
                } else {
                    self.paint.uv_live = None;
                    self.upload_paint();
                    self.status = "vector: shape is outside the UV square".to_string();
                }
            }
            VectorDrag::Move {
                id,
                input,
                original,
                ..
            } => {
                self.paint.uv_live = None;
                if input != original {
                    let shape = input.to_json();
                    self.run("paint.shape.update", json!({"id": id, "shape": shape}));
                    self.upload_paint();
                    if self.status == "vector shape updated" {
                        self.status = format!("vector: moved shape #{id}");
                    }
                } else {
                    self.upload_paint();
                }
            }
        }
    }

    /// Add one clicked shape or explain why it could not be built.
    fn vector_click_add(&mut self, shape: Option<ShapeInput>) {
        if let Some(shape) = shape {
            self.vector_add_shapes(&[shape]);
        } else {
            self.status = "vector: shape is outside the UV square".to_string();
        }
    }

    /// Handle one Vector tool click on the model or in the UV Editor.
    fn vector_click(&mut self, rect: Rect, pointer: Pos2, from_uv_panel: bool) {
        if !self.vector_ready_or_status() {
            return;
        }
        let Some(uv) = self.paint_uv_at_pointer(rect, pointer, from_uv_panel) else {
            return;
        };
        match self.paint.vector_tool {
            VectorTool::Shape | VectorTool::Brush => {
                let shape = self.vector_solid_shape(uv);
                self.vector_click_add(shape);
            }
            VectorTool::Gradient => {
                let shape = self.vector_gradient_shape(uv, None);
                self.vector_click_add(shape);
            }
            VectorTool::Select => {
                let picked = self.vector_pick_id(uv);
                self.vector_pick_command(uv);
                self.paint.vector_selected = picked;
                self.status = match picked {
                    Some(id) => format!("vector: selected shape #{id}; drag to move it"),
                    None => "vector: no shape under pointer".to_string(),
                };
            }
            VectorTool::Erase => {
                let picked = self.vector_pick_id(uv);
                self.vector_pick_command(uv);
                if let Some(id) = picked {
                    self.run("paint.shape.remove", json!({"id": id}));
                    self.paint.vector_selected = None;
                    if self.status == "vector shape removed" {
                        self.status = format!("vector: removed shape #{id}");
                    }
                } else {
                    self.status = "vector: no shape under pointer".to_string();
                }
            }
            VectorTool::Pick => {
                let picked = self.vector_pick_id(uv);
                let channel = self.paint.channel;
                if let Some(rgb) = self.doc.paint.texel_rgb(channel, uv) {
                    if channel.is_color() {
                        self.paint.set_active_color(rgb);
                    } else {
                        self.paint.value = rgb[0] as f32 / 255.0;
                    }
                }
                self.vector_pick_command(uv);
                let picked_text = if channel.is_color() {
                    format!("picked {}", color_text(self.paint.active_color()))
                } else {
                    format!("picked {} {:.2}", channel.name(), self.paint.value)
                };
                self.status = match picked {
                    Some(id) => format!("{picked_text} · shape #{id}"),
                    None => picked_text,
                };
            }
        }
    }

    /// Draw the Vector tool size ring at the pointer on the model.
    fn draw_vector_ring(&self, ui: &egui::Ui, rect: Rect, pointer: Pos2) {
        let (_, hit, depth) = self.paint_ray_hit(rect, pointer);
        let centre = screen_of(&self.camera, rect, hit).unwrap_or(pointer);
        let diagonal = self
            .doc
            .mesh
            .bounds()
            .map(|(min, max)| (max - min).length())
            .unwrap_or(1.0);
        let world_radius = (self.paint.vector_size * diagonal * 0.5).max(0.002);
        let ring = world_radius * rect.height() * 0.5 / (depth * (self.camera.fov_y * 0.5).tan());
        let ring = ring.clamp(2.0, rect.width().max(rect.height()));
        let color = match self.paint.vector_tool {
            VectorTool::Gradient => Color32::from_rgb(210, 160, 255),
            _ => Color32::from_rgb(110, 220, 230),
        };
        ui.painter_at(rect)
            .circle_stroke(centre, ring, egui::Stroke::new(1.5, color));
    }

    /// One frame of Vector paint input and cursor ring on the model.
    fn vector_paint_ui(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        response: &egui::Response,
        primary: egui::PointerButton,
        pointer: Option<Pos2>,
        ctx: &egui::Context,
    ) {
        let viewport_drag = self
            .paint
            .vector_drag
            .as_ref()
            .is_some_and(|drag| !drag.is_uv_panel());
        if (response.hovered() || viewport_drag)
            && matches!(
                self.paint.vector_tool,
                VectorTool::Shape | VectorTool::Brush | VectorTool::Gradient
            )
            && let Some(pointer) = pointer
        {
            self.draw_vector_ring(ui, rect, pointer);
        }
        if response.drag_started_by(primary) && self.paint.vector_tool.drags() {
            let pressed = ctx.input(|i| i.pointer.press_origin()).or(pointer);
            if let Some(pressed) = pressed {
                self.vector_start_drag(rect, pressed, false);
            }
        }
        if viewport_drag
            && response.dragged_by(primary)
            && let Some(pointer) = pointer
        {
            self.vector_drag_to(rect, pointer, false);
        }
        if response.drag_stopped_by(primary) && viewport_drag {
            self.end_vector_drag();
        }
        if response.clicked_by(primary)
            && self.paint.vector_drag.is_none()
            && let Some(pointer) = pointer
        {
            self.vector_click(rect, pointer, false);
        }
    }

    /// Fingerprint the paint data that affects the UV Editor image without
    /// holding extra `Paint` clones; `live_dabs` marks in-place live edits.
    fn uv_preview_key(
        paint: &Paint,
        channel: Channel,
        side: u32,
        live_dabs: usize,
    ) -> UvPreviewKey {
        // The shared UV layout version changes whenever a new layout replaces
        // the faces (unwrap, load, append_faces), so no face walk is needed.
        let uv_hash = paint.uv_version() ^ (u64::from(paint.resolution()) << 32);
        let mut layers = [UvLayerKey {
            pixels: 0,
            len: 0,
            opacity: 0,
            blend: 0,
        }; CHANNEL_COUNT * LAYER_COUNT];
        for (channel_index, each) in Channel::ALL.into_iter().enumerate() {
            for layer_index in 0..LAYER_COUNT {
                if let Some(layer) = paint.layer(each, layer_index) {
                    layers[channel_index * LAYER_COUNT + layer_index] = UvLayerKey {
                        pixels: std::sync::Arc::as_ptr(&layer.pixels) as usize,
                        len: layer.pixels.len(),
                        opacity: layer.opacity.to_bits(),
                        blend: layer.blend as u8,
                    };
                }
            }
        }
        UvPreviewKey {
            channel,
            side,
            uv_hash,
            live_dabs,
            mode: match paint.mode() {
                PaintMode::Unset => 0,
                PaintMode::Pixel => 1,
                PaintMode::Vector => 2,
            },
            vector_hash: paint.vector_source().fingerprint(),
            layers,
        }
    }

    /// Keep the UV Editor texture in step with the document paint, the active
    /// channel, the panel size and any live stroke preview. The preview image
    /// samples at the panel's resolution instead of uploading the full texture.
    fn sync_uv_preview(&mut self, ctx: &egui::Context, side: u32) {
        if !self.paint_ready() {
            self.paint.uv_preview = None;
            return;
        }
        let channel = self.paint.channel;
        let side = side.clamp(1, self.doc.paint.resolution());
        // A live Vector drag updates the model viewport through a small
        // region composite; recompositing the UV Editor image every drag frame
        // would cost much more, so it catches up when the drag ends.
        if self.paint.vector_drag.is_some() {
            return;
        }
        let source = self.paint.uv_live.as_ref().unwrap_or(&self.doc.paint);
        let live_dabs = self.paint.drag.as_ref().map_or(0, |drag| drag.dabs.len());
        let key = Self::uv_preview_key(source, channel, side, live_dabs);
        let stale = self
            .paint
            .uv_preview
            .as_ref()
            .is_none_or(|preview| preview.key != key);
        if !stale {
            return;
        }
        let rgba = source.preview_rgba(channel, side);
        let pixels = side as usize;
        let image = egui::ColorImage::from_rgba_unmultiplied([pixels, pixels], &rgba);
        #[cfg(test)]
        let preview_pixels = rgba;
        match &mut self.paint.uv_preview {
            Some(preview) => {
                preview.texture.set(image, TextureOptions::LINEAR);
                preview.key = key;
                #[cfg(test)]
                {
                    preview.pixels = preview_pixels;
                }
            }
            None => {
                let texture = ctx.load_texture("paint uv editor", image, TextureOptions::LINEAR);
                self.paint.uv_preview = Some(UvPreview {
                    key,
                    texture,
                    #[cfg(test)]
                    pixels: preview_pixels,
                });
            }
        }
    }

    /// One frame of paint input and brush ring.
    pub(super) fn paint_ui(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        response: &egui::Response,
        primary: egui::PointerButton,
        pointer: Option<Pos2>,
        ctx: &egui::Context,
    ) {
        if self.doc.mesh.is_empty() {
            if response.clicked_by(primary) {
                self.status = "add a mesh before painting".to_string();
            }
            return;
        }
        if self.doc.paint.is_vector() {
            self.vector_paint_ui(ui, rect, response, primary, pointer, ctx);
            return;
        }
        let viewport_drag = self
            .paint
            .drag
            .as_ref()
            .is_some_and(|drag| !drag.from_uv_panel);
        if (response.hovered() || viewport_drag)
            && self.paint.tool.drags_stroke()
            && let Some(pointer) = pointer
        {
            self.draw_paint_ring(ui, rect, pointer);
        }
        if response.drag_started_by(primary) && self.paint.tool.drags_stroke() {
            let pressed = ctx.input(|i| i.pointer.press_origin()).or(pointer);
            if let Some(pressed) = pressed {
                self.start_paint_stroke(rect, pressed, ctx, false);
            }
        }
        if self
            .paint
            .drag
            .as_ref()
            .is_some_and(|drag| !drag.from_uv_panel)
            && response.dragged_by(primary)
            && let Some(pointer) = pointer
        {
            self.paint_drag_to(rect, pointer);
        }
        if response.drag_stopped_by(primary) && viewport_drag {
            self.end_paint_drag();
        }
        if response.clicked_by(primary)
            && self.paint.drag.is_none()
            && let Some(pointer) = pointer
        {
            self.paint_click(rect, pointer, ctx, false);
        }
    }

    /// Apply the Vector Base shader setting and send the shown paint through
    /// the chosen path again. A live edit is cancelled first so an unrecorded
    /// preview cannot stay on the GPU.
    pub(super) fn sync_vector_base_shader(&mut self) {
        self.cancel_paint_edit();
        let enabled = self.settings.vector_base_shader;
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        gpu.viewport
            .set_vector_base_shader(&gpu.state.device, enabled);
        gpu.paint_sync.live = false;
        if gpu.paint_sync.matches_shown {
            gpu.viewport
                .set_paint(&gpu.state.device, &gpu.state.queue, Some(&self.doc.paint));
            gpu.paint_sync.uploaded = self.doc.paint.clone();
        }
    }

    /// Upload paint texture changes without rebuilding the vertex buffers.
    /// Also restores the GPU textures after a cancelled or committed live
    /// stroke, even when the document paint is back to its old value.
    pub(super) fn upload_paint(&mut self) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if !gpu.paint_sync.matches_shown
            || (!gpu.paint_sync.live && gpu.paint_sync.uploaded.snapshot_matches(&self.doc.paint))
        {
            return;
        }
        gpu.viewport
            .set_paint(&gpu.state.device, &gpu.state.queue, Some(&self.doc.paint));
        gpu.paint_sync.uploaded = self.doc.paint.clone();
        gpu.paint_sync.live = false;
    }

    /// Sync paint textures after a paint-only command without rebuilding the
    /// mesh. The mesh and its UV layout did not change, so the shown paint
    /// state stays the same.
    pub(super) fn sync_paint_only(&mut self) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        let show_paint = gpu.paint_sync.matches_shown;
        self.sync_paint_after_mesh_upload(show_paint);
    }

    /// Sync the viewport paint textures after a mesh upload.
    pub(super) fn sync_paint_after_mesh_upload(&mut self, show_paint: bool) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if show_paint != gpu.paint_sync.matches_shown
            || gpu.paint_sync.live
            || (show_paint && !gpu.paint_sync.uploaded.snapshot_matches(&self.doc.paint))
        {
            gpu.viewport.set_paint(
                &gpu.state.device,
                &gpu.state.queue,
                show_paint.then_some(&self.doc.paint),
            );
            gpu.paint_sync.uploaded = if show_paint {
                self.doc.paint.clone()
            } else {
                Paint::default()
            };
            gpu.paint_sync.matches_shown = show_paint;
            gpu.paint_sync.live = false;
        }
    }

    /// Cancel a live paint stroke, Vector drag or layer-opacity drag and
    /// restore the GPU paint textures.
    pub(super) fn cancel_paint_edit(&mut self) {
        let stroke = self.paint.drag.take().is_some();
        let vector = self.paint.vector_drag.take().is_some();
        if stroke || vector {
            self.paint.uv_live = None;
            self.upload_paint();
        }
        if let Some(before) = self.paint.opacity_before.take() {
            self.doc.paint = before;
            self.upload_paint();
        }
    }

    /// Play repeated live brush strokes across the front face for
    /// `--demo-paint`: 36 pointer moves per stroke, then a release frame.
    pub(super) fn demo_paint_input(&mut self, input: &mut egui::RawInput) {
        if self.view_rect == Rect::NOTHING || !self.doc.paint.is_active() {
            return;
        }
        let rect = self.view_rect;
        let (Some(a), Some(b)) = (
            screen_of(&self.camera, rect, Vec3::new(-0.3, -0.2, 0.5)),
            screen_of(&self.camera, rect, Vec3::new(0.3, 0.2, 0.5)),
        ) else {
            return;
        };
        let step = self.paint.demo_step;
        self.paint.demo_step += 1;
        let cycle = 44u32;
        let stroke = step / cycle;
        let phase = step % cycle;
        let (start, end) = if stroke.is_multiple_of(2) {
            (a, b)
        } else {
            (b, a)
        };
        let event = match phase {
            0 => egui::Event::PointerMoved(start),
            1 => egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            2..=37 => {
                let t = (phase - 1) as f32 / 36.0;
                let along = start + (end - start) * t;
                let wave = Vec2::new(
                    0.0,
                    (t * std::f32::consts::TAU).sin() * rect.height() * 0.05,
                );
                egui::Event::PointerMoved(along + wave)
            }
            38 => egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
            _ => return,
        };
        input.events.push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_source_fingerprint_differs_when_only_the_layer_channel_differs() {
        use simp_core::paint::Value as PaintValue;
        let input = ShapeInput {
            kind: ShapeKind::Circle {
                center: [0.5, 0.5],
                radius: 0.1,
            },
            fill: Fill::Solid(PaintValue::Color([255, 0, 0])),
            opacity: 1.0,
        };
        let mesh = simp_core::mesh::primitives::cube(1.0);
        let mut base = Paint::unwrap_mode(&mesh, 64, PaintMode::Vector).expect("Vector unwrap");
        base.vector_mut()
            .expect("Vector paint")
            .add_shapes(Channel::Base, 0, std::slice::from_ref(&input))
            .expect("base shape");
        let mut emissive = Paint::unwrap_mode(&mesh, 64, PaintMode::Vector).expect("Vector unwrap");
        emissive
            .vector_mut()
            .expect("Vector paint")
            .add_shapes(Channel::Emissive, 0, &[input])
            .expect("emissive shape");
        assert_ne!(
            base.vector_source().fingerprint(),
            emissive.vector_source().fingerprint()
        );
    }

    #[test]
    fn browser_unwrap_reminders_name_box_projection_and_release_limits() {
        for text in [UNWRAP_WEB_HINT, UNWRAP_WEB_NOTE] {
            let lower = text.to_lowercase();
            assert!(lower.contains("browser demo"), "{text}");
            assert!(lower.contains("box projection"), "{text}");
            assert!(lower.contains("unwrap"), "{text}");
            assert!(lower.contains("release version"), "{text}");
        }
        assert!(UNWRAP_WEB_HINT.starts_with(UNWRAP_HINT));
        assert!(UNWRAP_WEB_HINT.ends_with(
            "This browser demo uses box projection; full unwrap is only in the Release version."
        ));
        assert!(UNWRAP_HINT.contains("Create UV coordinates"));
        assert!(!UNWRAP_HINT.contains("browser demo"));
    }
}
