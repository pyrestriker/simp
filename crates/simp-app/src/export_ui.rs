//! The Export dialog: GLB/OBJ export and the imposter card exporter.
//!
//! The card preview draws the card with the shipped `impostor.wgsl` shader
//! through [`simp_render::card`], next to the mesh reference from the same
//! view. The dialog also shows the worst check angle from
//! [`simp_tools::check_card`] and documents the card limits.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use eframe::egui;
use egui::Color32;
use serde_json::json;
use simp_core::BakedGeometry;
use simp_core::card::{self, CardBake, CardSettings, Coverage, direction_from_angles};
use simp_core::export_loss::{ExportTarget, LossReport};
use simp_render::card::{CardTextures, CardView};
use simp_tools::Document;

use crate::{App, PickerPurpose, hover_hint};

const PREVIEW_SIZE: u32 = 192;
const PREVIEW_ELEVATION_DEG: f32 = 20.0;
const ERROR_COLOR: Color32 = Color32::from_rgb(235, 100, 100);
const DIALOG_MAX_WIDTH: f32 = 580.0;
const DIALOG_MARGIN: f32 = 32.0;
const WIDE_ROW_MIN_WIDTH: f32 = 555.0;
const TWO_COLUMN_MIN_WIDTH: f32 = 276.0;
const PREVIEW_MIN_COLUMN: f32 = 132.0;
const PREVIEW_MIN_SIZE: f32 = 80.0;
const PREVIEW_GAP: f32 = 12.0;
const COMPACT_HEIGHT_LIMIT: f32 = 560.0;
const COMPACT_FIXED_HEIGHT: f32 = 372.0;

#[derive(Default)]
struct PreviewCache {
    bake_key: Option<u64>,
    frame_key: Option<u64>,
    card: Option<CardBake>,
    textures: Option<CardTextures>,
    baked: Option<BakedGeometry>,
    card_texture: Option<egui::TextureHandle>,
    mesh_texture: Option<egui::TextureHandle>,
    preview_error: Option<String>,
    check_key: Option<u64>,
    check: Option<Result<simp_tools::CardCheckReport, String>>,
}

/// A pending export loss warning, shown after the destination is picked.
pub(crate) struct ExportWarning {
    pub target: ExportTarget,
    pub path: PathBuf,
    pub report: LossReport,
    pub error: Option<String>,
    focus_set: bool,
}

/// How a Vector document writes its paint on export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum VectorExportMode {
    /// Bake vector paint into fixed PNG texture maps for GLB, OBJ and card.
    #[default]
    BakedUvs,
    /// Keep editable vector polygon shapes in the Vector UVs SVG folder.
    KeepPolyShapes,
}

/// State of the Export dialog.
pub(crate) struct ExportDialog {
    pub open: bool,
    pub settings: CardSettings,
    pub shader: String,
    pub turntable: bool,
    pub angle: f32,
    pub vector_export: VectorExportMode,
    pub warning: Option<ExportWarning>,
    preview: PreviewCache,
}

impl Default for ExportDialog {
    fn default() -> Self {
        Self {
            open: false,
            settings: CardSettings::default(),
            shader: "bevy".to_string(),
            turntable: true,
            angle: 35.0,
            vector_export: VectorExportMode::BakedUvs,
            warning: None,
            preview: PreviewCache::default(),
        }
    }
}

fn hash_key(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

impl App {
    /// Open the Export dialog. Save and import dialogs close.
    pub(crate) fn open_export_dialog(&mut self) {
        if self.bevel_preview.is_some() {
            self.status = "apply or cancel the bevel preview before exporting".to_string();
            return;
        }
        if self.auto_mesh.is_some() {
            self.status = "apply or cancel the auto-mesh preview before exporting".to_string();
            return;
        }
        self.cancel_pointer_edit();
        self.radial = None;
        self.command_bar = None;
        self.settings_open = false;
        self.reference_dialog_open = false;
        self.reference_crop = None;
        self.close_picker();
        self.export.warning = None;
        self.export.open = true;
        self.export.preview.check_key = None;
    }

    /// Run the loss preflight after the destination pick. When anything is
    /// lost, hold the export in the warning dialog and write nothing yet.
    pub(crate) fn begin_export(
        &mut self,
        target: ExportTarget,
        path: PathBuf,
    ) -> Result<(), String> {
        if self.bevel_preview.is_some() {
            return Err("apply or cancel the bevel preview before exporting".into());
        }
        if self.auto_mesh.is_some() {
            return Err("apply or cancel the auto-mesh preview before exporting".into());
        }
        let report = simp_tools::export_loss_report(&self.doc, target)?;
        if report.confirm_required() {
            self.export.warning = Some(ExportWarning {
                target,
                path,
                report,
                error: None,
                focus_set: false,
            });
            self.export.open = false;
            Ok(())
        } else {
            self.write_export(target, &path, false)
        }
    }

    fn write_export(
        &mut self,
        target: ExportTarget,
        path: &Path,
        confirm_loss: bool,
    ) -> Result<(), String> {
        match target {
            ExportTarget::Glb => self.export_file_to("glb", path, confirm_loss),
            ExportTarget::Obj => self.export_file_to("obj", path, confirm_loss),
            ExportTarget::ImpostorCard => self.export_card_to(path, confirm_loss),
            ExportTarget::VectorUvs => self.export_vector_uvs_to(path, confirm_loss),
        }
    }

    /// Write Vector UVs layers, manifest and preview through the shared command.
    pub(crate) fn export_vector_uvs_to(
        &mut self,
        dir: &Path,
        confirm_loss: bool,
    ) -> Result<(), String> {
        if self.bevel_preview.is_some() {
            return Err("apply or cancel the bevel preview before exporting".into());
        }
        if self.auto_mesh.is_some() {
            return Err("apply or cancel the auto-mesh preview before exporting".into());
        }
        let receipt = simp_tools::run_with_report(
            &mut self.doc,
            "io.export_vector_uvs",
            &json!({
                "path": dir.to_string_lossy(),
                "confirm_loss": confirm_loss
            }),
        )
        .map_err(|error| error.message)?;
        let written = export_written_path(&receipt, dir);
        let lost = export_lost_texts(&receipt);
        if receipt["confirmed_loss"].as_bool().unwrap_or(false) && !lost.is_empty() {
            self.status = format!(
                "exported Vector UVs to {written}; left out: {}",
                lost.join("; ")
            );
        } else {
            self.status = format!("exported Vector UVs to {written}");
        }
        Ok(())
    }

    /// Export the model as GLB or OBJ through the shared command.
    pub(crate) fn export_file_to(
        &mut self,
        format: &str,
        path: &Path,
        confirm_loss: bool,
    ) -> Result<(), String> {
        if self.bevel_preview.is_some() {
            return Err("apply or cancel the bevel preview before exporting".into());
        }
        if self.auto_mesh.is_some() {
            return Err("apply or cancel the auto-mesh preview before exporting".into());
        }
        let receipt = simp_tools::run_with_report(
            &mut self.doc,
            "io.export",
            &json!({
                "path": path.to_string_lossy(),
                "format": format,
                "confirm_loss": confirm_loss
            }),
        )
        .map_err(|error| error.message)?;
        let written = export_written_path(&receipt, path);
        let lost = export_lost_texts(&receipt);
        if receipt["confirmed_loss"].as_bool().unwrap_or(false) && !lost.is_empty() {
            self.status = format!(
                "exported {written} ({format}); left out: {}",
                lost.join("; ")
            );
        } else {
            self.status = format!("exported {written} ({format})");
        }
        Ok(())
    }

    /// Bake the card with the chosen preset and shader and write the folder.
    pub(crate) fn export_card_to(&mut self, dir: &Path, confirm_loss: bool) -> Result<(), String> {
        if self.bevel_preview.is_some() {
            return Err("apply or cancel the bevel preview before exporting".into());
        }
        if self.auto_mesh.is_some() {
            return Err("apply or cancel the auto-mesh preview before exporting".into());
        }
        let settings = self.export.settings;
        let params = json!({
            "path": dir.to_string_lossy(),
            "views": format!("{}x{}", settings.azimuth_views, settings.elevation_views),
            "cell": settings.cell,
            "coverage": settings.coverage.name(),
            "shader": self.export.shader,
            "confirm_loss": confirm_loss,
        });
        let receipt = simp_tools::run_with_report(&mut self.doc, "io.export_impostor", &params)
            .map_err(|error| error.message)?;
        let check = card::verify_export(dir)?;
        if !check.ok {
            return Err(format!(
                "card export check failed: {}",
                check.problems.join("; ")
            ));
        }
        let written = export_written_path(&receipt, dir);
        let lost = export_lost_texts(&receipt);
        let preset = if settings.is_quick() { "quick" } else { "full" };
        let mut status = format!(
            "exported imposter card to {written} ({} preset, {}×{} cells of {} px)",
            preset, settings.azimuth_views, settings.elevation_views, settings.cell
        );
        if receipt["confirmed_loss"].as_bool().unwrap_or(false) && !lost.is_empty() {
            status.push_str(&format!("; left out: {}", lost.join("; ")));
        }
        self.status = status;
        Ok(())
    }

    pub(crate) fn export_ui(&mut self, ctx: &egui::Context) {
        if self.export.warning.is_some() {
            self.export_warning_ui(ctx);
            return;
        }
        if !self.export.open {
            return;
        }
        if self.export.turntable {
            self.export.angle = (self.export.angle + self.last_dt * 45.0).rem_euclid(360.0);
        }
        if let Some(gpu) = self.gpu.as_ref() {
            update_preview(gpu, &mut self.export, &self.doc, self.doc.revision(), ctx);
        } else {
            self.export.preview.preview_error =
                Some("The live card preview needs a GPU.".to_string());
        }

        let mut pick_quick = false;
        let mut pick_full = false;
        let mut pick_shader: Option<&'static str> = None;
        let mut check_now = false;
        let mut export_clicked = false;
        let mut export_glb = false;
        let mut export_obj = false;
        let mut export_vector_uvs = false;
        let mut pick_vector_export: Option<VectorExportMode> = None;
        let mut cancel = false;
        let vector_enabled = self.doc.paint.is_unwrapped_vector();
        let vector_export = if vector_enabled {
            self.export.vector_export
        } else {
            VectorExportMode::BakedUvs
        };
        let keep_poly_shapes = vector_export == VectorExportMode::KeepPolyShapes;
        let preview_error = self.export.preview.preview_error.clone();
        let card_texture = self.export.preview.card_texture.clone();
        let mesh_texture = self.export.preview.mesh_texture.clone();
        let check = self.export.preview.check.clone();
        let content_rect = ctx.content_rect();
        let max_width = (content_rect.width() - DIALOG_MARGIN).clamp(240.0, DIALOG_MAX_WIDTH);
        let max_height = (content_rect.height() - DIALOG_MARGIN).max(120.0);
        let modal = egui::Modal::new(egui::Id::unique("export dialog")).show(ctx, |ui| {
            ui.set_width(max_width);
            ui.set_max_height(max_height);
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
            let content_width = ui.available_width();
            ui.set_width(content_width);
            let wide_row = content_width >= WIDE_ROW_MIN_WIDTH;
            let preview_size = if wide_row {
                PREVIEW_SIZE as f32
            } else if content_width >= TWO_COLUMN_MIN_WIDTH {
                ((content_width - PREVIEW_GAP) / 2.0)
                    .floor()
                    .clamp(PREVIEW_MIN_SIZE, PREVIEW_SIZE as f32)
            } else {
                content_width.clamp(PREVIEW_MIN_SIZE, PREVIEW_SIZE as f32)
            };
            // Short windows shrink the previews instead of pushing the
            // action row off screen; the scroll area is the final fallback.
            let height_limited = if max_height < COMPACT_HEIGHT_LIMIT {
                (max_height - COMPACT_FIXED_HEIGHT).clamp(PREVIEW_MIN_SIZE, PREVIEW_SIZE as f32)
            } else {
                PREVIEW_SIZE as f32
            };
            let preview_size = preview_size.min(height_limited);
            ui.heading("Export");
            ui.label("Export the model as GLB or OBJ, or as an imposter card: one quad with 2 triangles and a shader that draws the model from the baked atlas. The preview draws the card with the shipped shader, not a flat image.");
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Vector paint");
                let response = hover_hint(
                    ui.add(
                        egui::Button::new("Baked UVs")
                            .selected(vector_export == VectorExportMode::BakedUvs),
                    ),
                    "Baked UVs: bake vector paint into fixed PNG texture maps for GLB, OBJ and card exports.",
                );
                push_export_hit(self, ui, "Baked UVs", &response);
                if response.clicked() {
                    pick_vector_export = Some(VectorExportMode::BakedUvs);
                }
                let keep_hint = if vector_enabled {
                    "Keep Poly Shapes: preserve editable vector paint as SVG polygon shapes in the Vector UVs folder instead of baking PNG maps."
                } else {
                    "Keep Poly Shapes needs an unwrapped Vector document"
                };
                let response = hover_hint(
                    ui.add_enabled(
                        vector_enabled,
                        egui::Button::new("Keep Poly Shapes")
                            .selected(vector_export == VectorExportMode::KeepPolyShapes),
                    ),
                    keep_hint,
                );
                push_export_hit(self, ui, "Keep Poly Shapes", &response);
                if response.clicked() {
                    pick_vector_export = Some(VectorExportMode::KeepPolyShapes);
                }
            });
            if vector_enabled {
                let note = match vector_export {
                    VectorExportMode::BakedUvs => {
                        "Baked UVs writes fixed-resolution PNG texture maps for GLB, OBJ and card exports."
                    }
                    VectorExportMode::KeepPolyShapes => {
                        "Keep Poly Shapes writes a Vector UVs folder: uv.svg, layer SVGs, vector.json and preview.png. No PNG texture maps are baked."
                    }
                };
                ui.add(egui::Label::new(egui::RichText::new(note).small()).wrap());
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Card preset");
                let response = hover_hint(
                    ui.selectable_label(self.export.settings.is_quick(), "Quick card"),
                    "Quick card: one view in one cell, with blend and parallax off. For tiny props seen from one side.",
                );
                push_export_hit(self, ui, "Quick card", &response);
                if response.clicked() {
                    pick_quick = true;
                }
                let response = hover_hint(
                    ui.selectable_label(!self.export.settings.is_quick(), "Full card"),
                    "Full card: 8 azimuth × 4 elevation views of 256 px cells in a hemisphere, blended, with parallax and relighting.",
                );
                push_export_hit(self, ui, "Full card", &response);
                if response.clicked() {
                    pick_full = true;
                }
            });
            let settings = self.export.settings;
            if settings.is_quick() {
                ui.label("1 view · 1 cell · 1 × 1 atlas · blend and parallax off");
            } else {
                ui.label(format!(
                    "{} × {} views ({} coverage) · {} px cells · {} × {} px atlas",
                    settings.azimuth_views,
                    settings.elevation_views,
                    settings.coverage.name(),
                    settings.cell,
                    settings.cell * settings.azimuth_views,
                    settings.cell * settings.elevation_views,
                ));
            }
            ui.horizontal(|ui| {
                ui.label("Shader");
                let response = hover_hint(
                    ui.selectable_label(self.export.shader == "bevy", "Bevy 0.20 (WESL)"),
                    "Primary shader for the Bevy 0.20 example crate: impostor.wesl. The folder always ships both shaders.",
                );
                push_export_hit(self, ui, "Shader Bevy", &response);
                if response.clicked() {
                    pick_shader = Some("bevy");
                }
                let response = hover_hint(
                    ui.selectable_label(self.export.shader == "wgsl", "WGSL"),
                    "Primary shader for plain wgpu/WebGPU programs: impostor.wgsl. The folder always ships both shaders.",
                );
                push_export_hit(self, ui, "Shader WGSL", &response);
                if response.clicked() {
                    pick_shader = Some("wgsl");
                }
            });
            ui.horizontal(|ui| {
                let response = hover_hint(
                    ui.checkbox(&mut self.export.turntable, "Turntable"),
                    "Turn the preview view around the card so view blending and parallax show.",
                );
                push_export_hit(self, ui, "Turntable", &response);
                ui.label("Angle");
                let response = hover_hint(
                    ui.add(
                        egui::DragValue::new(&mut self.export.angle)
                            .range(0.0..=360.0)
                            .speed(1.0)
                            .suffix("°"),
                    ),
                    "Azimuth of the preview view in degrees.",
                );
                push_export_hit(self, ui, "Card angle", &response);
            });
            ui.separator();
            if wide_row {
                ui.horizontal_top(|ui| {
                    preview_columns(ui, &card_texture, &mesh_texture, preview_size);
                    ui.add_space(PREVIEW_GAP);
                    worst_angle_column(ui, &check, preview_error.as_deref());
                });
            } else {
                if content_width >= TWO_COLUMN_MIN_WIDTH {
                    ui.horizontal_top(|ui| {
                        preview_columns(ui, &card_texture, &mesh_texture, preview_size);
                    });
                } else {
                    preview_columns(ui, &card_texture, &mesh_texture, preview_size);
                }
                ui.add_space(8.0);
                worst_angle_column(ui, &check, preview_error.as_deref());
            }
            ui.separator();
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Limits: one static pose (no animation or morph targets); no correct shadow, so use a simple box as a shadow proxy; parallax holds small depth only, and deep holes look flat; at extreme angles three views blend and a small step can show. Alpha cuts at 0.5, the parallax shift stays inside its clamp, and impostor.json carries the bounding sphere.",
                    )
                    .small(),
                )
                .wrap(),
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let response = hover_hint(
                    ui.button("Check card"),
                    "Draw the mesh and the card from 16 directions and compare the pixels, cells, alpha, normals, exported sizes and parallax clamp.",
                );
                push_export_hit(self, ui, "Check card", &response);
                if response.clicked() {
                    check_now = true;
                }
                let glb_hint = if keep_poly_shapes {
                    "GLB needs baked UVs. Select Baked UVs, or export Vector UVs to keep poly shapes."
                } else {
                    "Export the model, hair and paint to a .glb file."
                };
                let response = hover_hint(
                    ui.add_enabled(!keep_poly_shapes, egui::Button::new("Export GLB…")),
                    glb_hint,
                );
                push_export_hit(self, ui, "Export GLB", &response);
                if response.clicked() {
                    export_glb = true;
                }
                let obj_hint = if keep_poly_shapes {
                    "OBJ needs baked UVs. Select Baked UVs, or export Vector UVs to keep poly shapes."
                } else {
                    "Export the model and hair to an .obj file with an .mtl file."
                };
                let response = hover_hint(
                    ui.add_enabled(!keep_poly_shapes, egui::Button::new("Export OBJ…")),
                    obj_hint,
                );
                push_export_hit(self, ui, "Export OBJ", &response);
                if response.clicked() {
                    export_obj = true;
                }
                let card_hint = if keep_poly_shapes {
                    "The imposter card keeps only the flat mesh colour and hair, so it cannot keep poly shapes. Select Baked UVs to export a card."
                } else {
                    "Choose a folder for the card atlas, descriptor, both shaders and the Bevy example crate."
                };
                let response = hover_hint(
                    ui.add_enabled(!keep_poly_shapes, egui::Button::new("Export card…")),
                    card_hint,
                );
                push_export_hit(self, ui, "Export card", &response);
                if response.clicked() {
                    export_clicked = true;
                }
                let vector_hint = if !vector_enabled {
                    "Vector UVs export needs an unwrapped Vector document"
                } else if keep_poly_shapes {
                    "Keep Poly Shapes. Choose a folder for uv.svg, one SVG per non-empty layer, vector.json and preview.png."
                } else {
                    "Baked UVs is selected. Select Keep Poly Shapes to export editable SVG polygon shapes."
                };
                let response = hover_hint(
                    ui.add_enabled(
                        vector_enabled && keep_poly_shapes,
                        egui::Button::new("Export Vector UVs…"),
                    ),
                    vector_hint,
                );
                push_export_hit(self, ui, "Export Vector UVs", &response);
                if response.clicked() {
                    export_vector_uvs = true;
                }
                let response = hover_hint(ui.button("Cancel"), "Close the Export dialog.");
                push_export_hit(self, ui, "Cancel export", &response);
                if response.clicked() {
                    cancel = true;
                }
            });
                });
        });
        if pick_quick {
            self.export.settings = CardSettings::quick();
        }
        if pick_full {
            self.export.settings = CardSettings::default();
        }
        if let Some(shader) = pick_shader {
            self.export.shader = shader.to_string();
        }
        if let Some(mode) = pick_vector_export {
            self.export.vector_export = mode;
        }
        if check_now {
            self.export.preview.check_key = None;
        }
        if export_clicked {
            self.open_picker(PickerPurpose::ExportCard);
        } else if export_vector_uvs {
            self.open_picker(PickerPurpose::ExportVectorUvs);
        } else if export_glb {
            self.open_picker(PickerPurpose::ExportGlb);
        } else if export_obj {
            self.open_picker(PickerPurpose::ExportObj);
        } else if cancel || modal.should_close() {
            self.export.open = false;
        }
    }

    fn export_warning_ui(&mut self, ctx: &egui::Context) {
        let Some(warning) = self.export.warning.as_ref() else {
            return;
        };
        let target = warning.target;
        let path = warning.path.clone();
        let report = warning.report.clone();
        let error = warning.error.clone();
        let needs_focus = !warning.focus_set;
        let label = target.label();
        let max_width = (ctx.content_rect().width() - 48.0).clamp(240.0, 540.0);
        let mut cancel = false;
        let mut confirm = false;
        let mut cancel_id = None;
        let mut confirm_id = None;
        let modal = egui::Modal::new(egui::Id::unique("export loss warning")).show(ctx, |ui| {
            ui.set_width(max_width);
            ui.heading(format!("Export as {label}"));
            ui.add(
                egui::Label::new(format!("Exporting to {} will leave out:", path.display())).wrap(),
            );
            for item in &report.items {
                ui.add(egui::Label::new(format!("• {}", item.text)).wrap());
            }
            if let Some(error) = &error {
                ui.add_space(4.0);
                ui.colored_label(ERROR_COLOR, error);
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let response = hover_hint(
                    ui.button("Cancel"),
                    "Cancel the export and keep the destination unchanged.",
                );
                if needs_focus {
                    response.request_focus();
                }
                cancel_id = Some(response.id);
                push_export_hit(self, ui, "Cancel export warning", &response);
                if response.clicked() {
                    cancel = true;
                }
                let response = hover_hint(
                    ui.button("Export anyway"),
                    "Export with the listed features left out. This writes the files now.",
                );
                confirm_id = Some(response.id);
                push_export_hit(self, ui, "Export anyway", &response);
                if response.clicked() {
                    confirm = true;
                }
            });
        });
        if needs_focus && let Some(warning) = self.export.warning.as_mut() {
            warning.focus_set = true;
        }
        let activate = ctx.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });
        if activate {
            let focused = ctx.memory(|memory| memory.focused());
            if confirm_id.is_some() && focused == confirm_id {
                confirm = true;
            } else if focused == cancel_id || focused.is_none() {
                cancel = true;
            }
        }
        let should_close = modal.should_close();
        if cancel || should_close {
            self.export.warning = None;
            self.export.open = true;
            self.status = "export cancelled; nothing written".to_string();
        } else if confirm {
            match self.write_export(target, &path, true) {
                Ok(()) => {
                    self.export.warning = None;
                    self.export.open = false;
                    self.picker = None;
                }
                Err(error) => {
                    self.status = error.clone();
                    if let Some(warning) = self.export.warning.as_mut() {
                        warning.error = Some(error);
                    }
                }
            }
        }
    }
}

fn export_written_path(receipt: &serde_json::Value, fallback: &Path) -> String {
    receipt["path"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| fallback.display().to_string())
}

fn export_lost_texts(receipt: &serde_json::Value) -> Vec<String> {
    receipt["lost"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["text"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn push_export_hit(app: &mut App, ui: &egui::Ui, name: &'static str, response: &egui::Response) {
    let _ = ui;
    app.hits.push((name, response.rect));
}

fn preview_columns(
    ui: &mut egui::Ui,
    card_texture: &Option<egui::TextureHandle>,
    mesh_texture: &Option<egui::TextureHandle>,
    size: f32,
) {
    preview_column(
        ui,
        "Card (shipped shader)",
        card_texture,
        "card preview",
        size,
    );
    ui.add_space(PREVIEW_GAP);
    preview_column(ui, "Mesh reference", mesh_texture, "mesh preview", size);
}

fn preview_column(
    ui: &mut egui::Ui,
    title: &str,
    texture: &Option<egui::TextureHandle>,
    label: &'static str,
    size: f32,
) {
    ui.vertical(|ui| {
        ui.set_width(size.max(PREVIEW_MIN_COLUMN));
        ui.add(egui::Label::new(egui::RichText::new(title).strong()).wrap());
        let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let response = hover_hint(response, label);
        let _ = response;
        let visuals = ui.visuals().clone();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(24, 26, 30));
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        if let Some(texture) = texture {
            painter.image(
                texture.id(),
                rect.shrink(1.0),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "no preview",
                egui::FontId::proportional(12.0),
                visuals.weak_text_color(),
            );
        }
    });
}

fn worst_angle_column(
    ui: &mut egui::Ui,
    check: &Option<Result<simp_tools::CardCheckReport, String>>,
    preview_error: Option<&str>,
) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new("Worst angle").strong());
        match check {
            Some(Ok(report)) => {
                if report.ok {
                    ui.colored_label(Color32::from_rgb(120, 200, 130), "Card check ok");
                } else {
                    ui.colored_label(ERROR_COLOR, "Card check failed");
                }
                if let Some(angle) = report.angles.get(report.worst_angle) {
                    ui.add(
                        egui::Label::new(format!(
                            "Angle {}: azimuth {:.1}°, elevation {:.1}°",
                            report.worst_angle, angle.azimuth_deg, angle.elevation_deg
                        ))
                        .wrap(),
                    );
                }
                ui.add(
                    egui::Label::new(format!(
                        "Mean diff {:.2}/255 (limit {:.0})",
                        report.worst_mean, report.mean_limit
                    ))
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(format!(
                        "{:.2}% differ by more than {} (limit {:.1}%)",
                        report.worst_high_fraction * 100.0,
                        report.high_diff_threshold,
                        report.high_fraction_limit * 100.0
                    ))
                    .wrap(),
                );
                for problem in report.problems.iter().take(4) {
                    ui.add(egui::Label::new(egui::RichText::new(problem).small()).wrap());
                }
            }
            Some(Err(error)) => {
                ui.colored_label(ERROR_COLOR, "Card check failed");
                ui.add(egui::Label::new(egui::RichText::new(error).small()).wrap());
            }
            None => {
                if preview_error.is_some() {
                    ui.add(
                        egui::Label::new(egui::RichText::new("No card to check.").small()).wrap(),
                    );
                } else {
                    ui.label("Checking the card…");
                }
            }
        }
        if let Some(error) = preview_error {
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(error).color(ERROR_COLOR)).wrap());
        }
    });
}

/// Bake or redraw the preview when the document, settings or view changed,
/// and run the card check when the card changed.
fn update_preview(
    gpu: &crate::Gpu,
    export: &mut ExportDialog,
    doc: &Document,
    doc_rev: u64,
    ctx: &egui::Context,
) {
    let settings = export.settings;
    let bake_key = hash_key((
        doc_rev,
        settings.azimuth_views,
        settings.elevation_views,
        settings.cell,
        settings.coverage == Coverage::Full,
    ));
    let cache = &mut export.preview;
    if cache.bake_key != Some(bake_key) {
        cache.bake_key = Some(bake_key);
        cache.frame_key = None;
        cache.card = None;
        cache.textures = None;
        cache.baked = None;
        cache.card_texture = None;
        cache.mesh_texture = None;
        cache.preview_error = None;
        let result = (|| -> Result<(), String> {
            let mesh = doc.effective_mesh()?;
            let baked = simp_core::bake::bake(&mesh, &doc.hair)
                .map_err(|problem| format!("cannot bake the card: {problem}"))?;
            let card = card::bake(&mesh, &doc.hair, settings)?;
            let textures =
                gpu.card_renderer
                    .upload_card(&gpu.state.device, &gpu.state.queue, &card);
            cache.baked = Some(baked);
            cache.card = Some(card);
            cache.textures = Some(textures);
            Ok(())
        })();
        if let Err(error) = result {
            cache.preview_error = Some(error);
        }
    }

    let check_key = hash_key((bake_key, export.shader.as_str()));
    if cache.check_key != Some(check_key) {
        cache.check_key = Some(check_key);
        let result = match cache.preview_error.clone() {
            Some(error) => Err(error),
            None => match doc.effective_mesh() {
                Ok(mesh) => simp_tools::check_card(&mesh, &doc.hair, settings, &export.shader),
                Err(error) => Err(error),
            },
        };
        cache.check = Some(result);
    }

    let Some(card_bake) = cache.card.as_ref() else {
        return;
    };
    let Some(textures) = cache.textures.as_ref() else {
        return;
    };
    let Some(baked) = cache.baked.as_ref() else {
        return;
    };
    let frame_key = hash_key((
        bake_key,
        (export.angle * 4.0).round() as i64,
        PREVIEW_ELEVATION_DEG.to_bits(),
    ));
    if cache.frame_key == Some(frame_key) && cache.card_texture.is_some() {
        return;
    }
    let view = CardView::new(direction_from_angles(
        export.angle.to_radians(),
        PREVIEW_ELEVATION_DEG.to_radians(),
    ));
    let size = [PREVIEW_SIZE, PREVIEW_SIZE];
    let card_pixels = gpu.card_renderer.draw_card(
        &gpu.state.device,
        &gpu.state.queue,
        textures,
        card_bake,
        &view,
        size,
    );
    let mesh_pixels = gpu.card_renderer.draw_reference(
        &gpu.state.device,
        &gpu.state.queue,
        baked,
        doc.hair.settings().color,
        &view,
        size,
    );
    cache.card_texture = Some(preview_texture(ctx, "export card preview", &card_pixels));
    cache.mesh_texture = Some(preview_texture(ctx, "export mesh preview", &mesh_pixels));
    cache.frame_key = Some(frame_key);
}

fn preview_texture(ctx: &egui::Context, name: &str, rgba: &[u8]) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [PREVIEW_SIZE as usize, PREVIEW_SIZE as usize],
        rgba,
    );
    ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_dialog_defaults_match_the_full_card() {
        let dialog = ExportDialog::default();
        assert!(!dialog.open);
        assert!(!dialog.settings.is_quick());
        assert_eq!(dialog.settings.azimuth_views, 8);
        assert_eq!(dialog.settings.elevation_views, 4);
        assert_eq!(dialog.settings.cell, 256);
        assert_eq!(dialog.shader, "bevy");
        assert_eq!(dialog.vector_export, VectorExportMode::BakedUvs);
        assert!(dialog.turntable);
        assert!(dialog.angle >= 0.0 && dialog.angle <= 360.0);
    }

    #[test]
    fn card_limits_are_in_the_dialog_and_readme() {
        let source = include_str!("export_ui.rs");
        assert!(source.contains("one static pose"));
        assert!(source.contains("no correct shadow"));
        assert!(source.contains("parallax holds small depth only"));
        assert!(source.contains("three views blend"));
        assert!(source.contains("bounding sphere"));
        let readme = simp_core::card::IMPOSTOR_README;
        assert!(readme.contains("One static pose"));
        assert!(readme.contains("casts no correct shadow"));
        assert!(readme.contains("Parallax works for small depth only"));
        assert!(readme.contains("three views blend"));
        assert!(readme.contains("spawn_card"));
        let basis = card::card_basis(card::check_directions(Coverage::Hemi)[0]);
        assert!((basis.0.length() - 1.0).abs() < 1e-4);
        let _ = direction_from_angles(0.0, PREVIEW_ELEVATION_DEG.to_radians());
    }
}
