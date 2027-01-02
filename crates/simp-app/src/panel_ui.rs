//! Right-panel layout and its option sections.

use eframe::egui;
use egui::Color32;
use glam::{EulerRot, Vec3};
use serde_json::json;
use simp_core::mesh::ops::{BEVEL_PROFILE_MAX, BEVEL_PROFILE_MIN};
use simp_core::{Pose, SubdivTarget, Tessellation};

use crate::generator_ui;
use crate::{App, BevelPreview, PickerPurpose, hover_hint, menu_hint};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RightPanelSection {
    Object,
    Generator,
    Cloth,
    Hair,
    Rig,
    ObjectInfo,
    SelectionInfo,
    Shading,
    Tessellation,
    Paint,
    LastCommand,
    SelectionButtons,
}

/// The right-panel sections in display order. Upcoming UI changes can regroup,
/// hide or reorder options here without editing a single long panel closure.
const RIGHT_PANEL_SECTIONS: [RightPanelSection; 12] = [
    RightPanelSection::Object,
    RightPanelSection::Generator,
    RightPanelSection::Cloth,
    RightPanelSection::Hair,
    RightPanelSection::Rig,
    RightPanelSection::ObjectInfo,
    RightPanelSection::SelectionInfo,
    RightPanelSection::Shading,
    RightPanelSection::Tessellation,
    RightPanelSection::Paint,
    RightPanelSection::LastCommand,
    RightPanelSection::SelectionButtons,
];

/// The focused panel shown after Start Generate: only the Generator section.
const GENERATOR_ONLY_SECTIONS: [RightPanelSection; 1] = [RightPanelSection::Generator];

/// Default height of the portrait right-panel sheet. Paint colors adds rows
/// to the Generator section, so the sheet starts taller while they are shown
/// and the controls and Generate stay in view without scrolling.
fn compact_right_sheet_height(content_height: f32, generator_paint: bool) -> f32 {
    let max_height = (content_height * 0.55).clamp(180.0, 380.0);
    let base = (content_height * 0.36).clamp(180.0, 300.0);
    if generator_paint {
        base.max((content_height * 0.43).clamp(220.0, 380.0))
            .min(max_height)
    } else {
        base
    }
}

/// Values captured before any panel section is drawn, so a click in an earlier
/// section does not change later sections until the next frame.
struct RightPanelSnapshot {
    name: String,
    summary: String,
    selection_line: String,
    centre_line: String,
    last: Option<String>,
}

impl RightPanelSnapshot {
    fn capture(app: &App) -> Self {
        let selection_line = format!(
            "Selection: {} faces, {} edges, {} verts",
            app.doc.selection.faces.len(),
            app.doc.selection.edges.len(),
            app.doc.selection.verts.len()
        );
        let centre_line = match app.doc.selection.centre(&app.doc.mesh) {
            Some(centre) => format!("centre {:.3}, {:.3}, {:.3}", centre.x, centre.y, centre.z),
            None => "nothing selected".to_string(),
        };
        Self {
            name: app.doc_name(),
            summary: app.report.summary(),
            selection_line,
            centre_line,
            last: app.doc.last_command.clone(),
        }
    }
}

/// Hover hint for one procedural hair model type.
pub(super) fn hair_model_hint(model: simp_core::HairModel) -> &'static str {
    match model {
        simp_core::HairModel::Strands => {
            "Grow thin individual hair strands, like grass or bristles."
        }
        simp_core::HairModel::Patches => "Grow broad tufts that read as patches of moss or grass.",
        simp_core::HairModel::Fur => {
            "Grow short, full fur tufts that taper to a soft point, for animal coats and rugs."
        }
        simp_core::HairModel::Leaves => "Grow pointed leaf shapes, for foliage and plants.",
        simp_core::HairModel::Feathers => "Grow long tapered feather shapes, for birds and wings.",
    }
}

/// Stable hit label for a hair model menu option.
pub(super) fn hair_model_hit(model: simp_core::HairModel) -> &'static str {
    match model {
        simp_core::HairModel::Strands => "Hair model strands",
        simp_core::HairModel::Patches => "Hair model patches",
        simp_core::HairModel::Fur => "Hair model fur",
        simp_core::HairModel::Leaves => "Hair model leaves",
        simp_core::HairModel::Feathers => "Hair model feathers",
    }
}

/// Update `settings.model` and say whether it changed.
pub(super) fn changed_model(
    settings: &mut simp_core::HairSettings,
    model: simp_core::HairModel,
) -> bool {
    if settings.model == model {
        false
    } else {
        settings.model = model;
        true
    }
}

impl App {
    /// Show the right panel. Each section has its own function below.
    ///
    /// On a narrow phone portrait viewport the panel becomes a bottom sheet
    /// above the shelf, so the viewport keeps the full width beside the rail.
    /// On short landscape viewports it stays on the right but is narrower.
    pub(super) fn right_panel(&mut self, ui: &mut egui::Ui) {
        let snapshot = RightPanelSnapshot::capture(self);
        let ctx = ui.ctx().clone();
        let narrow = crate::narrow_shell(&ctx);
        let compact = crate::compact_shell(&ctx);
        let generator_paint = self.generator.paint_enabled;
        // egui remembers a resizable panel's size. Paint colors changes how
        // tall the compact sheets should start, so clear the remembered sizes
        // when it changes and let the new defaults apply. Both sheets keep
        // their single ids, so a manual resize is remembered otherwise.
        if generator_paint != self.panel_sheet_paint_rows {
            self.panel_sheet_paint_rows = generator_paint;
            let sheet_id = ui.make_persistent_id("panel_sheet");
            let uv_sheet_id = ui.make_persistent_id("paint_uv_sheet");
            ui.ctx().data_mut(|data| {
                data.remove::<egui::PanelState>(sheet_id);
                data.remove::<egui::PanelState>(uv_sheet_id);
            });
        }
        if narrow {
            let content_height = ctx.content_rect().height();
            let max_height = (content_height * 0.55).clamp(180.0, 380.0);
            egui::Panel::bottom("panel_sheet")
                .default_size(compact_right_sheet_height(content_height, generator_paint))
                .min_size(140.0)
                .max_size(max_height)
                .resizable(true)
                .show(ui, |ui| self.right_panel_contents(ui, &snapshot));
        } else {
            egui::Panel::right("panel")
                .default_size(if compact { 220.0 } else { 260.0 })
                .resizable(true)
                .show(ui, |ui| self.right_panel_contents(ui, &snapshot));
        }
    }

    /// Scrollable right-panel section list, shared by the side panel and the
    /// narrow-screen bottom sheet.
    fn right_panel_contents(&mut self, ui: &mut egui::Ui, snapshot: &RightPanelSnapshot) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let sections: &[RightPanelSection] = if self.panel_generator_only {
                &GENERATOR_ONLY_SECTIONS
            } else {
                &RIGHT_PANEL_SECTIONS
            };
            for (index, section) in sections.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                self.right_panel_section(*section, snapshot, ui);
            }
        });
    }

    /// Draw one right-panel section. Keep the widget order of each section
    /// unchanged so tests and hit labels stay stable.
    fn right_panel_section(
        &mut self,
        section: RightPanelSection,
        snapshot: &RightPanelSnapshot,
        ui: &mut egui::Ui,
    ) {
        match section {
            RightPanelSection::Object => {
                ui.heading("Object");
                ui.label(&snapshot.name);
                let response = hover_hint(
                    ui.button("Import Reference Sheets"),
                    "Choose front, side and back images to show as scaled, see-through reference sheets that stand on the floor.",
                );
                self.hits.push(("Import Reference Sheets", response.rect));
                if response.clicked() {
                    self.open_reference_dialog();
                }
            }
            RightPanelSection::Generator => {
                if generator_ui::controls(ui, &mut self.generator, &mut self.hits) {
                    self.panel_generator_only = true;
                    let depth = self.doc.history.depth();
                    let mut params = json!({
                        "kind": self.generator.kind(),
                        "seed": self.generator.seed,
                        "size": self.generator.size,
                        "poly": self.generator.poly.name(),
                    });
                    if let Some(paint) = self.generator.paint_params() {
                        params["paint"] = paint;
                    }
                    self.run("mesh.generate", params);
                    if self.doc.history.depth() != depth {
                        self.use_object_selection_mode();
                        self.frame_view();
                    }
                }
            }
            RightPanelSection::Cloth => self.cloth_controls(ui),
            RightPanelSection::Hair => self.hair_controls(ui),
            RightPanelSection::Rig => self.rig_controls(ui),
            RightPanelSection::ObjectInfo => {
                ui.label(&snapshot.summary);
            }
            RightPanelSection::SelectionInfo => {
                ui.label(&snapshot.selection_line);
                ui.label(&snapshot.centre_line);
            }
            RightPanelSection::Shading => self.shading_controls(ui),
            RightPanelSection::Tessellation => self.tessellation_controls(ui),
            RightPanelSection::Paint => self.paint_controls(ui),
            RightPanelSection::LastCommand => {
                ui.label(match &snapshot.last {
                    Some(id) => format!("last command: {id}"),
                    None => "last command: none".to_string(),
                });
                let response = hover_hint(
                    ui.button("Import GLB…"),
                    "Open a 3D model from a .glb file. It replaces the current model in this document.",
                );
                self.hits.push(("Import GLB", response.rect));
                if response.clicked() {
                    self.open_picker(PickerPurpose::ImportGlb);
                }
            }
            RightPanelSection::SelectionButtons => {
                ui.label("Selection");
                ui.horizontal_wrapped(|ui| {
                    if let Some(action) = self.selection_buttons(ui) {
                        self.run_select_action(action);
                    }
                });
            }
        }
    }

    /// Convert open shells to cloth and let them fall onto the closed pieces.
    pub(super) fn cloth_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Cloth");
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

    /// Hair settings, counts and Grow/Clear actions in the right panel.
    pub(super) fn hair_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Hair");
        let mut settings = *self.doc.hair.settings();
        let mut changed = false;
        let mut grow = false;
        let mut clear = false;
        ui.horizontal(|ui| {
            let mut model = settings.model;
            ui.label("model");
            let response = hover_hint(
                egui::ComboBox::from_id_salt("hair_model_panel")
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
        ui.horizontal(|ui| {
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
        });
        ui.horizontal(|ui| {
            ui.label("grow count");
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
        });
        ui.horizontal(|ui| {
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
        });
        ui.horizontal(|ui| {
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
        });
        ui.horizontal(|ui| {
            ui.label("seed");
            let response = hover_hint(
                ui.add(egui::DragValue::new(&mut settings.seed).speed(1.0)),
                "Number that picks the random pattern. Change it to get a different hair layout.",
            );
            self.hits.push(("Hair seed", response.rect));
            changed |= response.changed();
        });
        ui.horizontal(|ui| {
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
        });
        ui.horizontal(|ui| {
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
        });
        ui.horizontal(|ui| {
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
        });
        ui.horizontal(|ui| {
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
        });
        let guides = self.doc.hair.guide_count();
        let ribbons = self
            .doc
            .hair
            .guides()
            .iter()
            .filter(|guide| guide.points.len() >= 2)
            .count();
        let triangles = self.doc.hair.triangle_count();
        ui.label(format!(
            "{guides} guides, {ribbons} ribbons, {triangles} triangles"
        ));
        ui.horizontal(|ui| {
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
        });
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

    /// Soft-normal angle, per-edge overrides, bevel settings and the smooth op.
    fn shading_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Shading & smoothing");
        let mut angle = self.doc.mesh.shade_angle_deg();
        ui.horizontal(|ui| {
            ui.label("soft angle");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut angle)
                        .range(0.0..=180.0)
                        .speed(1.0)
                        .suffix("°"),
                ),
                "Edges with a sharper bend than this angle look hard; gentler bends look smooth.",
            );
            self.hits.push(("Shade angle", response.rect));
            if response.drag_started() && self.shade_drag.is_none() {
                self.shade_drag = Some((self.doc.mesh.clone(), self.doc.selection.clone()));
            }
            if response.changed() && !self.doc.mesh.is_empty() {
                if self.shade_drag.is_some() {
                    if self.doc.mesh.set_shade_angle_deg(angle).is_ok() {
                        self.refresh();
                    }
                } else {
                    self.run("smooth.shade", json!({"angle_deg": angle}));
                }
            }
            if response.drag_stopped()
                && let Some((mesh, selection)) = self.shade_drag.take()
                && self.doc.mesh != mesh
            {
                let rig = self.doc.rig.clone();
                self.doc.record_drag(mesh, selection, rig);
                self.doc.last_command = Some("smooth.shade".to_string());
                self.status = "changed shade angle".to_string();
            }
        });
        let has_edges = !self.doc.selection.edges.is_empty();
        ui.horizontal(|ui| {
            for (label, state, hint) in [
                (
                    "Sharp",
                    "sharp",
                    "Make the selected edges look hard, like a sharp fold.",
                ),
                (
                    "Smooth",
                    "smooth",
                    "Make the selected edges look soft, so the surface blends across them.",
                ),
                (
                    "Auto",
                    "auto",
                    "Let the soft angle above decide whether the selected edges look hard or soft.",
                ),
            ] {
                let response =
                    hover_hint(ui.add_enabled(has_edges, egui::Button::new(label)), hint);
                self.hits.push((label, response.rect));
                if response.clicked() {
                    self.run("smooth.edge", json!({"state": state}));
                }
            }
        });
        ui.label("Select edges to override their shading");
        ui.separator();
        ui.label("Bevel");
        let mut bevel_changed = false;
        ui.horizontal(|ui| {
            ui.label("width");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.bevel_width)
                        .range(0.001..=1.0)
                        .speed(0.001)
                        .fixed_decimals(3),
                ),
                "How wide the cut or rounded edge is, in metres. Changing a bevel value shows a live preview on the selected edges.",
            );
            self.hits.push(("Bevel width", response.rect));
            bevel_changed |= response.changed();
            ui.label("segments");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.bevel_segments)
                        .range(1..=4)
                        .speed(1.0),
                ),
                "How many strips make up the bevel. More strips give a rounder curve. Changing a bevel value shows a live preview on the selected edges.",
            );
            self.hits.push(("Bevel segments", response.rect));
            bevel_changed |= response.changed();
        });
        ui.horizontal(|ui| {
            ui.label("profile");
            let response = hover_hint(
                ui.add(
                    egui::DragValue::new(&mut self.bevel_profile)
                        .range(BEVEL_PROFILE_MIN..=BEVEL_PROFILE_MAX)
                        .speed(0.01)
                        .fixed_decimals(2),
                ),
                "Shape of the bevel: 0.25 gives a flat cut, 0.5 gives a round curve on square corners. Lower values curve inward; higher values bulge outward. Changing a bevel value shows a live preview on the selected edges.",
            );
            self.hits.push(("Bevel profile", response.rect));
            bevel_changed |= response.changed();
        });
        if bevel_changed {
            self.update_bevel_preview();
        }
        let bevel_refused = matches!(self.bevel_preview, Some(BevelPreview::Refused { .. }));
        let can_bevel =
            !bevel_refused && !self.doc.mesh.is_empty() && !self.doc.selection.edges.is_empty();
        let mut apply_bevel = false;
        let mut cancel_bevel = false;
        ui.horizontal(|ui| {
            let response = hover_hint(
                ui.add_enabled(can_bevel, egui::Button::new("Apply bevel")),
                "Bevel the selected edges with the width, segments and profile above. This is one undo step.",
            );
            self.hits.push(("Apply bevel", response.rect));
            apply_bevel |= response.clicked();
            let response = hover_hint(
                ui.add_enabled(
                    self.bevel_preview.is_some(),
                    egui::Button::new("Cancel preview"),
                ),
                "Stop the live preview and leave the shape as it was.",
            );
            self.hits.push(("Cancel preview", response.rect));
            cancel_bevel |= response.clicked();
        });
        if apply_bevel {
            self.run(
                "mesh.bevel",
                json!({"width": self.bevel_width, "segments": self.bevel_segments, "profile": self.bevel_profile}),
            );
        }
        if cancel_bevel {
            self.clear_bevel_preview();
            self.status = "bevel preview cleared".to_string();
        }
        if let Some(preview) = &self.bevel_preview {
            match preview {
                BevelPreview::Refused { error } => {
                    ui.colored_label(
                        Color32::from_rgb(255, 160, 90),
                        format!("Bevel preview: {error}"),
                    );
                }
                BevelPreview::Ready { before, after, .. } => {
                    ui.label(format!("Bevel preview: {before} -> {after} faces"));
                }
            }
        } else if can_bevel {
            ui.label("Change a bevel value to see the live preview");
        } else {
            ui.label("Select edges to preview and apply a bevel");
        }
        let response = hover_hint(
            ui.add_enabled(
                !self.doc.mesh.is_empty(),
                egui::Button::new("Smooth (Taubin)"),
            ),
            "Smooth away bumps and rough spots on the selected corners, or on the whole model when nothing is selected. Taubin smoothing is a method that evens the surface without shrinking the model.",
        );
        self.hits.push(("Smooth (Taubin)", response.rect));
        if response.clicked() {
            self.run("smooth.taubin", json!({"iterations": 1}));
        }
    }

    /// Live Catmull-Clark preview, face-count cost readout, bake and cage toggle.
    fn tessellation_controls(&mut self, ui: &mut egui::Ui) {
        hover_hint(
            ui.label("Tessellation (Catmull-Clark)"),
            "Split each face into smaller faces and smooth the result. Catmull-Clark is the name of this smoothing method.",
        );
        let mut level = self.doc.tessellation.level;
        let mut target = self.doc.tessellation.target;
        ui.horizontal(|ui| {
            ui.label("level");
            let response = hover_hint(
                ui.add(egui::DragValue::new(&mut level).range(0..=3).speed(1.0)),
                "How many times to split each face into smaller faces. 0 is off; 1 to 3 gives an increasingly smooth surface.",
            );
            self.hits.push(("Tessellation level", response.rect));
            ui.label("target");
            let response = hover_hint(
                egui::ComboBox::from_id_salt("tessellation_target")
                    .selected_text(target.name())
                    .show_ui(ui, |ui| {
                        let response = menu_hint(
                            ui.selectable_value(&mut target, SubdivTarget::Whole, "whole"),
                            "Smooth and split the whole model.",
                        );
                        self.hits.push(("Target whole", response.rect));
                        let response = menu_hint(
                            ui.selectable_value(&mut target, SubdivTarget::Selection, "selection"),
                            "Smooth and split only the selected faces.",
                        );
                        self.hits.push(("Target selection", response.rect));
                    })
                    .response,
                "Choose whether the preview covers the whole model or only the selected faces.",
            );
            self.hits.push(("Tessellation target", response.rect));
        });
        if level != self.doc.tessellation.level || target != self.doc.tessellation.target {
            self.bevel_preview = None;
            self.doc
                .set_tessellation_preview(Tessellation { level, target });
            self.dirty = true;
            self.upload_mesh();
            self.status = match &self.preview_error {
                Some(error) => error.clone(),
                None => format!(
                    "tessellation preview: {} -> {} faces",
                    self.doc.mesh.face_count(),
                    self.preview_faces
                ),
            };
        }
        let base = self.doc.mesh.face_count();
        ui.label(format!("{base} → {} faces", self.preview_faces));
        if let Some(error) = self.preview_error.clone() {
            ui.colored_label(Color32::from_rgb(255, 160, 90), error);
        }
        let selection_ok = target == SubdivTarget::Whole || !self.doc.selection.faces.is_empty();
        let bake_enabled = level > 0 && base > 0 && selection_ok;
        ui.horizontal(|ui| {
            let response = hover_hint(
                ui.add_enabled(bake_enabled, egui::Button::new("Bake")),
                "Make the preview the real shape you edit. This is one undo step.",
            );
            self.hits.push(("Bake", response.rect));
            if response.clicked() {
                self.run(
                    "mesh.tessellate",
                    json!({"levels": level, "target": target.name(), "bake": true}),
                );
            }
            let label = if self.show_cage {
                "Show surface (Tab)"
            } else {
                "Show cage (Tab)"
            };
            let response = hover_hint(
                ui.add_enabled(level > 0, egui::Button::new(label)),
                "Switch between the simple shape you edit (the cage) and the smooth preview. You can also press Tab.",
            );
            self.hits.push(("Cage toggle", response.rect));
            if response.clicked() {
                self.toggle_cage();
            }
        });
        ui.label("Tab swaps cage and surface; the cage stays editable");
    }

    /// Swap the viewport between the editable cage and the preview surface.
    pub(super) fn toggle_cage(&mut self) {
        if self.clear_bevel_preview() {
            self.status = "bevel preview cleared".to_string();
        }
        if self.doc.tessellation.level == 0 {
            self.status = "set tessellation level 1-3 to swap cage and surface".to_string();
            return;
        }
        self.show_cage = !self.show_cage;
        self.upload_mesh();
        self.status = if self.show_cage {
            "cage view: the cage stays editable".to_string()
        } else if let Some(error) = &self.preview_error {
            format!("surface view: preview unavailable ({error})")
        } else {
            "surface view: showing the Catmull-Clark preview".to_string()
        };
    }

    /// Rig summary and actions in the right panel.
    fn rig_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Rig");
        let bones = self.doc.rig.skeleton().bone_count();
        ui.label(format!(
            "{bones} bones; pose: {}",
            if self.doc.pose.is_rest() {
                "rest"
            } else {
                "posed"
            }
        ));
        let response = hover_hint(
            ui.button("Auto Bone"),
            "Find the body, place core bones and extend bones to any extremities. Also binds distance weights.",
        );
        self.hits.push(("Panel Auto Bone", response.rect));
        if response.clicked() {
            self.run("rig.auto_bone", json!({}));
        }
        let response = hover_hint(
            ui.button("Distance Weights"),
            "Bind every vertex to its nearest bones by distance, keeping the current skeleton.",
        );
        self.hits.push(("Panel Distance Weights", response.rect));
        if response.clicked() {
            self.run("rig.distance_weights", json!({}));
        }
        if bones > 0 {
            let bone = self.weight_bone.min(bones - 1);
            ui.separator();
            self.pose_controls(ui, bone);
        }
        let response = hover_hint(
            ui.add_enabled(!self.doc.pose.is_rest(), egui::Button::new("Reset Pose")),
            "Return every bone to its rest pose.",
        );
        self.hits.push(("Panel Reset Pose", response.rect));
        if response.clicked() {
            self.pose_before = None;
            self.run("rig.reset_pose", json!({}));
        }
    }

    /// Refresh the pose angle fields from the selected bone's rest pose.
    pub(super) fn sync_pose_euler(&mut self) {
        if let Some(bone) = self.doc.pose.bone(self.weight_bone) {
            let (x, y, z) = bone.rotation.to_euler(EulerRot::XYZ);
            self.pose_euler = Vec3::new(
                clean_degrees(x.to_degrees()),
                clean_degrees(y.to_degrees()),
                clean_degrees(z.to_degrees()),
            );
        } else {
            self.pose_euler = Vec3::ZERO;
        }
    }

    /// Per-bone local pose angle fields. Dragging changes the posed preview
    /// live; release or focus loss commits one `rig.pose` command and undo step.
    fn pose_controls(&mut self, ui: &mut egui::Ui, bone: usize) {
        let name = self
            .doc
            .rig
            .skeleton()
            .bones()
            .get(bone)
            .map(|bone| bone.name().to_string())
            .unwrap_or_default();
        ui.label(format!("Pose {}", bone + 1));
        ui.label(name);
        let mut values = [self.pose_euler.x, self.pose_euler.y, self.pose_euler.z];
        let mut changed = false;
        let mut finished = false;
        for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(label);
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut values[axis])
                            .range(-180.0..=180.0)
                            .speed(1.0)
                            .fixed_decimals(0)
                            .suffix("°")
                            .custom_formatter(|value, _| format_pose_angle(value)),
                    ),
                    "Turn this bone around its local axis, in degrees. The mesh preview follows in Animate mode.",
                );
                self.hits.push(("Pose angle", response.rect));
                if response.changed() {
                    changed = true;
                    if self.pose_before.is_none() {
                        self.pose_before = Some(self.doc.pose.clone());
                    }
                }
                if response.drag_stopped() || response.lost_focus() {
                    finished = true;
                }
            });
        }
        if changed {
            self.pose_euler = Vec3::new(
                clean_degrees(values[0]),
                clean_degrees(values[1]),
                clean_degrees(values[2]),
            );
            let before = self
                .pose_before
                .clone()
                .unwrap_or_else(|| self.doc.pose.clone());
            self.doc.pose = before;
            let count = self.doc.rig.skeleton().bone_count();
            if self.doc.pose.bone_count() != count {
                self.doc.pose = Pose::new(count);
            }
            if let Err(error) = self.doc.pose.set_rotation_degrees(bone, self.pose_euler) {
                self.status = error.to_string();
            } else {
                self.status = "pose preview: release to keep".to_string();
            }
            self.upload_mesh();
        }
        if finished && let Some(before) = self.pose_before.take() {
            self.doc.pose = before;
            self.run(
                "rig.pose",
                json!({"bone": bone, "rotation": [self.pose_euler.x, self.pose_euler.y, self.pose_euler.z]}),
            );
        }
    }
}

/// Turn negative zero into positive zero so a rest-pose field never shows `-0°`.
fn clean_degrees(degrees: f32) -> f32 {
    if degrees == 0.0 { 0.0 } else { degrees }
}

/// Text shown in a pose angle field: whole degrees, without negative zero.
fn format_pose_angle(value: f64) -> String {
    let rounded = value.round();
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{rounded:.0}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_angles_never_show_negative_zero() {
        assert_eq!(format_pose_angle(-0.0), "0");
        assert_eq!(format_pose_angle(0.0), "0");
        assert_eq!(format_pose_angle(-0.4), "0");
        assert_eq!(format_pose_angle(-0.6), "-1");
        assert_eq!(format_pose_angle(25.0), "25");
        assert_eq!(clean_degrees(-0.0).to_bits(), 0.0f32.to_bits());
        assert_eq!(clean_degrees(-12.0), -12.0);
    }

    #[test]
    fn right_panel_sections_keep_expected_order() {
        assert_eq!(
            RIGHT_PANEL_SECTIONS,
            [
                RightPanelSection::Object,
                RightPanelSection::Generator,
                RightPanelSection::Cloth,
                RightPanelSection::Hair,
                RightPanelSection::Rig,
                RightPanelSection::ObjectInfo,
                RightPanelSection::SelectionInfo,
                RightPanelSection::Shading,
                RightPanelSection::Tessellation,
                RightPanelSection::Paint,
                RightPanelSection::LastCommand,
                RightPanelSection::SelectionButtons,
            ]
        );
    }
}
