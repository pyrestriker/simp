//! In-app file picker for Open, Save As, Import and reference images.
//!
//! The picker shows one folder at a time as an icon grid: folders, model files
//! and image thumbnails. A preview pane shows the selected image or file
//! details. It works the same in a window and in the headless tests.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui;

use crate::hints::hover_hint;

const MODAL_WIDTH: f32 = 640.0;
const GRID_WIDTH: f32 = 400.0;
const PREVIEW_WIDTH: f32 = 200.0;
const TILE_WIDTH: f32 = 88.0;
const TILE_HEIGHT: f32 = 102.0;
const ICON_SIZE: f32 = 56.0;
const THUMB_MAX: u32 = 128;
const PREVIEW_MAX: u32 = 480;
const THUMBS_PER_FRAME: usize = 4;
const GRID_GAP: f32 = 8.0;
const SEARCH_ID: &str = "simp-picker-search";
const NAME_ID: &str = "simp-picker-name";
const NEW_FOLDER_ID: &str = "simp-picker-new-folder";
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];
const ERROR_COLOR: egui::Color32 = egui::Color32::from_rgb(235, 100, 100);

/// What the picker is choosing a file for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Open,
    SaveAs,
    ImportGlb,
    ReferenceImage,
    ExportGlb,
    ExportObj,
    ExportCard,
    ExportVectorUvs,
}

impl Purpose {
    fn title(self) -> &'static str {
        match self {
            Purpose::Open => "Open .simp file",
            Purpose::SaveAs => "Save As",
            Purpose::ImportGlb => "Import GLB",
            Purpose::ReferenceImage => "Choose reference image",
            Purpose::ExportGlb => "Export GLB",
            Purpose::ExportObj => "Export OBJ",
            Purpose::ExportCard => "Export imposter card",
            Purpose::ExportVectorUvs => "Export Vector UVs",
        }
    }

    fn action(self) -> &'static str {
        match self {
            Purpose::Open => "Open",
            Purpose::SaveAs => "Save",
            Purpose::ImportGlb => "Import",
            Purpose::ReferenceImage => "Use image",
            Purpose::ExportGlb
            | Purpose::ExportObj
            | Purpose::ExportCard
            | Purpose::ExportVectorUvs => "Export",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Purpose::Open | Purpose::SaveAs => &["simp"],
            Purpose::ImportGlb | Purpose::ExportGlb => &["glb"],
            Purpose::ReferenceImage => IMAGE_EXTENSIONS,
            Purpose::ExportObj => &["obj"],
            // Card and Vector UVs exports pick a folder, so no files are shown.
            Purpose::ExportCard | Purpose::ExportVectorUvs => &[],
        }
    }

    fn is_folder_export(self) -> bool {
        matches!(self, Purpose::ExportCard | Purpose::ExportVectorUvs)
    }
}

/// What the picker asks the app to do after this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Cancelled,
    Chosen(PathBuf),
}

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

struct PickerImage {
    texture: egui::TextureHandle,
    width: u32,
    height: u32,
}

#[derive(Default)]
struct GridAction {
    select: Option<PathBuf>,
    enter: Option<PathBuf>,
    confirm: Option<PathBuf>,
}

/// One open file picker window.
pub struct Picker {
    purpose: Purpose,
    dir: PathBuf,
    name: String,
    /// True when a file tile filled `name`. A folder click clears only such a
    /// name, so typed and prefilled names survive folder navigation.
    name_from_tile: bool,
    entries: Vec<Entry>,
    /// All folders and matching files in `dir`, before the search filter.
    all_entries: Vec<Entry>,
    /// Type-to-search text. Only `entries` that match it are shown.
    query: String,
    error: Option<String>,
    selected: Option<PathBuf>,
    thumbs: HashMap<PathBuf, Option<PickerImage>>,
    preview: Option<(PathBuf, Result<PickerImage, String>)>,
    /// Name field for the inline New folder prompt.
    new_folder_name: Option<String>,
    focus_new_folder: bool,
    /// Give the selected tile focus and scroll it into view next frame.
    focus_grid: bool,
    scroll_selected: bool,
    /// Columns measured from the last painted grid row. Arrow Up/Down use
    /// this so the selection follows the real layout.
    grid_columns: usize,
}

impl Picker {
    /// Start in the remembered folder, or the folder of the current document,
    /// or the working folder.
    pub fn new(purpose: Purpose, current: Option<&Path>, remembered: Option<&Path>) -> Self {
        let dir = start_dir(current, remembered);
        let stem = current
            .and_then(Path::file_stem)
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| "model".to_string());
        let name = match purpose {
            Purpose::SaveAs => current
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "model.simp".to_string()),
            Purpose::Open | Purpose::ReferenceImage => String::new(),
            Purpose::ImportGlb | Purpose::ExportGlb => "model.glb".to_string(),
            Purpose::ExportObj => "model.obj".to_string(),
            Purpose::ExportCard => format!("{stem}-impostor"),
            Purpose::ExportVectorUvs => format!("{stem}-vector-uvs"),
        };
        let mut picker = Self {
            purpose,
            dir,
            name,
            name_from_tile: false,
            entries: Vec::new(),
            all_entries: Vec::new(),
            query: String::new(),
            error: None,
            selected: None,
            thumbs: HashMap::new(),
            preview: None,
            new_folder_name: None,
            focus_new_folder: false,
            focus_grid: false,
            scroll_selected: false,
            grid_columns: grid_columns(),
        };
        picker.refresh();
        if matches!(
            purpose,
            Purpose::SaveAs | Purpose::ImportGlb | Purpose::ExportGlb | Purpose::ExportObj
        ) && !picker.name.is_empty()
        {
            picker.selected = picker
                .entries
                .iter()
                .find(|entry| !entry.is_dir && entry.name == picker.name)
                .map(|entry| entry.path.clone());
        }
        picker
    }

    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    #[cfg(test)]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Show a file error inside the open picker.
    pub fn set_error(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    /// The names in the current folder, for tests.
    #[cfg(test)]
    pub fn names(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    /// The error shown in the picker, for tests.
    #[cfg(test)]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Read the current folder and keep folders plus files of the right type.
    pub fn refresh(&mut self) {
        self.entries.clear();
        self.all_entries.clear();
        self.selected = None;
        self.thumbs.clear();
        self.preview = None;
        match fs::read_dir(&self.dir) {
            Ok(read) => {
                for item in read.flatten() {
                    let path = item.path();
                    let Some(name) = path.file_name() else {
                        continue;
                    };
                    let name = name.to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    let is_dir = fs::metadata(&path)
                        .map(|meta| meta.is_dir())
                        .unwrap_or(false);
                    if !is_dir && !self.matches(&path) {
                        continue;
                    }
                    self.all_entries.push(Entry { name, path, is_dir });
                }
                self.all_entries.sort_by(|a, b| {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                        .then_with(|| a.name.cmp(&b.name))
                });
                self.error = None;
            }
            Err(error) => {
                self.error = Some(format!("cannot read {}: {error}", self.dir.display()));
            }
        }
        self.apply_filter();
    }

    /// Rebuild the shown entries from the search text. Clear a selection that
    /// no longer matches so the file name and preview stay in sync.
    fn apply_filter(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.entries = self
            .all_entries
            .iter()
            .filter(|entry| query.is_empty() || entry.name.to_lowercase().contains(&query))
            .cloned()
            .collect();
        if let Some(selected) = self.selected.clone()
            && !self.entries.iter().any(|entry| entry.path == selected)
        {
            self.selected = None;
            self.preview = None;
            if self.name_from_tile {
                self.name.clear();
                self.name_from_tile = false;
            }
        }
        self.focus_grid = false;
        self.scroll_selected = false;
    }

    fn matches(&self, path: &Path) -> bool {
        let wanted = self.purpose.extensions();
        !wanted.is_empty() && has_extension(path, wanted)
    }

    fn open_dir(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.query.clear();
        self.new_folder_name = None;
        self.focus_new_folder = false;
        self.refresh();
    }

    fn up(&mut self) {
        let Some(parent) = self.dir.parent() else {
            return;
        };
        let parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if parent.is_dir() {
            self.open_dir(parent.to_path_buf());
        }
    }

    fn home(&mut self) {
        // Windows uses USERPROFILE; Wine also sets HOME to a Unix path.
        let home = if cfg!(windows) {
            std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
        } else {
            std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
        }
        .map(PathBuf::from);
        match home {
            Some(home) if home.is_dir() => self.open_dir(home),
            _ => self.error = Some("home folder not found".to_string()),
        }
    }

    fn next_folder_name(&self) -> String {
        let base = "New folder";
        let mut index = 1usize;
        loop {
            let name = if index == 1 {
                base.to_string()
            } else {
                format!("{base} {index}")
            };
            if !self.dir.join(&name).exists() {
                return name;
            }
            index += 1;
        }
    }

    fn start_new_folder_prompt(&mut self) {
        self.new_folder_name = Some(self.next_folder_name());
        self.focus_new_folder = true;
        self.error = None;
    }

    fn cancel_new_folder_prompt(&mut self) {
        self.new_folder_name = None;
        self.focus_new_folder = false;
        self.error = None;
    }

    /// Keep the prompt open with an error and select the name next frame so
    /// the user can type a replacement right away.
    fn fail_new_folder(&mut self, message: String) {
        self.error = Some(message);
        self.focus_new_folder = true;
    }

    /// Create the folder named in the New folder prompt, show it in the
    /// current folder and select it. Invalid or duplicate names keep the
    /// prompt open with an error.
    fn create_new_folder(&mut self) {
        let Some(raw) = self.new_folder_name.clone() else {
            return;
        };
        let name = raw.trim();
        if name.is_empty() {
            self.fail_new_folder("type a folder name".to_string());
            return;
        }
        if name == "." || name == ".." {
            self.fail_new_folder(format!("{name} is not a valid folder name"));
            return;
        }
        if name.contains(['/', '\\']) {
            self.fail_new_folder("a folder name cannot contain / or \\".to_string());
            return;
        }
        let path = self.dir.join(name);
        match fs::create_dir(&path) {
            Ok(()) => {
                self.new_folder_name = None;
                self.focus_new_folder = false;
                self.query.clear();
                self.refresh();
                self.select_path(&path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                self.fail_new_folder(if path.is_dir() {
                    format!("folder already exists: {name}")
                } else {
                    format!("a file named {name} already exists")
                });
            }
            Err(error) => {
                self.fail_new_folder(format!("cannot create folder {}: {error}", path.display()));
            }
        }
    }

    /// Move the grid selection with an arrow key. Left and Right move through
    /// the sorted list; Up and Down stay in the same grid column when possible.
    fn navigate_grid(&mut self, key: egui::Key) -> bool {
        let len = self.entries.len();
        if len == 0 {
            return false;
        }
        let columns = self.grid_columns.max(1);
        let current = self.selected.as_ref().and_then(|selected| {
            self.entries
                .iter()
                .position(|entry| &entry.path == selected)
        });
        let next = match (current, key) {
            (None, egui::Key::ArrowRight | egui::Key::ArrowDown) => 0,
            (None, egui::Key::ArrowLeft | egui::Key::ArrowUp) => len - 1,
            (Some(index), egui::Key::ArrowLeft) => index.saturating_sub(1),
            (Some(index), egui::Key::ArrowRight) => (index + 1).min(len - 1),
            (Some(index), egui::Key::ArrowUp) => {
                if index >= columns {
                    index - columns
                } else {
                    index
                }
            }
            (Some(index), egui::Key::ArrowDown) => {
                if index / columns < (len - 1) / columns {
                    (index + columns).min(len - 1)
                } else {
                    index
                }
            }
            _ => return false,
        };
        let path = self.entries[next].path.clone();
        if current != Some(next) {
            self.select_path(&path);
        }
        self.focus_grid = true;
        self.scroll_selected = true;
        true
    }

    /// Arrow keys navigate the grid and typing filters it while no text field
    /// has focus. Backspace removes the last filter character. Up and Down in
    /// the Search field move the selection into the filtered grid; Left and
    /// Right stay in the field for the caret.
    fn grid_keys(&mut self, ctx: &egui::Context) {
        if self.new_folder_name.is_some() {
            return;
        }
        let search_focused = ctx.memory(|memory| memory.has_focus(egui::Id::unique(SEARCH_ID)));
        let name_focused = ctx.memory(|memory| memory.has_focus(egui::Id::unique(NAME_ID)));
        if name_focused {
            return;
        }
        let keys: &[egui::Key] = if search_focused {
            &[egui::Key::ArrowUp, egui::Key::ArrowDown]
        } else {
            &[
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
            ]
        };
        let mut navigation = None;
        let mut typed = String::new();
        let mut backspace = false;
        ctx.input(|input| {
            for &key in keys {
                if input.key_pressed(key) {
                    navigation = Some(key);
                    break;
                }
            }
            if !search_focused
                && !input.modifiers.ctrl
                && !input.modifiers.alt
                && !input.modifiers.command
            {
                for event in &input.events {
                    if let egui::Event::Text(text) = event {
                        typed.push_str(text);
                    }
                }
                if input.key_pressed(egui::Key::Backspace) && !self.query.is_empty() {
                    backspace = true;
                }
            }
        });
        if let Some(key) = navigation
            && self.navigate_grid(key)
        {
            // The picker owns arrow navigation in the grid. Clear egui's
            // directional focus move so it cannot jump to a nearby field.
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        if !typed.is_empty() {
            self.query.push_str(&typed);
            self.error = None;
            self.apply_filter();
        } else if backspace {
            self.query.pop();
            self.error = None;
            self.apply_filter();
        }
    }

    fn select_path(&mut self, path: &Path) {
        self.selected = Some(path.to_path_buf());
        if let Some(entry) = self.entries.iter().find(|entry| entry.path == path) {
            if entry.is_dir {
                // A name filled by a file tile belongs to that file, so clear
                // it when a folder takes the selection. Typed and prefilled
                // names stay, so folder navigation keeps them.
                if self.name_from_tile {
                    self.name.clear();
                }
                self.name_from_tile = false;
            } else {
                self.name = entry.name.clone();
                self.name_from_tile = true;
            }
        }
        self.error = None;
    }

    fn ensure_preview(&mut self, ctx: &egui::Context) {
        let Some(path) = self.selected.clone() else {
            self.preview = None;
            return;
        };
        let is_image = self
            .entries
            .iter()
            .any(|entry| entry.path == path && !entry.is_dir && is_image_path(&entry.path));
        if !is_image {
            self.preview = None;
            return;
        }
        let stale = match &self.preview {
            Some((cached, _)) => cached != &path,
            None => true,
        };
        if stale {
            let image = load_picker_image(ctx, &path, PREVIEW_MAX);
            self.preview = Some((path, image));
        }
    }

    /// The path from the current folder and file name. Save As adds `.simp`
    /// when the name does not have it.
    pub fn resolve(&self) -> Result<PathBuf, String> {
        let raw = self.name.trim();
        if raw.is_empty() {
            return Err("type or pick a file name".to_string());
        }
        let mut path = if Path::new(raw).is_absolute() {
            PathBuf::from(raw)
        } else {
            self.dir.join(raw)
        };
        let extension = match self.purpose {
            Purpose::SaveAs => Some("simp"),
            Purpose::ExportGlb => Some("glb"),
            Purpose::ExportObj => Some("obj"),
            _ => None,
        };
        if let Some(extension) = extension
            && !has_extension(&path, &[extension])
        {
            let mut name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            name.push('.');
            name.push_str(extension);
            path.set_file_name(name);
        }
        Ok(path)
    }

    /// Check the current name and turn it into a chosen path.
    pub fn confirm(&mut self) -> Outcome {
        let path = match self.resolve() {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(error);
                return Outcome::None;
            }
        };
        if !self.purpose.is_folder_export() && path.is_dir() {
            self.error = Some(format!("{} is a folder", path.display()));
            return Outcome::None;
        }
        match self.purpose {
            Purpose::Open | Purpose::ImportGlb | Purpose::ReferenceImage => {
                if !path.exists() {
                    self.error = Some(format!("file not found: {}", path.display()));
                    return Outcome::None;
                }
                let wanted = self.purpose.extensions();
                if !has_extension(&path, wanted) {
                    let list = wanted
                        .iter()
                        .map(|ext| format!(".{ext}"))
                        .collect::<Vec<_>>()
                        .join(" or ");
                    self.error = Some(format!("pick a {list} file"));
                    return Outcome::None;
                }
            }
            Purpose::SaveAs
            | Purpose::ExportGlb
            | Purpose::ExportObj
            | Purpose::ExportCard
            | Purpose::ExportVectorUvs => {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                    && !parent.is_dir()
                {
                    self.error = Some(format!("folder not found: {}", parent.display()));
                    return Outcome::None;
                }
                if self.purpose.is_folder_export() {
                    if path.exists() && !path.is_dir() {
                        self.error = Some(format!("{} is a file", path.display()));
                        return Outcome::None;
                    }
                    if path.is_dir()
                        && fs::read_dir(&path)
                            .map(|mut entries| entries.next().is_some())
                            .unwrap_or(false)
                    {
                        self.error = Some(format!(
                            "folder already exists and is not empty: {}",
                            path.display()
                        ));
                        return Outcome::None;
                    }
                }
            }
        }
        Outcome::Chosen(path)
    }

    /// Draw the picker body inside its window.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Outcome {
        let ctx = ui.ctx().clone();
        // The New folder field only keeps focus while its prompt is open.
        if self.new_folder_name.is_none() {
            ui.memory_mut(|memory| {
                memory.surrender_focus(egui::Id::unique(NEW_FOLDER_ID));
            });
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.new_folder_name.is_some() {
                self.cancel_new_folder_prompt();
                return Outcome::None;
            }
            if !self.query.is_empty() {
                self.query.clear();
                self.apply_filter();
                self.error = None;
                return Outcome::None;
            }
            return Outcome::Cancelled;
        }
        self.grid_keys(&ctx);
        let mut outcome = Outcome::None;
        let grid_height = (ctx.content_rect().height() - 300.0).clamp(140.0, 320.0);

        ui.set_width(MODAL_WIDTH);
        ui.heading(self.purpose.title());
        ui.separator();
        ui.horizontal(|ui| {
            if hover_hint(ui.button("Up"), "Go up one folder.").clicked() {
                self.up();
            }
            if hover_hint(ui.button("Home"), "Go to your home folder.").clicked() {
                self.home();
            }
            if hover_hint(ui.button("Refresh"), "Read this folder again.").clicked() {
                self.refresh();
            }
            if hover_hint(
                ui.button("New folder"),
                "Type a name and create a new folder in this folder.",
            )
            .clicked()
            {
                self.start_new_folder_prompt();
            }
            let path = self.dir.display().to_string();
            let response =
                ui.add(egui::Label::new(egui::RichText::new(&path).monospace()).truncate());
            let _ = hover_hint(response, &format!("Current folder.\n{path}"));
        });

        let mut create_folder = false;
        let mut cancel_folder = false;
        let mut folder_name_changed = false;
        if let Some(name) = self.new_folder_name.as_mut() {
            let focus = std::mem::take(&mut self.focus_new_folder);
            ui.horizontal(|ui| {
                ui.label("Folder name");
                let output = egui::TextEdit::singleline(name)
                    .id(egui::Id::unique(NEW_FOLDER_ID))
                    .desired_width(MODAL_WIDTH - 240.0)
                    .hint_text("New folder")
                    .show(ui);
                let response = output.response.response;
                if focus {
                    // Focus the field and select the whole default (or failed)
                    // name so typing replaces it.
                    response.request_focus();
                    let mut state = output.state;
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(name.chars().count()),
                        )));
                    state.store(ui.ctx(), response.id);
                }
                let response = hover_hint(response, "Type a name for the new folder.");
                if response.changed() {
                    folder_name_changed = true;
                }
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    create_folder = true;
                }
                if hover_hint(
                    ui.button("Create"),
                    "Create this folder here and select it.",
                )
                .clicked()
                {
                    create_folder = true;
                }
                if hover_hint(ui.button("Cancel"), "Do not create a folder.").clicked() {
                    cancel_folder = true;
                }
            });
        }
        if folder_name_changed {
            self.error = None;
        }
        if create_folder {
            self.create_new_folder();
        } else if cancel_folder {
            self.cancel_new_folder_prompt();
        }

        ui.horizontal(|ui| {
            ui.label("Search");
            let response = hover_hint(
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .id(egui::Id::unique(SEARCH_ID))
                        .desired_width(MODAL_WIDTH - 100.0)
                        .hint_text("Type to filter this folder"),
                ),
                "Type to show only folders and files whose names contain this text.",
            );
            if response.changed() {
                self.error = None;
                self.apply_filter();
            }
        });
        ui.separator();

        let mut entered = false;
        ui.horizontal_top(|ui| {
            let action = {
                ui.vertical(|ui| {
                    ui.set_width(GRID_WIDTH);
                    self.grid_ui(ui, grid_height, &ctx)
                })
                .inner
            };
            if let Some(dir) = action.enter {
                self.open_dir(dir);
                entered = true;
            } else {
                if let Some(path) = action.select {
                    self.select_path(&path);
                }
                if let Some(path) = action.confirm {
                    self.name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_default();
                    outcome = self.confirm();
                }
            }
            if !entered {
                let (divider, _) =
                    ui.allocate_exact_size(egui::vec2(9.0, grid_height), egui::Sense::hover());
                let painter = ui.painter_at(divider);
                let x = divider.center().x;
                let color = ui.visuals().widgets.noninteractive.bg_stroke.color;
                painter.line_segment(
                    [
                        egui::pos2(x, divider.top()),
                        egui::pos2(x, divider.bottom()),
                    ],
                    egui::Stroke::new(1.0, color),
                );
                ui.vertical(|ui| {
                    ui.set_width(PREVIEW_WIDTH);
                    self.preview_ui(ui, grid_height);
                });
            }
        });
        if entered {
            return Outcome::None;
        }
        if outcome != Outcome::None {
            return outcome;
        }

        ui.separator();
        ui.horizontal(|ui| {
            let is_folder = self.purpose.is_folder_export();
            ui.label(if is_folder {
                "Folder name"
            } else {
                "File name"
            });
            let hint = match self.purpose {
                Purpose::Open | Purpose::SaveAs => "model.simp",
                Purpose::ImportGlb | Purpose::ExportGlb => "model.glb",
                Purpose::ExportObj => "model.obj",
                Purpose::ReferenceImage => "front.png",
                Purpose::ExportCard => "model-impostor",
                Purpose::ExportVectorUvs => "model-vector-uvs",
            };
            let name_hint = if is_folder {
                "Type a folder name for the exported files, or pick a folder above."
            } else {
                "Type a file name, or click an icon."
            };
            let response = hover_hint(
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .id(egui::Id::unique(NAME_ID))
                        .desired_width(MODAL_WIDTH - 120.0)
                        .hint_text(hint),
                ),
                name_hint,
            );
            if response.changed() {
                self.error = None;
                self.selected = None;
                self.preview = None;
                self.name_from_tile = false;
            }
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                outcome = self.confirm();
            }
        });
        if self.purpose == Purpose::SaveAs
            && let Ok(path) = self.resolve()
            && path.exists()
        {
            ui.label(format!(
                "{} exists and will be replaced; its previous version is kept as .bak.",
                path.display()
            ));
        }
        if let Some(error) = &self.error {
            ui.colored_label(ERROR_COLOR, error);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let action_hint = match self.purpose {
                Purpose::Open => "Open the chosen .simp file.",
                Purpose::SaveAs => {
                    "Save with this name. If the file already exists, its old copy is kept as a .bak file."
                }
                Purpose::ImportGlb => "Replace the current model with this .glb file.",
                Purpose::ReferenceImage => "Use this image as a reference sheet.",
                Purpose::ExportGlb => "Export the model, hair and paint to this .glb file.",
                Purpose::ExportObj => "Export the model and hair to this .obj file with an .mtl file.",
                Purpose::ExportCard => "Export the imposter card files into this folder.",
                Purpose::ExportVectorUvs => {
                    "Export uv.svg, layer SVGs, vector.json and preview.png into this folder."
                }
            };
            if hover_hint(ui.button(self.purpose.action()), action_hint).clicked() {
                outcome = self.confirm();
            }
            if hover_hint(
                ui.button("Cancel"),
                "Close this dialog without opening, saving or importing anything.",
            )
            .clicked()
            {
                outcome = Outcome::Cancelled;
            }
        });
        outcome
    }

    fn grid_ui(&mut self, ui: &mut egui::Ui, height: f32, ctx: &egui::Context) -> GridAction {
        let mut action = GridAction::default();
        let mut first_row_y: Option<f32> = None;
        let mut first_row_count = 0usize;
        let mut saw_second_row = false;
        egui::ScrollArea::vertical()
            .id_salt("picker_grid")
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(GRID_GAP, GRID_GAP);
                let focus_selected = std::mem::take(&mut self.focus_grid);
                let scroll_selected = std::mem::take(&mut self.scroll_selected);
                if self.entries.is_empty() {
                    ui.add_space(10.0);
                    ui.label("No folders or matching files.");
                    return;
                }
                let mut decoded_this_frame = 0usize;
                ui.horizontal_wrapped(|ui| {
                    for index in 0..self.entries.len() {
                        let entry = self.entries[index].clone();
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(TILE_WIDTH, TILE_HEIGHT),
                            egui::Sense::click(),
                        );
                        if !saw_second_row {
                            match first_row_y {
                                None => {
                                    first_row_y = Some(rect.top());
                                    first_row_count = 1;
                                }
                                Some(y) if (rect.top() - y).abs() < 0.5 => first_row_count += 1,
                                Some(_) => saw_second_row = true,
                            }
                        }
                        let selected = self.selected.as_deref() == Some(entry.path.as_path());
                        if selected && scroll_selected {
                            response.scroll_to_me(Some(egui::Align::Center));
                        }
                        if selected && focus_selected {
                            response.request_focus();
                        }
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        if !entry.is_dir
                            && is_image_path(&entry.path)
                            && !self.thumbs.contains_key(&entry.path)
                            && decoded_this_frame < THUMBS_PER_FRAME
                        {
                            let thumb = load_picker_image(ctx, &entry.path, THUMB_MAX).ok();
                            self.thumbs.insert(entry.path.clone(), thumb);
                            decoded_this_frame += 1;
                        }
                        let visuals = ui.visuals().clone();
                        let painter = ui.painter_at(rect);
                        if selected {
                            painter.rect_filled(rect, 6.0, visuals.selection.bg_fill);
                        } else if response.hovered() {
                            painter.rect_filled(rect, 6.0, visuals.widgets.hovered.weak_bg_fill);
                        }
                        if response.has_focus() {
                            painter.rect_stroke(
                                rect,
                                6.0,
                                visuals.selection.stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.center().x, rect.top() + 8.0 + ICON_SIZE / 2.0),
                            egui::Vec2::splat(ICON_SIZE),
                        );
                        painter.rect_filled(icon_rect.expand(4.0), 6.0, visuals.faint_bg_color);
                        if entry.is_dir {
                            paint_folder_icon(&painter, icon_rect);
                        } else if let Some(Some(image)) = self.thumbs.get(&entry.path) {
                            paint_image_fit(
                                &painter,
                                icon_rect,
                                image,
                                visuals.weak_text_color(),
                            );
                        } else {
                            let (label, accent) = file_icon_style(&entry.path);
                            paint_file_icon(&painter, icon_rect, label, accent);
                        }
                        let text_color = if selected {
                            egui::Color32::WHITE
                        } else {
                            visuals.text_color()
                        };
                        let mut job = egui::text::LayoutJob::simple(
                            entry.name.clone(),
                            egui::FontId::proportional(11.0),
                            text_color,
                            TILE_WIDTH - 8.0,
                        );
                        job.wrap.max_rows = 2;
                        job.wrap.break_anywhere = true;
                        let galley = painter.layout_job(job);
                        let text_pos = egui::pos2(
                            rect.center().x - galley.size().x / 2.0,
                            rect.top() + 8.0 + ICON_SIZE + 8.0,
                        );
                        painter
                            .with_clip_rect(rect.shrink(1.0))
                            .galley(text_pos, galley, text_color);
                        let hint = if entry.is_dir {
                            format!(
                                "Open this folder. Click to select it, or double-click (or press Enter) to go inside.\n{}",
                                entry.path.display()
                            )
                        } else if self.purpose == Purpose::SaveAs {
                            format!("Use this file name.\n{}", entry.path.display())
                        } else {
                            format!(
                                "Select this file. Double-click to confirm it.\n{}",
                                entry.path.display()
                            )
                        };
                        let response = hover_hint(response, &hint);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                true,
                                selected,
                                entry.name.as_str(),
                            )
                        });
                        let pointer_clicked = response.clicked_by(egui::PointerButton::Primary);
                        let keyboard_clicked = response.clicked() && !pointer_clicked;
                        if response.double_clicked() {
                            if entry.is_dir {
                                action.enter = Some(entry.path.clone());
                            } else {
                                action.select = Some(entry.path.clone());
                                if self.purpose != Purpose::SaveAs {
                                    action.confirm = Some(entry.path.clone());
                                }
                            }
                        } else if response.clicked() {
                            action.select = Some(entry.path.clone());
                            if keyboard_clicked {
                                if entry.is_dir {
                                    action.enter = Some(entry.path.clone());
                                } else if self.purpose != Purpose::SaveAs {
                                    action.confirm = Some(entry.path.clone());
                                }
                            }
                        }
                    }
                });
            });
        if saw_second_row {
            self.grid_columns = first_row_count.max(1);
        }
        action
    }

    fn preview_ui(&mut self, ui: &mut egui::Ui, grid_height: f32) {
        let ctx = ui.ctx().clone();
        self.ensure_preview(&ctx);
        let visuals = ui.visuals().clone();
        ui.label(egui::RichText::new("Preview").strong());
        ui.separator();
        let area_height = (grid_height - 92.0).clamp(70.0, 220.0);
        let selected = self
            .selected
            .as_ref()
            .and_then(|path| self.entries.iter().find(|entry| &entry.path == path));
        let (rect, _) = ui.allocate_exact_size(
            egui::Vec2::new(PREVIEW_WIDTH, area_height),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, visuals.extreme_bg_color);
        painter.rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        let content = rect.shrink(8.0);
        let Some(entry) = selected else {
            paint_placeholder_icon(&painter, content, visuals.weak_text_color());
            ui.add_space(4.0);
            ui.add(egui::Label::new("Select a file or folder to see its preview.").wrap());
            if self.purpose == Purpose::SaveAs {
                let name = self.name.trim();
                if !name.is_empty() {
                    ui.add(
                        egui::Label::new(egui::RichText::new(format!("Save as: {name}")).small())
                            .truncate(),
                    );
                }
            }
            return;
        };
        let mut dims: Option<(u32, u32)> = None;
        let mut preview_error = false;
        if entry.is_dir {
            paint_folder_icon(
                &painter,
                egui::Rect::from_center_size(
                    rect.center(),
                    egui::Vec2::splat((area_height * 0.45).clamp(26.0, 56.0)),
                ),
            );
        } else if is_image_path(&entry.path) {
            let mut drawn = false;
            if let Some((path, result)) = &self.preview
                && path == &entry.path
            {
                match result {
                    Ok(image) => {
                        paint_image_fit(&painter, content, image, visuals.weak_text_color());
                        dims = Some((image.width, image.height));
                        drawn = true;
                    }
                    Err(_) => {
                        preview_error = true;
                        drawn = true;
                    }
                }
            }
            if preview_error {
                let (label, accent) = file_icon_style(&entry.path);
                paint_file_icon(
                    &painter,
                    egui::Rect::from_center_size(
                        rect.center(),
                        egui::Vec2::splat((area_height * 0.5).clamp(30.0, 60.0)),
                    ),
                    label,
                    accent,
                );
            } else if !drawn {
                paint_placeholder_icon(&painter, content, visuals.weak_text_color());
            }
        } else {
            let (label, accent) = file_icon_style(&entry.path);
            paint_file_icon(
                &painter,
                egui::Rect::from_center_size(
                    rect.center(),
                    egui::Vec2::splat((area_height * 0.55).clamp(32.0, 64.0)),
                ),
                label,
                accent,
            );
        }
        ui.add_space(4.0);
        ui.add(egui::Label::new(egui::RichText::new(&entry.name).strong()).truncate());
        if entry.is_dir {
            ui.label("Folder");
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Double-click the icon to open this folder, or press Enter.",
                    )
                    .small(),
                )
                .wrap(),
            );
        } else if is_image_path(&entry.path) {
            if let Some((width, height)) = dims {
                let size = fs::metadata(&entry.path)
                    .map(|meta| format_file_size(meta.len()))
                    .unwrap_or_default();
                ui.label(format!("Image · {width} × {height} pixels"));
                if !size.is_empty() {
                    ui.label(size);
                }
            } else if preview_error {
                ui.colored_label(ERROR_COLOR, "Cannot preview this image.");
            } else {
                ui.label("Image");
            }
        } else {
            ui.label(file_kind(&entry.path));
            if let Ok(meta) = fs::metadata(&entry.path) {
                ui.label(format_file_size(meta.len()));
            }
        }
        ui.add(
            egui::Label::new(egui::RichText::new(entry.path.display().to_string()).small())
                .truncate(),
        );
    }
}

fn has_extension(path: &Path, wanted: &[&str]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| wanted.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)))
}

fn is_image_path(path: &Path) -> bool {
    has_extension(path, IMAGE_EXTENSIONS)
}

fn file_kind(path: &Path) -> &'static str {
    if has_extension(path, &["simp"]) {
        "SIMP model"
    } else if has_extension(path, &["glb"]) {
        "GLB model"
    } else {
        "File"
    }
}

fn file_icon_style(path: &Path) -> (&'static str, egui::Color32) {
    if has_extension(path, &["simp"]) {
        ("SIMP", egui::Color32::from_rgb(64, 112, 190))
    } else if has_extension(path, &["glb"]) {
        ("GLB", egui::Color32::from_rgb(70, 140, 95))
    } else if is_image_path(path) {
        ("IMG", egui::Color32::from_rgb(90, 135, 105))
    } else {
        ("FILE", egui::Color32::from_rgb(110, 115, 125))
    }
}

fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn load_picker_image(ctx: &egui::Context, path: &Path, max: u32) -> Result<PickerImage, String> {
    let decoded = crate::image_file::decode_image(path)?;
    let width = decoded.width();
    let height = decoded.height();
    if width == 0 || height == 0 {
        return Err(format!("{} has no pixels", path.display()));
    }
    let scaled = if width > max || height > max {
        decoded.thumbnail(max, max)
    } else {
        decoded
    };
    let rgba = scaled.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [scaled.width() as usize, scaled.height() as usize],
        rgba.as_raw(),
    );
    let texture = ctx.load_texture(
        format!("picker image {} @ {max}", path.display()),
        color,
        egui::TextureOptions::LINEAR,
    );
    Ok(PickerImage {
        texture,
        width,
        height,
    })
}

fn paint_folder_icon(painter: &egui::Painter, rect: egui::Rect) {
    let w = rect.width();
    let h = rect.height();
    let fill = egui::Color32::from_rgb(216, 168, 82);
    let stroke = egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 88, 35));
    let tab = egui::Rect::from_min_max(
        egui::pos2(rect.left() + w * 0.10, rect.top() + h * 0.20),
        egui::pos2(rect.left() + w * 0.46, rect.top() + h * 0.36),
    );
    painter.rect_filled(tab, 3.0, fill);
    let body = egui::Rect::from_min_max(
        egui::pos2(rect.left() + w * 0.06, rect.top() + h * 0.32),
        egui::pos2(rect.right() - w * 0.04, rect.bottom() - h * 0.08),
    );
    painter.rect_filled(body, 4.0, fill);
    painter.rect_stroke(body, 4.0, stroke, egui::StrokeKind::Inside);
    let highlight = egui::Rect::from_min_max(
        egui::pos2(body.left() + w * 0.08, body.top() + h * 0.10),
        egui::pos2(body.right() - w * 0.08, body.top() + h * 0.16),
    );
    painter.rect_filled(highlight, 2.0, egui::Color32::from_rgb(236, 198, 118));
}

fn paint_file_icon(painter: &egui::Painter, rect: egui::Rect, label: &str, accent: egui::Color32) {
    let w = rect.width();
    let h = rect.height();
    let page = egui::Rect::from_min_max(
        egui::pos2(rect.left() + w * 0.22, rect.top() + h * 0.06),
        egui::pos2(rect.right() - w * 0.22, rect.bottom() - h * 0.06),
    );
    let fill = egui::Color32::from_rgb(226, 230, 238);
    let stroke = egui::Stroke::new(1.5, egui::Color32::from_rgb(95, 105, 122));
    painter.rect_filled(page, 3.0, fill);
    painter.rect_stroke(page, 3.0, stroke, egui::StrokeKind::Inside);
    let fold = w * 0.20;
    let corner = vec![
        egui::pos2(page.right() - fold, page.top()),
        egui::pos2(page.right(), page.top() + fold),
        egui::pos2(page.right() - fold, page.top() + fold),
    ];
    painter.add(egui::Shape::convex_polygon(
        corner,
        egui::Color32::from_rgb(180, 189, 204),
        stroke,
    ));
    let badge = egui::Rect::from_center_size(
        egui::pos2(page.center().x, page.center().y + h * 0.16),
        egui::vec2(page.width() * 0.84, h * 0.24),
    );
    painter.rect_filled(badge, 3.0, accent);
    painter.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(9.0),
        egui::Color32::WHITE,
    );
}

fn paint_image_fit(
    painter: &egui::Painter,
    rect: egui::Rect,
    image: &PickerImage,
    frame_color: egui::Color32,
) {
    let ratio = image.width as f32 / image.height.max(1) as f32;
    let target = rect.size();
    let size = if ratio >= target.x / target.y {
        egui::Vec2::new(target.x, target.x / ratio)
    } else {
        egui::Vec2::new(target.y * ratio, target.y)
    };
    let dest = egui::Rect::from_center_size(rect.center(), size);
    painter.image(
        image.texture.id(),
        dest,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    painter.rect_stroke(
        dest,
        1.0,
        egui::Stroke::new(1.0, frame_color),
        egui::StrokeKind::Outside,
    );
}

fn paint_placeholder_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let side = rect.width().min(rect.height());
    let frame = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side * 0.62));
    painter.rect_stroke(
        frame,
        4.0,
        egui::Stroke::new(1.5, color),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(
        egui::pos2(
            frame.left() + frame.width() * 0.30,
            frame.top() + frame.height() * 0.30,
        ),
        frame.width().min(frame.height()) * 0.08,
        color,
    );
    let mountain = [
        egui::pos2(
            frame.left() + frame.width() * 0.12,
            frame.bottom() - frame.height() * 0.12,
        ),
        egui::pos2(
            frame.left() + frame.width() * 0.42,
            frame.top() + frame.height() * 0.55,
        ),
        egui::pos2(
            frame.left() + frame.width() * 0.62,
            frame.bottom() - frame.height() * 0.28,
        ),
        egui::pos2(
            frame.left() + frame.width() * 0.78,
            frame.top() + frame.height() * 0.48,
        ),
        egui::pos2(
            frame.right() - frame.width() * 0.10,
            frame.bottom() - frame.height() * 0.12,
        ),
    ];
    painter.add(egui::Shape::line(
        mountain.to_vec(),
        egui::Stroke::new(1.2, color),
    ));
}

/// The number of tiles that fit on one grid row.
fn grid_columns() -> usize {
    (((GRID_WIDTH + GRID_GAP) / (TILE_WIDTH + GRID_GAP)).floor() as usize).max(1)
}

fn start_dir(current: Option<&Path>, remembered: Option<&Path>) -> PathBuf {
    if let Some(dir) = remembered.filter(|dir| dir.is_dir()) {
        return dir.to_path_buf();
    }
    if let Some(parent) = current.and_then(Path::parent)
        && !parent.as_os_str().is_empty()
        && parent.is_dir()
    {
        return parent.to_path_buf();
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("simp-picker-{}-{}-{id}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write_png(path: &Path, width: u32, height: u32, rgba: [u8; 4]) {
        let file = fs::File::create(path).expect("png file");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels: Vec<u8> = (0..width * height).flat_map(|_| rgba).collect();
        encoder
            .write_header()
            .expect("header")
            .write_image_data(&pixels)
            .expect("pixels");
    }

    fn bare(purpose: Purpose, dir: &Path) -> Picker {
        let mut picker = Picker {
            purpose,
            dir: dir.to_path_buf(),
            name: String::new(),
            name_from_tile: false,
            entries: Vec::new(),
            all_entries: Vec::new(),
            query: String::new(),
            error: None,
            selected: None,
            thumbs: HashMap::new(),
            preview: None,
            new_folder_name: None,
            focus_new_folder: false,
            focus_grid: false,
            scroll_selected: false,
            grid_columns: grid_columns(),
        };
        picker.refresh();
        picker
    }

    #[test]
    fn the_grid_shows_folders_first_and_only_the_matching_files() {
        let dir = temp_dir("list");
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("b.simp"), "b").unwrap();
        fs::write(dir.join("a.simp"), "a").unwrap();
        fs::write(dir.join("note.txt"), "x").unwrap();
        fs::write(dir.join("ball.glb"), "g").unwrap();
        fs::write(dir.join("front.png"), "p").unwrap();
        fs::write(dir.join("side.jpg"), "j").unwrap();
        fs::write(dir.join(".hidden.simp"), "h").unwrap();

        let open = bare(Purpose::Open, &dir);
        assert_eq!(open.names(), vec!["sub", "a.simp", "b.simp"]);
        let save = bare(Purpose::SaveAs, &dir);
        assert_eq!(save.names(), vec!["sub", "a.simp", "b.simp"]);
        let import = bare(Purpose::ImportGlb, &dir);
        assert_eq!(import.names(), vec!["sub", "ball.glb"]);
        let reference = bare(Purpose::ReferenceImage, &dir);
        assert_eq!(reference.names(), vec!["sub", "front.png", "side.jpg"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_picker_accepts_png_and_jpeg_and_keeps_the_picker_on_a_wrong_file() {
        let dir = temp_dir("images");
        fs::write(dir.join("front.png"), "p").unwrap();
        fs::write(dir.join("side.JPEG"), "j").unwrap();
        fs::write(dir.join("model.simp"), "s").unwrap();
        let mut picker = bare(Purpose::ReferenceImage, &dir);
        assert_eq!(picker.names(), vec!["front.png", "side.JPEG"]);
        picker.name = "front.png".to_string();
        assert_eq!(picker.confirm(), Outcome::Chosen(dir.join("front.png")));
        picker.name = "side.JPEG".to_string();
        assert_eq!(picker.confirm(), Outcome::Chosen(dir.join("side.JPEG")));
        picker.name = "model.simp".to_string();
        assert_eq!(picker.confirm(), Outcome::None);
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains(".png")),
            "{:?}",
            picker.error
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_as_adds_the_simp_extension_only_when_it_is_missing() {
        let dir = temp_dir("resolve");
        let mut picker = bare(Purpose::SaveAs, &dir);
        picker.name = "chair".to_string();
        assert_eq!(picker.resolve().unwrap(), dir.join("chair.simp"));
        picker.name = "chair.simp".to_string();
        assert_eq!(picker.resolve().unwrap(), dir.join("chair.simp"));
        picker.name = "chair.SIMP".to_string();
        assert_eq!(picker.resolve().unwrap(), dir.join("chair.SIMP"));
        picker.name = "  ".to_string();
        assert!(picker.resolve().is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_reports_a_missing_file_in_the_picker() {
        let dir = temp_dir("missing");
        let mut picker = bare(Purpose::Open, &dir);
        picker.name = "nope.simp".to_string();
        assert_eq!(picker.confirm(), Outcome::None);
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|e| e.contains("not found")),
            "{:?}",
            picker.error
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn up_moves_to_the_parent_folder() {
        let dir = temp_dir("up");
        let sub = dir.join("sub");
        fs::create_dir(&sub).unwrap();
        let mut picker = bare(Purpose::Open, &sub);
        picker.up();
        assert_eq!(picker.dir, dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_starts_in_the_document_folder_with_its_name_for_save_as() {
        let dir = temp_dir("start");
        let file = dir.join("chair.simp");
        fs::write(&file, "x").unwrap();
        let picker = Picker::new(Purpose::SaveAs, Some(&file), None);
        assert_eq!(picker.dir, dir);
        assert_eq!(picker.name, "chair.simp");
        assert_eq!(picker.selected.as_deref(), Some(file.as_path()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_uses_the_remembered_folder_when_it_exists() {
        let dir = temp_dir("remember-start");
        let remembered = dir.join("remembered");
        let current = dir.join("current");
        fs::create_dir(&remembered).unwrap();
        fs::create_dir(&current).unwrap();
        let file = current.join("doc.simp");
        fs::write(&file, "x").unwrap();
        let picker = Picker::new(Purpose::Open, Some(&file), Some(&remembered));
        assert_eq!(picker.dir, remembered, "the remembered folder wins");
        let missing = dir.join("missing");
        let picker = Picker::new(Purpose::Open, Some(&file), Some(&missing));
        assert_eq!(
            picker.dir, current,
            "a missing remembered folder falls back"
        );
        let picker = Picker::new(Purpose::Open, Some(&file), None);
        assert_eq!(
            picker.dir, current,
            "no remembered folder uses the document"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    fn collect_text(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                let rect = egui::Rect::from_min_size(text.pos, text.galley.rect.size());
                out.push((text.galley.text().to_string(), rect));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_text(shape, out);
                }
            }
            _ => {}
        }
    }

    fn collect_textures(shape: &egui::Shape, out: &mut Vec<egui::TextureId>) {
        match shape {
            egui::Shape::Mesh(mesh) => out.push(mesh.texture_id),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_textures(shape, out);
                }
            }
            _ => {}
        }
    }

    fn picker_frame_shapes(
        ctx: &egui::Context,
        picker: &mut Picker,
        time: &mut f64,
        events: Vec<egui::Event>,
    ) -> Vec<egui::Shape> {
        *time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(800.0, 600.0),
            )),
            time: Some(*time),
            events,
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let _ = picker.ui(ui);
        });
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect()
    }

    fn picker_frame(
        ctx: &egui::Context,
        picker: &mut Picker,
        time: &mut f64,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let shapes = picker_frame_shapes(ctx, picker, time, events);
        let mut texts = Vec::new();
        for shape in &shapes {
            collect_text(shape, &mut texts);
        }
        texts
    }

    fn button_event(at: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn click_at(ctx: &egui::Context, picker: &mut Picker, time: &mut f64, at: egui::Pos2) {
        picker_frame(ctx, picker, time, vec![egui::Event::PointerMoved(at)]);
        picker_frame(ctx, picker, time, vec![button_event(at, true)]);
        picker_frame(ctx, picker, time, vec![button_event(at, false)]);
    }

    fn key_event(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn double_click_at(ctx: &egui::Context, picker: &mut Picker, time: &mut f64, at: egui::Pos2) {
        click_at(ctx, picker, time, at);
        click_at(ctx, picker, time, at);
    }

    #[test]
    fn picker_buttons_show_hover_hints() {
        let dir = temp_dir("hints");
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("a.simp"), "a").unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        for (label, word) in [
            ("Up", "Go up one folder"),
            ("Home", "Go to your home folder"),
            ("Refresh", "Read this folder again"),
            ("New folder", "Type a name and create"),
            ("Type to filter this folder", "Type to show only folders"),
            ("Open", "Open the chosen .simp file"),
            ("Cancel", "Close this dialog without opening"),
            ("sub", "Open this folder"),
            ("a.simp", "Select this file"),
        ] {
            let at = texts
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("the {label} control"))
                .1
                .center();
            picker_frame(
                &ctx,
                &mut picker,
                &mut time,
                vec![egui::Event::PointerMoved(at)],
            );
            let mut shown = Vec::new();
            for _ in 0..40 {
                shown.extend(
                    picker_frame(&ctx, &mut picker, &mut time, Vec::new())
                        .into_iter()
                        .map(|(text, _)| text),
                );
            }
            assert!(
                shown.iter().any(|text| text.contains(word)),
                "no {label} hint: {shown:?}"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn icon_grid_shows_image_thumbnails_and_selection_previews_the_image() {
        let dir = temp_dir("grid");
        fs::create_dir(dir.join("sub")).unwrap();
        let front = dir.join("front.png");
        write_png(&front, 20, 10, [220, 60, 60, 255]);
        let side = dir.join("side.png");
        write_png(&side, 10, 20, [60, 120, 220, 255]);
        let mut picker = bare(Purpose::ReferenceImage, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let shapes = picker_frame_shapes(&ctx, &mut picker, &mut time, Vec::new());
        let mut texts = Vec::new();
        let mut textures = Vec::new();
        for shape in &shapes {
            collect_text(shape, &mut texts);
            collect_textures(shape, &mut textures);
        }
        for label in [
            "Preview",
            "Select a file or folder to see its preview.",
            "sub",
            "front.png",
            "side.png",
        ] {
            assert!(
                texts.iter().any(|(text, _)| text == label),
                "missing {label:?}: {texts:?}"
            );
        }
        let front_thumb = picker.thumbs[&front]
            .as_ref()
            .expect("front thumbnail")
            .texture
            .id();
        let side_thumb = picker.thumbs[&side]
            .as_ref()
            .expect("side thumbnail")
            .texture
            .id();
        assert!(
            textures.contains(&front_thumb),
            "front thumbnail is painted"
        );
        assert!(textures.contains(&side_thumb), "side thumbnail is painted");
        assert!(picker.preview.is_none());

        let front_at = texts
            .iter()
            .find(|(text, _)| text == "front.png")
            .expect("front tile label")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, front_at);
        let shapes = picker_frame_shapes(&ctx, &mut picker, &mut time, Vec::new());
        let mut texts = Vec::new();
        let mut textures = Vec::new();
        for shape in &shapes {
            collect_text(shape, &mut texts);
            collect_textures(shape, &mut textures);
        }
        assert_eq!(picker.name, "front.png");
        assert_eq!(picker.selected.as_deref(), Some(front.as_path()));
        let (preview_path, preview) = picker.preview.as_ref().expect("preview result");
        assert_eq!(preview_path, &front);
        let preview = preview.as_ref().expect("good preview");
        assert_eq!((preview.width, preview.height), (20, 10));
        let preview_id = preview.texture.id();
        assert_ne!(preview_id, front_thumb);
        assert!(textures.contains(&preview_id), "preview image is painted");
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == "Image · 20 × 10 pixels"),
            "{texts:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_folder_prompt_creates_unique_folders_and_cancels() {
        let dir = temp_dir("new-folder");
        fs::write(dir.join("a.simp"), "a").unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let new_folder_button = |texts: &[(String, egui::Rect)]| {
            texts
                .iter()
                .filter(|(text, _)| text == "New folder")
                .min_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y))
                .expect("New folder button")
                .1
                .center()
        };
        click_at(&ctx, &mut picker, &mut time, new_folder_button(&texts));
        assert_eq!(picker.new_folder_name.as_deref(), Some("New folder"));
        // The prompt focuses the field and selects the default name, so typing
        // replaces it instead of appending.
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        for label in ["Folder name", "Create"] {
            assert!(
                texts.iter().any(|(text, _)| text == label),
                "missing {label:?}: {texts:?}"
            );
        }
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("alpha".to_string())],
        );
        assert_eq!(
            picker.new_folder_name.as_deref(),
            Some("alpha"),
            "typing replaces the selected default name"
        );
        picker.query = "a.simp".to_string();
        picker.apply_filter();
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let create = texts
            .iter()
            .find(|(text, _)| text == "Create")
            .expect("Create button")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, create);
        let created = dir.join("alpha");
        assert!(created.is_dir(), "the folder is created");
        assert!(picker.new_folder_name.is_none());
        assert_eq!(picker.selected.as_deref(), Some(created.as_path()));
        assert_eq!(picker.query, "", "creating a folder clears the filter");
        assert!(picker.names().contains(&"alpha".to_string()));
        assert!(picker.error.is_none());

        // A second prompt suggests a unique name; Enter creates it.
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        click_at(&ctx, &mut picker, &mut time, new_folder_button(&texts));
        assert_eq!(picker.new_folder_name.as_deref(), Some("New folder"));
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::Enter)],
        );
        let second = dir.join("New folder");
        assert!(second.is_dir(), "Enter creates the folder");
        assert_eq!(picker.selected.as_deref(), Some(second.as_path()));

        // Cancel closes only the prompt.
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        click_at(&ctx, &mut picker, &mut time, new_folder_button(&texts));
        assert_eq!(picker.new_folder_name.as_deref(), Some("New folder 2"));
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let cancel = texts
            .iter()
            .filter(|(text, _)| text == "Cancel")
            .min_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y))
            .expect("prompt Cancel button")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, cancel);
        assert!(picker.new_folder_name.is_none());
        assert!(!dir.join("New folder 2").exists());
        assert!(picker.error.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_folder_rejects_bad_and_duplicate_names_and_keeps_the_prompt() {
        let dir = temp_dir("new-folder-errors");
        fs::create_dir(dir.join("taken")).unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        picker.start_new_folder_prompt();
        assert_eq!(picker.new_folder_name.as_deref(), Some("New folder"));
        picker.new_folder_name = Some("taken".to_string());
        picker.create_new_folder();
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains("already exists")),
            "{:?}",
            picker.error
        );
        assert!(picker.new_folder_name.is_some());
        picker.new_folder_name = Some("bad/name".to_string());
        picker.create_new_folder();
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains("cannot contain")),
            "{:?}",
            picker.error
        );
        assert!(!dir.join("bad").exists());
        picker.new_folder_name = Some("  ".to_string());
        picker.create_new_folder();
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains("type a folder name")),
            "{:?}",
            picker.error
        );
        picker.new_folder_name = Some("..".to_string());
        picker.create_new_folder();
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains("not a valid")),
            "{:?}",
            picker.error
        );
        fs::create_dir(dir.join("New folder")).unwrap();
        picker.new_folder_name = Some("New folder".to_string());
        picker.create_new_folder();
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains("already exists")),
            "{:?}",
            picker.error
        );
        assert!(picker.new_folder_name.is_some());
        assert!(
            picker.focus_new_folder,
            "an error asks for focus again next frame"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_folder_error_refocuses_and_selects_the_name_for_typing() {
        let dir = temp_dir("new-folder-retry");
        fs::create_dir(dir.join("taken")).unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let new_folder = texts
            .iter()
            .find(|(text, _)| text == "New folder")
            .expect("New folder button")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, new_folder);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("taken".to_string())],
        );
        assert_eq!(picker.new_folder_name.as_deref(), Some("taken"));
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let create = texts
            .iter()
            .find(|(text, _)| text == "Create")
            .expect("Create button")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, create);
        assert!(
            picker
                .error
                .as_deref()
                .is_some_and(|error| error.contains("already exists")),
            "{:?}",
            picker.error
        );
        // The next frame focuses the field and selects the failed name, so
        // typing a corrected name works without clicking the field again.
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert!(
            texts
                .iter()
                .any(|(text, _)| text.contains("already exists"))
        );
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("fixed".to_string())],
        );
        assert_eq!(picker.new_folder_name.as_deref(), Some("fixed"));
        assert!(picker.error.is_none(), "editing clears the old error");
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let create = texts
            .iter()
            .find(|(text, _)| text == "Create")
            .expect("Create button")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, create);
        assert!(dir.join("fixed").is_dir(), "the corrected name is created");
        assert!(picker.new_folder_name.is_none());
        assert_eq!(
            picker.selected.as_deref(),
            Some(dir.join("fixed").as_path())
        );
        assert!(picker.error.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn arrow_keys_navigate_the_grid_by_rows_and_open_a_folder_on_enter() {
        let dir = temp_dir("arrow-grid");
        fs::create_dir(dir.join("a")).unwrap();
        fs::create_dir(dir.join("b")).unwrap();
        for name in ["c.simp", "d.simp", "e.simp", "f.simp", "g.simp"] {
            fs::write(dir.join(name), "x").unwrap();
        }
        let mut picker = bare(Purpose::Open, &dir);
        assert_eq!(
            picker.names(),
            vec!["a", "b", "c.simp", "d.simp", "e.simp", "f.simp", "g.simp"]
        );
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let y_of = |label: &str| {
            texts
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("missing tile {label}"))
                .1
                .center()
                .y
        };
        assert_eq!(picker.grid_columns, 4, "the painted grid row has 4 tiles");
        assert!(
            (y_of("a") - y_of("d.simp")).abs() < 1.0,
            "4 tiles share the first row"
        );
        assert!(
            y_of("e.simp") > y_of("d.simp"),
            "the fifth tile starts the next row"
        );
        let selected_name = |picker: &Picker| {
            picker
                .selected
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().to_string())
        };
        let press = |picker: &mut Picker, time: &mut f64, key| {
            picker_frame(&ctx, picker, time, vec![key_event(key)]);
        };
        press(&mut picker, &mut time, egui::Key::ArrowDown);
        assert_eq!(selected_name(&picker).as_deref(), Some("a"));
        assert_eq!(picker.name, "", "a folder does not fill the file name");
        picker.selected = None;
        picker.name.clear();
        picker.name_from_tile = false;
        press(&mut picker, &mut time, egui::Key::ArrowUp);
        assert_eq!(selected_name(&picker).as_deref(), Some("g.simp"));
        assert_eq!(picker.name, "g.simp");
        press(&mut picker, &mut time, egui::Key::ArrowRight);
        assert_eq!(
            selected_name(&picker).as_deref(),
            Some("g.simp"),
            "Right stops at the last tile"
        );
        picker.selected = None;
        picker.name.clear();
        picker.name_from_tile = false;
        press(&mut picker, &mut time, egui::Key::ArrowDown);
        press(&mut picker, &mut time, egui::Key::ArrowRight);
        press(&mut picker, &mut time, egui::Key::ArrowDown);
        assert_eq!(selected_name(&picker).as_deref(), Some("f.simp"));
        press(&mut picker, &mut time, egui::Key::ArrowLeft);
        assert_eq!(selected_name(&picker).as_deref(), Some("e.simp"));
        press(&mut picker, &mut time, egui::Key::ArrowDown);
        assert_eq!(
            selected_name(&picker).as_deref(),
            Some("e.simp"),
            "Down stays on the last row"
        );
        press(&mut picker, &mut time, egui::Key::ArrowUp);
        assert_eq!(selected_name(&picker).as_deref(), Some("a"));
        press(&mut picker, &mut time, egui::Key::ArrowLeft);
        assert_eq!(selected_name(&picker).as_deref(), Some("a"));
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        press(&mut picker, &mut time, egui::Key::Enter);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(picker.dir, dir.join("a"), "Enter opens the selected folder");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn arrow_navigation_scrolls_an_offscreen_tile_into_view() {
        let dir = temp_dir("arrow-scroll");
        for index in 0..20 {
            fs::write(dir.join(format!("f{index:02}.simp")), "x").unwrap();
        }
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert!(
            !texts.iter().any(|(text, _)| text == "f12.simp"),
            "f12.simp starts below the visible grid"
        );
        // Down from no selection picks f00.simp, then each Down moves one row.
        for _ in 0..4 {
            picker_frame(
                &ctx,
                &mut picker,
                &mut time,
                vec![key_event(egui::Key::ArrowDown)],
            );
        }
        assert_eq!(picker.name, "f12.simp");
        let mut visible = None;
        for _ in 0..60 {
            let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
            if let Some((_, rect)) = texts.iter().find(|(text, _)| text == "f12.simp") {
                visible = Some(*rect);
                break;
            }
        }
        let rect = visible.expect("the selected tile scrolls into the visible grid");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(800.0, 600.0));
        assert!(
            screen.contains(rect.min) && screen.contains(rect.max),
            "f12.simp is on screen after scrolling: {rect:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn type_to_search_filters_and_arrows_pick_from_the_filtered_grid() {
        let dir = temp_dir("type-search");
        fs::create_dir(dir.join("alpha")).unwrap();
        fs::create_dir(dir.join("beta")).unwrap();
        for name in ["apple.simp", "apricot.simp", "banana.simp"] {
            fs::write(dir.join(name), "x").unwrap();
        }
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let search_at = texts
            .iter()
            .find(|(text, _)| text == "Type to filter this folder")
            .expect("search hint")
            .1
            .center();
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("ap".to_string())],
        );
        assert_eq!(picker.query, "ap");
        assert_eq!(picker.names(), vec!["apple.simp", "apricot.simp"]);
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("r".to_string())],
        );
        assert_eq!(picker.query, "apr");
        assert_eq!(picker.names(), vec!["apricot.simp"]);
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::Backspace)],
        );
        assert_eq!(picker.query, "ap");
        assert_eq!(picker.names(), vec!["apple.simp", "apricot.simp"]);
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::ArrowDown)],
        );
        assert_eq!(
            picker.name, "apple.simp",
            "arrows pick in the filtered grid"
        );
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::ArrowRight)],
        );
        assert_eq!(picker.name, "apricot.simp");

        // Clicking the search field edits the query with the caret. Typing
        // and Backspace stay in the field; Up/Down then hand the selection to
        // the filtered grid.
        click_at(&ctx, &mut picker, &mut time, search_at);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("x".to_string())],
        );
        assert_eq!(picker.query, "apx");
        assert!(picker.names().is_empty(), "no entry matches apx");
        assert_eq!(picker.selected, None);
        assert_eq!(picker.name, "", "a filtered-out tile name is cleared");
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::Backspace)],
        );
        assert_eq!(picker.query, "ap");
        assert_eq!(picker.names(), vec!["apple.simp", "apricot.simp"]);
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::ArrowDown)],
        );
        assert_eq!(
            picker.name, "apple.simp",
            "Down in the search field selects the first filtered result"
        );
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::ArrowRight)],
        );
        assert_eq!(
            picker.name, "apricot.simp",
            "arrows continue in the grid after leaving the search field"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_click_previews_and_double_click_opens_it() {
        let dir = temp_dir("folders");
        let sub = dir.join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("inside.simp"), "x").unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let at = texts
            .iter()
            .find(|(text, _)| text == "sub")
            .expect("folder tile label")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, at);
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(picker.dir, dir, "one click selects the folder");
        assert_eq!(picker.selected.as_deref(), Some(sub.as_path()));
        for label in [
            "Folder",
            "Double-click the icon to open this folder, or press Enter.",
        ] {
            assert!(
                texts.iter().any(|(text, _)| text == label),
                "missing {label:?}: {texts:?}"
            );
        }
        time += 1.0;
        double_click_at(&ctx, &mut picker, &mut time, at);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(picker.dir, sub, "double-click opens the folder");
        assert_eq!(picker.names(), vec!["inside.simp"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_image_shows_an_error_in_the_preview_pane() {
        let dir = temp_dir("broken-preview");
        let bad = dir.join("bad.png");
        fs::write(&bad, "not an image").unwrap();
        let mut picker = bare(Purpose::ReferenceImage, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let at = texts
            .iter()
            .find(|(text, _)| text == "bad.png")
            .expect("broken image tile")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, at);
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == "Cannot preview this image."),
            "{texts:?}"
        );
        assert_eq!(picker.name, "bad.png");
        assert!(picker.thumbs[&bad].is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_file_selection_previews_its_name_type_and_size() {
        let dir = temp_dir("model-preview");
        let chair = dir.join("chair.simp");
        fs::write(&chair, "0123456789").unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let at = texts
            .iter()
            .find(|(text, _)| text == "chair.simp")
            .expect("model tile")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, at);
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        for label in ["Preview", "chair.simp", "SIMP model", "10 B"] {
            assert!(
                texts.iter().any(|(text, _)| text == label),
                "missing {label:?}: {texts:?}"
            );
        }
        assert!(picker.preview.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_click_clears_previous_file_name() {
        let dir = temp_dir("folder-name");
        let sub = dir.join("sub");
        fs::create_dir(&sub).unwrap();
        let file = dir.join("a.simp");
        fs::write(&file, "x").unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let file_at = texts
            .iter()
            .find(|(text, _)| text == "a.simp")
            .expect("file tile")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, file_at);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(picker.name, "a.simp");
        assert_eq!(picker.selected.as_deref(), Some(file.as_path()));
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let folder_at = texts
            .iter()
            .find(|(text, _)| text == "sub")
            .expect("folder tile")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, folder_at);
        assert_eq!(picker.selected.as_deref(), Some(sub.as_path()));
        assert_eq!(picker.name, "", "a folder clears a name from a file tile");
        assert_eq!(picker.confirm(), Outcome::None);
        assert!(
            picker
                .error()
                .is_some_and(|error| error.contains("type or pick a file name")),
            "{:?}",
            picker.error()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_and_typed_names_survive_folder_navigation() {
        let dir = temp_dir("keep-name");
        let sub = dir.join("sub");
        fs::create_dir(&sub).unwrap();
        let model = dir.join("model.simp");
        fs::write(&model, "x").unwrap();
        let mut picker = Picker::new(Purpose::SaveAs, Some(&model), None);
        assert_eq!(picker.name, "model.simp");
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let folder_at = texts
            .iter()
            .find(|(text, _)| text == "sub")
            .expect("folder tile")
            .1
            .center();
        double_click_at(&ctx, &mut picker, &mut time, folder_at);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(picker.dir, sub);
        assert_eq!(
            picker.name, "model.simp",
            "double-clicking a folder keeps the prefilled Save As name"
        );

        picker.up();
        fs::write(dir.join("a.simp"), "x").unwrap();
        picker.refresh();
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let file_at = texts
            .iter()
            .find(|(text, _)| text == "a.simp")
            .expect("file tile")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, file_at);
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(picker.name, "a.simp");
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let field_at = texts
            .iter()
            .filter(|(text, _)| text == "a.simp")
            .max_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y))
            .expect("name field text")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, field_at);
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![egui::Event::Text("x".to_string())],
        );
        let typed = picker.name.clone();
        assert_ne!(typed, "a.simp", "typing edits the file name");
        assert_eq!(picker.query, "", "typing in the file name does not filter");
        let texts = picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        let folder_at = texts
            .iter()
            .find(|(text, _)| text == "sub")
            .expect("folder tile")
            .1
            .center();
        click_at(&ctx, &mut picker, &mut time, folder_at);
        assert_eq!(picker.selected.as_deref(), Some(sub.as_path()));
        assert_eq!(picker.name, typed, "selecting a folder keeps a typed name");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn thumbnail_decoding_is_spread_across_frames() {
        let dir = temp_dir("lazy-thumbs");
        for index in 0..THUMBS_PER_FRAME + 2 {
            write_png(
                &dir.join(format!("img{index}.png")),
                8,
                8,
                [10, 100, 200, 255],
            );
        }
        let mut picker = bare(Purpose::ReferenceImage, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(
            picker.thumbs.len(),
            THUMBS_PER_FRAME,
            "only a few thumbnails decode on the first frame"
        );
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(
            picker.thumbs.len(),
            THUMBS_PER_FRAME + 2,
            "the rest decode on the next frame"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_can_be_opened_with_the_keyboard() {
        let dir = temp_dir("keyboard-folder");
        let sub = dir.join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("inside.simp"), "x").unwrap();
        let mut picker = bare(Purpose::Open, &dir);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        for _ in 0..6 {
            picker_frame(
                &ctx,
                &mut picker,
                &mut time,
                vec![key_event(egui::Key::Tab)],
            );
        }
        picker_frame(
            &ctx,
            &mut picker,
            &mut time,
            vec![key_event(egui::Key::Enter)],
        );
        picker_frame(&ctx, &mut picker, &mut time, Vec::new());
        assert_eq!(
            picker.dir, sub,
            "Tab to the folder and press Enter to open it"
        );
        assert_eq!(picker.names(), vec!["inside.simp"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
