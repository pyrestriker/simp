//! Bottom shelves for every mode.

use eframe::egui;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Vec2};
use serde_json::json;
use simp_core::{
    AnimationPreset, Falloff, MAX_SURFACE_CURVE_WIDTH, Mode as MeshMode,
    SURFACE_CURVE_KEY_TIME_EPSILON,
};

use crate::icons;
use crate::panel_ui::{changed_model, hair_model_hint, hair_model_hit};
use crate::{
    AnimateTool, App, BRUSHES, MarkerDrag, Mode, SHELF_MIN_HEIGHT, SNAP_STEPS, SelectAction,
    TimelineKeyDrag, TimelineTrack, Tool, brush_hint, falloff_hint, hover_hint, menu_hint,
    shelf_icon_button,
};

/// Screen distance in pixels that picks a timeline key dot. Keep this close to
/// the drawn dot so empty track between dense keys still scrubs.
const TIMELINE_KEY_REACH: f32 = 5.0;
/// Vertical half-height of each key dot lane inside the timeline strip.
const TIMELINE_KEY_LANE: f32 = 6.0;
/// Desktop timeline strip: text row, bone key lane, hair key lane, surface
/// curve key lane and lower playhead handle.
const TIMELINE_HEIGHT: f32 = 64.0;
/// Larger timeline controls for touch input in the compact shell.
const COMPACT_TIMELINE_HEIGHT: f32 = 80.0;
const COMPACT_TIMELINE_KEY_REACH: f32 = 8.0;
const COMPACT_TIMELINE_KEY_LANE: f32 = 7.0;
/// Wider horizontal grab for marker flags, which sit in their own top band.
const TIMELINE_MARKER_REACH: f32 = 7.0;
const COMPACT_TIMELINE_MARKER_REACH: f32 = 12.0;
/// Markers within 0.1 ms draw on the same flag and cycle together.
pub(super) const MARKER_SAME_TIME_EPSILON: f32 = 1e-4;
/// Animation frame rate used by marker frame steps and drag snapping.
pub(super) const TIMELINE_FPS: f32 = 24.0;
/// Highest timeline zoom factor; the whole clip fits at 1x.
const TIMELINE_MAX_ZOOM: f32 = 16.0;
/// Hair keys sit below the bone keys so dense clips keep both rows visible
/// and draggable.
const TIMELINE_HAIR_LANE_OFFSET: f32 = 8.0;
const COMPACT_TIMELINE_HAIR_LANE_OFFSET: f32 = 11.0;
/// Surface curve style keys sit below the hair keys so all three rows stay
/// readable and draggable.
const TIMELINE_CURVE_LANE_OFFSET: f32 = 15.0;
const COMPACT_TIMELINE_CURVE_LANE_OFFSET: f32 = 20.0;
/// Violet dots mark surface curve style keys on the timeline.
const TIMELINE_CURVE_COLOR: Color32 = Color32::from_rgb(190, 140, 255);

/// Index range of the marker-time group that contains marker `index`.
/// Markers sort by time, so a group starts at its earliest marker and includes
/// later markers within `MARKER_SAME_TIME_EPSILON` of that start. Anchoring
/// each group once keeps click cycling, status counts and marker navigation in
/// agreement even when a chain of near times spans more than the epsilon.
pub(super) fn marker_time_group(
    markers: &[simp_core::TimelineMarker],
    index: usize,
) -> std::ops::Range<usize> {
    if index >= markers.len() {
        return 0..0;
    }
    let mut start = 0;
    for i in 1..=index {
        if markers[i].time - markers[start].time > MARKER_SAME_TIME_EPSILON {
            start = i;
        }
    }
    let anchor = markers[start].time;
    let count = markers[start..]
        .iter()
        .take_while(|marker| marker.time - anchor <= MARKER_SAME_TIME_EPSILON)
        .count();
    start..start + count
}

/// Centre Y of the upper bone key lane inside a timeline strip.
fn timeline_bone_lane_y(rect: Rect) -> f32 {
    rect.center().y
}

/// Centre Y of the lower hair key lane inside a timeline strip.
fn timeline_hair_lane_y(rect: Rect, compact: bool) -> f32 {
    rect.center().y
        + if compact {
            COMPACT_TIMELINE_HAIR_LANE_OFFSET
        } else {
            TIMELINE_HAIR_LANE_OFFSET
        }
}

/// Centre Y of the bottom surface curve key lane inside a timeline strip.
fn timeline_curve_lane_y(rect: Rect, compact: bool) -> f32 {
    rect.center().y
        + if compact {
            COMPACT_TIMELINE_CURVE_LANE_OFFSET
        } else {
            TIMELINE_CURVE_LANE_OFFSET
        }
}

/// Visible part of the timeline strip: pixel edges, key lanes, hit bands and
/// the time window.
#[derive(Clone, Copy)]
struct TimelineView {
    left: f32,
    right: f32,
    bone_y: f32,
    hair_y: f32,
    curve_y: f32,
    compact: bool,
    reach: f32,
    lane: f32,
    start: f32,
    span_time: f32,
    duration: f32,
}

impl TimelineView {
    fn new(track: Rect, compact: bool, duration: f32, zoom: f32, view_start: f32) -> Self {
        let duration = duration.max(0.5);
        let zoom = zoom.clamp(1.0, TIMELINE_MAX_ZOOM);
        let (reach, lane) = if compact {
            (COMPACT_TIMELINE_KEY_REACH, COMPACT_TIMELINE_KEY_LANE)
        } else {
            (TIMELINE_KEY_REACH, TIMELINE_KEY_LANE)
        };
        Self {
            left: track.left() + 8.0,
            right: track.right() - 8.0,
            bone_y: timeline_bone_lane_y(track),
            hair_y: timeline_hair_lane_y(track, compact),
            curve_y: timeline_curve_lane_y(track, compact),
            compact,
            reach,
            lane,
            start: view_start,
            span_time: duration / zoom,
            duration,
        }
    }

    /// Width of the key area in pixels.
    fn width(&self) -> f32 {
        (self.right - self.left).max(1.0)
    }

    /// X position of a time inside the visible view.
    fn x(&self, time: f32) -> f32 {
        self.left + ((time - self.start) / self.span_time) * self.width()
    }

    /// Time at an X position, clamped to the clip.
    fn time_at(&self, x: f32) -> f32 {
        (self.start + ((x - self.left) / self.width()) * self.span_time).clamp(0.0, self.duration)
    }

    /// True when a key time lies in the visible time window.
    fn shows(&self, time: f32) -> bool {
        const EPSILON: f32 = 1e-5;
        time >= self.start - EPSILON && time <= self.start + self.span_time + EPSILON
    }

    /// Centre Y of a key track's lane.
    fn lane_y(&self, track: TimelineTrack) -> f32 {
        match track {
            TimelineTrack::Bone(_) => self.bone_y,
            TimelineTrack::Hair => self.hair_y,
            TimelineTrack::Curve => self.curve_y,
        }
    }
}

/// Nearest timeline key within `reach` pixels in the visible view. The bool
/// marks a preferred stacked bone key, which wins near ties within 0.5 px.
fn nearest_timeline_key(
    pointer_x: f32,
    view: TimelineView,
    keys: impl Iterator<Item = (f32, TimelineTrack, bool)>,
) -> Option<(TimelineTrack, f32)> {
    let mut nearest: Option<(f32, TimelineTrack, f32, bool)> = None;
    for (time, track, preferred) in keys {
        if !view.shows(time) {
            continue;
        }
        let dx = (pointer_x - view.x(time)).abs();
        if dx > view.reach {
            continue;
        }
        let better = match nearest {
            None => true,
            Some((best, _, _, best_preferred)) => {
                dx < best - 0.5 || ((dx - best).abs() <= 0.5 && preferred && !best_preferred)
            }
        };
        if better {
            nearest = Some((dx, track, time, preferred));
        }
    }
    nearest.map(|(_, track, time, _)| (track, time))
}

/// Draw a centred timeline label in the strip's top row, keeping a long label
/// inside the strip without panicking when it is wider than the track.
fn timeline_top_label(painter: &egui::Painter, rect: Rect, text: String, color: Color32) {
    let galley = painter.layout_no_wrap(text, FontId::proportional(10.0), color);
    let min_x = rect.left() + 4.0;
    let max_x = rect.right() - galley.size().x - 4.0;
    let x = if max_x >= min_x {
        (rect.center().x - galley.size().x * 0.5).clamp(min_x, max_x)
    } else {
        min_x
    };
    let pos = egui::pos2(x, rect.top() + 2.0);
    painter.rect_filled(
        Rect::from_min_size(pos, galley.size()).expand2(Vec2::new(3.0, 1.0)),
        3.0,
        Color32::from_rgba_unmultiplied(28, 32, 42, 240),
    );
    painter.galley(pos, galley, color);
}

/// Time between labelled timeline ticks.
fn timeline_tick_step(duration: f32) -> f32 {
    if duration <= 2.5 {
        0.25
    } else if duration <= 10.0 {
        0.5
    } else {
        (duration / 12.0).ceil()
    }
}

/// Amount dragged timeline keys snap to: one fifth of a tick.
pub(super) fn timeline_snap_step(duration: f32) -> f32 {
    (timeline_tick_step(duration.max(0.5)) / 5.0).max(0.005)
}

/// Snap a dragged key time to the timeline grid, keeping 0 and the end exact.
pub(super) fn timeline_snap_time(time: f32, duration: f32) -> f32 {
    let duration = duration.max(0.5);
    let clamped = time.clamp(0.0, duration);
    let step = timeline_snap_step(duration);
    let mut snapped = (clamped / step).round() * step;
    if clamped <= step * 0.5 {
        snapped = 0.0;
    } else if (duration - clamped).abs() <= step * 0.5 {
        snapped = duration;
    }
    snapped.clamp(0.0, duration)
}

/// Snap a marker time to the nearest whole 24 fps animation frame inside the
/// clip. A clip that ends between frames uses the last whole frame, so the
/// returned frame and time always match. Returns the frame and time in seconds.
pub(super) fn timeline_frame_snap(time: f32, duration: f32) -> (i32, f32) {
    let duration = duration.max(0.5);
    let mut frame = (time.clamp(0.0, duration) * TIMELINE_FPS).round() as i32;
    let mut snapped = frame as f32 / TIMELINE_FPS;
    if snapped > duration {
        if snapped - duration <= 1e-4 {
            // A clip end that equals a frame within float rounding.
            snapped = duration;
        } else {
            frame = (frame - 1).max(0);
            snapped = frame as f32 / TIMELINE_FPS;
        }
    }
    (frame, snapped)
}

const FALLOFF_CHOICES: [Falloff; 5] = [
    Falloff::Smooth,
    Falloff::Sphere,
    Falloff::Sharp,
    Falloff::Linear,
    Falloff::Constant,
];

/// Falloff picker shared by the Sculpt and Hair shelves. Returns true when the
/// choice changed.
fn falloff_combo(
    ui: &mut egui::Ui,
    id_salt: &'static str,
    value: &mut Falloff,
    hits: &mut Vec<(&'static str, Rect)>,
    label_hit: &'static str,
    option_hits: [&'static str; 5],
) -> bool {
    let mut changed = false;
    let response = hover_hint(
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(value.name())
            .show_ui(ui, |ui| {
                for (falloff, hit) in FALLOFF_CHOICES.into_iter().zip(option_hits) {
                    let response = menu_hint(
                        ui.selectable_value(value, falloff, falloff.name()),
                        falloff_hint(falloff),
                    );
                    hits.push((hit, response.rect));
                    if response.clicked() {
                        changed = true;
                    }
                }
            })
            .response,
        "How strongly the brush acts from the centre of its circle out to the edge.",
    );
    hits.push((label_hit, response.rect));
    changed
}

/// X/Y/Z symmetry checkboxes shared by the Sculpt and Hair shelves. Returns
/// true when any axis changed.
fn symmetry_checkboxes(
    ui: &mut egui::Ui,
    symmetry: &mut [bool; 3],
    hits: &mut Vec<(&'static str, Rect)>,
    option_hits: [&'static str; 3],
) -> bool {
    let mut changed = false;
    for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
        let mut on = symmetry[axis];
        let hint = match axis {
            0 => "Mirror each stroke across the X axis.",
            1 => "Mirror each stroke across the Y axis.",
            _ => "Mirror each stroke across the Z axis.",
        };
        let response = hover_hint(ui.checkbox(&mut on, label), hint);
        if response.changed() {
            symmetry[axis] = on;
            changed = true;
        }
        hits.push((option_hits[axis], response.rect));
    }
    changed
}

impl App {
    /// Fill the Model shelf and return the choices it made.
    fn model_shelf(&mut self, ui: &mut egui::Ui) -> (Option<&'static str>, Option<SelectAction>) {
        match self.tool {
            Tool::Cloth => {
                self.cloth_tool_shelf(ui);
                return (None, None);
            }
            Tool::Hair => {
                self.hair_tool_shelf(ui);
                return (None, None);
            }
            _ => {}
        }
        let mut primitive = None;
        for (icon, name, hint) in [
            (icons::Icon::Cube, "cube", "Add a cube"),
            (icons::Icon::Plane, "plane", "Add a flat plane"),
            (icons::Icon::Cylinder, "cylinder", "Add a cylinder"),
            (icons::Icon::Cone, "cone", "Add a cone"),
            (
                icons::Icon::Icosphere,
                "icosphere",
                "Add a round ball of triangles",
            ),
            (
                icons::Icon::QuadSphere,
                "quadsphere",
                "Add a round ball made of four-sided faces",
            ),
        ] {
            let response = hover_hint(shelf_icon_button(ui, icon, name, false), hint);
            self.hits.push((name, response.rect));
            if response.clicked() {
                primitive = Some(name);
            }
        }
        if !self.doc.surface_curves.is_empty() {
            ui.add_space(6.0);
            let response = hover_hint(
                ui.add(egui::Button::new("Bake curves")),
                "Turn every surface curve into mesh edges and clear the curves. Push/Pull and Bevel work again after baking.",
            );
            self.hits.push(("Bake curves", response.rect));
            if response.clicked() {
                self.commit_curve_style_edit();
                self.run("surface.curve.bake", json!({}));
            }
        }
        let picked = self.selected_curve.and_then(|id| {
            self.doc
                .surface_curves
                .get(id)
                .map(|curve| (id, curve.color, curve.width))
        });
        let picked_id = picked.map(|picked| picked.0);
        if self
            .curve_style_edit
            .as_ref()
            .is_some_and(|edit| Some(edit.id) != picked_id)
        {
            self.commit_curve_style_edit();
        }
        if let Some((id, mut color, mut width)) = picked {
            ui.add_space(6.0);
            ui.label(format!("curve {id}"));
            ui.label("width");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut width)
                        .range(0.0..=MAX_SURFACE_CURVE_WIDTH)
                        .speed(0.1)
                        .fixed_decimals(1),
                ),
                "Line width in pixels for the picked surface curve's own style. Style keys override it in Animate mode.",
            );
            self.hits.push(("Curve width", response.rect));
            let width_changed = response.changed();
            let width_finished = response.drag_stopped()
                || response.lost_focus()
                || (width_changed && !response.has_focus() && !response.dragged());
            ui.label("colour");
            let response = hover_hint(
                ui.color_edit_button_srgb(&mut color),
                "Choose the line colour for the picked surface curve's own style. Style keys override it in Animate mode.",
            );
            self.hits.push(("Curve colour", response.rect));
            let color_changed = response.changed();
            ui.label(format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]));
            if width_changed {
                self.edit_picked_curve_style(id, color, width, false);
            }
            if color_changed {
                self.edit_picked_curve_style(id, color, width, true);
            }
            let commit = self.curve_style_edit.as_ref().is_some_and(|edit| {
                edit.id == id
                    && (width_finished
                        || (edit.color_picker && !egui::Popup::is_any_open(ui.ctx())))
            });
            if commit {
                self.commit_curve_style_edit();
            }
        }
        ui.add_space(6.0);
        for (mode, label, hint) in [
            (
                MeshMode::Object,
                "Object",
                "Pick a whole separate piece, with all its faces",
            ),
            (MeshMode::Vert, "Vertex", "Pick one corner point (a vertex)"),
            (
                MeshMode::Edge,
                "Edge",
                "Pick one line between two corners (an edge)",
            ),
            (MeshMode::Face, "Face", "Pick one flat side (a face)"),
        ] {
            let response = hover_hint(ui.selectable_label(self.pick_mode == mode, label), hint);
            self.hits.push((label, response.rect));
            if response.clicked() && self.pick_mode != mode {
                self.pick_mode = mode;
                self.doc.selection.convert_mode(&self.doc.mesh, mode);
                self.status = format!(
                    "converted selection to {}: {}",
                    mode.name(),
                    self.selection_status()
                );
                self.upload_mesh();
            }
        }
        ui.add_space(6.0);
        let response = hover_hint(
            egui::ComboBox::from_label("snap")
                .selected_text(match self.snap {
                    Some(step) => format!("{:.2} m", SNAP_STEPS[step]),
                    None => "off".to_string(),
                })
                .show_ui(ui, |ui| {
                    let response = menu_hint(
                        ui.selectable_label(self.snap.is_none(), "off"),
                        "Move freely, with no fixed step",
                    );
                    self.hits.push(("Snap off", response.rect));
                    if response.clicked() {
                        self.snap = None;
                    }
                    for (step, value) in SNAP_STEPS.iter().enumerate() {
                        let hint =
                            format!("Round Move and Push/Pull drags to steps of {value:.2} m");
                        let response = menu_hint(
                            ui.selectable_label(self.snap == Some(step), format!("{value:.2} m")),
                            &hint,
                        );
                        if response.clicked() {
                            self.snap = Some(step);
                        }
                    }
                })
                .response,
            "Round Move and Push/Pull drags to fixed steps; choose off to move freely",
        );
        self.hits.push(("snap", response.rect));
        ui.add_space(6.0);
        let select_action = self.selection_buttons(ui);
        (primitive, select_action)
    }

    /// Cloth tool options: convert an open shape, or let existing cloth fall.
    fn cloth_tool_shelf(&mut self, ui: &mut egui::Ui) {
        ui.label(
            "Cloth: click an open shape in the viewport, or select shapes and press Make cloth",
        );
        let response = hover_hint(
            ui.button("Make cloth"),
            "Turn open shapes (or selected open shapes) into cloth that can drape. Closed shapes stay solid.",
        );
        self.hits.push(("Make cloth", response.rect));
        if response.clicked() {
            self.run("cloth.convert", json!({}));
        }
        let response = hover_hint(
            ui.button("Let fall"),
            "Let the cloth fall and rest on the solid shapes under it.",
        );
        self.hits.push(("Let fall", response.rect));
        if response.clicked() {
            self.run("cloth.drop", json!({}));
        }
    }

    /// Hair tool options: procedural model type, stiffness and growth controls.
    fn hair_tool_shelf(&mut self, ui: &mut egui::Ui) {
        ui.label(
            "Hair: click a shape in the viewport to grow hair, or select faces and press Grow hair",
        );
        let mut settings = *self.doc.hair.settings();
        let mut changed = false;
        let mut grow = false;
        let mut clear = false;
        ui.horizontal(|ui| {
            let mut model = settings.model;
            ui.label("model");
            let response = hover_hint(
                egui::ComboBox::from_id_salt("hair_model_shelf")
                    .selected_text(model.label())
                    .show_ui(ui, |ui| {
                        for option in simp_core::HairModel::ALL {
                            let response = menu_hint(
                                ui.selectable_value(&mut model, option, option.label()),
                                hair_model_hint(option),
                            );
                            self.hits.push((hair_model_hit(option), response.rect));
                        }
                    })
                    .response,
                simp_core::HairModel::menu_hint(),
            );
            self.hits.push(("Hair model", response.rect));
            if changed_model(&mut settings, model) {
                changed = true;
            }
        });
        ui.label("count");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.count)
                    .range(1..=1024)
                    .speed(1.0),
            ),
            "How many strands of hair to grow on the selected faces.",
        );
        self.hits.push(("Hair count", response.rect));
        changed |= response.changed();
        ui.label("stiffness");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.stiffness)
                    .range(0.0..=1.0)
                    .speed(0.01)
                    .fixed_decimals(2),
            ),
            "How stiff each new strand is: 0 droops softly, 1 stays straight along the surface normal.",
        );
        self.hits.push(("Hair stiffness", response.rect));
        changed |= response.changed();
        ui.label("length");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.length)
                    .range(0.01..=2.0)
                    .speed(0.005)
                    .fixed_decimals(3),
            ),
            "Hair length in metres.",
        );
        self.hits.push(("Hair length", response.rect));
        changed |= response.changed();
        ui.label("width");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.width)
                    .range(0.002..=0.05)
                    .speed(0.001)
                    .fixed_decimals(3),
            ),
            "Width of each strand in metres. Wider strands look thicker.",
        );
        self.hits.push(("Hair width", response.rect));
        changed |= response.changed();
        ui.label("curl");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.curl)
                    .range(0.0..=1.0)
                    .speed(0.01)
                    .fixed_decimals(2),
            ),
            "How much each strand curls, from 0 (straight) to 1 (tight curl).",
        );
        self.hits.push(("Hair curl", response.rect));
        changed |= response.changed();
        ui.label("segments");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.segments)
                    .range(2..=8)
                    .speed(1.0),
            ),
            "How many straight pieces make up each strand. More pieces give smoother curves.",
        );
        self.hits.push(("Hair segments", response.rect));
        changed |= response.changed();
        ui.label("colour");
        let mut srgb = settings.color;
        let response = hover_hint(
            ui.color_edit_button_srgb(&mut srgb),
            "Choose the colour of the hair.",
        );
        self.hits.push(("Hair colour", response.rect));
        if response.changed() {
            settings.color = srgb;
            changed = true;
        }
        ui.label(format!("#{:02x}{:02x}{:02x}", srgb[0], srgb[1], srgb[2]));
        ui.label("seed");
        let response = hover_hint(
            ui.add(egui::DragValue::new(&mut settings.seed).speed(1.0)),
            "Number that picks the random pattern. Change it to get a different hair layout.",
        );
        self.hits.push(("Hair seed", response.rect));
        changed |= response.changed();
        ui.label("roughness");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut settings.roughness)
                    .range(0.0..=1.0)
                    .speed(0.01)
                    .fixed_decimals(2),
            ),
            "How rough the hair looks: 0 is glossy, 1 is dull.",
        );
        self.hits.push(("Hair roughness", response.rect));
        changed |= response.changed();
        let response = hover_hint(
            ui.add_enabled(
                self.doc.mesh.face_count() > 0,
                egui::Button::new("Grow hair"),
            ),
            "Grow hair on the selected faces, or on the whole model when nothing is selected.",
        );
        self.hits.push(("Hair Grow", response.rect));
        if response.clicked() {
            grow = true;
        }
        let response = hover_hint(
            ui.add_enabled(!self.doc.hair.is_empty(), egui::Button::new("Clear hair")),
            "Remove all hair from the model but keep these hair settings.",
        );
        self.hits.push(("Hair Clear", response.rect));
        if response.clicked() {
            clear = true;
        }
        if changed {
            self.run(
                "hair.set",
                json!({
                    "count": settings.count,
                    "length": settings.length,
                    "width": settings.width,
                    "segments": settings.segments,
                    "curl": settings.curl,
                    "seed": settings.seed,
                    "color": format!("#{:02x}{:02x}{:02x}", settings.color[0], settings.color[1], settings.color[2]),
                    "roughness": settings.roughness,
                    "model": settings.model.name(),
                    "stiffness": settings.stiffness,
                }),
            );
        }
        if grow {
            self.run("hair.grow", json!({}));
        }
        if clear {
            self.run("hair.clear", json!({}));
        }
    }

    pub(super) fn shelf(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode;
        let mut primitive = None;
        let mut select_action = None;
        let panel = egui::Panel::bottom("shelf")
            .min_size(SHELF_MIN_HEIGHT)
            .show(ui, |ui| match mode {
                Mode::Model => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
                        let (p, a) = self.model_shelf(ui);
                        primitive = p;
                        select_action = a;
                    });
                }
                Mode::Sculpt => self.sculpt_shelf(ui),
                Mode::Paint => self.paint_shelf(ui),
                Mode::Hair => self.hair_shelf(ui),
                Mode::Animate => self.animate_shelf(ui),
            });
        self.shelf_rect = panel.response.rect;
        if let Some(name) = primitive {
            self.add_primitive(name);
        }
        if let Some(action) = select_action {
            self.run_select_action(action);
        }
    }

    /// Sculpt brushes and brush settings in the bottom shelf.
    fn sculpt_shelf(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            for (index, brush) in BRUSHES.iter().enumerate() {
                let response = hover_hint(
                    ui.selectable_label(self.brush == index, *brush),
                    brush_hint(index),
                );
                self.hits.push((
                    match index {
                        0 => "Sculpt Draw",
                        1 => "Sculpt Grab",
                        2 => "Sculpt Smooth",
                        3 => "Sculpt Flatten",
                        4 => "Sculpt Pinch",
                        _ => "Sculpt Crease",
                    },
                    response.rect,
                ));
                if response.clicked() {
                    self.select_sculpt_brush(index);
                }
            }
            ui.separator();
            ui.label("radius");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.sculpt_radius)
                        .range(0.02..=2.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "Size of the brush circle, in metres. With a selection, the circle also sets how wide the soft falloff ring is.",
            );
            self.hits.push(("Sculpt radius", response.rect));
            ui.label("strength");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.sculpt_strength)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "How strongly the brush changes the surface, from 0 (no change) to 1 (full effect).",
            );
            self.hits.push(("Sculpt strength", response.rect));
            ui.label("falloff");
            let _ = falloff_combo(
                ui,
                "sculpt_falloff",
                &mut self.sculpt_falloff,
                &mut self.hits,
                "Sculpt falloff",
                [
                    "Sculpt falloff smooth",
                    "Sculpt falloff sphere",
                    "Sculpt falloff sharp",
                    "Sculpt falloff linear",
                    "Sculpt falloff constant",
                ],
            );
            ui.label("symmetry");
            let _ = symmetry_checkboxes(
                ui,
                &mut self.sculpt_symmetry,
                &mut self.hits,
                ["Sculpt sym X", "Sculpt sym Y", "Sculpt sym Z"],
            );
            let mask = hover_hint(
                ui.selectable_label(self.sculpt_mask_mode, "Mask"),
                "Paint a mask on the surface instead of sculpting. Masked vertices stay still. Hold Ctrl while dragging to erase the mask.",
            );
            self.hits.push(("Sculpt mask", mask.rect));
            if mask.clicked() {
                self.sculpt_mask_mode = !self.sculpt_mask_mode;
                self.status = if self.sculpt_mask_mode {
                    "mask mode: drag to paint a mask; Ctrl erases".to_string()
                } else {
                    "sculpt mode".to_string()
                };
            }
            let clear = hover_hint(
                ui.add_enabled(
                    !self.doc.mask.is_empty(),
                    egui::Button::new("Clear mask"),
                ),
                "Remove the mask so every vertex can be sculpted again.",
            );
            self.hits.push(("Sculpt clear mask", clear.rect));
            if clear.clicked() {
                self.run("sculpt.mask", json!({"clear": true}));
                self.status = "sculpt mask cleared".to_string();
            }
        });
    }

    /// Hair brush settings in the bottom shelf.
    fn hair_shelf(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            ui.label("radius");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.hair_radius)
                        .speed(0.005)
                        .range(0.005..=1.0)
                        .fixed_decimals(3),
                ),
                "Size of the brush circle, in metres. A bigger circle affects more hair at once.",
            );
            self.hits.push(("Hair radius", response.rect));
            ui.label("strength");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.hair_strength)
                        .speed(0.01)
                        .range(0.0..=1.0)
                        .fixed_decimals(2),
                ),
                "How strongly each stroke moves the hair, from 0 (no change) to 1 (full effect).",
            );
            self.hits.push(("Hair strength", response.rect));
            ui.label("falloff");
            let changed_falloff = falloff_combo(
                ui,
                "hair_falloff",
                &mut self.hair_falloff,
                &mut self.hits,
                "Hair falloff",
                [
                    "Falloff smooth",
                    "Falloff sphere",
                    "Falloff sharp",
                    "Falloff linear",
                    "Falloff constant",
                ],
            );
            if changed_falloff {
                self.hair_stroke = None;
            }
            ui.label("symmetry");
            if symmetry_checkboxes(
                ui,
                &mut self.hair_symmetry,
                &mut self.hits,
                ["Hair sym X", "Hair sym Y", "Hair sym Z"],
            ) {
                self.hair_stroke = None;
            }
            ui.label("Shift smooths");
        });
    }

    /// Animate shelf: timeline/keyframes, bone tools, weights and brush.
    fn animate_shelf(&mut self, ui: &mut egui::Ui) {
        let bones = self.doc.rig.skeleton().bone_count();
        let selected = if bones == 0 {
            0
        } else {
            self.weight_bone.min(bones - 1)
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            let play_label = if self.animate_playing {
                "Pause"
            } else {
                "Play"
            };
            let has_animation = self.doc.has_animation_keys();
            let response = hover_hint(
                ui.add_enabled(has_animation, egui::Button::new(play_label)),
                "Play the keyed bone, hair, part visibility and camera animation in a loop, or pause it. The Space key does the same in Animate mode.",
            );
            self.hits.push(("Animation Play", response.rect));
            if response.clicked() {
                self.toggle_animation_playback();
            }
            ui.label("time");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.animation_time)
                        .range(0.0..=self.timeline_duration)
                        .speed(0.05)
                        .fixed_decimals(2)
                        .suffix(" s"),
                ),
                "Current time on the timeline, in seconds. Changing it evaluates the keyed poses and hair for preview.",
            );
            self.hits.push(("Animation time", response.rect));
            if response.changed() {
                self.animation_time = self.animation_time.clamp(0.0, self.timeline_duration);
                self.animate_playing = false;
                self.apply_animation_preview();
            }
            ui.label("length");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.timeline_duration)
                        .range(0.5..=600.0)
                        .speed(0.1)
                        .fixed_decimals(2)
                        .suffix(" s"),
                ),
                "Length of the timeline in seconds. Playback loops from 0 to this time.",
            );
            self.hits.push(("Timeline length", response.rect));
            if response.changed() {
                self.timeline_duration = self.timeline_duration.max(0.5);
                self.animation_time = self.animation_time.min(self.timeline_duration);
                self.animate_playing = false;
                self.apply_animation_preview();
            }
            ui.separator();
            let response = hover_hint(
                ui.add_enabled(
                    self.timeline_zoom < TIMELINE_MAX_ZOOM,
                    egui::Button::new("Zoom In"),
                ),
                "Zoom in on the timeline around the playhead so dense keys are easier to pick and drag.",
            );
            self.hits.push(("Timeline zoom in", response.rect));
            if response.clicked() {
                self.set_timeline_zoom((self.timeline_zoom * 2.0).min(TIMELINE_MAX_ZOOM));
            }
            let response = hover_hint(
                ui.add_enabled(
                    self.timeline_zoom > 1.0,
                    egui::Button::new("Zoom Out"),
                ),
                "Zoom out one step to show more of the timeline.",
            );
            self.hits.push(("Timeline zoom out", response.rect));
            if response.clicked() {
                self.set_timeline_zoom((self.timeline_zoom * 0.5).max(1.0));
            }
            let response = hover_hint(
                ui.add_enabled(
                    self.timeline_zoom > 1.0 || self.timeline_view_start > 0.0,
                    egui::Button::new("Fit"),
                ),
                "Fit the whole clip in the timeline again.",
            );
            self.hits.push(("Timeline fit", response.rect));
            if response.clicked() {
                self.set_timeline_zoom(1.0);
            }
            ui.label(format!("zoom {:.0}x", self.timeline_zoom));
            ui.separator();
            ui.label("preset");
            for preset in AnimationPreset::ALL {
                let (hit, hint) = match preset {
                    AnimationPreset::Idle => (
                        "Preset Idle",
                        "Apply the looping Idle preset to the timeline (2.0 s): gentle breathing and sway. It replaces the current keys.",
                    ),
                    AnimationPreset::Walk => (
                        "Preset Walk",
                        "Apply the looping Walk preset to the timeline (1.0 s): opposite leg and arm swings with a root bob. It replaces the current keys.",
                    ),
                    AnimationPreset::Run => (
                        "Preset Run",
                        "Apply the looping Run preset to the timeline (0.6 s): a faster, bigger stride and arm swing with a root bob. It replaces the current keys.",
                    ),
                    AnimationPreset::Talk => (
                        "Preset Talk",
                        "Apply the looping Talk preset to the timeline (2.0 s): head nods, turns and hand gestures. It replaces the current keys.",
                    ),
                    AnimationPreset::Wave => (
                        "Preset Wave",
                        "Apply the looping Wave preset to the timeline (1.2 s): one raised arm waves with a slight body sway. It replaces the current keys.",
                    ),
                };
                let response = hover_hint(
                    ui.add_enabled(bones > 0, egui::Button::new(preset.label())),
                    hint,
                );
                self.hits.push((hit, response.rect));
                if response.clicked() {
                    self.apply_animation_preset(preset);
                }
            }
            ui.separator();
            let response = hover_hint(
                ui.add_enabled(bones > 0, egui::Button::new("Set Key")),
                "Key the selected bone's current head position at the current time. A bone with a path shows it in the viewport.",
            );
            self.hits.push(("Set Key", response.rect));
            if response.clicked() {
                self.set_selected_key();
            }
            let has_path = bones > 0 && self.doc.animation.has_path(selected);
            let response = hover_hint(
                ui.add_enabled(has_path, egui::Button::new("Remove Key")),
                "Remove the keyframe nearest the current time from the selected bone's path.",
            );
            self.hits.push(("Remove Key", response.rect));
            if response.clicked() {
                self.remove_selected_key();
            }
            let response = hover_hint(
                ui.add_enabled(has_path, egui::Button::new("Clear Path")),
                "Remove every keyframe from the selected bone's path.",
            );
            self.hits.push(("Clear Path", response.rect));
            if response.clicked() {
                self.clear_selected_path();
            }
            let keys = if bones > 0 {
                self.doc.animation.keys(selected).len()
            } else {
                0
            };
            ui.label(format!(
                "path: {keys} keys{}",
                if has_path { " (visible)" } else { "" }
            ));
            ui.separator();
            let hair_key_count = self.doc.hair_animation.key_count();
            let has_hair_keys = hair_key_count > 0;
            let has_hair = self.doc.hair.guide_count() > 0 || has_hair_keys;
            let hair_near = self
                .doc
                .hair_animation
                .keys()
                .iter()
                .any(|key| (key.time - self.animation_time).abs() <= 0.05);
            let response = hover_hint(
                ui.add_enabled(has_hair, egui::Button::new("Set Hair Key")),
                "Key the current hair transform at the current time. Hair keys appear as green dots on the timeline.",
            );
            self.hits.push(("Set Hair Key", response.rect));
            if response.clicked() {
                self.set_hair_key();
            }
            let response = hover_hint(
                ui.add_enabled(hair_near, egui::Button::new("Remove Hair Key")),
                "Remove the hair transform keyframe nearest the current time.",
            );
            self.hits.push(("Remove Hair Key", response.rect));
            if response.clicked() {
                self.remove_hair_key();
            }
            let response = hover_hint(
                ui.add_enabled(has_hair_keys, egui::Button::new("Clear Hair Keys")),
                "Remove every keyed hair transform.",
            );
            self.hits.push(("Clear Hair Keys", response.rect));
            if response.clicked() {
                self.clear_hair_keys();
            }
            ui.label(format!("hair: {hair_key_count} keys"));
        });
        self.animate_timeline(ui, selected);
        let compact = crate::compact_shell(ui.ctx());
        let control_height = if compact {
            36.0
        } else {
            ui.spacing().interact_size.y
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            ui.label("marker");
            let response = hover_hint(
                ui.add_sized(
                    [if compact { 84.0 } else { 64.0 }, control_height],
                    egui::TextEdit::singleline(&mut self.marker_name).hint_text("Start"),
                ),
                "Name for the next timeline marker, for example Start or Stop.",
            );
            self.hits.push(("Marker name", response.rect));
            let response = hover_hint(
                ui.add_enabled(
                    !self.marker_name.trim().is_empty(),
                    egui::Button::new("Set Marker").min_size(Vec2::new(0.0, control_height)),
                ),
                "Put a marker with this name at the nearest 24 fps animation frame to the current time. Markers draw on the timeline and save in the .simp file.",
            );
            self.hits.push(("Set Marker", response.rect));
            if response.clicked() {
                self.set_marker();
            }
            let marker_near = self.marker_near_playhead().is_some();
            let response = hover_hint(
                ui.add_enabled(
                    marker_near,
                    egui::Button::new("Remove Marker").min_size(Vec2::new(0.0, control_height)),
                ),
                "Remove the selected marker, or the timeline marker nearest the current time (within 0.05 s).",
            );
            self.hits.push(("Remove Marker", response.rect));
            if response.clicked() {
                self.remove_marker_near_playhead();
            }
            for (forward, label, hit, hint) in [
                (
                    false,
                    "Prev Marker",
                    "Previous marker",
                    "Move the playhead to the previous marker time before the current time. Marker times do not change.",
                ),
                (
                    true,
                    "Next Marker",
                    "Next marker",
                    "Move the playhead to the next marker time after the current time. Marker times do not change.",
                ),
            ] {
                let enabled = self.marker_jump_target(forward).is_some();
                let response = hover_hint(
                    ui.add_enabled(
                        enabled,
                        egui::Button::new(label).min_size(Vec2::new(0.0, control_height)),
                    ),
                    hint,
                );
                self.hits.push((hit, response.rect));
                if response.clicked() {
                    self.jump_marker(forward);
                }
            }
            for (frames, label, hit, hint) in [
                (
                    -1,
                    "Marker -1f",
                    "Marker previous frame",
                    "Move the selected marker one 24 fps animation frame (1/24 s) earlier.",
                ),
                (
                    1,
                    "Marker +1f",
                    "Marker next frame",
                    "Move the selected marker one 24 fps animation frame (1/24 s) later.",
                ),
            ] {
                let response = hover_hint(
                    ui.add_enabled(
                        marker_near,
                        egui::Button::new(label).min_size(Vec2::new(0.0, control_height)),
                    ),
                    hint,
                );
                self.hits.push((hit, response.rect));
                if response.clicked() {
                    self.nudge_marker(frames);
                }
            }
            let response = hover_hint(
                ui.add_enabled(
                    !self.doc.markers.is_empty(),
                    egui::Button::new("Clear Markers").min_size(Vec2::new(0.0, control_height)),
                ),
                "Remove every timeline marker.",
            );
            self.hits.push(("Clear Markers", response.rect));
            if response.clicked() {
                self.animate_playing = false;
                self.run("marker.clear", json!({}));
            }
            ui.label(format!("markers: {}", self.doc.markers.markers().len()));
        });
        if !self.doc.surface_curves.is_empty() {
            self.sync_curve_key_fields();
            self.curve_key_shelf(ui);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            let response = hover_hint(
                ui.button("Auto Bone"),
                "Find the body, place core bones and extend bones to any extremities. Also binds distance weights.",
            );
            self.hits.push(("Auto Bone", response.rect));
            if response.clicked() {
                self.run("rig.auto_bone", json!({}));
            }
            let response = hover_hint(
                ui.button("Distance Weights"),
                "Bind every vertex to its nearest bones by distance, keeping the current skeleton.",
            );
            self.hits.push(("Distance Weights", response.rect));
            if response.clicked() {
                self.run("rig.distance_weights", json!({}));
            }
            ui.separator();
            let names: Vec<String> = self
                .doc
                .rig
                .skeleton()
                .bones()
                .iter()
                .map(|bone| bone.name().to_string())
                .collect();
            if names.is_empty() {
                ui.label("no bones yet");
            } else {
                if self.weight_bone >= names.len() {
                    self.weight_bone = names.len() - 1;
                }
                let current = self.weight_bone;
                let mut chosen = current;
                ui.label("bone");
                let response = hover_hint(
                    egui::ComboBox::from_id_salt("weight_bone_shelf")
                        .selected_text(format!("{}: {}", current + 1, names[current]))
                        .show_ui(ui, |ui| {
                            for (index, name) in names.iter().enumerate() {
                                let response = menu_hint(
                                    ui.selectable_value(
                                        &mut chosen,
                                        index,
                                        format!("{}: {name}", index + 1),
                                    ),
                                    "Select this bone for weight painting, posing, editing or keyframing.",
                                );
                                self.hits.push(("Weight bone", response.rect));
                            }
                        })
                        .response,
                    "Choose the selected bone for weights, posing, editing and keyframes.",
                );
                self.hits.push(("Weight bone", response.rect));
                if chosen != current {
                    if self.cancel_weight_stroke() {
                        self.upload_mesh();
                    }
                    self.weight_bone = chosen;
                    self.sync_pose_euler();
                }
            }
            if self.animate_tool.is_bone() {
                let hint = match self.animate_tool {
                    AnimateTool::MoveBone => {
                        "Drag a bone to turn it around its head; its children and the weighted model follow. Hold Shift while dragging to move the bone."
                    }
                    AnimateTool::AddBone => {
                        "Click the model or ground to add a bone there, or drag to set its tail. A new bone starts at the selected bone's tail so the chain stays connected."
                    }
                    AnimateTool::EditBone => {
                        "Click a bone to select it. Drag its tail or head to reshape the connected chain, or drag the middle to move the bone and its children."
                    }
                    _ => "Click a bone in the viewport to remove it, or remove the selected bone here.",
                };
                ui.label(hint);
                if self.animate_tool == AnimateTool::RemoveBone {
                    let response = hover_hint(
                        ui.add_enabled(
                            self.doc.rig.skeleton().bone_count() > 0,
                            egui::Button::new("Remove Selected Bone"),
                        ),
                        "Remove the selected bone, lift its children and keep the remaining rig weighted.",
                    );
                    self.hits.push(("Remove Selected Bone", response.rect));
                    if response.clicked() {
                        self.remove_selected_bone();
                    }
                }
            } else {
                ui.label("radius");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.weight_radius)
                            .range(0.01..=2.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    ),
                    "Size of the weight brush circle, in metres.",
                );
                self.hits.push(("Weight radius", response.rect));
                ui.label("strength");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.weight_strength)
                            .range(0.0..=1.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    ),
                    "How strongly each stroke changes the weight, from 0 to 1.",
                );
                self.hits.push(("Weight strength", response.rect));
                ui.label("weight");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.weight_value)
                            .range(0.0..=1.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    ),
                    "Target weight for Paint, from 0 to 100 percent of this bone.",
                );
                self.hits.push(("Weight value", response.rect));
            }
            ui.separator();
            let response = hover_hint(
                ui.add_enabled(!self.doc.pose.is_rest(), egui::Button::new("Reset Pose")),
                "Return every bone to its rest pose.",
            );
            self.hits.push(("Reset Pose", response.rect));
            if response.clicked() {
                self.pose_before = None;
                self.animate_playing = false;
                self.run("rig.reset_pose", json!({}));
            }
        });
    }

    /// Surface curve style fields and key buttons in the Animate shelf.
    fn curve_key_shelf(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            let key_count = self.doc.surface_curve_animation.key_count();
            let key_near = self
                .doc
                .surface_curve_animation
                .keys()
                .iter()
                .any(|key| (key.time - self.animation_time).abs() <= 0.05);
            let mut edited = false;
            let mut style_changed = false;
            ui.label("curve");
            let response = hover_hint(
                ui.checkbox(&mut self.curve_key_draft.style.visible, "visible"),
                "Show or hide every surface curve from the next key onward. Visibility holds between keys.",
            );
            self.hits.push(("Curve visible", response.rect));
            style_changed |= response.changed();
            edited |= response.changed() || response.clicked() || response.has_focus();
            ui.label("opacity");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.curve_key_draft.style.opacity)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "Line opacity for the next surface curve key, from 0 (clear) to 1 (opaque).",
            );
            self.hits.push(("Curve opacity", response.rect));
            style_changed |= response.changed();
            edited |= response.changed() || response.clicked() || response.has_focus();
            ui.label("width");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.curve_key_draft.style.width)
                        .range(0.0..=MAX_SURFACE_CURVE_WIDTH)
                        .speed(0.1)
                        .fixed_decimals(1),
                ),
                "Line width in pixels for the next surface curve key.",
            );
            self.hits.push(("Curve width", response.rect));
            style_changed |= response.changed();
            edited |= response.changed() || response.clicked() || response.has_focus();
            ui.label("colour");
            let mut srgb = self.curve_key_draft.style.color;
            let response = hover_hint(
                ui.color_edit_button_srgb(&mut srgb),
                "Choose the line colour for the next surface curve key.",
            );
            self.hits.push(("Curve colour", response.rect));
            if response.changed() {
                self.curve_key_draft.style.color = srgb;
                style_changed = true;
            }
            edited |= response.changed() || response.clicked() || response.has_focus();
            ui.label(format!("#{:02x}{:02x}{:02x}", srgb[0], srgb[1], srgb[2]));
            if style_changed {
                self.curve_key_draft.edited = true;
            }
            if edited {
                self.animate_playing = false;
            }
            ui.separator();
            let response = hover_hint(
                ui.button("Set Curve Key"),
                "Store the visible, opacity, colour and width fields as one style key for every surface curve at the current time.",
            );
            self.hits.push(("Set Curve Key", response.rect));
            if response.clicked() {
                self.set_curve_key();
            }
            let response = hover_hint(
                ui.add_enabled(
                    key_near,
                    egui::Button::new("Remove Curve Key"),
                ),
                "Remove the surface curve style key nearest the current time (within 0.05 s).",
            );
            self.hits.push(("Remove Curve Key", response.rect));
            if response.clicked() {
                self.remove_curve_key();
            }
            let response = hover_hint(
                ui.add_enabled(
                    key_count > 0,
                    egui::Button::new("Clear Curve Keys"),
                ),
                "Remove every surface curve style key.",
            );
            self.hits.push(("Clear Curve Keys", response.rect));
            if response.clicked() {
                self.clear_curve_keys();
            }
            ui.label(format!("curve: {key_count} keys"));
        });
        let readout_key = self
            .hovered_curve_key
            .and_then(|time| self.surface_curve_key_at(time))
            .map(|key| ("hovered", key))
            .or_else(|| {
                self.selected_curve_key
                    .and_then(|time| self.surface_curve_key_at(time))
                    .map(|key| ("selected", key))
            });
        let readout = match readout_key {
            Some((state, mut key)) => {
                if self.curve_key_draft.edited
                    && (key.time - self.animation_time).abs() < SURFACE_CURVE_KEY_TIME_EPSILON
                {
                    let draft = self.curve_key_draft.style;
                    key.visible = draft.visible;
                    key.opacity = draft.opacity;
                    key.color = draft.color;
                    key.width = draft.width;
                }
                format!(
                    "{state} key {:.2} s: {}, opacity {:.2}, width {:.1} px, #{:02x}{:02x}{:02x}",
                    key.time,
                    if key.visible { "visible" } else { "hidden" },
                    key.opacity,
                    key.width,
                    key.color[0],
                    key.color[1],
                    key.color[2],
                )
            }
            None => "curve key: hover or select a key".to_string(),
        };
        let hint = if readout_key.is_some() {
            format!(
                "{readout}. Click a violet key dot in the timeline to select it, or hover one to inspect it."
            )
        } else {
            "Readout for the selected or hovered surface curve style key: its timeline time, visibility, opacity, width and colour. Click a violet key dot in the timeline to select it, or hover one to inspect it.".to_string()
        };
        let response = hover_hint(
            ui.add(egui::Label::new(egui::RichText::new(readout).size(10.5)).truncate()),
            &hint,
        );
        self.hits.push(("Curve key readout", response.rect));
    }

    /// Marker flag under a pointer inside the top marker band. Markers at the
    /// same time share one flag: `cycle` returns the next marker in name order
    /// after the marker selected at the playhead, else the first sorted name;
    /// without `cycle`, the selected marker at the playhead wins, else the
    /// first sorted name. The band sits above the bone key lane, so markers at
    /// key times stay separate from key dots.
    fn timeline_marker_at(
        &self,
        pointer: egui::Pos2,
        rect: Rect,
        view: TimelineView,
        cycle: bool,
    ) -> Option<usize> {
        let band_bottom = view.bone_y - view.lane;
        if pointer.y < rect.top() || pointer.y > band_bottom {
            return None;
        }
        let marker_reach = if view.compact {
            COMPACT_TIMELINE_MARKER_REACH
        } else {
            TIMELINE_MARKER_REACH
        };
        let markers = self.doc.markers.markers();
        let anchor = markers
            .iter()
            .enumerate()
            .filter(|(_, marker)| view.shows(marker.time))
            .map(|(index, marker)| (index, (pointer.x - view.x(marker.time)).abs()))
            .filter(|(_, dx)| *dx <= marker_reach)
            .min_by(|(ia, da), (ib, db)| da.total_cmp(db).then_with(|| ia.cmp(ib)))
            .map(|(index, _)| index)?;
        let group = marker_time_group(markers, anchor);
        let selected = self
            .marker_near_playhead()
            .map(|marker| marker.name.as_str());
        let mut first = None;
        let mut selected_index = None;
        let mut next_after_selected = None;
        for (index, marker) in markers.iter().enumerate().take(group.end).skip(group.start) {
            if !view.shows(marker.time) {
                continue;
            }
            if first.is_none() {
                first = Some(index);
            }
            if selected == Some(marker.name.as_str()) {
                selected_index = Some(index);
            } else if selected_index.is_some() && next_after_selected.is_none() {
                next_after_selected = Some(index);
            }
        }
        let first = first?;
        if !cycle {
            return selected_index.or(Some(first));
        }
        match selected_index {
            Some(_) => next_after_selected.or(Some(first)),
            None => Some(first),
        }
    }

    /// Nearest visible timeline key dot to a pointer, within the tight hit
    /// reach and the nearer key row. Bone keys and hair keys have separate
    /// vertical rows, so dense clips keep both draggable at the same times.
    /// Stacked bone keys prefer the selected bone. Empty space between dots,
    /// keys outside the visible view and space outside the two thin rows are
    /// left for scrubbing.
    fn timeline_key_at(
        &self,
        pointer: egui::Pos2,
        preferred: usize,
        view: TimelineView,
    ) -> Option<(TimelineTrack, f32)> {
        let bone_dy = (pointer.y - view.bone_y).abs();
        let hair_dy = (pointer.y - view.hair_y).abs();
        let curve_dy = (pointer.y - view.curve_y).abs();
        let bone_near = bone_dy <= view.lane;
        let hair_near = hair_dy <= view.lane;
        let curve_near = curve_dy <= view.lane;
        if !bone_near && !hair_near && !curve_near {
            return None;
        }
        let bone_hit = if bone_near {
            nearest_timeline_key(
                pointer.x,
                view,
                self.doc.animation.paths().iter().flat_map(|path| {
                    path.keys.iter().map(move |key| {
                        (
                            key.time,
                            TimelineTrack::Bone(path.bone),
                            path.bone == preferred,
                        )
                    })
                }),
            )
        } else {
            None
        };
        let hair_hit = if hair_near {
            nearest_timeline_key(
                pointer.x,
                view,
                self.doc
                    .hair_animation
                    .keys()
                    .iter()
                    .map(|key| (key.time, TimelineTrack::Hair, false)),
            )
        } else {
            None
        };
        let curve_hit = if curve_near {
            nearest_timeline_key(
                pointer.x,
                view,
                self.doc
                    .surface_curve_animation
                    .keys()
                    .iter()
                    .map(|key| (key.time, TimelineTrack::Curve, false)),
            )
        } else {
            None
        };
        // The nearer row wins; in the narrow overlap between rows, fall back
        // to the other rows only when the nearer row has no dot in reach.
        let mut chosen: Option<(f32, (TimelineTrack, f32))> = None;
        for (dy, hit) in [
            (bone_dy, bone_hit),
            (hair_dy, hair_hit),
            (curve_dy, curve_hit),
        ] {
            let Some(hit) = hit else {
                continue;
            };
            if chosen.is_none_or(|(best, _)| dy < best) {
                chosen = Some((dy, hit));
            }
        }
        chosen.map(|(_, hit)| hit)
    }

    /// Clamp the zoom to 1..16x and return the clip duration and visible span.
    fn clamp_timeline_zoom(&mut self) -> (f32, f32) {
        let duration = self.timeline_duration.max(0.5);
        self.timeline_zoom = self.timeline_zoom.clamp(1.0, TIMELINE_MAX_ZOOM);
        (duration, duration / self.timeline_zoom)
    }

    /// Set the timeline zoom, keeping the playhead at the view centre.
    fn set_timeline_zoom(&mut self, zoom: f32) {
        self.timeline_zoom = zoom;
        let (duration, view_span) = self.clamp_timeline_zoom();
        let start = self.animation_time.clamp(0.0, duration) - view_span * 0.5;
        self.timeline_view_start = start.clamp(0.0, (duration - view_span).max(0.0));
    }

    /// Scroll the zoomed view so the playhead stays visible.
    fn follow_timeline_playhead(&mut self) {
        let (duration, view_span) = self.clamp_timeline_zoom();
        let max_start = (duration - view_span).max(0.0);
        self.timeline_view_start = self.timeline_view_start.clamp(0.0, max_start);
        let time = self.animation_time.clamp(0.0, duration);
        if time < self.timeline_view_start {
            self.timeline_view_start = time;
        } else if time > self.timeline_view_start + view_span {
            self.timeline_view_start = time - view_span;
        }
    }

    /// Bone name for timeline labels and status text.
    pub(super) fn timeline_bone_name(&self, bone: usize) -> String {
        self.doc
            .rig
            .skeleton()
            .bones()
            .get(bone)
            .map(|bone| bone.name().to_string())
            .unwrap_or_else(|| format!("bone {}", bone + 1))
    }

    /// Track name for timeline labels and status text.
    fn timeline_track_name(&self, track: TimelineTrack) -> String {
        match track {
            TimelineTrack::Bone(bone) => self.timeline_bone_name(bone),
            TimelineTrack::Hair => "hair".to_string(),
            TimelineTrack::Curve => "curve".to_string(),
        }
    }

    /// Start dragging a key dot, keeping the pre-drag clip, pose, hair keys
    /// and playhead.
    fn begin_timeline_key_drag(&mut self, track: TimelineTrack, from_time: f32) {
        let duration = self.timeline_duration.max(0.5);
        let snap_step = timeline_snap_step(duration);
        if let TimelineTrack::Bone(bone) = track {
            self.weight_bone = bone;
        }
        self.selected_curve_key = match track {
            TimelineTrack::Curve => Some(from_time),
            TimelineTrack::Bone(_) | TimelineTrack::Hair => None,
        };
        self.animate_playing = false;
        self.timeline_key_drag = Some(TimelineKeyDrag {
            track,
            from_time,
            to_time: from_time,
            before_animation: self.doc.animation.clone(),
            before_hair_animation: self.doc.hair_animation.clone(),
            before_surface_curve_animation: self.doc.surface_curve_animation.clone(),
            before_pose: self.doc.pose.clone(),
            before_time: self.animation_time,
        });
        self.animation_time = from_time;
        self.apply_animation_preview();
        self.sync_curve_key_fields();
        let name = self.timeline_track_name(track);
        self.status = format!(
            "moving {name} key: {:.2} s (snap {:.2} s)",
            from_time, snap_step
        );
    }

    /// Preview one snapped key position while the pointer drags the dot.
    fn update_timeline_key_drag(&mut self, pointer_x: f32, view: TimelineView) {
        let Some((track, from, mut animation, mut hair_animation, mut curves)) =
            self.timeline_key_drag.as_ref().map(|drag| {
                (
                    drag.track,
                    drag.from_time,
                    drag.before_animation.clone(),
                    drag.before_hair_animation.clone(),
                    drag.before_surface_curve_animation.clone(),
                )
            })
        else {
            return;
        };
        let duration = view.duration;
        let raw = view.time_at(pointer_x);
        let to = timeline_snap_time(raw, duration);
        let moved = match track {
            TimelineTrack::Bone(bone) => animation.move_key(bone, from, to).is_ok(),
            TimelineTrack::Hair => hair_animation.move_key(from, to).is_ok(),
            TimelineTrack::Curve => curves.move_key(from, to).is_ok(),
        };
        if !moved {
            return;
        }
        let step = timeline_snap_step(duration);
        self.doc.animation = animation;
        self.doc.hair_animation = hair_animation;
        self.doc.surface_curve_animation = curves;
        self.animation_time = to;
        if track == TimelineTrack::Curve {
            self.selected_curve_key = Some(to);
        }
        self.apply_animation_preview();
        self.sync_curve_key_fields();
        if let Some(drag) = self.timeline_key_drag.as_mut() {
            drag.to_time = to;
        }
        let name = self.timeline_track_name(track);
        self.status = format!("moving {name} key: {to:.2} s (snap {step:.2} s)");
    }

    /// Commit a key drag through `rig.move_key` or `hair.move_key`, or keep
    /// the old key when the pointer released at the same snapped time.
    fn finish_timeline_key_drag(&mut self) {
        let Some(drag) = self.timeline_key_drag.take() else {
            return;
        };
        let name = self.timeline_track_name(drag.track);
        if drag.track == TimelineTrack::Curve {
            self.selected_curve_key = Some(drag.from_time);
        }
        self.doc.animation = drag.before_animation;
        self.doc.hair_animation = drag.before_hair_animation;
        self.doc.surface_curve_animation = drag.before_surface_curve_animation;
        self.doc.pose = drag.before_pose;
        self.sync_pose_euler();
        self.sync_curve_key_fields();
        if (drag.to_time - drag.from_time).abs() < 1e-6 {
            self.animation_time = drag.from_time;
            self.apply_animation_preview();
            self.status = format!("selected {name} key at {:.2} s", drag.from_time);
            return;
        }
        let depth = self.doc.history.depth();
        self.animate_playing = false;
        self.animation_time = drag.to_time;
        self.timeline_duration = self.timeline_duration.max(drag.to_time);
        match drag.track {
            TimelineTrack::Bone(bone) => self.run(
                "rig.move_key",
                json!({
                    "bone": bone,
                    "from": drag.from_time,
                    "to": drag.to_time,
                    "time": drag.to_time,
                }),
            ),
            TimelineTrack::Hair => self.run(
                "hair.move_key",
                json!({
                    "from": drag.from_time,
                    "to": drag.to_time,
                }),
            ),
            TimelineTrack::Curve => self.run(
                "surface.curve.move_key",
                json!({
                    "from": drag.from_time,
                    "to": drag.to_time,
                }),
            ),
        }
        if self.doc.history.depth() == depth {
            // The command failed; show the untouched key again.
            self.animation_time = drag.from_time;
            if drag.track == TimelineTrack::Curve {
                self.selected_curve_key = Some(drag.from_time);
            }
            self.apply_animation_preview();
        } else {
            if drag.track == TimelineTrack::Curve {
                self.selected_curve_key = Some(drag.to_time);
            }
            let snap_step = timeline_snap_step(self.timeline_duration.max(0.5));
            self.status = format!(
                "moved {name} key to {:.2} s (snap {:.2} s)",
                drag.to_time, snap_step
            );
        }
    }

    /// Cancel a live timeline key drag and restore the clip, pose, hair keys
    /// and playhead. The rest of the pointer gesture is ignored until release.
    pub(super) fn cancel_timeline_key_drag(&mut self) -> bool {
        let Some(drag) = self.timeline_key_drag.take() else {
            return false;
        };
        self.doc.animation = drag.before_animation;
        self.doc.hair_animation = drag.before_hair_animation;
        self.doc.surface_curve_animation = drag.before_surface_curve_animation;
        self.doc.pose = drag.before_pose;
        self.animation_time = drag.before_time;
        if drag.track == TimelineTrack::Curve {
            self.selected_curve_key = Some(drag.from_time);
        }
        self.sync_pose_euler();
        self.sync_curve_key_fields();
        self.timeline_pointer_cancelled = true;
        true
    }

    /// Start dragging a marker flag. The marker name becomes the shelf name and
    /// the playhead moves to the marker.
    fn begin_marker_drag(&mut self, index: usize) {
        let Some(marker) = self.doc.markers.markers().get(index).cloned() else {
            return;
        };
        self.selected_curve_key = None;
        self.animate_playing = false;
        self.marker_name = marker.name.clone();
        self.timeline_duration = self.timeline_duration.max(marker.time);
        self.marker_drag = Some(MarkerDrag {
            name: marker.name.clone(),
            from_time: marker.time,
            to_time: marker.time,
            before_markers: self.doc.markers.clone(),
            before_time: self.animation_time,
        });
        self.animation_time = marker.time;
        self.apply_animation_preview();
        let frame = timeline_frame_snap(marker.time, self.timeline_duration).0;
        self.status = format!(
            "moving marker {}: frame {} ({:.3} s)",
            marker.name, frame, marker.time
        );
    }

    /// Preview one frame-snapped marker position while the pointer drags it.
    fn update_marker_drag(&mut self, pointer_x: f32, view: TimelineView) {
        let Some(name) = self.marker_drag.as_ref().map(|drag| drag.name.clone()) else {
            return;
        };
        let (frame, to) = timeline_frame_snap(view.time_at(pointer_x), view.duration);
        if self.doc.markers.set_marker(to, &name).is_err() {
            return;
        }
        if let Some(drag) = self.marker_drag.as_mut() {
            drag.to_time = to;
        }
        self.animation_time = to;
        self.apply_animation_preview();
        self.status = format!("moving marker {name}: frame {frame} ({to:.3} s)");
    }

    /// Commit a marker drag through `marker.set`, or keep the old marker when
    /// the pointer released on the same frame.
    fn finish_marker_drag(&mut self) {
        let Some(drag) = self.marker_drag.take() else {
            return;
        };
        self.doc.markers = drag.before_markers;
        let (from_frame, _) = timeline_frame_snap(drag.from_time, self.timeline_duration);
        let (frame, _) = timeline_frame_snap(drag.to_time, self.timeline_duration);
        let selected = format!(
            "selected marker {} at {:.2} s (frame {from_frame})",
            drag.name, drag.from_time
        );
        if (drag.to_time - drag.from_time).abs() < 1e-4 {
            self.animation_time = drag.from_time;
            self.apply_animation_preview();
            self.status = selected;
            return;
        }
        let depth = self.doc.history.depth();
        self.animate_playing = false;
        self.animation_time = drag.to_time;
        self.timeline_duration = self.timeline_duration.max(drag.to_time);
        self.run(
            "marker.set",
            json!({"name": drag.name, "time": drag.to_time}),
        );
        if self.doc.history.depth() == depth {
            // The command failed; show the untouched marker again.
            self.animation_time = drag.from_time;
            self.apply_animation_preview();
            self.status = selected;
        } else {
            self.status = format!(
                "moved marker {} to frame {frame} ({:.3} s)",
                drag.name, drag.to_time
            );
        }
    }

    /// Cancel a live marker drag and restore the markers and playhead. The
    /// rest of the pointer gesture is ignored until release.
    pub(super) fn cancel_marker_drag(&mut self) -> bool {
        let Some(drag) = self.marker_drag.take() else {
            return false;
        };
        self.doc.markers = drag.before_markers;
        self.animation_time = drag.before_time;
        self.apply_animation_preview();
        self.timeline_pointer_cancelled = true;
        true
    }

    /// Timeline strip with time ticks, keyframe markers and a draggable
    /// playhead. Clicking or dragging inside it scrubs the current time;
    /// dragging a key dot retimes that key with snapping.
    fn animate_timeline(&mut self, ui: &mut egui::Ui, selected: usize) {
        let compact = crate::compact_shell(ui.ctx());
        let height = if compact {
            COMPACT_TIMELINE_HEIGHT
        } else {
            TIMELINE_HEIGHT
        };
        let width = ui.available_width().max(120.0);
        let (_rect, response) =
            ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
        let response = hover_hint(
            response,
            "Timeline: click or drag to scrub time. Drag a key dot to retime it with snapping. Bone keys sit on the upper row: the selected bone is pink and other bones are gold. Hair keys are green on the lower row. Surface curve style keys are violet on the bottom row; hidden curve keys draw as hollow rings. Cyan flags at the top are named markers; hover one for its name and time, click it to jump there, or drag it to retime it on a 24 fps frame. Click a flag shared by several markers again to cycle through them. While dragging a flag, tap Cancel or press Escape to keep its old time. Hover a dot to see its track and time; click it to jump to that key. Click a curve key to select it and show its style in the Animate shelf, or hover one to inspect it. The white line is the current time. Use Zoom In for dense keys.",
        );
        self.hits.push(("Timeline", response.rect));
        self.follow_timeline_playhead();
        let view = TimelineView::new(
            response.rect,
            compact,
            self.timeline_duration,
            self.timeline_zoom,
            self.timeline_view_start,
        );
        let primary = egui::PointerButton::Primary;
        let pointer_active = ui
            .ctx()
            .input(|input| input.pointer.primary_down() || input.any_touches());
        if response.drag_started_by(primary)
            && self.timeline_key_drag.is_none()
            && self.marker_drag.is_none()
            && !self.timeline_pointer_cancelled
        {
            let press = ui
                .ctx()
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            if let Some(pointer) = press {
                if let Some(index) = self.timeline_marker_at(pointer, response.rect, view, false) {
                    self.begin_marker_drag(index);
                } else if let Some((track, time)) = self.timeline_key_at(pointer, selected, view) {
                    self.begin_timeline_key_drag(track, time);
                }
            }
        }
        let marker_cancel = self.marker_drag.is_some().then(|| {
            let size = if compact {
                Vec2::new(88.0, 36.0)
            } else {
                Vec2::new(68.0, 24.0)
            };
            Rect::from_min_size(
                egui::pos2(
                    response.rect.right() - size.x - 4.0,
                    response.rect.bottom() - size.y - if compact { 0.0 } else { 2.0 },
                ),
                size,
            )
        });
        self.marker_cancel_rect = marker_cancel;
        let dragging = self.timeline_key_drag.is_some()
            || self.marker_drag.is_some()
            || self.timeline_pointer_cancelled;
        let hovered_marker = if !dragging {
            response
                .hover_pos()
                .and_then(|pointer| self.timeline_marker_at(pointer, response.rect, view, false))
        } else {
            None
        };
        let hovered_key = if !dragging && hovered_marker.is_none() {
            response
                .hover_pos()
                .and_then(|pointer| self.timeline_key_at(pointer, selected, view))
        } else {
            None
        };
        if let Some(cancel_rect) = marker_cancel {
            self.hits.push(("Cancel Marker Drag", cancel_rect));
            let cancel_hover = ui.interact(
                cancel_rect,
                ui.scope_id().with("marker_cancel_hint"),
                egui::Sense::hover(),
            );
            let _ = hover_hint(
                cancel_hover,
                "Cancel the marker drag and keep the marker at its old time.",
            );
            let cancel_touched = ui.ctx().input(|input| {
                input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Touch {
                            phase: egui::TouchPhase::Start,
                            pos,
                            ..
                        } if cancel_rect.contains(*pos)
                    )
                })
            });
            if cancel_touched {
                self.cancel_marker_drag();
                self.status = "marker move cancelled".to_string();
                self.marker_cancel_rect = None;
            } else {
                if response.dragged_by(primary)
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    self.update_marker_drag(pointer.x, view);
                }
                if response.drag_stopped_by(primary) {
                    let release = ui.ctx().input(|input| input.pointer.latest_pos());
                    if release.is_some_and(|pos| cancel_rect.contains(pos)) {
                        self.cancel_marker_drag();
                        self.status = "marker move cancelled".to_string();
                        self.marker_cancel_rect = None;
                    } else {
                        self.finish_marker_drag();
                    }
                }
            }
        } else if self.timeline_key_drag.is_some() {
            if response.dragged_by(primary)
                && let Some(pointer) = response.interact_pointer_pos()
            {
                self.update_timeline_key_drag(pointer.x, view);
            }
            if response.drag_stopped_by(primary) {
                self.finish_timeline_key_drag();
            }
        } else if !self.timeline_pointer_cancelled
            && (response.clicked() || response.dragged())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let marker_hit = if response.clicked() && !response.dragged() {
                self.timeline_marker_at(pointer, response.rect, view, true)
            } else {
                None
            };
            let key_hit = if marker_hit.is_none() && response.clicked() && !response.dragged() {
                self.timeline_key_at(pointer, selected, view)
            } else {
                None
            };
            let t = if let Some(index) = marker_hit {
                self.selected_curve_key = None;
                self.select_marker(index)
                    .expect("clicked timeline marker index is valid")
            } else {
                match key_hit {
                    Some((TimelineTrack::Bone(bone), time)) => {
                        self.selected_curve_key = None;
                        self.weight_bone = bone;
                        self.timeline_duration = self.timeline_duration.max(time);
                        let name = self.timeline_bone_name(bone);
                        self.status = format!("selected {name} key at {:.2} s", time);
                        time
                    }
                    Some((TimelineTrack::Hair, time)) => {
                        self.selected_curve_key = None;
                        self.timeline_duration = self.timeline_duration.max(time);
                        self.status = format!("selected hair key at {:.2} s", time);
                        time
                    }
                    Some((TimelineTrack::Curve, time)) => {
                        self.selected_curve_key = Some(time);
                        self.timeline_duration = self.timeline_duration.max(time);
                        self.status = format!("selected curve key at {:.2} s", time);
                        time
                    }
                    None => {
                        self.selected_curve_key = None;
                        view.time_at(pointer.x)
                    }
                }
            };
            self.animate_playing = false;
            if (self.animation_time - t).abs() > 1e-6 || key_hit.is_some() {
                self.animation_time = t;
                self.apply_animation_preview();
            }
        }
        self.hovered_curve_key = match hovered_key {
            Some((TimelineTrack::Curve, time)) => Some(time),
            _ => None,
        };
        let rect = response.rect;
        let painter = ui.painter_at(rect);
        self.paint_timeline(&painter, rect, view, hovered_key, hovered_marker, selected);
        if let Some(cancel_rect) = self.marker_cancel_rect {
            painter.rect_filled(cancel_rect, 4.0, Color32::from_rgb(156, 48, 48));
            painter.rect_stroke(
                cancel_rect,
                4.0,
                Stroke::new(1.5, Color32::WHITE),
                egui::StrokeKind::Inside,
            );
            painter.text(
                cancel_rect.center(),
                Align2::CENTER_CENTER,
                "Cancel",
                FontId::proportional(if compact { 14.0 } else { 11.0 }),
                Color32::WHITE,
            );
        }
        if !pointer_active {
            self.timeline_pointer_cancelled = false;
        }
    }

    /// Paint the timeline strip for the current clip and view.
    fn paint_timeline(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        view: TimelineView,
        hovered_key: Option<(TimelineTrack, f32)>,
        hovered_marker: Option<usize>,
        selected: usize,
    ) {
        painter.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(28, 32, 42, 240));
        let bone_y = view.bone_y;
        let hair_y = view.hair_y;
        let curve_y = view.curve_y;
        let tick_step = timeline_tick_step(view.span_time);
        let tick_color = Color32::from_rgba_unmultiplied(140, 150, 170, 120);
        let mut tick = (view.start / tick_step).ceil() * tick_step;
        while tick <= view.start + view.span_time + 1e-4 && tick <= view.duration + 1e-4 {
            let x = view.x(tick).clamp(view.left, view.right);
            let tall = (tick / tick_step).round() as i32 % 5 == 0;
            painter.line_segment(
                [
                    egui::pos2(x, bone_y - if tall { 8.0 } else { 5.0 }),
                    egui::pos2(x, curve_y + if tall { 5.0 } else { 3.0 }),
                ],
                Stroke::new(1.0, tick_color),
            );
            tick += tick_step;
        }
        // Cyan marker flags sit at the top of the strip; key dots and the
        // playhead draw over their vertical lines.
        let marker_color = Color32::from_rgb(90, 200, 255);
        for (index, marker) in self.doc.markers.markers().iter().enumerate() {
            if !view.shows(marker.time) {
                continue;
            }
            let x = view.x(marker.time);
            let flag_y = rect.top() + if view.compact { 12.0 } else { 11.0 };
            let active = hovered_marker == Some(index)
                || self
                    .marker_drag
                    .as_ref()
                    .is_some_and(|drag| drag.name == marker.name);
            let width = if active { 2.5 } else { 1.5 };
            painter.line_segment(
                [egui::pos2(x, flag_y), egui::pos2(x, rect.bottom() - 2.0)],
                Stroke::new(width, marker_color),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - 4.0, flag_y),
                    egui::pos2(x + 4.0, flag_y),
                    egui::pos2(x, flag_y + 6.0),
                ],
                marker_color,
                Stroke::NONE,
            ));
        }
        // Every bone shares one lane, so key dots that fall at the same time
        // are drawn once: a 47-bone clip with 359 keys has 16,873 bone keys
        // but only a few hundred dot positions. Other bones' dots go first and
        // the selected bone's dots go on top so they stay visible; the moving
        // dot is drawn last as the topmost marker.
        let paths = self.doc.animation.paths();
        let mut other_times: Vec<f32> = Vec::new();
        for path in paths.iter().filter(|path| path.bone != selected) {
            for key in &path.keys {
                if view.shows(key.time) {
                    other_times.push(key.time);
                }
            }
        }
        other_times.sort_by(f32::total_cmp);
        other_times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let other_radius = if view.compact { 3.0 } else { 2.2 };
        let other_color = Color32::from_rgba_unmultiplied(255, 210, 120, 160);
        for time in other_times {
            let pos = egui::pos2(view.x(time), bone_y);
            painter.circle_filled(pos, other_radius, other_color);
        }
        if let Some(path) = paths.iter().find(|path| path.bone == selected) {
            let color = Color32::from_rgb(255, 120, 230);
            let radius = if view.compact { 5.0 } else { 3.5 };
            for key in &path.keys {
                if view.shows(key.time) {
                    let pos = egui::pos2(view.x(key.time), bone_y);
                    painter.circle_filled(pos, radius, color);
                }
            }
        }
        for key in self.doc.hair_animation.keys() {
            if !view.shows(key.time) {
                continue;
            }
            let pos = egui::pos2(view.x(key.time), hair_y);
            let radius = if view.compact { 5.0 } else { 3.0 };
            painter.circle_filled(pos, radius, Color32::from_rgb(110, 230, 150));
        }
        for key in self.doc.surface_curve_animation.keys() {
            if !view.shows(key.time) {
                continue;
            }
            let pos = egui::pos2(view.x(key.time), curve_y);
            let radius = if view.compact { 5.0 } else { 3.0 };
            if key.visible && key.opacity > 0.0 {
                painter.circle_filled(pos, radius, TIMELINE_CURVE_COLOR);
            } else {
                painter.circle(
                    pos,
                    radius,
                    Color32::TRANSPARENT,
                    Stroke::new(1.5, TIMELINE_CURVE_COLOR),
                );
            }
        }
        let play_x = view.x(self.animation_time).clamp(view.left, view.right);
        let handle_y = rect.bottom() - if view.compact { 6.0 } else { 5.0 };
        painter.line_segment(
            [
                egui::pos2(play_x, rect.top() + 14.0),
                egui::pos2(play_x, handle_y),
            ],
            Stroke::new(2.0, Color32::WHITE),
        );
        let play_radius = if view.compact { 4.5 } else { 3.5 };
        painter.circle_filled(egui::pos2(play_x, handle_y), play_radius, Color32::WHITE);
        if let Some(drag) = &self.timeline_key_drag {
            let moving_time = match drag.track {
                TimelineTrack::Bone(bone) => paths
                    .iter()
                    .find(|path| path.bone == bone)
                    .and_then(|path| {
                        path.keys
                            .iter()
                            .find(|key| (drag.to_time - key.time).abs() < 1e-4)
                    })
                    .map(|key| key.time),
                TimelineTrack::Hair => self
                    .doc
                    .hair_animation
                    .keys()
                    .iter()
                    .find(|key| (drag.to_time - key.time).abs() < 1e-4)
                    .map(|key| key.time),
                TimelineTrack::Curve => self
                    .doc
                    .surface_curve_animation
                    .keys()
                    .iter()
                    .find(|key| (drag.to_time - key.time).abs() < 1e-4)
                    .map(|key| key.time),
            };
            if let Some(time) = moving_time {
                let x = view.x(time);
                let pos = egui::pos2(x, view.lane_y(drag.track));
                let moving_color = match drag.track {
                    TimelineTrack::Hair => Color32::from_rgb(110, 230, 150),
                    TimelineTrack::Curve => TIMELINE_CURVE_COLOR,
                    TimelineTrack::Bone(_) => Color32::from_rgb(255, 120, 230),
                };
                let moving_radius = if view.compact { 7.5 } else { 5.5 };
                painter.circle_filled(pos, moving_radius, moving_color);
                painter.circle_stroke(pos, moving_radius, Stroke::new(1.5, Color32::WHITE));
                painter.line_segment(
                    [egui::pos2(x, rect.top() + 14.0), egui::pos2(x, handle_y)],
                    Stroke::new(1.5, moving_color),
                );
            }
        }
        painter.text(
            egui::pos2(view.left, rect.top() + 2.0),
            Align2::LEFT_TOP,
            format!("{:.2} s", self.animation_time),
            FontId::proportional(9.0),
            Color32::from_rgb(220, 226, 236),
        );
        painter.text(
            egui::pos2(view.right, rect.top() + 2.0),
            Align2::RIGHT_TOP,
            format!("{:.1} s", view.duration),
            FontId::proportional(9.0),
            tick_color,
        );
        if let Some(drag) = &self.marker_drag {
            let frame = timeline_frame_snap(drag.to_time, view.duration).0;
            let label = format!(
                "moving marker {}: frame {frame} ({:.3} s)",
                drag.name, drag.to_time
            );
            timeline_top_label(painter, rect, label, Color32::from_rgb(175, 225, 255));
        } else if let Some(drag) = &self.timeline_key_drag {
            let name = self.timeline_track_name(drag.track);
            let label = format!("moving {name} key: {:.2} s", drag.to_time);
            let color = match drag.track {
                TimelineTrack::Hair => Color32::from_rgb(180, 255, 200),
                TimelineTrack::Curve => Color32::from_rgb(225, 205, 255),
                TimelineTrack::Bone(_) => Color32::from_rgb(255, 180, 240),
            };
            timeline_top_label(painter, rect, label, color);
        } else if let Some(index) = hovered_marker {
            let marker = &self.doc.markers.markers()[index];
            let label = format!("marker {}: {:.2} s", marker.name, marker.time);
            timeline_top_label(painter, rect, label, Color32::from_rgb(175, 225, 255));
        } else if let Some((track, time)) = hovered_key {
            let name = self.timeline_track_name(track);
            let label = format!("key {name}: {time:.2} s");
            let color = match track {
                TimelineTrack::Hair => Color32::from_rgb(180, 255, 200),
                TimelineTrack::Curve => Color32::from_rgb(225, 205, 255),
                TimelineTrack::Bone(_) => Color32::from_rgb(255, 225, 180),
            };
            timeline_top_label(painter, rect, label, color);
        } else if let Some(marker) = self.marker_near_playhead() {
            let label = format!("marker {}: {:.2} s", marker.name, marker.time);
            timeline_top_label(painter, rect, label, Color32::from_rgb(175, 225, 255));
        }
    }
}
