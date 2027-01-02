//! Left tool rails for every mode.

use eframe::egui;
use simp_core::StrokeTool;

use crate::icons;
use crate::{
    AnimateTool, App, BRUSHES, Mode, RAIL_WIDTH, Tool, brush_hint, hair_action, hair_tool_hint,
    hair_tool_label, hover_hint, icon_button, rail_button_size, sculpt_action, with_shortcut,
};

impl App {
    pub(super) fn rail(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode;
        let mut tool = None;
        let mut hair_tool = None;
        let mut paint_tool = None;
        let mut vector_tool = None;
        egui::Panel::left("rail")
            .exact_size(RAIL_WIDTH)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        match mode {
                            Mode::Model => tool = self.model_rail(ui),
                            Mode::Sculpt => self.sculpt_rail(ui),
                            Mode::Paint => {
                                if self.doc.paint.is_vector() {
                                    vector_tool = self.vector_rail(ui);
                                } else {
                                    paint_tool = self.paint_rail(ui);
                                }
                            }
                            Mode::Hair => hair_tool = self.hair_rail(ui),
                            Mode::Animate => self.animate_rail(ui),
                        }
                    });
            });
        if let Some(tool) = hair_tool {
            self.select_hair_tool(tool);
        }
        if let Some(tool) = paint_tool {
            self.select_paint_tool(tool);
        }
        if let Some(tool) = vector_tool {
            self.select_vector_tool(tool);
        }
        if let Some(tool) = tool {
            self.activate_tool(tool);
        }
    }

    /// Model tools in the left rail. Returns the clicked tool, if any.
    fn model_rail(&mut self, ui: &mut egui::Ui) -> Option<Tool> {
        let mut tool = None;
        for (candidate, icon, label, hint) in [
            (
                Tool::Select,
                icons::Icon::Select,
                "Select",
                "Click a face, edge or corner point (vertex) to select it",
            ),
            (
                Tool::Move,
                icons::Icon::Move,
                "Move",
                "Drag an arrow handle to move the selection along the X, Y or Z direction.",
            ),
            (
                Tool::Size,
                icons::Icon::Size,
                "Size",
                "Drag an arrow handle to stretch the selection on one axis, or the centre square to resize all sides evenly.",
            ),
            (
                Tool::Rotate,
                icons::Icon::Rotate,
                "Rotate",
                "Drag a coloured ring to turn the selection around the X, Y or Z axis.",
            ),
            (
                Tool::Draw,
                icons::Icon::Draw,
                "Draw",
                "Draw on a face: line, rectangle, circle, arc, Bezier curve or many-sided shape (polygon).",
            ),
            (
                Tool::Slice,
                icons::Icon::Slice,
                "Slice",
                "Drag a line across the object to cut it into two pieces.",
            ),
            (
                Tool::PushPull,
                icons::Icon::PushPull,
                "Push/Pull",
                "Drag a face outward or inward to add or remove space along the direction the face points.",
            ),
            (
                Tool::Extrude,
                icons::Icon::Extrude,
                "Extrude",
                "Pull the selected faces out to add new sides.",
            ),
            (
                Tool::Inset,
                icons::Icon::Inset,
                "Inset",
                "Shrink the selected faces inward and fill the border with new faces.",
            ),
            (
                Tool::Bevel,
                icons::Icon::Bevel,
                "Bevel",
                "Shave or round off the selected edges, using the Bevel settings in the right panel (press N to show it).",
            ),
            (
                Tool::LoopCut,
                icons::Icon::LoopCut,
                "Loop cut",
                "Add a ring of new edges around the object so it can bend or bevel in more places.",
            ),
            (
                Tool::Delete,
                icons::Icon::Delete,
                "Delete",
                "Remove the selected corners, edges or faces.",
            ),
        ] {
            let shortcut = self.tool_shortcut(candidate);
            let display = if candidate == Tool::Delete {
                format!("{label} (Del)")
            } else {
                with_shortcut(label, shortcut)
            };
            let hint_text = match (candidate, shortcut) {
                (Tool::Draw, Some(key)) => {
                    format!("{hint} Press {key} again to swap the type. ({key})")
                }
                (Tool::Delete, _) => format!("{hint} Press Del to delete."),
                _ => with_shortcut(hint, shortcut),
            };
            let response = hover_hint(
                icon_button(ui, icon, &display, self.tool == candidate),
                &hint_text,
            );
            if ui.clip_rect().contains(response.rect.center()) {
                self.hits.push((label, response.rect));
            }
            if response.clicked() {
                tool = Some(candidate);
            }
        }
        ui.separator();
        for (candidate, icon, label, hint) in [
            (
                Tool::Cloth,
                icons::Icon::Cloth,
                "Cloth",
                "Cloth tool: click an open shape in the viewport to turn it into cloth. Select shapes first to use the shelf buttons on your selection.",
            ),
            (
                Tool::Hair,
                icons::Icon::Hair,
                "Hair",
                "Hair tool: click a shape in the viewport to grow procedural hair on it. Choose strands, patches, fur, leaves or feathers and stiffness in the shelf.",
            ),
        ] {
            let shortcut = self.tool_shortcut(candidate);
            let display = with_shortcut(label, shortcut);
            let hint_text = with_shortcut(hint, shortcut);
            let response = hover_hint(
                icon_button(ui, icon, &display, self.tool == candidate),
                &hint_text,
            );
            if ui.clip_rect().contains(response.rect.center()) {
                self.hits.push((label, response.rect));
            }
            if response.clicked() {
                tool = Some(candidate);
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("F swaps tool").small());
        tool
    }

    /// Sculpt brushes in the left rail.
    fn sculpt_rail(&mut self, ui: &mut egui::Ui) {
        let size = rail_button_size(ui.ctx());
        for (index, brush) in BRUSHES.iter().enumerate() {
            let shortcut = self.settings.shortcut(sculpt_action(index));
            let display = with_shortcut(brush, shortcut);
            let hint = with_shortcut(brush_hint(index), shortcut);
            let response = hover_hint(
                ui.add_sized(
                    size,
                    egui::Button::new(display).selected(self.brush == index),
                ),
                &hint,
            );
            if response.clicked() {
                self.select_sculpt_brush(index);
            }
        }
    }

    /// Hair tools in the left rail. Returns the clicked tool, if any.
    fn hair_rail(&mut self, ui: &mut egui::Ui) -> Option<StrokeTool> {
        let size = rail_button_size(ui.ctx());
        let mut hair_tool = None;
        for candidate in [StrokeTool::Comb, StrokeTool::Clump, StrokeTool::Trim] {
            let label = hair_tool_label(candidate);
            let shortcut = self.settings.shortcut(hair_action(candidate));
            let display = with_shortcut(label, shortcut);
            let hint = with_shortcut(hair_tool_hint(candidate), shortcut);
            let response = hover_hint(
                ui.add_sized(
                    size,
                    egui::Button::new(display).selected(self.hair_tool == candidate),
                ),
                &hint,
            );
            self.hits.push((label, response.rect));
            if response.clicked() {
                hair_tool = Some(candidate);
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Shift smooths").small());
        hair_tool
    }

    /// Animate rail: weight paint/erase and bone add/edit/remove tools.
    fn animate_rail(&mut self, ui: &mut egui::Ui) {
        let size = rail_button_size(ui.ctx());
        let mut chosen = None;
        for (tool, label, hit, hint) in [
            (
                AnimateTool::WeightPaint,
                "Paint",
                "Weight Paint",
                "Paint the selected bone's weight on the model. Drag to build up the weight.",
            ),
            (
                AnimateTool::WeightErase,
                "Erase",
                "Weight Erase",
                "Erase the selected bone's weight on the model. Other bones take the freed weight.",
            ),
        ] {
            let response = hover_hint(
                ui.add_sized(
                    size,
                    egui::Button::new(label).selected(self.animate_tool == tool),
                ),
                hint,
            );
            self.hits.push((hit, response.rect));
            if response.clicked() {
                chosen = Some(tool);
            }
        }
        ui.separator();
        for (tool, label, hit, hint) in [
            (
                AnimateTool::AddBone,
                "Add Bone",
                "Bone Add",
                "Add Bone tool: click on the model or ground to add a bone to the rest skeleton, or drag to set its length. A new bone starts at the selected bone's tail when one exists.",
            ),
            (
                AnimateTool::MoveBone,
                "Move Bone",
                "Bone Move",
                "Move Bone tool: drag a bone to turn it around its head; its children and the weighted model follow. Hold Shift while dragging to move the bone.",
            ),
            (
                AnimateTool::EditBone,
                "Edit Bone",
                "Bone Edit",
                "Edit Bone tool edits the rest skeleton: click a bone to select it. Drag its tail or head to reshape the connected chain, or drag the middle to move the bone and its children.",
            ),
            (
                AnimateTool::RemoveBone,
                "Remove Bone",
                "Bone Remove",
                "Remove Bone tool: click a rest bone in the viewport to remove it, or remove the selected bone from the shelf.",
            ),
        ] {
            let response = hover_hint(
                ui.add_sized(
                    size,
                    egui::Button::new(label).selected(self.animate_tool == tool),
                ),
                hint,
            );
            self.hits.push((hit, response.rect));
            if response.clicked() {
                chosen = Some(tool);
            }
        }
        if let Some(tool) = chosen {
            self.select_animate_tool(tool);
        }
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(if self.animate_tool.is_bone() {
                "click or drag on model"
            } else {
                "drag on model"
            })
            .small(),
        );
    }
}
