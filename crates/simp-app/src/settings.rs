//! Saved app settings, stored as a small JSON file in the user config folder.

#[cfg(not(target_arch = "wasm32"))]
use std::ffi::OsString;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

use serde_json::{Value, json};

/// The app settings file name inside the user config folder.
#[cfg(not(target_arch = "wasm32"))]
pub const SETTINGS_FILE: &str = "settings.json";

/// The modes that own tool shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutMode {
    Model,
    Sculpt,
    Paint,
    Hair,
}

impl ShortcutMode {
    pub const ALL: [Self; 4] = [Self::Model, Self::Sculpt, Self::Paint, Self::Hair];

    pub fn label(self) -> &'static str {
        match self {
            Self::Model => "Model tools",
            Self::Sculpt => "Sculpt brushes",
            Self::Paint => "Paint tools",
            Self::Hair => "Hair tools",
        }
    }
}

/// One tool that can have a keyboard shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum ShortcutAction {
    ModelSelect,
    ModelMove,
    ModelSize,
    ModelRotate,
    ModelDraw,
    ModelSlice,
    ModelPushPull,
    ModelExtrude,
    ModelInset,
    ModelBevel,
    ModelLoopCut,
    ModelCloth,
    ModelHair,
    SculptDraw,
    SculptGrab,
    SculptSmooth,
    SculptFlatten,
    SculptPinch,
    SculptCrease,
    PaintBrush,
    PaintFill,
    PaintErase,
    PaintPick,
    HairComb,
    HairClump,
    HairTrim,
}

/// One tool shortcut: its action, saved id, label, mode and default key.
struct ShortcutInfo {
    action: ShortcutAction,
    id: &'static str,
    label: &'static str,
    mode: ShortcutMode,
    default_key: Option<char>,
}

macro_rules! shortcut {
    ($action:ident, $id:literal, $label:literal, $mode:ident, $default:expr) => {
        ShortcutInfo {
            action: ShortcutAction::$action,
            id: $id,
            label: $label,
            mode: ShortcutMode::$mode,
            default_key: $default,
        }
    };
}

const SHORTCUTS: [ShortcutInfo; 26] = [
    shortcut!(ModelSelect, "model.select", "Select", Model, Some('A')),
    shortcut!(ModelMove, "model.move", "Move", Model, Some('G')),
    shortcut!(ModelSize, "model.size", "Size", Model, Some('S')),
    shortcut!(ModelRotate, "model.rotate", "Rotate", Model, Some('R')),
    shortcut!(ModelDraw, "model.draw", "Draw", Model, Some('D')),
    shortcut!(ModelSlice, "model.slice", "Slice", Model, Some('X')),
    shortcut!(
        ModelPushPull,
        "model.push_pull",
        "Push/Pull",
        Model,
        Some('P')
    ),
    shortcut!(ModelExtrude, "model.extrude", "Extrude", Model, Some('E')),
    shortcut!(ModelInset, "model.inset", "Inset", Model, Some('I')),
    shortcut!(ModelBevel, "model.bevel", "Bevel", Model, Some('B')),
    shortcut!(ModelLoopCut, "model.loop_cut", "Loop cut", Model, Some('L')),
    shortcut!(ModelCloth, "model.cloth", "Cloth", Model, Some('C')),
    shortcut!(ModelHair, "model.hair", "Hair", Model, Some('H')),
    shortcut!(SculptDraw, "sculpt.draw", "Draw", Sculpt, None),
    shortcut!(SculptGrab, "sculpt.grab", "Grab", Sculpt, None),
    shortcut!(SculptSmooth, "sculpt.smooth", "Smooth", Sculpt, None),
    shortcut!(SculptFlatten, "sculpt.flatten", "Flatten", Sculpt, None),
    shortcut!(SculptPinch, "sculpt.pinch", "Pinch", Sculpt, None),
    shortcut!(SculptCrease, "sculpt.crease", "Crease", Sculpt, None),
    shortcut!(PaintBrush, "paint.brush", "Brush", Paint, None),
    shortcut!(PaintFill, "paint.fill", "Fill", Paint, None),
    shortcut!(PaintErase, "paint.erase", "Erase", Paint, None),
    shortcut!(PaintPick, "paint.pick", "Pick", Paint, None),
    shortcut!(HairComb, "hair.comb", "Comb", Hair, None),
    shortcut!(HairClump, "hair.clump", "Clump", Hair, None),
    shortcut!(HairTrim, "hair.trim", "Trim", Hair, None),
];

impl ShortcutAction {
    pub const ALL: [Self; 26] = [
        Self::ModelSelect,
        Self::ModelMove,
        Self::ModelSize,
        Self::ModelRotate,
        Self::ModelDraw,
        Self::ModelSlice,
        Self::ModelPushPull,
        Self::ModelExtrude,
        Self::ModelInset,
        Self::ModelBevel,
        Self::ModelLoopCut,
        Self::ModelCloth,
        Self::ModelHair,
        Self::SculptDraw,
        Self::SculptGrab,
        Self::SculptSmooth,
        Self::SculptFlatten,
        Self::SculptPinch,
        Self::SculptCrease,
        Self::PaintBrush,
        Self::PaintFill,
        Self::PaintErase,
        Self::PaintPick,
        Self::HairComb,
        Self::HairClump,
        Self::HairTrim,
    ];

    fn info(self) -> &'static ShortcutInfo {
        let info = &SHORTCUTS[self.index()];
        debug_assert_eq!(info.action, self);
        info
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn id(self) -> &'static str {
        self.info().id
    }

    pub fn label(self) -> &'static str {
        self.info().label
    }

    pub fn mode(self) -> ShortcutMode {
        self.info().mode
    }

    fn default_key(self) -> Option<char> {
        self.info().default_key
    }
}

/// Default transparency of reference sheets, in percent.
pub const DEFAULT_REFERENCE_TRANSPARENCY: u8 = 50;

/// Keys offered for tool shortcuts. F swaps tools and N toggles the panel, so
/// those keys stay fixed.
pub const SHORTCUT_KEYS: [char; 24] = [
    'A', 'B', 'C', 'D', 'E', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'O', 'P', 'Q', 'R', 'S', 'T', 'U',
    'V', 'W', 'X', 'Y', 'Z',
];

fn parse_shortcut_key(text: &str) -> Option<char> {
    let mut chars = text.trim().chars();
    let key = chars.next()?.to_ascii_uppercase();
    if chars.next().is_some() || !SHORTCUT_KEYS.contains(&key) {
        return None;
    }
    Some(key)
}

/// Saved app settings. Missing or broken files give these defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub selection_icons_only: bool,
    /// Reference sheet transparency from 0 (solid) to 100 (invisible).
    pub reference_transparency: u8,
    /// Draw the Vector Base channel with the prototype GPU shader.
    pub vector_base_shader: bool,
    pub shortcuts: [Option<char>; ShortcutAction::ALL.len()],
    /// The folder the file picker last showed, if any.
    pub last_folder: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        let mut shortcuts = [None; ShortcutAction::ALL.len()];
        for action in ShortcutAction::ALL {
            shortcuts[action.index()] = action.default_key();
        }
        Self {
            selection_icons_only: false,
            reference_transparency: DEFAULT_REFERENCE_TRANSPARENCY,
            vector_base_shader: false,
            shortcuts,
            last_folder: None,
        }
    }
}

impl Settings {
    pub fn shortcut(&self, action: ShortcutAction) -> Option<char> {
        self.shortcuts[action.index()]
    }

    /// Set a tool shortcut. A key can be used once per mode, so assigning a
    /// key that another tool in the same mode uses clears that other tool.
    pub fn set_shortcut(&mut self, action: ShortcutAction, key: Option<char>) {
        if let Some(key) = key {
            let key = key.to_ascii_uppercase();
            if !SHORTCUT_KEYS.contains(&key) {
                return;
            }
            for other in ShortcutAction::ALL {
                if other != action
                    && other.mode() == action.mode()
                    && self.shortcuts[other.index()] == Some(key)
                {
                    self.shortcuts[other.index()] = None;
                }
            }
            self.shortcuts[action.index()] = Some(key);
        } else {
            self.shortcuts[action.index()] = None;
        }
    }
}

/// Current settings schema version. Version 1 files wrote all old tool
/// shortcuts, including explicit `null` for tools that had no default; version
/// 2 adds the requested Model defaults (Select, Slice, Push/Pull, Extrude,
/// Inset, Bevel, Loop cut, Cloth, Hair) and makes Delete a fixed Del key.
const SETTINGS_VERSION: u64 = 2;

/// Parse saved settings text. Broken text or wrong types fall back to the
/// defaults for those entries. Legacy files without a version keep their old
/// custom keys and deliberate clears for Move/Size/Rotate/Draw, but receive
/// the new Model defaults instead of the old `null` placeholders; the old
/// `model.delete` letter is ignored because Delete uses Del.
pub(crate) fn settings_from_text(text: &str) -> Settings {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Settings::default();
    };
    let legacy = value.get("version").and_then(Value::as_u64).unwrap_or(1) < SETTINGS_VERSION;
    let mut settings = Settings {
        selection_icons_only: value
            .get("selection_icons_only")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        reference_transparency: value
            .get("reference_transparency")
            .and_then(Value::as_u64)
            .map(|percent| percent.min(100) as u8)
            .unwrap_or(DEFAULT_REFERENCE_TRANSPARENCY),
        vector_base_shader: value
            .get("vector_base_shader")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        last_folder: value
            .get("last_folder")
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from),
        ..Settings::default()
    };
    if let Some(shortcuts) = value.get("shortcuts").and_then(Value::as_object) {
        for action in ShortcutAction::ALL {
            let Some(entry) = shortcuts.get(action.id()) else {
                continue;
            };
            match entry {
                Value::Null => {
                    let old_default = matches!(
                        action,
                        ShortcutAction::ModelMove
                            | ShortcutAction::ModelSize
                            | ShortcutAction::ModelRotate
                            | ShortcutAction::ModelDraw
                    );
                    if !legacy || old_default {
                        settings.set_shortcut(action, None);
                    }
                }
                Value::String(text) => {
                    if let Some(key) = parse_shortcut_key(text) {
                        settings.set_shortcut(action, Some(key));
                    }
                }
                _ => {}
            }
        }
    }
    settings
}

/// Encode settings as the JSON text stored on disk or in browser storage.
pub(crate) fn settings_to_text(settings: &Settings) -> String {
    let mut shortcuts = serde_json::Map::new();
    for action in ShortcutAction::ALL {
        let value = match settings.shortcut(action) {
            Some(key) => Value::String(key.to_string()),
            None => Value::Null,
        };
        shortcuts.insert(action.id().to_string(), value);
    }
    let value = json!({
        "version": SETTINGS_VERSION,
        "selection_icons_only": settings.selection_icons_only,
        "reference_transparency": settings.reference_transparency,
        "vector_base_shader": settings.vector_base_shader,
        "shortcuts": shortcuts,
        "last_folder": settings
            .last_folder
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
    });
    format!("{value}\n")
}

/// The user config folder for the given environment values.
///
/// On Linux a relative `XDG_CONFIG_HOME` is ignored and `HOME/.config` is used.
#[cfg(all(not(target_arch = "wasm32"), not(windows)))]
fn config_root_from(xdg_config_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    xdg_config_home
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| home.map(|home| home.join(".config")))
}

/// The user config folder on Windows: an absolute `APPDATA`, else
/// `USERPROFILE/AppData/Roaming`.
#[cfg(any(windows, test))]
fn config_root_from_windows(appdata: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    appdata
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| {
            home.filter(|path| path.is_absolute())
                .map(|home| home.join("AppData").join("Roaming"))
        })
}

/// The saved settings file path, or `None` when there is no config folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn settings_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        config_root_from_windows(appdata.as_deref(), home.as_deref())
    };
    #[cfg(not(windows))]
    let root = {
        let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        config_root_from(xdg.as_deref(), home.as_deref())
    };
    root.map(|dir| dir.join("simp").join(SETTINGS_FILE))
}

/// Read the saved settings. A missing, unreadable or broken file gives the
/// defaults, so a bad file never stops the app from starting.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_settings(path: &Path) -> Settings {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Settings::default();
    };
    settings_from_text(&text)
}

/// Write the settings file, creating its folder when it is missing.
///
/// The file is written to a temporary file in the same folder and renamed into
/// place, so a crash or full disk does not leave half a settings file.
#[cfg(not(target_arch = "wasm32"))]
pub fn store_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }
    let mut tmp_name: OsString = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(tmp_name);
    let text = settings_to_text(settings);
    std::fs::write(&tmp, text).map_err(|error| format!("{}: {error}", tmp.display()))?;
    if let Err(error) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {error}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "simp-settings-{}-{name}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn shortcut_table_matches_the_action_order() {
        for (index, action) in ShortcutAction::ALL.into_iter().enumerate() {
            assert_eq!(action.index(), index);
            assert_eq!(SHORTCUTS[index].action, action);
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn config_folder_uses_xdg_then_home() {
        let xdg = Path::new("/tmp/xdg");
        let home = Path::new("/home/me");
        assert_eq!(
            config_root_from(Some(xdg), Some(home)),
            Some(xdg.to_path_buf())
        );
        assert_eq!(
            config_root_from(Some(Path::new("relative")), Some(home)),
            Some(home.join(".config")),
            "a relative XDG_CONFIG_HOME is ignored"
        );
        assert_eq!(
            config_root_from(None, Some(home)),
            Some(home.join(".config"))
        );
        assert_eq!(config_root_from(None, None), None);
    }

    #[test]
    fn config_folder_uses_appdata_then_userprofile() {
        let temp = std::env::temp_dir();
        let appdata = temp.join("simp-appdata-roaming");
        let home = temp.join("simp-home");
        assert_eq!(
            config_root_from_windows(Some(&appdata), Some(&home)),
            Some(appdata.clone())
        );
        assert_eq!(
            config_root_from_windows(Some(Path::new("relative")), Some(&home)),
            Some(home.join("AppData").join("Roaming")),
            "a relative APPDATA is ignored"
        );
        assert_eq!(
            config_root_from_windows(None, Some(&home)),
            Some(home.join("AppData").join("Roaming"))
        );
        assert_eq!(config_root_from_windows(None, None), None);
    }

    #[test]
    fn missing_or_broken_settings_files_give_defaults() {
        let dir = temp_dir("bad");
        let path = dir.join(SETTINGS_FILE);
        assert_eq!(load_settings(&path), Settings::default());
        std::fs::write(&path, "not json").expect("write broken settings");
        assert_eq!(load_settings(&path), Settings::default());
        std::fs::write(&path, r#"{ "selection_icons_only": "yes" }"#).expect("write wrong type");
        assert_eq!(load_settings(&path), Settings::default());
        std::fs::write(
            &path,
            r#"{ "selection_icons_only": true, "shortcuts": "bad" }"#,
        )
        .expect("write wrong shortcuts type");
        assert_eq!(
            load_settings(&path),
            Settings {
                selection_icons_only: true,
                ..Settings::default()
            }
        );
        std::fs::write(&path, r#"{ "reference_transparency": 500 }"#)
            .expect("write out-of-range transparency");
        assert_eq!(load_settings(&path).reference_transparency, 100);
        std::fs::write(&path, r#"{ "reference_transparency": "half" }"#)
            .expect("write wrong transparency type");
        assert_eq!(load_settings(&path).reference_transparency, 50);
        std::fs::write(&path, r#"{ "vector_base_shader": "on" }"#)
            .expect("write wrong shader type");
        assert!(!load_settings(&path).vector_base_shader);
        std::fs::write(&path, r#"{ "vector_base_shader": true }"#).expect("write shader setting");
        assert!(load_settings(&path).vector_base_shader);
        std::fs::write(&path, r#"{ "last_folder": 5 }"#).expect("write wrong last folder type");
        assert_eq!(load_settings(&path).last_folder, None);
        std::fs::write(&path, r#"{ "last_folder": "" }"#).expect("write empty last folder");
        assert_eq!(load_settings(&path).last_folder, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_round_trip_and_store_errors_leave_no_temp_file() {
        let dir = temp_dir("round-trip");
        let path = dir.join("nested").join("simp").join(SETTINGS_FILE);
        assert_eq!(load_settings(&path), Settings::default());

        let on = Settings {
            selection_icons_only: true,
            reference_transparency: 35,
            vector_base_shader: true,
            last_folder: Some(PathBuf::from("/tmp/models")),
            ..Settings::default()
        };
        store_settings(&path, &on).expect("store on");
        let loaded = load_settings(&path);
        assert!(loaded.selection_icons_only);
        assert_eq!(loaded.reference_transparency, 35);
        assert!(loaded.vector_base_shader);
        assert_eq!(
            loaded.last_folder.as_deref(),
            Some(Path::new("/tmp/models"))
        );
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read settings"))
                .expect("settings JSON");
        assert_eq!(saved["selection_icons_only"], true);
        assert_eq!(saved["reference_transparency"], 35);
        assert_eq!(saved["vector_base_shader"], true);
        assert_eq!(saved["last_folder"], "/tmp/models");
        assert_eq!(saved["shortcuts"]["model.move"], "G");
        assert_eq!(saved["shortcuts"]["model.select"], "A");
        assert_eq!(saved["shortcuts"]["paint.fill"], Value::Null);
        store_settings(&path, &Settings::default()).expect("store off");
        let loaded = load_settings(&path);
        assert!(!loaded.selection_icons_only);
        assert_eq!(loaded.reference_transparency, 50);
        assert!(!loaded.vector_base_shader);
        assert_eq!(loaded.last_folder, None);
        let tmp = path.with_file_name(format!("{SETTINGS_FILE}.{}.tmp", std::process::id()));
        assert!(!tmp.exists(), "the temp file is renamed into place");

        // A folder blocked by a file cannot be created.
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "x").expect("write blocker");
        assert!(store_settings(&blocker.join(SETTINGS_FILE), &on).is_err());

        // Renaming a file over an existing folder fails and cleans up the temp.
        let target = dir.join("target");
        std::fs::create_dir(&target).expect("target dir");
        assert!(store_settings(&target, &on).is_err());
        let failed_tmp = dir.join(format!("target.{}.tmp", std::process::id()));
        assert!(
            !failed_tmp.exists(),
            "the temp file is removed after a failed rename"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn shortcut_defaults_and_conflicts() {
        let mut settings = Settings::default();
        assert_eq!(settings.shortcut(ShortcutAction::ModelMove), Some('G'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelSize), Some('S'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelRotate), Some('R'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelDraw), Some('D'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelSelect), Some('A'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelSlice), Some('X'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelPushPull), Some('P'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelExtrude), Some('E'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelInset), Some('I'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelBevel), Some('B'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelLoopCut), Some('L'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelCloth), Some('C'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelHair), Some('H'));
        assert_eq!(settings.shortcut(ShortcutAction::SculptDraw), None);
        assert!(
            ShortcutAction::ALL
                .iter()
                .all(|action| action.label() != "Delete"),
            "Delete is fixed to the Del key and not rebindable"
        );

        settings.set_shortcut(ShortcutAction::ModelSelect, Some('G'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelSelect), Some('G'));
        assert_eq!(
            settings.shortcut(ShortcutAction::ModelMove),
            None,
            "a key is used once per mode"
        );
        settings.set_shortcut(ShortcutAction::SculptDraw, Some('G'));
        assert_eq!(settings.shortcut(ShortcutAction::SculptDraw), Some('G'));
        assert_eq!(
            settings.shortcut(ShortcutAction::ModelSelect),
            Some('G'),
            "another mode can use the same key"
        );
        settings.set_shortcut(ShortcutAction::SculptGrab, Some('G'));
        assert_eq!(settings.shortcut(ShortcutAction::SculptDraw), None);
        assert_eq!(settings.shortcut(ShortcutAction::SculptGrab), Some('G'));

        settings.set_shortcut(ShortcutAction::ModelMove, Some('F'));
        assert_eq!(
            settings.shortcut(ShortcutAction::ModelMove),
            None,
            "F is a fixed app shortcut"
        );
        settings.set_shortcut(ShortcutAction::ModelMove, Some('N'));
        assert_eq!(
            settings.shortcut(ShortcutAction::ModelMove),
            None,
            "N is a fixed app shortcut"
        );
        settings.set_shortcut(ShortcutAction::ModelMove, Some('q'));
        assert_eq!(settings.shortcut(ShortcutAction::ModelMove), Some('Q'));
        settings.set_shortcut(ShortcutAction::ModelMove, None);
        assert_eq!(settings.shortcut(ShortcutAction::ModelMove), None);
    }

    #[test]
    fn shortcut_actions_are_in_index_order() {
        for (index, action) in ShortcutAction::ALL.iter().enumerate() {
            assert_eq!(action.index(), index);
            assert_eq!(ShortcutAction::ALL[action.index()], *action);
        }
        assert_eq!(SHORTCUT_KEYS.len(), 24);
        assert!(!SHORTCUT_KEYS.contains(&'F'));
        assert!(!SHORTCUT_KEYS.contains(&'N'));
    }

    #[test]
    fn shortcut_settings_round_trip() {
        let dir = temp_dir("shortcuts");
        let path = dir.join(SETTINGS_FILE);
        let mut settings = Settings::default();
        settings.set_shortcut(ShortcutAction::ModelMove, Some('Q'));
        settings.set_shortcut(ShortcutAction::ModelSelect, None);
        settings.set_shortcut(ShortcutAction::PaintFill, Some('B'));
        store_settings(&path, &settings).expect("store shortcuts");
        assert_eq!(load_settings(&path), settings);
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read settings"))
                .expect("settings JSON");
        assert_eq!(saved["version"], 2);
        assert_eq!(saved["shortcuts"]["model.move"], "Q");
        assert_eq!(saved["shortcuts"]["model.select"], Value::Null);
        assert_eq!(saved["shortcuts"]["paint.fill"], "B");

        // Invalid keys keep the default; null clears; lowercase is accepted.
        std::fs::write(
            &path,
            r#"{"shortcuts":{"model.move":"F","model.size":null,"paint.fill":"b"}}"#,
        )
        .expect("write shortcuts");
        let loaded = load_settings(&path);
        assert_eq!(loaded.shortcut(ShortcutAction::ModelMove), Some('G'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelSize), None);
        assert_eq!(loaded.shortcut(ShortcutAction::PaintFill), Some('B'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_settings_get_new_defaults_and_ignore_delete_letter() {
        let text = r#"{
            "selection_icons_only": true,
            "reference_transparency": 70,
            "shortcuts": {
                "model.select": null,
                "model.move": "G",
                "model.size": null,
                "model.rotate": "R",
                "model.draw": "D",
                "model.slice": null,
                "model.push_pull": null,
                "model.extrude": "Q",
                "model.inset": null,
                "model.bevel": null,
                "model.loop_cut": null,
                "model.delete": "X"
            },
            "last_folder": null
        }"#;
        let loaded = settings_from_text(text);
        assert!(loaded.selection_icons_only);
        assert_eq!(loaded.reference_transparency, 70);
        assert_eq!(loaded.shortcut(ShortcutAction::ModelSelect), Some('A'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelSlice), Some('X'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelPushPull), Some('P'));
        assert_eq!(
            loaded.shortcut(ShortcutAction::ModelExtrude),
            Some('Q'),
            "a custom legacy key is kept"
        );
        assert_eq!(loaded.shortcut(ShortcutAction::ModelInset), Some('I'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelBevel), Some('B'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelLoopCut), Some('L'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelCloth), Some('C'));
        assert_eq!(loaded.shortcut(ShortcutAction::ModelHair), Some('H'));
        assert_eq!(
            loaded.shortcut(ShortcutAction::ModelSize),
            None,
            "a deliberate legacy clear stays cleared"
        );
        let saved: Value = serde_json::from_str(&settings_to_text(&loaded)).expect("saved JSON");
        assert_eq!(saved["version"], 2);
        assert!(
            saved["shortcuts"].get("model.delete").is_none(),
            "Delete is fixed to Del and has no letter entry"
        );

        let current = r#"{"version":2,"shortcuts":{"model.select":null,"model.cloth":null}}"#;
        let loaded = settings_from_text(current);
        assert_eq!(
            loaded.shortcut(ShortcutAction::ModelSelect),
            None,
            "version 2 explicit null clears a new default"
        );
        assert_eq!(loaded.shortcut(ShortcutAction::ModelCloth), None);
        assert_eq!(loaded.shortcut(ShortcutAction::ModelHair), Some('H'));
    }
}
