//! Generator panel state and controls for the right panel.

use eframe::egui;
use simp_core::generate::{GeneratorPattern, KINDS, PolyCount, paint_spec};
use simp_core::paint::{PaintMode, color_text};

use crate::{hover_hint, menu_hint};

/// Hit labels for the three labelled generator paint colour pickers.
pub(crate) const GENERATOR_COLOR_HITS: [&str; 3] = [
    "Generator paint color 1",
    "Generator paint color 2",
    "Generator paint color 3",
];

/// Generator kinds included in the browser demo. The Release version offers
/// every kind in `KINDS`.
pub(crate) const BROWSER_KINDS: &[&str] = &[
    "plant",
    "fern",
    "bushy_tree",
    "leafy_tree",
    "pine",
    "mushroom",
    "coral",
    "fish",
    "octopus",
];

/// One group in the Generator category dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GeneratorCategory {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) kinds: &'static [&'static str],
}

/// Subtype choices under a type id, in menu order. Each entry pairs the
/// subtype label with the concrete kind it generates. Types without an entry
/// have no subtype dropdown.
pub(crate) const SUBTYPES: &[(&str, &[(&str, &str)])] = &[
    (
        "biped",
        &[
            ("Generic", "biped"),
            ("Man", "biped_man"),
            ("Woman", "biped_woman"),
            ("Sasquatch", "biped_sasquatch"),
            ("Alien", "biped_alien"),
        ],
    ),
    (
        "quadruped",
        &[
            ("Generic", "quadruped"),
            ("Dog", "dog"),
            ("Cat", "cat"),
            ("Bear", "bear"),
            ("Fox", "fox"),
            ("Koala", "koala"),
            ("Capybara", "capybara"),
            ("Snake", "snake"),
        ],
    ),
];

/// The generator categories in dropdown order. Every kind in `KINDS` appears
/// once, so the second dropdown always has at least one choice.
pub(crate) const CATEGORIES: &[GeneratorCategory] = &[
    GeneratorCategory {
        id: "plants",
        label: "Plants",
        kinds: &["plant", "fern"],
    },
    GeneratorCategory {
        id: "trees",
        label: "Trees",
        kinds: &["bushy_tree", "leafy_tree", "pine"],
    },
    GeneratorCategory {
        id: "fungi",
        label: "Fungi",
        kinds: &["mushroom"],
    },
    GeneratorCategory {
        id: "sea_life",
        label: "Sea life",
        kinds: &["coral", "shell", "spiral_shell", "fish", "octopus", "squid"],
    },
    GeneratorCategory {
        id: "creatures",
        label: "Creatures",
        kinds: &[
            "biped",
            "biped_man",
            "biped_woman",
            "biped_sasquatch",
            "biped_alien",
            "quadruped",
            "dog",
            "cat",
            "bear",
            "fox",
            "koala",
            "capybara",
            "snake",
            "spider",
            "insect",
            "bird",
        ],
    },
    GeneratorCategory {
        id: "platforms",
        label: "Platforms",
        kinds: &[
            "platform",
            "stepped_platform",
            "ramp_platform",
            "round_platform",
            "floating_platform",
            "bridge_platform",
        ],
    },
    GeneratorCategory {
        id: "rocks_minerals",
        label: "Rocks & minerals",
        kinds: &[
            "rock",
            "boulder",
            "crystal_cluster",
            "gem",
            "geode",
            "ore_cluster",
        ],
    },
    GeneratorCategory {
        id: "tools",
        label: "Tools",
        kinds: &[
            "hammer",
            "wrench",
            "screwdriver",
            "saw",
            "axe",
            "shovel",
            "pickaxe",
        ],
    },
    GeneratorCategory {
        id: "buildings",
        label: "Buildings",
        kinds: &["house", "cabin", "shed", "tower", "shop", "barn"],
    },
    GeneratorCategory {
        id: "office",
        label: "Office",
        kinds: &[
            "desk",
            "office_chair",
            "filing_cabinet",
            "computer",
            "printer",
            "bookshelf",
            "desk_lamp",
        ],
    },
    GeneratorCategory {
        id: "building_interior",
        label: "Building interior",
        kinds: &[
            "door",
            "window",
            "stairs",
            "fireplace",
            "kitchen_counter",
            "bed",
            "sofa",
            "carpet",
            "wall_lamp",
        ],
    },
    GeneratorCategory {
        id: "everyday_items",
        label: "Everyday items",
        kinds: &[
            "mug", "plate", "book", "lamp", "clock", "bucket", "backpack", "umbrella",
        ],
    },
];

/// Subtype choices for `type_id`, or `None` when the type has no subtypes.
pub(crate) fn subtypes_for_type(type_id: &str) -> Option<&'static [(&'static str, &'static str)]> {
    SUBTYPES
        .iter()
        .find(|(id, _)| *id == type_id)
        .map(|(_, subtypes)| *subtypes)
}

/// The type dropdown entry that owns `kind`: the subtype's type when `kind`
/// is a subtype kind, otherwise `kind` itself.
pub(crate) fn type_for_kind(kind: &'static str) -> &'static str {
    for (type_id, subtypes) in SUBTYPES {
        if subtypes
            .iter()
            .any(|(_, subtype_kind)| *subtype_kind == kind)
        {
            return type_id;
        }
    }
    kind
}

/// Type dropdown options for a category. Subtype kinds stay out of the type
/// list; their type id takes their place.
pub(crate) fn type_options(category: &GeneratorCategory) -> Vec<&'static str> {
    category
        .kinds
        .iter()
        .copied()
        .filter(|kind| type_for_kind(kind) == *kind)
        .collect()
}

/// First concrete kind under a type: its first subtype, or the type itself.
fn first_kind_for_type(type_id: &'static str) -> &'static str {
    subtypes_for_type(type_id)
        .and_then(|subtypes| subtypes.first())
        .map(|(_, kind)| *kind)
        .unwrap_or(type_id)
}

/// The generator category that holds `kind`.
pub(crate) fn category_for_kind(kind: &str) -> Option<&'static GeneratorCategory> {
    CATEGORIES
        .iter()
        .find(|category| category.kinds.contains(&kind))
}

pub(crate) fn category_by_id(id: &str) -> Option<&'static GeneratorCategory> {
    CATEGORIES.iter().find(|category| category.id == id)
}

fn category_available_for(category: &GeneratorCategory, browser: bool) -> bool {
    category
        .kinds
        .iter()
        .any(|kind| kind_available_for(kind, browser))
}

fn category_menu_label_for(category: &GeneratorCategory, browser: bool) -> String {
    if category_available_for(category, browser) {
        category.label.to_string()
    } else {
        format!("{} (Release version only)", category.label)
    }
}

/// The generator kinds shown in the Generator panel. The browser demo lists
/// every kind too, so its entries show where the missing kinds would be.
#[cfg(test)]
pub(crate) fn available_kinds() -> &'static [&'static str] {
    KINDS
}

fn kind_available_for(kind: &str, browser: bool) -> bool {
    if browser {
        BROWSER_KINDS.contains(&kind)
    } else {
        KINDS.contains(&kind)
    }
}

/// True when this build may generate `kind`.
pub(crate) fn kind_available(kind: &str) -> bool {
    kind_available_for(kind, cfg!(target_arch = "wasm32"))
}

fn kind_menu_label_for(kind: &str, browser: bool) -> String {
    let label = GeneratorUi::label(kind);
    if kind_available_for(kind, browser) {
        label
    } else {
        format!("{label} (Release version only)")
    }
}

/// Menu label for a type option. A grouped type (Biped, Quadruped) is marked
/// release-only in the browser demo when none of its subtypes can build.
fn type_menu_label_for(type_id: &str, browser: bool) -> String {
    if let Some(subtypes) = subtypes_for_type(type_id) {
        let label = GeneratorUi::label(type_id);
        if subtypes
            .iter()
            .any(|(_, kind)| kind_available_for(kind, browser))
        {
            label
        } else {
            format!("{label} (Release version only)")
        }
    } else {
        kind_menu_label_for(type_id, browser)
    }
}

/// Hover hint for a type option.
fn type_option_hint_for(type_id: &str, browser: bool) -> String {
    if let Some(subtypes) = subtypes_for_type(type_id) {
        let hint = format!(
            "Choose {}, then pick a subtype to generate.",
            GeneratorUi::label(type_id)
        );
        if subtypes
            .iter()
            .any(|(_, kind)| kind_available_for(kind, browser))
        {
            hint
        } else {
            format!("{hint} {}", crate::RELEASE_ONLY_NOTE)
        }
    } else {
        GeneratorUi::kind_option_hint(type_id)
    }
}

/// Menu label for a subtype option, with the browser release-only note.
fn subtype_menu_label_for(label: &str, kind: &str, browser: bool) -> String {
    if kind_available_for(kind, browser) {
        label.to_string()
    } else {
        format!("{label} (Release version only)")
    }
}

fn kind_option_hint_for(kind: &str, browser: bool) -> String {
    let hint = GeneratorUi::kind_hint(kind);
    if kind_available_for(kind, browser) {
        hint
    } else {
        format!("{hint} {}", crate::RELEASE_ONLY_NOTE)
    }
}

/// Width of the longest Generator row label, so every row's control starts at
/// the same x position.
fn control_label_width(ui: &egui::Ui) -> f32 {
    ui.painter()
        .layout_no_wrap(
            "category".to_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
        )
        .size()
        .x
}

/// Reserve the shared label column and draw `text` left-aligned in it.
fn control_label(ui: &mut egui::Ui, width: f32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::Sense::hover(),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.label(text);
}

/// Mix entropy into a seed value.
fn mix_seed(entropy: u64) -> u32 {
    let mut x = entropy ^ 0x9e37_79b9_7f4a_7c15;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)) as u32
}

/// Pick a fresh seed from the clock on desktop or `Math.random` in the browser.
fn random_seed() -> u32 {
    #[cfg(target_arch = "wasm32")]
    let entropy = (js_sys::Math::random() * (u32::MAX as f64 + 1.0)) as u64;
    #[cfg(not(target_arch = "wasm32"))]
    let entropy = {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0)
    };
    mix_seed(entropy)
}

/// Generator panel choices. Generate sends them to `mesh.generate`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GeneratorUi {
    category: &'static str,
    kind: &'static str,
    pub(crate) seed: u32,
    pub(crate) size: f32,
    pub(crate) poly: PolyCount,
    pub(crate) auto_random_seed: bool,
    pub(crate) paint_enabled: bool,
    pub(crate) paint_mode: PaintMode,
    pub(crate) paint_colors: [[u8; 3]; 3],
    pub(crate) paint_pattern: GeneratorPattern,
    paint_kind: &'static str,
}

impl Default for GeneratorUi {
    fn default() -> Self {
        let category = CATEGORIES[0].id;
        let kind = KINDS[0];
        let spec = paint_spec(kind);
        Self {
            category,
            kind,
            seed: 0,
            size: 1.0,
            poly: PolyCount::Low,
            auto_random_seed: false,
            paint_enabled: false,
            paint_mode: PaintMode::Pixel,
            paint_colors: spec.default_colors(),
            paint_pattern: spec.default_pattern(),
            paint_kind: kind,
        }
    }
}

impl GeneratorUi {
    /// The selected generator kind id.
    pub(crate) fn kind(&self) -> &'static str {
        self.kind
    }

    /// The selected category id.
    #[cfg(test)]
    pub(crate) fn category(&self) -> &'static str {
        self.category
    }

    /// True when the category and kind still agree and name a real kind.
    #[cfg(test)]
    pub(crate) fn is_valid(&self) -> bool {
        category_by_id(self.category).is_some_and(|category| category.kinds.contains(&self.kind))
    }

    /// Human-readable name for a kind id, such as `Spiral shell`.
    pub(crate) fn label(kind: &str) -> String {
        let mut label = String::with_capacity(kind.len());
        for (index, word) in kind.split('_').enumerate() {
            if index > 0 {
                label.push(' ');
            }
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                label.push(first.to_ascii_uppercase());
                label.extend(chars);
            }
        }
        label
    }

    /// Hint for one kind choice, with the right article ("a tree", "an octopus").
    pub(crate) fn kind_hint(kind: &str) -> String {
        let lower = Self::label(kind).to_lowercase();
        let article = match lower.chars().next() {
            Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
            _ => "a",
        };
        format!("Generate {article} {lower}.")
    }

    /// Status line after `mesh.generate` succeeds.
    pub(crate) fn status(kind: &str) -> String {
        format!("generated {}", Self::label(kind).to_lowercase())
    }

    /// Reset palette and pattern to the recommended defaults for the current
    /// kind.
    fn sync_paint_kind(&mut self) {
        let spec = paint_spec(self.kind);
        self.paint_kind = self.kind;
        self.paint_colors = spec.default_colors();
        self.paint_pattern = spec.default_pattern();
    }

    /// Select a kind with its category and recommended paint recipe.
    #[cfg(test)]
    pub(crate) fn choose_kind_for_test(&mut self, kind: &'static str) {
        assert!(KINDS.contains(&kind), "unknown kind {kind}");
        self.category = category_for_kind(kind)
            .expect("every kind has a category")
            .id;
        self.kind = kind;
        self.sync_paint_kind();
    }

    /// Paint parameters sent to `mesh.generate`, or `None` when paint is off.
    pub(crate) fn paint_params(&self) -> Option<serde_json::Value> {
        if !self.paint_enabled {
            return None;
        }
        let spec = paint_spec(self.kind);
        let mut colors = serde_json::Map::new();
        for (index, color) in spec.colors.iter().enumerate() {
            colors.insert(
                color.key.to_string(),
                serde_json::Value::String(color_text(self.paint_colors[index])),
            );
        }
        Some(serde_json::json!({
            "mode": self.paint_mode.name(),
            "colors": colors,
            "pattern": self.paint_pattern.name(),
        }))
    }

    /// Pick a fresh seed and keep it different from the current seed.
    pub(crate) fn randomize_seed(&mut self) {
        let mut seed = random_seed();
        if seed == self.seed {
            seed = seed.wrapping_add(1);
        }
        self.seed = seed;
    }

    /// Hover hint for a kind choice, with the Release-version note when the
    /// browser demo cannot generate it.
    pub(crate) fn kind_option_hint(kind: &str) -> String {
        kind_option_hint_for(kind, cfg!(target_arch = "wasm32"))
    }
}

/// Draw the Generator panel controls. Returns true when Generate is clicked.
///
/// The rows use closer vertical spacing than other panel sections so the
/// whole control set, with paint options on, stays visible at 720x480 and in
/// the compact sheet.
pub(crate) fn controls(
    ui: &mut egui::Ui,
    state: &mut GeneratorUi,
    hits: &mut Vec<(&'static str, egui::Rect)>,
) -> bool {
    let spacing_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 2.0;
    let clicked = generator_controls(ui, state, hits);
    ui.spacing_mut().item_spacing.y = spacing_y;
    clicked
}

/// Body of [`controls`], after the tighter row spacing is set.
fn generator_controls(
    ui: &mut egui::Ui,
    state: &mut GeneratorUi,
    hits: &mut Vec<(&'static str, egui::Rect)>,
) -> bool {
    ui.label(egui::RichText::new("Generator").strong());
    if cfg!(target_arch = "wasm32") {
        let note = format!(
            "Browser demo: {} low-poly kinds; more are only in the Release version.",
            BROWSER_KINDS.len()
        );
        ui.label(egui::RichText::new(note).small().weak());
    }
    let browser = cfg!(target_arch = "wasm32");
    let label_width = control_label_width(ui);
    let mut category = category_by_id(state.category)
        .filter(|category| category.kinds.contains(&state.kind))
        .unwrap_or_else(|| category_for_kind(state.kind).unwrap_or(&CATEGORIES[0]));
    let previous_category = category.id;
    let mut type_id = type_for_kind(state.kind);
    if !category.kinds.contains(&type_id) {
        type_id = type_options(category)[0];
    }
    ui.horizontal(|ui| {
        control_label(ui, label_width, "category");
        let response = hover_hint(
            egui::ComboBox::from_id_salt("generator_category")
                .width(190.0)
                .selected_text(category_menu_label_for(category, browser))
                .show_ui(ui, |ui| {
                    for option in CATEGORIES {
                        let label = category_menu_label_for(option, browser);
                        let hint = format!(
                            "Choose the {} group of shapes to generate.",
                            option.label.to_lowercase()
                        );
                        let response = menu_hint(
                            ui.selectable_value(&mut category, option, label.as_str()),
                            &hint,
                        );
                        hits.push((option.id, response.rect));
                    }
                })
                .response,
            "Choose the group of low-poly shapes to generate.",
        );
        hits.push(("Generator category", response.rect));
    });
    let category_changed = category.id != previous_category;
    let options = type_options(category);
    if category_changed || !options.contains(&type_id) {
        type_id = options[0];
    }
    let mut chosen_type = type_id;
    ui.horizontal(|ui| {
        control_label(ui, label_width, "type");
        let response = hover_hint(
            egui::ComboBox::from_id_salt("generator_kind")
                .width(190.0)
                .selected_text(type_menu_label_for(chosen_type, browser))
                .show_ui(ui, |ui| {
                    for &option in &options {
                        let label = type_menu_label_for(option, browser);
                        let hint = type_option_hint_for(option, browser);
                        let response = menu_hint(
                            ui.selectable_value(&mut chosen_type, option, label.as_str()),
                            &hint,
                        );
                        hits.push((option, response.rect));
                    }
                })
                .response,
            "Choose the type of shape to generate in this category.",
        );
        hits.push(("Generator type", response.rect));
    });
    let type_changed = chosen_type != type_id;
    type_id = chosen_type;
    let mut kind = if type_changed || category_changed || !category.kinds.contains(&state.kind) {
        first_kind_for_type(type_id)
    } else {
        state.kind
    };
    if let Some(subtypes) = subtypes_for_type(type_id) {
        ui.horizontal(|ui| {
            control_label(ui, label_width, "subtype");
            let selected = subtypes
                .iter()
                .find(|(_, subtype_kind)| *subtype_kind == kind)
                .unwrap_or(&subtypes[0]);
            let selected = subtype_menu_label_for(selected.0, selected.1, browser);
            let response = hover_hint(
                egui::ComboBox::from_id_salt("generator_subtype")
                    .width(190.0)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (label, subtype_kind) in subtypes {
                            let menu_label = subtype_menu_label_for(label, subtype_kind, browser);
                            let hint = kind_option_hint_for(subtype_kind, browser);
                            let response = menu_hint(
                                ui.selectable_value(&mut kind, *subtype_kind, menu_label.as_str()),
                                &hint,
                            );
                            hits.push((*subtype_kind, response.rect));
                        }
                    })
                    .response,
                "Choose the subtype of shape to generate under this type.",
            );
            hits.push(("Generator subtype", response.rect));
        });
    }
    state.category = category.id;
    state.kind = kind;
    if state.paint_kind != kind {
        state.sync_paint_kind();
    }
    ui.horizontal(|ui| {
        control_label(ui, label_width, "poly count");
        for (value, label, hit, hint) in [
            (
                PolyCount::Low,
                "Low",
                "Generator low poly",
                "Default game-ready budget. Same result as earlier SIMP versions.",
            ),
            (
                PolyCount::High,
                "High",
                "Generator high poly",
                "More sides and segments for close-ups and baking. Same seed and size keep the same overall shape.",
            ),
        ] {
            let response = hover_hint(ui.selectable_label(state.poly == value, label), hint);
            hits.push((hit, response.rect));
            if response.clicked() {
                state.poly = value;
            }
        }
    });
    let available = kind_available(kind);
    if !available {
        ui.label(
            egui::RichText::new(crate::release_only_status(&GeneratorUi::label(kind)))
                .small()
                .color(egui::Color32::from_rgb(255, 190, 100)),
        );
    }
    ui.horizontal(|ui| {
        control_label(ui, label_width, "seed");
        let response = hover_hint(
            ui.add_sized(
                [96.0, ui.spacing().interact_size.y],
                egui::DragValue::new(&mut state.seed).speed(1.0),
            ),
            "Number that picks the random variant. The same kind, seed and size always build the same shape.",
        );
        hits.push(("Generator seed", response.rect));
        let response = hover_hint(
            ui.button("Random"),
            "Pick a new random seed number. The seed stays visible so you can use it again. With Auto random seed on, the next Generate picks another seed.",
        );
        hits.push(("Random", response.rect));
        if response.clicked() {
            state.randomize_seed();
        }
    });
    ui.horizontal(|ui| {
        control_label(ui, label_width, "size");
        let response = hover_hint(
            ui.add(
                egui::DragValue::new(&mut state.size)
                    .range(0.05..=100.0)
                    .speed(0.05)
                    .fixed_decimals(2)
                    .suffix(" m"),
            ),
            "Overall size of the generated shape in metres. Size stays between 0.05 and 100 m.",
        );
        hits.push(("Generator size", response.rect));
    });
    ui.horizontal_wrapped(|ui| {
        let response = hover_hint(
            ui.checkbox(&mut state.auto_random_seed, "Auto random seed"),
            "Pick a new random seed before each Generate. Turn it off to repeat the visible seed.",
        );
        hits.push(("Auto random seed", response.rect));
        let response = hover_hint(
            ui.checkbox(&mut state.paint_enabled, "Paint colors"),
            "Paint the generated shape with its labelled colours. Turn this off to generate an unpainted shape.",
        );
        hits.push(("Generator paint", response.rect));
    });
    let spec = paint_spec(state.paint_kind);
    if state.paint_enabled {
        ui.horizontal(|ui| {
            control_label(ui, label_width, "mode");
            for (mode, label, hit, hint) in [
                (
                    PaintMode::Pixel,
                    "Pixel",
                    "Generator paint pixel",
                    "Paint the generator colours as pixels in a Base paint layer.",
                ),
                (
                    PaintMode::Vector,
                    "Vector",
                    "Generator paint vector",
                    "Paint the generator colours as editable vector shapes in a Base paint layer.",
                ),
            ] {
                let response =
                    hover_hint(ui.selectable_label(state.paint_mode == mode, label), hint);
                hits.push((hit, response.rect));
                if response.clicked() {
                    state.paint_mode = mode;
                }
            }
        });
        // Three labelled swatches share one row, with each label above its
        // swatch so long labels stay in their own column instead of crossing
        // into the swatch or the panel edge.
        ui.columns(3, |columns| {
            for (index, color) in spec.colors.iter().enumerate() {
                let ui = &mut columns[index];
                let column_width = ui.available_width();
                ui.label(egui::RichText::new(color.label).small());
                // Make the colour well fill its column so its click and hover
                // box match the painted swatch.
                ui.spacing_mut().interact_size.x = column_width;
                let hint = format!(
                    "Choose the {} colour for a generated {}. The recommended default is {}.",
                    color.label.to_lowercase(),
                    GeneratorUi::label(state.kind).to_lowercase(),
                    color_text(color.default_rgb)
                );
                let response = hover_hint(
                    ui.color_edit_button_srgb(&mut state.paint_colors[index]),
                    &hint,
                );
                hits.push((GENERATOR_COLOR_HITS[index], response.rect));
            }
        });
        if spec.patterns.len() > 1 {
            ui.horizontal(|ui| {
                control_label(ui, label_width, "pattern");
                let response = hover_hint(
                    egui::ComboBox::from_id_salt("generator_pattern")
                        .width(190.0)
                        .selected_text(state.paint_pattern.label())
                        .show_ui(ui, |ui| {
                            for &pattern in spec.patterns {
                                let hint = match pattern {
                                    GeneratorPattern::Solid => {
                                        "Paint the whole generated shape with the recipe's face colours."
                                            .to_string()
                                    }
                                    GeneratorPattern::Checker => {
                                        "Use checker cells with the secondary colour on the generated shape."
                                            .to_string()
                                    }
                                    _ => format!(
                                        "Use {} marks with the secondary and accent colours on the generated shape.",
                                        pattern.label().to_lowercase()
                                    ),
                                };
                                let response = menu_hint(
                                    ui.selectable_value(
                                        &mut state.paint_pattern,
                                        pattern,
                                        pattern.label(),
                                    ),
                                    &hint,
                                );
                                hits.push((pattern.name(), response.rect));
                            }
                        })
                        .response,
                    "Choose how the secondary and accent colours form a pattern on the generated shape.",
                );
                hits.push(("Generator pattern", response.rect));
            });
        }
    }
    ui.label(
        egui::RichText::new("Adds beside the current model; it does not replace it.")
            .small()
            .weak(),
    );
    let generate_hint = if !available {
        "This generator is only in the Release version. This is a browser demo. Generate shows a note and keeps the current model."
    } else if state.auto_random_seed {
        "Pick a new random seed, then add this generated shape beside the current model. The kind, size and new seed set the result. This is one undo step."
    } else {
        "Add this generated shape beside the current model. The kind, seed, size and poly count set the result. This is one undo step."
    };
    let response = hover_hint(ui.button("Generate"), generate_hint);
    hits.push(("Generate", response.rect));
    if response.clicked() {
        if state.auto_random_seed && available {
            state.randomize_seed();
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_offers_every_generator_kind() {
        assert_eq!(available_kinds(), KINDS);
        assert!(BROWSER_KINDS.iter().all(|kind| KINDS.contains(kind)));
        for kind in KINDS {
            assert!(kind_available(kind));
            assert_eq!(kind_menu_label_for(kind, false), GeneratorUi::label(kind));
            assert_eq!(type_menu_label_for(kind, false), GeneratorUi::label(kind));
            assert!(!GeneratorUi::kind_option_hint(kind).contains("Release version"));
            assert!(!type_option_hint_for(kind, false).contains("Release version"));
        }
        assert!(!kind_available("not_a_kind"));
        assert!(kind_available(GeneratorUi::default().kind()));
        let default = GeneratorUi::default();
        assert!(default.is_valid());
        assert!(category_by_id(default.category()).is_some());
    }

    #[test]
    fn every_kind_belongs_to_exactly_one_category() {
        let mut seen = Vec::new();
        for category in CATEGORIES {
            assert!(!category.kinds.is_empty(), "{} is empty", category.id);
            assert!(
                category_available_for(category, false),
                "desktop must offer {}",
                category.id
            );
            let options = type_options(category);
            assert!(!options.is_empty(), "{} has no types", category.id);
            for option in &options {
                assert!(
                    category.kinds.contains(option),
                    "{} type {option} is not in its category",
                    category.id
                );
                if let Some(subtypes) = subtypes_for_type(option) {
                    assert!(!subtypes.is_empty(), "{option} has no subtypes");
                    for (label, kind) in subtypes {
                        assert!(!label.is_empty(), "{option} has an empty subtype label");
                        assert!(
                            category.kinds.contains(kind),
                            "{} subtype {kind} is not in its category",
                            category.id
                        );
                        assert!(KINDS.contains(kind), "unknown subtype kind {kind}");
                        assert_eq!(type_for_kind(kind), *option);
                    }
                }
            }
            for &kind in category.kinds {
                assert!(KINDS.contains(&kind), "unknown kind {kind}");
                assert!(seen.iter().all(|other| *other != kind), "duplicate {kind}");
                seen.push(kind);
                assert_eq!(category_for_kind(kind).map(|c| c.id), Some(category.id));
                let owner = type_for_kind(kind);
                assert!(category.kinds.contains(&owner), "{kind} type is missing");
                assert!(options.contains(&owner), "{kind} type is not offered");
                if owner != kind {
                    let subtypes = subtypes_for_type(owner).expect("owner has subtypes");
                    assert!(
                        subtypes
                            .iter()
                            .any(|(_, subtype_kind)| *subtype_kind == kind),
                        "{kind} is not listed under {owner}"
                    );
                }
            }
        }
        assert_eq!(seen.len(), KINDS.len());
        for (type_id, subtypes) in SUBTYPES {
            assert!(KINDS.contains(type_id), "unknown subtype owner {type_id}");
            assert!(subtypes.iter().any(|(_, kind)| kind == type_id));
            assert_eq!(first_kind_for_type(type_id), subtypes[0].1);
        }
        assert_eq!(first_kind_for_type("bird"), "bird");
    }

    #[test]
    fn browser_notes_cover_grouped_types_and_subtypes() {
        assert_eq!(type_menu_label_for("biped", false), "Biped");
        assert!(type_option_hint_for("biped", false).contains("pick a subtype"));
        assert_eq!(
            type_menu_label_for("biped", true),
            "Biped (Release version only)"
        );
        assert!(type_option_hint_for("biped", true).ends_with(crate::RELEASE_ONLY_NOTE));
        assert_eq!(type_menu_label_for("bushy_tree", true), "Bushy Tree");
        assert_eq!(
            subtype_menu_label_for("Dog", "dog", true),
            "Dog (Release version only)"
        );
        assert_eq!(subtype_menu_label_for("Dog", "dog", false), "Dog");
    }

    #[test]
    fn new_categories_and_animal_subtypes_are_offered() {
        let labels: Vec<&str> = CATEGORIES.iter().map(|category| category.label).collect();
        for label in [
            "Platforms",
            "Rocks & minerals",
            "Tools",
            "Buildings",
            "Office",
            "Building interior",
            "Everyday items",
        ] {
            assert!(labels.contains(&label), "missing category {label}");
        }
        for category in CATEGORIES {
            if [
                "platforms",
                "rocks_minerals",
                "tools",
                "buildings",
                "office",
                "building_interior",
                "everyday_items",
            ]
            .contains(&category.id)
            {
                assert!(
                    category.kinds.len() >= 6,
                    "{} needs a good selection of options: {}",
                    category.id,
                    category.kinds.len()
                );
            }
        }
        let creatures = category_by_id("creatures").expect("creatures");
        let types = type_options(creatures);
        assert!(types.contains(&"biped") && types.contains(&"quadruped"));
        assert!(!types.contains(&"dog") && !types.contains(&"alien") && !types.contains(&"snake"));
        for (type_id, expected) in [
            (
                "biped",
                [
                    "biped",
                    "biped_man",
                    "biped_woman",
                    "biped_sasquatch",
                    "biped_alien",
                ]
                .as_slice(),
            ),
            (
                "quadruped",
                [
                    "quadruped",
                    "dog",
                    "cat",
                    "bear",
                    "fox",
                    "koala",
                    "capybara",
                    "snake",
                ]
                .as_slice(),
            ),
        ] {
            let subtypes = subtypes_for_type(type_id).expect("subtypes");
            let kinds: Vec<&str> = subtypes.iter().map(|(_, kind)| *kind).collect();
            assert_eq!(kinds, expected);
            assert_eq!(subtypes_for_type("bird"), None);
        }
    }

    #[test]
    fn random_seed_mixes_entropy_and_changes_the_seed() {
        assert_ne!(mix_seed(0), mix_seed(1));
        let mut state = GeneratorUi::default();
        assert_eq!(state.seed, 0);
        assert_eq!(state.poly, PolyCount::Low);
        assert_eq!(state.poly.name(), "low");
        assert!(!state.auto_random_seed);
        state.randomize_seed();
        let first = state.seed;
        assert_ne!(first, 0);
        state.randomize_seed();
        assert_ne!(state.seed, first);
    }

    #[test]
    fn browser_demo_keeps_missing_kinds_with_release_only_notes() {
        for kind in BROWSER_KINDS {
            assert!(kind_available_for(kind, true));
            assert!(!kind_option_hint_for(kind, true).contains("Release version"));
        }
        for kind in KINDS {
            if BROWSER_KINDS.contains(kind) {
                continue;
            }
            assert!(!kind_available_for(kind, true));
            assert!(kind_available_for(kind, false));
            assert_eq!(
                kind_menu_label_for(kind, true),
                format!("{} (Release version only)", GeneratorUi::label(kind))
            );
            assert!(
                kind_option_hint_for(kind, true).ends_with(crate::RELEASE_ONLY_NOTE),
                "missing browser note for {kind}"
            );
        }
    }
}
