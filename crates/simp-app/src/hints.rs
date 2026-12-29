//! Plain-language hover hints for the app controls.
//!
//! Every button, toggle, checkbox and menu choice uses one of these helpers so
//! a new user can learn what it does without leaving the control.

use eframe::egui;

/// Spots for a menu hint. Prefer a spot beside the menu row, then above or
/// below it, so the hint stays off the open menu and inside the screen.
const MENU_HINT_ALIGNS: [egui::RectAlign; 9] = [
    egui::RectAlign::RIGHT_END,
    egui::RectAlign::LEFT_START,
    egui::RectAlign::LEFT_END,
    egui::RectAlign::BOTTOM_START,
    egui::RectAlign::BOTTOM_END,
    egui::RectAlign::TOP_START,
    egui::RectAlign::TOP_END,
    egui::RectAlign::BOTTOM,
    egui::RectAlign::TOP,
];

/// Add a hover hint that works on enabled and disabled controls.
pub fn hover_hint(response: egui::Response, hint: &str) -> egui::Response {
    if response.enabled() {
        response.on_hover_text(hint)
    } else {
        response.on_disabled_hover_text(hint)
    }
}

/// Add a hover hint to an item inside a popup menu.
///
/// egui hides normal tooltips while a popup is open, so menu choices show
/// their hint in a tooltip layer directly. `on_hover_text` still records the
/// hint as the accessible description. The hint anchors to the menu row and
/// prefers the side, so it does not cover the menu or run off the screen.
pub fn menu_hint(response: egui::Response, hint: &str) -> egui::Response {
    let response = response.on_hover_text(hint);
    if response.contains_pointer() || response.hovered() {
        let mut tooltip = egui::Tooltip::always_open(
            response.ctx.clone(),
            response.layer_id,
            response.id.with("menu_hint"),
            egui::PopupAnchor::from(&response),
        );
        tooltip.popup = tooltip
            .popup
            .align(egui::RectAlign::RIGHT_START)
            .align_alternatives(&MENU_HINT_ALIGNS);
        tooltip.show(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(hint);
        });
    }
    response
}
