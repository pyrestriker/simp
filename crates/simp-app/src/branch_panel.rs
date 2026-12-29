//! Branching tool options panel.
//!
//! A reusable side panel that pops out directly to the right of the base tool
//! rail when the active tool has extra choices. Any tool can call [`show`] with
//! its own title and options; an empty option list hides the panel.

use eframe::egui;
use egui::{Rect, Sense, Vec2};

use crate::hints::hover_hint;
use crate::icons;
use crate::widgets::paint_icon_button;

/// Width of the branching side panel.
pub(super) const BRANCH_WIDTH: f32 = 124.0;
/// Width of an option button inside the panel.
const BUTTON_WIDTH: f32 = 116.0;

/// One choice shown in a branching side panel.
pub(super) struct BranchOption<T> {
    /// Value returned when the user clicks this option.
    pub value: T,
    /// Icon drawn on the left of the button.
    pub icon: icons::Icon,
    /// Button text and hit label.
    pub label: &'static str,
    /// Plain-language hover hint.
    pub hint: &'static str,
    /// Whether this option is the active one.
    pub selected: bool,
}

/// Content and wording for one tool's branching side panel.
pub(super) struct BranchPanel<'a, T> {
    /// Stable egui panel id.
    pub id: &'a str,
    /// Heading shown at the top of the panel.
    pub title: &'a str,
    /// Short note shown under the options; empty hides the note.
    pub note: &'a str,
    /// The options in display order; empty hides the whole panel.
    pub options: &'a [BranchOption<T>],
}

/// What happened in the branching side panel this frame.
pub(super) struct BranchResult<T> {
    /// The clicked option's value, if any.
    pub chosen: Option<T>,
    /// The panel rectangle, or `Rect::NOTHING` when the panel was hidden.
    pub rect: Rect,
}

impl<T> BranchResult<T> {
    /// Result when no branching panel is shown.
    pub(super) fn none() -> Self {
        Self {
            chosen: None,
            rect: Rect::NOTHING,
        }
    }
}

/// Show the branching side panel to the right of the tool rail.
///
/// Call this after the tool rail and before the viewport so the panel sits
/// directly right of the rail. Each option records its hit rectangle under its
/// label. Returns the clicked value and the panel rectangle, or a hidden result
/// when `options` is empty.
pub(super) fn show<T: Copy>(
    ui: &mut egui::Ui,
    panel: &BranchPanel<'_, T>,
    hits: &mut Vec<(&'static str, Rect)>,
) -> BranchResult<T> {
    if panel.options.is_empty() {
        return BranchResult::none();
    }
    let mut chosen = None;
    let panel_width = if crate::narrow_shell(ui.ctx()) {
        96.0
    } else {
        BRANCH_WIDTH
    };
    let button_height = crate::rail_button_height(ui.ctx());
    let response = egui::Panel::left(panel.id)
        .exact_size(panel_width)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(panel.title).strong());
                    ui.add_space(2.0);
                    for option in panel.options {
                        let width = ui.available_width().clamp(64.0, BUTTON_WIDTH);
                        let response = hover_hint(
                            panel_button(
                                ui,
                                option.icon,
                                option.label,
                                option.selected,
                                width,
                                button_height,
                            ),
                            option.hint,
                        );
                        hits.push((option.label, response.rect));
                        if response.clicked() {
                            chosen = Some(option.value);
                        }
                    }
                    if !panel.note.is_empty() {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(panel.note).small());
                    }
                });
        });
    BranchResult {
        chosen,
        rect: response.response.rect,
    }
}

/// A branch-panel option button, styled like a rail button and as wide as the
/// panel allows.
fn panel_button(
    ui: &mut egui::Ui,
    icon: icons::Icon,
    label: &str,
    selected: bool,
    width: f32,
    height: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    paint_icon_button(ui, rect, &response, icon, Some(label), selected);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Vec2};

    /// A non-Draw caller can pass its own value type through the panel, and an
    /// empty option list hides it without recording hits.
    #[test]
    fn branch_panel_returns_custom_values_and_hides_when_empty() {
        let ctx = egui::Context::default();
        let options = [
            BranchOption {
                value: 7u8,
                icon: icons::Icon::Line,
                label: "First",
                hint: "The first choice",
                selected: false,
            },
            BranchOption {
                value: 9u8,
                icon: icons::Icon::Circle,
                label: "Second",
                hint: "The second choice",
                selected: false,
            },
        ];
        let panel = BranchPanel {
            id: "test_branch",
            title: "Test options",
            note: "A custom note",
            options: &options,
        };
        let mut hits = Vec::new();
        let mut chosen = None;
        let mut hidden = None;
        let mut run = |events: Vec<egui::Event>, hits: &mut Vec<(&'static str, Rect)>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                events,
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let result = show(ui, &panel, hits);
                if let Some(value) = result.chosen {
                    chosen = Some(value);
                }
                let empty = show::<u8>(
                    ui,
                    &BranchPanel {
                        id: "test_empty_branch",
                        title: "Hidden",
                        note: "",
                        options: &[],
                    },
                    &mut Vec::new(),
                );
                hidden = Some(empty);
            });
            output.textures_delta.clear();
        };
        run(Vec::new(), &mut hits);
        let second = hits
            .iter()
            .find(|(name, _)| *name == "Second")
            .expect("the Second option")
            .1
            .center();
        let press = |pressed| egui::Event::PointerButton {
            pos: second,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(vec![egui::Event::PointerMoved(second)], &mut Vec::new());
        run(vec![press(true)], &mut Vec::new());
        run(vec![press(false)], &mut Vec::new());
        assert_eq!(
            chosen,
            Some(9),
            "the panel returns the caller's own value type"
        );
        let hidden = hidden.expect("the empty branch result");
        assert!(hidden.chosen.is_none());
        assert_eq!(hidden.rect, Rect::NOTHING);
    }
}
