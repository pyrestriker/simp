//! App shell bars, selection actions and the tool branch panel.

use eframe::egui;
use egui::Vec2;
use serde_json::json;

use crate::branch_panel::{self, BranchOption, BranchPanel, BranchResult};
use crate::icons;
use crate::{
    App, BarAction, DRAW_TYPES, Mode, PickerPurpose, SELECT_ACTIONS, SelectAction, Tool,
    hover_hint, icon_only_button, selection_button,
};

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let name = self.doc_name();
        let can_undo = self.doc.history.can_undo();
        let can_redo = self.doc.history.can_redo();
        let narrow = crate::narrow_shell(ui.ctx());
        let mut action: Option<BarAction> = None;
        egui::Panel::top("bar").show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            if narrow {
                // Phone portrait: title and Settings on top, wrapped mode tabs
                // below, then the file and history buttons. Nothing overlaps or
                // runs off the screen.
                ui.horizontal(|ui| {
                    ui.heading("SIMP");
                    ui.separator();
                    let name_width = (ui.available_width() - 28.0).max(24.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(name_width, 20.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(egui::Label::new(name).truncate());
                        },
                    );
                    self.settings_button(ui);
                });
                ui.horizontal_wrapped(|ui| self.mode_tabs(ui));
                ui.horizontal_wrapped(|ui| {
                    action = self.top_bar_actions(ui, can_undo, can_redo, false);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.heading("SIMP");
                    ui.separator();
                    ui.label(name);
                    ui.separator();
                    self.mode_tabs(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        action = self.top_bar_actions(ui, can_undo, can_redo, true);
                    });
                });
            }
        });
        match action {
            Some(BarAction::Save) => self.save(),
            Some(BarAction::SaveAs) => self.open_picker(PickerPurpose::SaveAs),
            Some(BarAction::Open) => self.open_picker(PickerPurpose::Open),
            #[cfg(not(target_arch = "wasm32"))]
            Some(BarAction::Export) => self.open_export_dialog(),
            None => {}
        }
    }

    /// The mode tabs, shared by the desktop and compact top bars.
    fn mode_tabs(&mut self, ui: &mut egui::Ui) {
        for (mode, label, key, hint) in [
            (
                Mode::Model,
                "Model",
                "1",
                "Build and edit shapes. Select faces, edges or corners, then use tools like Move, Draw and Bevel. (1)",
            ),
            (
                Mode::Sculpt,
                "Sculpt",
                "2",
                "Shape the surface like clay with brushes. The number of faces stays the same. (2)",
            ),
            (
                Mode::Paint,
                "Paint",
                "3",
                "Paint colour and surface detail onto the model with layers and channels. (3)",
            ),
            (
                Mode::Hair,
                "Hair",
                "5",
                "Grow and groom hair or fur on the model. (5)",
            ),
            (
                Mode::Animate,
                "Animate",
                "6",
                "Build a skeleton, edit bones, paint bone weights and keyframe bone and hair paths. (6)",
            ),
        ] {
            let response = hover_hint(
                ui.selectable_label(self.mode == mode, format!("{label} ({key})")),
                hint,
            );
            self.hits.push((label, response.rect));
            if response.clicked() {
                self.request_mode(mode);
            }
        }
    }

    /// The Settings cog, shared by the desktop and compact top bars.
    fn settings_button(&mut self, ui: &mut egui::Ui) {
        let response = hover_hint(
            icon_only_button(ui, icons::Icon::Cog, "Settings", self.settings_open),
            "Open the settings menu: change reference sheet transparency and tool shortcut keys, and see About information.",
        );
        self.hits.push(("Settings", response.rect));
        if response.clicked() {
            self.settings_open = !self.settings_open;
            if self.settings_open {
                self.cancel_pointer_edit();
                self.radial = None;
                self.command_bar = None;
                self.close_picker();
            }
        }
    }

    /// File, history and optional Settings buttons, in the top bar order.
    fn top_bar_actions(
        &mut self,
        ui: &mut egui::Ui,
        can_undo: bool,
        can_redo: bool,
        with_settings: bool,
    ) -> Option<BarAction> {
        let mut action = None;
        if with_settings {
            self.settings_button(ui);
        }
        let save_hint = if cfg!(target_arch = "wasm32") {
            "Save the model to a .simp file on your computer (Ctrl+S)"
        } else {
            "Save the model to its file (Ctrl+S)"
        };
        let response = hover_hint(ui.button("Save"), save_hint);
        self.hits.push(("Save", response.rect));
        if response.clicked() {
            action = Some(BarAction::Save);
        }
        let response = hover_hint(
            ui.button("Save As…"),
            "Save the model to a new .simp file (Ctrl+Shift+S)",
        );
        self.hits.push(("Save As", response.rect));
        if response.clicked() {
            action = Some(BarAction::SaveAs);
        }
        let open_hint = if cfg!(target_arch = "wasm32") {
            "Open a .simp file from your computer (Ctrl+O)"
        } else {
            "Open a .simp file from disk (Ctrl+O)"
        };
        let response = hover_hint(ui.button("Open…"), open_hint);
        self.hits.push(("Open", response.rect));
        if response.clicked() {
            action = Some(BarAction::Open);
        }
        let export_hint = if cfg!(target_arch = "wasm32") {
            "Export the model as GLB or OBJ, or as an imposter card."
        } else {
            "Export the model as GLB or OBJ, or as an imposter card drawn by the shipped card shader."
        };
        let response = hover_hint(ui.button("Export…"), export_hint);
        self.hits.push(("Export", response.rect));
        if response.clicked() {
            #[cfg(target_arch = "wasm32")]
            {
                let _ = action;
                self.status = crate::release_only_status("export");
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                action = Some(BarAction::Export);
            }
        }
        let response = hover_hint(
            ui.add_enabled(can_redo, egui::Button::new("Redo")),
            "Redo the last undone edit (Ctrl+Shift+Z)",
        );
        self.hits.push(("Redo", response.rect));
        if response.clicked() {
            self.run("edit.redo", json!({}));
        }
        let response = hover_hint(
            ui.add_enabled(can_undo, egui::Button::new("Undo")),
            "Undo the last edit (Ctrl+Z)",
        );
        self.hits.push(("Undo", response.rect));
        if response.clicked() {
            self.run("edit.undo", json!({}));
        }
        action
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let summary = self.report.summary();
        let problems = self.report.problems.join("; ");
        let ok = self.report.is_ok();
        let depth = self.doc.history.depth();
        let last = self
            .doc
            .last_command
            .clone()
            .unwrap_or_else(|| "no edit yet".to_string());
        let dt = self.last_dt;
        let status = self.status.clone();
        let dirty = self.dirty;
        let hair_triangles = self.doc.hair.triangle_count();
        let total_triangles = self.report.triangles + hair_triangles;
        let narrow = crate::narrow_shell(ui.ctx());
        egui::Panel::bottom("status").show(ui, |ui| {
            let summary_row = |ui: &mut egui::Ui| {
                ui.label(format!("{:.1} ms", dt * 1000.0));
                ui.separator();
                ui.label(summary);
                ui.separator();
                if ok {
                    ui.label("valid");
                } else {
                    ui.label(problems);
                }
                ui.separator();
                ui.label(format!("undo {depth} · {last}"));
                if hair_triangles > 0 {
                    ui.separator();
                    ui.label(format!(
                        "hair {hair_triangles} tris, total {total_triangles} tris"
                    ));
                }
                if dirty {
                    ui.separator();
                    ui.label("● unsaved");
                }
            };
            if narrow {
                // Phone portrait: let both rows wrap instead of cutting text
                // off at the right edge, where touch users cannot hover.
                ui.horizontal_wrapped(summary_row);
                ui.horizontal_wrapped(|ui| {
                    hover_hint(ui.add(egui::Label::new(status.clone()).wrap()), &status);
                });
            } else {
                ui.horizontal(summary_row);
                ui.horizontal(|ui| {
                    let max_width = (ui.ctx().content_rect().width() - 18.0).max(40.0);
                    hover_hint(
                        ui.add_sized(
                            [max_width, ui.spacing().interact_size.y],
                            egui::Label::new(status.clone()).truncate(),
                        ),
                        &status,
                    );
                });
            }
        });
    }

    /// The eight selection action buttons, sized by the settings. Returns the
    /// action that was clicked, if any.
    pub(super) fn selection_buttons(&mut self, ui: &mut egui::Ui) -> Option<SelectAction> {
        let mut clicked = None;
        for (action, icon, label, hint) in SELECT_ACTIONS {
            let response =
                selection_button(ui, icon, label, hint, self.settings.selection_icons_only);
            self.hits.push((label, response.rect));
            if response.clicked() {
                clicked = Some(action);
            }
        }
        clicked
    }

    /// Show the branching side panel for the active tool, if it has extra
    /// options. Other tools can add their own branch here later.
    pub(super) fn branch_panel_ui(&mut self, ui: &mut egui::Ui) {
        let result = if self.mode == Mode::Model && self.tool == Tool::Draw {
            let options = DRAW_TYPES.map(|(shape, icon, label, hint)| BranchOption {
                value: shape,
                icon,
                label,
                hint,
                selected: self.draw_shape == shape,
            });
            let panel = BranchPanel {
                id: "tool_branch",
                title: "Draw options",
                note: "D swaps the type",
                options: &options,
            };
            branch_panel::show(ui, &panel, &mut self.hits)
        } else {
            BranchResult::none()
        };
        self.branch_rect = result.rect;
        if let Some(shape) = result.chosen {
            self.choose_draw_shape(shape);
        }
    }
}
