//! Shared painted controls used by more than one UI module.

use eframe::egui;
use egui::{Align2, Pos2, Rect, Vec2};

use crate::icons;

/// Draw a button box in `rect` with `icon` and an optional `label`, styled like
/// `response`. A `None` label centers the icon and makes an icon-only button.
pub(crate) fn paint_icon_button(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    icon: icons::Icon,
    label: Option<&str>,
    selected: bool,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let style = ui.style();
    let (fill, stroke, ink) = if selected {
        let selection = &style.visuals.selection;
        (selection.bg_fill, selection.stroke, selection.stroke.color)
    } else {
        let visuals = style.interact(response);
        (
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            visuals.fg_stroke.color,
        )
    };
    let radius = style.visuals.widgets.inactive.corner_radius;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
    let icon_rect = match label {
        Some(_) => Rect::from_min_size(
            Pos2::new(rect.min.x + 6.0, rect.center().y - 8.0),
            Vec2::splat(16.0),
        ),
        None => Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
    };
    icons::paint(painter, icon_rect, icon, ink);
    if let Some(label) = label {
        let mut font = egui::TextStyle::Button.resolve(style);
        let available = (rect.max.x - (rect.min.x + 27.0) - 4.0).max(1.0);
        let width = painter
            .layout_no_wrap(label.to_owned(), font.clone(), ink)
            .size()
            .x;
        if width > available {
            font.size = (font.size * available / width).max(8.0);
        }
        painter.text(
            Pos2::new(rect.min.x + 27.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            ink,
        );
    }
}
