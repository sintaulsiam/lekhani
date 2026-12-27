//! Lekhani Settings & Configuration Engine

pub mod layout;
mod platform_linux;
mod platform_windows;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use layout::{
    get_layout_rows, layouts_match, short_layout_label, LayoutInfo, LayoutManager, FLAGSHIP_LAYOUTS,
};
pub use platform_linux::{
    is_linux_tray_running, reload_linux_ime, set_linux_tray_autostart, toggle_linux_tray,
};
pub use platform_windows::{
    ensure_user_tsf_profile_enabled, is_windows_autostart_enabled,
    is_windows_per_app_input_method_enabled, is_windows_service_running, is_windows_tsf_registered,
    open_windows_keyboard_settings, read_shared_ime_state, set_windows_autostart,
    start_windows_service, stop_windows_service, take_settings_tab_request,
    write_settings_tab_request, write_shared_ime_state, SharedImeStateSnapshot, TsfIpcMessage,
    SHARED_STATE_SOURCE_GUI, SHARED_STATE_SOURCE_TSF, WINDOWS_GUI_EXIT_EVENT, WINDOWS_GUI_MUTEX,
    WINDOWS_SETTINGS_MUTEX, WINDOWS_SETTINGS_WAKE_EVENT, WINDOWS_SETTINGS_WINDOW_TITLE,
    WINDOWS_TSF_IPC_MAGIC, WINDOWS_TSF_IPC_WINDOW,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LayoutOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classic_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_dictionary: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_english: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_predictive_next_words: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enter_key_closes_candidate_window: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_dari: Option<bool>,
}

impl LayoutOverride {
    pub fn is_empty(&self) -> bool {
        self.classic_mode.is_none()
            && self.use_dictionary.is_none()
            && self.include_english.is_none()
            && self.enable_predictive_next_words.is_none()
            && self.enter_key_closes_candidate_window.is_none()
            && self.auto_dari.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LinuxImeBackend {
    #[default]
    Auto,
    Fcitx5,
    IBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LinuxWaylandCsd {
    #[default]
    Auto,
    System,
    ClientSide,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinuxConfig {
    #[serde(default)]
    pub ime_backend: LinuxImeBackend,
    #[serde(default = "default_false")]
    pub autostart: bool,
    #[serde(default)]
    pub wayland_csd: LinuxWaylandCsd,
}

impl Default for LinuxConfig {
    fn default() -> Self {
        Self {
            ime_backend: LinuxImeBackend::Auto,
            autostart: false,
            wayland_csd: LinuxWaylandCsd::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WindowsIndicatorMode {
    #[default]
    Topbar,
    Tray,
    Hidden,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowsConfig {
    #[serde(default = "default_true")]
    pub start_with_windows: bool,
    #[serde(default = "default_true")]
    pub prefer_tsf: bool,
    #[serde(default = "default_false")]
    pub remember_window_mode: bool,
    #[serde(default)]
    pub indicator_mode: WindowsIndicatorMode,
}

impl Default for WindowsConfig {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            prefer_tsf: true,
            remember_window_mode: false,
            indicator_mode: WindowsIndicatorMode::Topbar,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlatformConfig {
    #[serde(default)]
    pub linux: LinuxConfig,
    #[serde(default)]
    pub windows: WindowsConfig,
}

#[derive(Debug, Clone, Default)]
pub struct PlatformDiagnostics {
    pub os_name: &'static str,
    pub display_server: String,
    pub active_ime: String,
    pub autostart_enabled: bool,
}

pub fn detect_platform_diagnostics(config: &AppConfig) -> PlatformDiagnostics {
    #[cfg(target_os = "linux")]
    {
        platform_linux::detect_linux_diagnostics(config)
    }
    #[cfg(target_os = "windows")]
    {
        platform_windows::detect_windows_diagnostics(config)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = config;
        PlatformDiagnostics {
            os_name: std::env::consts::OS,
            display_server: "Native".to_string(),
            active_ime: "Default".to_string(),
            autostart_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    pub general: GeneralConfig,
    pub phonetic: PhoneticConfig,
    pub fixed: FixedConfig,
    pub ui: UiConfig,
    #[serde(default)]
    pub platform: PlatformConfig,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub layout_overrides: std::collections::HashMap<String, LayoutOverride>,
}

fn default_toggle_key() -> String {
    "F12".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub active_layout: String,
    pub check_updates: bool,
    #[serde(default = "default_toggle_key")]
    pub toggle_key: String,
    #[serde(default = "default_true")]
    pub show_osd: bool,
    #[serde(default = "default_true")]
    pub auto_dari: bool,
    #[serde(default = "default_true")]
    pub setup_completed: bool,
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

pub use lekhani_core::phonetic::suggestion::AiProfile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhoneticConfig {
    #[serde(default)]
    pub ai_profile: AiProfile,
    #[serde(default = "default_true")]
    pub use_dictionary: bool,
    #[serde(default = "default_true")]
    pub include_english: bool,
    #[serde(default = "default_false")]
    pub enter_key_closes_candidate_window: bool,
    #[serde(default = "default_false")]
    pub enable_predictive_next_words: bool,
    #[serde(default = "default_false")]
    pub enable_code_shield: bool,
    #[serde(default = "default_false")]
    pub enable_word_segmentation: bool,
    #[serde(default = "default_true")]
    pub enable_colloquial_dialects: bool,
    #[serde(default = "default_true")]
    pub enable_banglish_shorthand: bool,
    #[serde(default = "default_true")]
    pub enable_reduplication: bool,
    #[serde(default = "default_true")]
    pub enable_phrase_prediction: bool,
    #[serde(default = "default_true")]
    pub enable_dynamic_macros: bool,
    #[serde(default = "default_false")]
    pub enable_bilingual_clitic: bool,
    #[serde(default = "default_false")]
    pub enable_lps_chip_shortcut: bool,
    #[serde(default = "default_true")]
    pub enable_retro_correction: bool,
    #[serde(default = "default_false")]
    pub strict_avro_mode: bool,
    #[serde(default = "default_true")]
    pub enable_pragyan: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixedConfig {
    pub auto_vowel_forming: bool,
    pub auto_chandra_position: bool,
    pub traditional_kar: bool,
    pub old_reph: bool,
    pub numberpad: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    pub horizontal_candidates: bool,
    pub topbar_x: i32,
    pub topbar_y: i32,
    pub dark_mode: bool,
    #[serde(default = "default_true")]
    pub show_candidates: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            active_layout: "Avro Phonetic".to_string(),
            check_updates: true,
            toggle_key: "F12".to_string(),
            show_osd: true,
            auto_dari: true,
            setup_completed: true,
        }
    }
}

impl Default for PhoneticConfig {
    fn default() -> Self {
        Self {
            ai_profile: AiProfile::default(),
            use_dictionary: true,
            include_english: true,
            enter_key_closes_candidate_window: false,
            enable_predictive_next_words: false,
            enable_code_shield: false,
            enable_word_segmentation: false,
            enable_colloquial_dialects: true,
            enable_banglish_shorthand: true,
            enable_reduplication: true,
            enable_phrase_prediction: true,
            enable_dynamic_macros: true,
            enable_bilingual_clitic: false,
            enable_lps_chip_shortcut: false,
            enable_retro_correction: true,
            strict_avro_mode: false,
            enable_pragyan: true,
        }
    }
}

impl Default for FixedConfig {
    fn default() -> Self {
        Self {
            auto_vowel_forming: true,
            auto_chandra_position: true,
            traditional_kar: false,
            old_reph: true,
            numberpad: true,
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            horizontal_candidates: true,
            topbar_x: 200,
            topbar_y: 50,
            dark_mode: true,
            show_candidates: true,
        }
    }
}

impl AppConfig {
    /// Returns true if the layout name selects the Lekhani Phonetic Standard (LPS) grammar.
    pub fn is_lps_layout(layout_name: &str) -> bool {
        let lower = layout_name.to_ascii_lowercase();
        lower.contains("lps") || lower.contains("lekhani phonetic")
    }

    pub fn global_classic_mode(&self) -> bool {
        self.phonetic.strict_avro_mode || self.phonetic.ai_profile == AiProfile::Off
    }

    pub fn effective_classic_mode(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .and_then(|o| o.classic_mode)
            .unwrap_or_else(|| self.global_classic_mode())
    }

    pub fn effective_use_dictionary(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .and_then(|o| o.use_dictionary)
            .unwrap_or(self.phonetic.use_dictionary)
    }

    pub fn effective_include_english(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .and_then(|o| o.include_english)
            .unwrap_or(self.phonetic.include_english)
    }

    pub fn effective_predictive_next_words(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .and_then(|o| o.enable_predictive_next_words)
            .unwrap_or(self.phonetic.enable_predictive_next_words)
    }

    pub fn effective_enter_closes(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .and_then(|o| o.enter_key_closes_candidate_window)
            .unwrap_or(self.phonetic.enter_key_closes_candidate_window)
    }

    pub fn effective_auto_dari(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .and_then(|o| o.auto_dari)
            .unwrap_or(self.general.auto_dari)
    }

    pub fn has_layout_override(&self, layout: &str) -> bool {
        self.layout_overrides
            .get(layout)
            .is_some_and(|o| !o.is_empty())
    }

    pub fn set_layout_override<F: FnOnce(&mut LayoutOverride)>(&mut self, layout: &str, f: F) {
        let entry = self.layout_overrides.entry(layout.to_string()).or_default();
        f(entry);
        if entry.is_empty() {
            self.layout_overrides.remove(layout);
        }
    }

    pub fn clear_layout_override(&mut self, layout: &str) {
        self.layout_overrides.remove(layout);
    }

    pub fn to_suggestion_config(&self) -> lekhani_core::PhoneticSuggestionConfig {
        let active = &self.general.active_layout;
        let classic = self.effective_classic_mode(active);
        let ai_profile = if classic {
            AiProfile::Off
        } else if self.phonetic.ai_profile == AiProfile::Off {
            AiProfile::Balanced
        } else {
            self.phonetic.ai_profile
        };
        lekhani_core::PhoneticSuggestionConfig {
            ai_profile,
            use_dictionary: self.effective_use_dictionary(active),
            include_english: self.effective_include_english(active),
            enable_code_shield: self.phonetic.enable_code_shield,
            enable_word_segmentation: self.phonetic.enable_word_segmentation,
            enable_colloquial_dialects: self.phonetic.enable_colloquial_dialects,
            enable_banglish_shorthand: self.phonetic.enable_banglish_shorthand,
            enable_reduplication: self.phonetic.enable_reduplication,
            enable_phrase_prediction: self.phonetic.enable_phrase_prediction,
            enable_dynamic_macros: self.phonetic.enable_dynamic_macros,
            auto_dari: self.effective_auto_dari(active),
            enable_bilingual_clitic: self.phonetic.enable_bilingual_clitic,
            strict_avro_mode: classic,
            enable_pragyan: self.phonetic.enable_pragyan,
            phonetic_grammar: if Self::is_lps_layout(active) {
                lekhani_core::PhoneticGrammar::Lps
            } else {
                lekhani_core::PhoneticGrammar::AvroClassic
            },
        }
    }

    pub fn apply_to_session(&self, session: &mut lekhani_core::InputSession) {
        session.update_suggestion_config(self.to_suggestion_config());
        session.update_fixed_config(
            self.fixed.auto_vowel_forming,
            self.fixed.auto_chandra_position,
            self.fixed.traditional_kar,
            self.fixed.old_reph,
            self.fixed.numberpad,
        );
    }
}

#[derive(Debug, Clone)]
pub struct ConfigManager {
    config_path: PathBuf,
    data_dir: PathBuf,
    pub config: AppConfig,
    last_config_mtime: Option<std::time::SystemTime>,
    last_autocorrect_mtime: Option<std::time::SystemTime>,
    last_learned_mtime: Option<std::time::SystemTime>,
    last_layout_dir_mtime: Option<std::time::SystemTime>,
}

impl Default for ConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

static SYSTEM_BASE_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Register an explicit base directory (e.g. an in-process DLL's own directory such as
/// `lekhani_tsf.dll` inside `WINWORD.EXE`) so system dictionaries and layouts resolve
/// relative to the Lekhani installation rather than the host executable.
pub fn set_system_base_dir(dir: PathBuf) {
    let _ = SYSTEM_BASE_DIR.set(dir);
}

impl ConfigManager {
    pub fn new() -> Self {
        let proj = ProjectDirs::from(
            "io.github",
            "lekhani",
            crate::platform_windows::APP_PROJECT_NAME,
        );

        let (config_path, data_dir) = if let Some(p) = proj {
            let conf_dir = p.config_dir().to_path_buf();
            let _ = std::fs::create_dir_all(&conf_dir);
            let d_dir = p.data_dir().to_path_buf();
            let _ = std::fs::create_dir_all(&d_dir);
            let _ = std::fs::create_dir_all(d_dir.join("layouts"));
            (conf_dir.join("config.toml"), d_dir)
        } else {
            let base_dir = std::env::var("APPDATA")
                .or_else(|_| std::env::var("USERPROFILE"))
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_else(|_| ".".to_string());
            let (conf, data) = if cfg!(windows) {
                let lekhani_dir = PathBuf::from(&base_dir).join("Lekhani");
                (lekhani_dir.clone(), lekhani_dir)
            } else {
                (
                    PathBuf::from(&base_dir).join(".config/lekhani"),
                    PathBuf::from(&base_dir).join(".local/share/lekhani"),
                )
            };
            let _ = std::fs::create_dir_all(&conf);
            let _ = std::fs::create_dir_all(&data);
            let _ = std::fs::create_dir_all(data.join("layouts"));
            (conf.join("config.toml"), data)
        };

        let mut mgr = Self {
            config_path,
            data_dir,
            config: AppConfig::default(),
            last_config_mtime: None,
            last_autocorrect_mtime: None,
            last_learned_mtime: None,
            last_layout_dir_mtime: None,
        };

        mgr.load();
        mgr
    }

    pub fn load(&mut self) {
        if self.config_path.exists() {
            if let Ok(metadata) = self.config_path.metadata() {
                self.last_config_mtime = metadata.modified().ok();
            }
            if let Ok(content) = std::fs::read_to_string(&self.config_path) {
                if let Ok(conf) = toml::from_str::<AppConfig>(&content) {
                    self.config = conf;
                }
            }
        } else {
            self.config.general.setup_completed = false;
            self.save();
            if let Ok(metadata) = self.config_path.metadata() {
                self.last_config_mtime = metadata.modified().ok();
            }
        }

        let ac_path = self.get_user_autocorrect_path();
        if ac_path.exists() {
            if let Ok(metadata) = ac_path.metadata() {
                self.last_autocorrect_mtime = metadata.modified().ok();
            }
        }

        let learned_path = self.get_user_learned_path();
        if learned_path.exists() {
            if let Ok(metadata) = learned_path.metadata() {
                self.last_learned_mtime = metadata.modified().ok();
            }
        }

        let layout_dir = self.get_user_layout_dir();
        if layout_dir.exists() {
            if let Ok(metadata) = layout_dir.metadata() {
                self.last_layout_dir_mtime = metadata.modified().ok();
            }
        }
    }

    /// Check if config.toml, autocorrect.json, user_learned.bin, or custom layouts have been modified
    pub fn check_and_reload(&mut self) -> bool {
        let mut config_changed = false;
        let mut other_changed = false;

        if let Ok(meta) = self.config_path.metadata() {
            if let Ok(mtime) = meta.modified() {
                if let Some(last) = self.last_config_mtime {
                    if mtime > last {
                        config_changed = true;
                    }
                } else {
                    self.last_config_mtime = Some(mtime);
                }
            }
        }

        let ac_path = self.get_user_autocorrect_path();
        if let Ok(meta) = ac_path.metadata() {
            if let Ok(mtime) = meta.modified() {
                if let Some(last) = self.last_autocorrect_mtime {
                    if mtime > last {
                        other_changed = true;
                        self.last_autocorrect_mtime = Some(mtime);
                    }
                } else {
                    self.last_autocorrect_mtime = Some(mtime);
                }
            }
        }

        let learned_path = self.get_user_learned_path();
        if let Ok(meta) = learned_path.metadata() {
            if let Ok(mtime) = meta.modified() {
                if let Some(last) = self.last_learned_mtime {
                    if mtime > last {
                        other_changed = true;
                        self.last_learned_mtime = Some(mtime);
                    }
                } else {
                    self.last_learned_mtime = Some(mtime);
                }
            }
        }

        let layout_dir = self.get_user_layout_dir();
        if let Ok(meta) = layout_dir.metadata() {
            if let Ok(mtime) = meta.modified() {
                if let Some(last) = self.last_layout_dir_mtime {
                    if mtime > last {
                        other_changed = true;
                        self.last_layout_dir_mtime = Some(mtime);
                    }
                } else {
                    self.last_layout_dir_mtime = Some(mtime);
                }
            }
        }

        if config_changed {
            self.load();
        }
        config_changed || other_changed
    }

    pub fn save(&self) {
        if let Ok(toml_str) = toml::to_string_pretty(&self.config) {
            let _ = lekhani_core::atomic_write_secure(&self.config_path, toml_str.as_bytes());
        }
        #[cfg(target_os = "windows")]
        let _ = write_shared_ime_state(None, true, SHARED_STATE_SOURCE_GUI);
    }

    pub fn get_data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    pub fn get_user_layout_dir(&self) -> PathBuf {
        self.data_dir.join("layouts")
    }

    pub fn get_user_autocorrect_path(&self) -> PathBuf {
        self.data_dir.join("autocorrect.json")
    }

    pub fn get_user_learned_path(&self) -> PathBuf {
        self.data_dir.join("user_learned.bin")
    }

    pub fn get_user_stats_path(&self) -> PathBuf {
        self.data_dir.join("stats.json")
    }

    pub fn get_system_layout_dir() -> PathBuf {
        let mut candidates = Vec::new();

        // 0. Explicit base dir registered by in-process hosts (e.g. lekhani_tsf.dll)
        if let Some(base_dir) = SYSTEM_BASE_DIR.get() {
            candidates.push(base_dir.join("data").join("layouts"));
            candidates.push(base_dir.join("layouts"));
        }

        // 1. Check relative to current executable (installed bundle or target/debug|release)
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                candidates.push(exe_dir.join("data").join("layouts"));
                candidates.push(exe_dir.join("layouts"));
                if let Some(parent) = exe_dir.parent() {
                    candidates.push(parent.join("data").join("layouts"));
                    candidates.push(parent.join("layouts"));
                    if let Some(grandparent) = parent.parent() {
                        candidates.push(grandparent.join("data").join("layouts"));
                    }
                }
            }
        }

        // 2. Local/relative development paths
        candidates.push(PathBuf::from("./data/layouts"));
        candidates.push(PathBuf::from("../data/layouts"));
        candidates.push(PathBuf::from("../../data/layouts"));

        // 3. Linux system paths
        candidates.push(PathBuf::from("/usr/share/lekhani/layouts"));
        candidates.push(PathBuf::from("/usr/local/share/lekhani/layouts"));

        // 4. Windows system/legacy app paths (fallback if not bundled next to exe)
        if let Some(progdata) = std::env::var_os("ProgramData") {
            candidates.push(PathBuf::from(progdata).join("Lekhani").join("layouts"));
        }
        if let Some(localapp) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(PathBuf::from(localapp).join("Lekhani").join("layouts"));
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            candidates.push(PathBuf::from(appdata).join("Lekhani").join("layouts"));
        }

        // Prefer complete modern layout sets (containing lekhani_phonetic.json)
        for c in &candidates {
            if c.exists() && c.join("lekhani_phonetic.json").exists() {
                return c.clone();
            }
        }

        for c in &candidates {
            if c.exists()
                && (c.join("avrophonetic.json").exists() || c.join("Probhat.json").exists())
            {
                return c.clone();
            }
        }

        if let Some(home) = std::env::var_os("HOME") {
            let u = PathBuf::from(home).join(".local/share/lekhani/layouts");
            if u.exists() {
                return u;
            }
        }
        PathBuf::from("./data/layouts")
    }

    pub fn get_system_data_dir() -> PathBuf {
        let mut candidates = Vec::new();

        // 0. Explicit base dir registered by in-process hosts (e.g. lekhani_tsf.dll)
        if let Some(base_dir) = SYSTEM_BASE_DIR.get() {
            candidates.push(base_dir.join("data").join("dictionaries"));
            candidates.push(base_dir.join("data"));
            candidates.push(base_dir.join("dictionaries"));
        }

        // 1. Check relative to current executable (installed bundle or target/debug|release)
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                candidates.push(exe_dir.join("data").join("dictionaries"));
                candidates.push(exe_dir.join("data"));
                candidates.push(exe_dir.join("dictionaries"));
                if let Some(parent) = exe_dir.parent() {
                    candidates.push(parent.join("data").join("dictionaries"));
                    candidates.push(parent.join("data"));
                    if let Some(grandparent) = parent.parent() {
                        candidates.push(grandparent.join("data").join("dictionaries"));
                        candidates.push(grandparent.join("data"));
                    }
                }
            }
        }

        // 2. Local/relative development paths
        candidates.push(PathBuf::from("./data/dictionaries"));
        candidates.push(PathBuf::from("./data"));
        candidates.push(PathBuf::from("../data/dictionaries"));
        candidates.push(PathBuf::from("../data"));
        candidates.push(PathBuf::from("../../data/dictionaries"));
        candidates.push(PathBuf::from("../../data"));

        // 3. Linux system paths
        candidates.push(PathBuf::from("/usr/share/lekhani/data"));
        candidates.push(PathBuf::from("/usr/share/lekhani"));
        candidates.push(PathBuf::from("/usr/local/share/lekhani/data"));
        candidates.push(PathBuf::from("/usr/local/share/lekhani"));

        // 4. User local share
        if let Some(home) = std::env::var_os("HOME") {
            let u_data = PathBuf::from(&home).join(".local/share/lekhani/data");
            if u_data.exists()
                && (u_data.join("dictionary.json").exists()
                    || u_data.join("dictionary.bin").exists()
                    || u_data.join("autocorrect.json").exists())
            {
                return u_data;
            }
            let u_dict = PathBuf::from(&home).join(".local/share/lekhani/dictionaries");
            if u_dict.exists()
                && (u_dict.join("dictionary.json").exists()
                    || u_dict.join("dictionary.bin").exists()
                    || u_dict.join("autocorrect.json").exists())
            {
                return u_dict;
            }
        }

        // 5. Windows system/legacy app paths
        if let Some(progdata) = std::env::var_os("ProgramData") {
            let p = PathBuf::from(progdata).join("Lekhani");
            candidates.push(p.join("data"));
            candidates.push(p.join("dictionaries"));
        }
        if let Some(localapp) = std::env::var_os("LOCALAPPDATA") {
            let p = PathBuf::from(localapp).join("Lekhani");
            candidates.push(p.join("data"));
            candidates.push(p.join("dictionaries"));
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let p = PathBuf::from(appdata).join("Lekhani");
            candidates.push(p.join("data"));
            candidates.push(p.join("dictionaries"));
        }

        for c in &candidates {
            if c.exists()
                && (c.join("dictionary.json").exists()
                    || c.join("dictionary.bin").exists()
                    || c.join("autocorrect.json").exists())
            {
                return c.clone();
            }
        }
        PathBuf::from("/usr/share/lekhani/data")
    }

    /// Export a complete backup bundle (config, autocorrect, learned words, custom layouts, user stats)
    pub fn export_backup<P: AsRef<std::path::Path>>(
        &self,
        dest: P,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut user_autocorrect = std::collections::HashMap::new();
        let ac_path = self.get_user_autocorrect_path();
        if ac_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&ac_path) {
                if let Ok(map) =
                    serde_json::from_str::<std::collections::HashMap<String, String>>(&content)
                {
                    user_autocorrect = map;
                }
            }
        }

        let mut user_learned = None;
        let learned_path = self.get_user_learned_path();
        if learned_path.exists() {
            let learner = lekhani_core::AutonomousLearner::load_from_path(&learned_path);
            if let Ok(val) = serde_json::to_value(&learner) {
                user_learned = Some(val);
            }
        }

        let mut custom_layouts = std::collections::HashMap::new();
        let layout_dir = self.get_user_layout_dir();
        if layout_dir.exists() {
            if let Ok(entries) = std::fs::read_dir(&layout_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                        if let Some(file_name) = path.file_name().and_then(|s| s.to_str()) {
                            if let Ok(content) = std::fs::read_to_string(&path) {
                                custom_layouts.insert(file_name.to_string(), content);
                            }
                        }
                    }
                }
            }
        }

        let mut user_stats = None;
        let stats_path = self.data_dir.join("stats.json");
        if stats_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&stats_path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                    user_stats = Some(val);
                }
            }
        }

        let bundle = BackupBundle {
            version: env!("CARGO_PKG_VERSION").to_string(),
            exported_at: chrono::Local::now().to_rfc3339(),
            config: self.config.clone(),
            user_autocorrect,
            user_learned,
            custom_layouts,
            user_stats,
        };

        let data = serde_json::to_string_pretty(&bundle)?;
        lekhani_core::atomic_write_secure(dest.as_ref(), data.as_bytes())?;
        Ok(())
    }

    /// Import and restore a complete backup bundle
    pub fn import_backup<P: AsRef<std::path::Path>>(
        &mut self,
        src: P,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let content = std::fs::read_to_string(src)?;
        let bundle: BackupBundle = serde_json::from_str(&content)?;

        self.config = bundle.config;
        self.save();

        let ac_path = self.get_user_autocorrect_path();
        let ac_json = serde_json::to_string_pretty(&bundle.user_autocorrect)?;
        lekhani_core::atomic_write_secure(&ac_path, ac_json.as_bytes())?;

        if let Some(learned_val) = bundle.user_learned {
            if let Ok(mut learner) =
                serde_json::from_value::<lekhani_core::AutonomousLearner>(learned_val)
            {
                let learned_path = self.get_user_learned_path();
                learner.dirty = true;
                learner.save_to_path(&learned_path)?;
            }
        }

        let layout_dir = self.get_user_layout_dir();
        std::fs::create_dir_all(&layout_dir)?;
        for (name, content) in bundle.custom_layouts {
            if name.contains("..")
                || name.contains('/')
                || name.contains('\\')
                || name.trim().is_empty()
            {
                return Err(
                    format!("Invalid or suspicious layout file name in backup: {}", name).into(),
                );
            }
            if !name.ends_with(".json") {
                return Err(format!("Layout file must have .json extension: {}", name).into());
            }
            let path_name = std::path::Path::new(&name);
            let file_name = match path_name.file_name() {
                Some(f) if f == std::ffi::OsStr::new(&name) => f,
                _ => return Err(format!("Invalid layout file name in backup: {}", name).into()),
            };
            let p = layout_dir.join(file_name);
            lekhani_core::atomic_write_secure(&p, content.as_bytes())?;
        }

        if let Some(stats_val) = bundle.user_stats {
            let stats_path = self.data_dir.join("stats.json");
            let stats_json = serde_json::to_string_pretty(&stats_val)?;
            lekhani_core::atomic_write_secure(&stats_path, stats_json.as_bytes())?;
        }

        self.load();
        Ok(())
    }
}

/// Loads the system dictionary database and bundled AI models into `session`, preferring
/// compiled `dictionary.bin` for fast binary loading and falling back to `dictionary.json`.
/// Shared by Linux (Fcitx5/IBus) and Windows (TSF/Hook) so every platform loads the same AI stack.
pub fn load_session_database<P: AsRef<std::path::Path>>(
    session: &mut lekhani_core::InputSession,
    system_data: P,
) {
    let dir = system_data.as_ref();
    let loaded_bin = dir.join("dictionary.bin").exists()
        && session
            .phonetic
            .suggestion_engine
            .load_from_dir_with_dict(dir, "dictionary.bin")
            .is_ok();
    if !loaded_bin {
        session.load_database(dir);
    }
    let _ = session
        .phonetic
        .suggestion_engine
        .load_pragyan_from_dir(dir);
    let _ = load_neural_from_dir(session, dir);
    let _ = session
        .phonetic
        .suggestion_engine
        .load_seq2seq_from_dir(dir);
    let pro_path = dir.join("transformer_pro_int8.bin");
    if pro_path.is_file() {
        let _ = session
            .phonetic
            .suggestion_engine
            .load_pro_transformer_from_path(&pro_path);
    }
}

/// Filters out empty, pure-punctuation, or stray single-char ASCII tokens from post-Space
/// next-word prediction strips so only meaningful words appear.
pub fn filter_prediction_candidates(cands: &[String]) -> Vec<String> {
    cands
        .iter()
        .filter(|s| {
            let t = s.trim();
            if t.is_empty() {
                return false;
            }
            let char_count = t.chars().count();
            if char_count == 1 && t.is_ascii() {
                return false;
            }
            !t.chars().all(|c| c.is_ascii_punctuation())
        })
        .cloned()
        .collect()
}

/// Loads `bengali_gru_v2.bin` + `bengali_vocab_v2.json` from `dir` into `session`
/// so in-process hosts (e.g. Word/Notepad TSF) get MicroGRU neural context prediction
/// without relying on process CWD or environment variables.
pub fn load_neural_from_dir<P: AsRef<std::path::Path>>(
    session: &mut lekhani_core::InputSession,
    dir: P,
) -> bool {
    let dir = dir.as_ref();
    let p_model = dir.join("bengali_gru_v2.bin");
    let p_vocab = dir.join("bengali_vocab_v2.json");
    if !p_model.is_file() || !p_vocab.is_file() {
        return false;
    }
    let (Ok(model), Ok(vocab)) = (
        lekhani_neural::MicroGruModel::load_binary(&p_model),
        lekhani_neural::BpeVocabulary::load_json(&p_vocab),
    ) else {
        return false;
    };
    if model.vocab_size() != vocab.len() {
        return false;
    }
    let Ok(pred) = lekhani_neural::NeuralContextPredictor::try_new(
        std::sync::Arc::new(model),
        std::sync::Arc::new(vocab),
    ) else {
        return false;
    };
    session
        .phonetic
        .suggestion_engine
        .set_neural_predictor(std::sync::Arc::new(pred));
    true
}

/// Dirty-checked background persistence for learned weights and typing stats.
/// Returns immediately so keystroke/focus handlers never stall on disk I/O or AV scans.
/// Shared process-wide `BigramMemoryStore` backed by `user_bigram_memory.json` beside `user_learned.json`.
pub fn bigram_memory_store() -> &'static lekhani_core::phonetic::BigramMemoryStore {
    static STORE: std::sync::OnceLock<lekhani_core::phonetic::BigramMemoryStore> =
        std::sync::OnceLock::new();
    STORE.get_or_init(lekhani_core::phonetic::BigramMemoryStore::default)
}

/// Loads bounded contextual bigram memory from `user_bigram_memory.json` beside `user_learned.json`.
pub fn load_bigram_memory(config_mgr: &ConfigManager) {
    let user_learned = config_mgr.get_user_learned_path();
    let learner_str = user_learned.to_string_lossy();
    bigram_memory_store().load_beside(&learner_str);
}

/// Records a context-scoped preference `(prev_word, raw_input) -> choice`.
pub fn record_bigram_choice(prev_word: &str, raw_input: &str, choice: &str) {
    bigram_memory_store().record(prev_word, raw_input, choice);
}

/// Looks up a context-scoped preference for `(prev_word, raw_input)`.
pub fn lookup_bigram_choice(prev_word: Option<&str>, raw_input: &str) -> Option<String> {
    let lower = raw_input.to_lowercase();
    bigram_memory_store().lookup(prev_word, raw_input, &lower)
}

/// Promotes a remembered contextual `(prev_word, raw_input) -> choice` candidate
/// to index `0` inside `session.phonetic.current_candidates` so the UI and commit index
/// always stay in sync.
pub fn boost_session_bigram_memory(session: &mut lekhani_core::InputSession) {
    if session.active_layout_type != lekhani_core::ActiveLayoutType::Phonetic
        || session.is_prediction_mode()
        || session.phonetic.current_candidates.len() < 2
    {
        return;
    }
    let raw = session.get_auxiliary_text().to_string();
    let prev = session.phonetic.last_committed_word.as_deref();
    if let Some(preferred) = lookup_bigram_choice(prev, &raw) {
        if let Some(pos) = session
            .phonetic
            .current_candidates
            .iter()
            .position(|c| c == &preferred)
        {
            if pos > 0 {
                let item = session.phonetic.current_candidates.remove(pos);
                session.phonetic.current_candidates.insert(0, item);
            }
        }
    }
}

/// Commits candidate `idx`, recording `(prev_word, raw_input) -> chosen` into
/// `BigramMemoryStore` when committing an active phonetic word with a preceding word.
pub fn commit_with_bigram_memory(
    session: &mut lekhani_core::InputSession,
    idx: usize,
) -> Option<String> {
    let should_record = session.active_layout_type == lekhani_core::ActiveLayoutType::Phonetic
        && !session.is_prediction_mode();
    let (prev_word, raw_input) = if should_record {
        let raw = session.get_auxiliary_text().to_string();
        if raw.is_empty() {
            (None, String::new())
        } else {
            (session.phonetic.last_committed_word.clone(), raw)
        }
    } else {
        (None, String::new())
    };
    let committed = session.commit(idx)?;
    if let Some(prev) = prev_word {
        record_bigram_choice(&prev, &raw_input, &committed);
    }
    Some(committed)
}

/// Saves `BigramMemoryStore` beside `user_learned` if dirty.
pub fn save_bigram_memory_if_dirty(user_learned: &std::path::Path) {
    let store = bigram_memory_store();
    if store.is_dirty() {
        let learner_str = user_learned.to_string_lossy();
        store.save_beside(&learner_str);
    }
}

pub fn flush_learned_async(session: &lekhani_core::InputSession, config_mgr: &ConfigManager) {
    let is_dirty = session
        .phonetic
        .suggestion_engine
        .database
        .learner
        .read()
        .map(|l| l.dirty)
        .unwrap_or(false);
    let bigram_dirty = bigram_memory_store().is_dirty();
    let stats_clone = session.get_stats();
    let has_stats = stats_clone.total_keystrokes > 0 || stats_clone.total_words_typed > 0;
    if !is_dirty && !bigram_dirty && !has_stats {
        return;
    }
    let learner_arc = session.phonetic.suggestion_engine.database.learner.clone();
    let user_learned = config_mgr.get_user_learned_path();
    let stats_path = config_mgr.get_user_stats_path();
    let _ = std::thread::Builder::new()
        .name("lekhani-persist".to_string())
        .spawn(move || {
            if has_stats {
                static LAST_FLUSHED: std::sync::OnceLock<
                    std::sync::Mutex<Option<lekhani_core::ngram::UserStats>>,
                > = std::sync::OnceLock::new();
                let baseline_mtx = LAST_FLUSHED.get_or_init(|| std::sync::Mutex::new(None));
                let mut baseline_guard = baseline_mtx.lock().unwrap_or_else(|e| e.into_inner());

                // Serialize cross-process stats.json read-modify-write on Windows with a named mutex.
                #[cfg(target_os = "windows")]
                let _stats_file_guard = {
                    use windows_sys::Win32::Foundation::{
                        CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0,
                    };
                    use windows_sys::Win32::System::Threading::{
                        CreateMutexW, ReleaseMutex, WaitForSingleObject,
                    };
                    struct StatsMutexGuard {
                        handle: windows_sys::Win32::Foundation::HANDLE,
                        owned: bool,
                    }
                    impl Drop for StatsMutexGuard {
                        fn drop(&mut self) {
                            if !self.handle.is_null() {
                                unsafe {
                                    if self.owned {
                                        ReleaseMutex(self.handle);
                                    }
                                    CloseHandle(self.handle);
                                }
                            }
                        }
                    }
                    let name: Vec<u16> = crate::platform_windows::WINDOWS_STATS_WRITE_MUTEX
                        .encode_utf16()
                        .collect();
                    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
                    let wait = if !handle.is_null() {
                        unsafe { WaitForSingleObject(handle, 500) }
                    } else {
                        u32::MAX
                    };
                    let owned = wait == WAIT_OBJECT_0 || wait == WAIT_ABANDONED;
                    StatsMutexGuard { handle, owned }
                };

                // Serialize cross-process stats.json read-modify-write on Unix with an advisory file lock.
                #[cfg(unix)]
                let _stats_file_guard = {
                    let lock_path = stats_path.with_file_name("stats.lock");
                    if let Some(parent) = lock_path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    std::fs::OpenOptions::new()
                        .create(true)
                        .truncate(false)
                        .read(true)
                        .write(true)
                        .open(&lock_path)
                        .ok()
                        .inspect(|file| {
                            let _ = file.lock();
                        })
                };

                let mut on_disk = lekhani_core::ngram::UserStats::load_from_path(&stats_path);

                let prev = baseline_guard.as_ref();
                let dk = stats_clone
                    .total_keystrokes
                    .saturating_sub(prev.map_or(0, |p| p.total_keystrokes));
                let dw = stats_clone
                    .total_words_typed
                    .saturating_sub(prev.map_or(0, |p| p.total_words_typed));
                let ds = stats_clone
                    .keystrokes_saved
                    .saturating_sub(prev.map_or(0, |p| p.keystrokes_saved));

                if dk > 0 || dw > 0 || ds > 0 {
                    on_disk.total_keystrokes += dk;
                    on_disk.total_words_typed += dw;
                    on_disk.keystrokes_saved += ds;
                    for (w, &cur_cnt) in &stats_clone.top_words {
                        let prev_cnt = prev.and_then(|p| p.top_words.get(w)).copied().unwrap_or(0);
                        let delta = cur_cnt.saturating_sub(prev_cnt);
                        if delta > 0 {
                            *on_disk.top_words.entry(w.clone()).or_insert(0) += delta;
                        }
                    }
                    for (&ch, &cur_cnt) in &stats_clone.char_frequencies {
                        let prev_cnt = prev
                            .and_then(|p| p.char_frequencies.get(&ch))
                            .copied()
                            .unwrap_or(0);
                        let delta = cur_cnt.saturating_sub(prev_cnt);
                        if delta > 0 {
                            *on_disk.char_frequencies.entry(ch).or_insert(0) += delta;
                        }
                    }
                    for (w, &ts) in &stats_clone.word_last_seen {
                        let entry = on_disk.word_last_seen.entry(w.clone()).or_insert(0);
                        if ts > *entry {
                            *entry = ts;
                        }
                    }
                    let _ = on_disk.save_to_path(&stats_path);
                    *baseline_guard = Some(stats_clone);
                }
            }
            if is_dirty {
                if let Ok(mut l) = learner_arc.write() {
                    let _ = l.save_to_path(&user_learned);
                }
            }
            if bigram_dirty {
                save_bigram_memory_if_dirty(&user_learned);
            }
        });
}

/// Shared IME session bootstrap helper for desktop backends (Windows TSF, Windows Hook, etc.).
/// Loads dictionary, Pragyan unit LM, MicroGRU neural predictor, user autocorrect, user learned
/// weights, stats, applies config, and sets the active layout.
pub fn init_session_from_config(
    config_mgr: &ConfigManager,
    layout_mgr: &LayoutManager,
    layout_name: &str,
) -> lekhani_core::InputSession {
    let system_data = ConfigManager::get_system_data_dir();
    // Ensure in-process hosts (e.g. WINWORD.EXE / Notepad.exe TSF) resolve installed
    // AI assets via lekhani-ai's env-var overrides when not explicitly configured.
    if std::env::var_os("LEKHANI_MODELS_DIR").is_none() && system_data.is_dir() {
        std::env::set_var("LEKHANI_MODELS_DIR", &system_data);
    }
    let lm_path = system_data.join("bengali_lm.bin");
    if std::env::var_os("LEKHANI_LM_PATH").is_none() && lm_path.is_file() {
        std::env::set_var("LEKHANI_LM_PATH", &lm_path);
    }
    let emb_path = system_data.join("bengali_embeddings.bin");
    if std::env::var_os("LEKHANI_EMBEDDINGS_PATH").is_none() && emb_path.is_file() {
        std::env::set_var("LEKHANI_EMBEDDINGS_PATH", &emb_path);
    }

    let mut session = lekhani_core::InputSession::new();
    load_session_database(&mut session, &system_data);
    session.load_user_autocorrect(config_mgr.get_user_autocorrect_path());
    session.load_user_learned(config_mgr.get_user_learned_path());
    load_bigram_memory(config_mgr);
    // Keep per-process session stats starting at 0 so `flush_learned_async` only adds
    // new deltas onto `stats.json` (loading disk totals here caused exponential 2^N doubling!).
    config_mgr.config.apply_to_session(&mut session);

    if let Some(info) = layout_mgr.get_layout(layout_name) {
        if let Some(json) = layout_mgr.load_layout_json(layout_name) {
            let layout_type = if info.layout_type == "fixed" {
                lekhani_core::ActiveLayoutType::Fixed
            } else {
                lekhani_core::ActiveLayoutType::Phonetic
            };
            session.set_layout(layout_type, &json);
        }
    }
    session
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub version: String,
    pub exported_at: String,
    pub config: AppConfig,
    pub user_autocorrect: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub user_learned: Option<serde_json::Value>,
    pub custom_layouts: std::collections::HashMap<String, String>,
    pub user_stats: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_general_config_defaults_and_backward_compatibility() {
        let legacy_toml = r#"
            [general]
            active_layout = "Avro Phonetic"
            check_updates = true

            [phonetic]
            use_dictionary = true
            include_english = true
            enter_key_closes_candidate_window = false

            [fixed]
            auto_vowel_forming = true
            auto_chandra_position = true
            traditional_kar = false
            old_reph = true
            numberpad = true

            [ui]
            horizontal_candidates = true
            topbar_x = 200
            topbar_y = 50
            dark_mode = true
        "#;

        let config: AppConfig = toml::from_str(legacy_toml).expect("Should parse legacy config");
        assert_eq!(config.general.toggle_key, "F12");
        assert!(config.general.show_osd);
        assert!(config.general.auto_dari);
        assert!(!config.phonetic.enable_code_shield);
        assert!(!config.phonetic.enable_word_segmentation);
        assert!(config.phonetic.enable_colloquial_dialects);
        assert!(config.phonetic.enable_banglish_shorthand);
        assert!(config.phonetic.enable_reduplication);
        assert!(config.phonetic.enable_phrase_prediction);
        assert!(config.phonetic.enable_dynamic_macros);
    }

    #[test]
    fn test_layout_discovery_and_distinct_mappings() {
        let mut layout_mgr = LayoutManager::new();
        let system_dir = ConfigManager::get_system_layout_dir();
        layout_mgr.discover_layouts(system_dir, std::path::PathBuf::from("/nonexistent"));
        let layouts = layout_mgr.get_layout_list();
        assert!(
            layouts.len() >= 6,
            "Should discover at least 6 layouts, got: {:?}",
            layouts
        );
        for name in &layouts {
            let json = layout_mgr.load_layout_json(name);
            assert!(json.is_some(), "Layout '{}' should have valid JSON", name);
        }
    }

    #[test]
    fn test_layout_cycle_next() {
        let mut layout_mgr = LayoutManager::new();
        let system_dir = ConfigManager::get_system_layout_dir();
        layout_mgr.discover_layouts(system_dir, std::path::PathBuf::from("/nonexistent"));
        let layouts = layout_mgr.get_layout_list();
        assert!(layouts.len() >= 2);

        let first = &layouts[0];
        let next = layout_mgr
            .get_next_layout(first)
            .expect("Next layout should exist");
        assert_eq!(next, layouts[1]);

        let last = &layouts[layouts.len() - 1];
        let wrapped = layout_mgr
            .get_next_layout(last)
            .expect("Next layout should wrap");
        assert_eq!(wrapped, layouts[0]);
    }

    #[test]
    fn test_backup_bundle_export_import() {
        let temp_dir = std::env::temp_dir().join(format!(
            "lekhani_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&temp_dir);
        let conf_dir = temp_dir.join("config");
        let data_dir = temp_dir.join("data");
        let _ = std::fs::create_dir_all(&conf_dir);
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(data_dir.join("layouts"));

        let mut cm = ConfigManager {
            config_path: conf_dir.join("config.toml"),
            data_dir: data_dir.clone(),
            config: AppConfig::default(),
            last_config_mtime: None,
            last_autocorrect_mtime: None,
            last_learned_mtime: None,
            last_layout_dir_mtime: None,
        };

        cm.config.general.toggle_key = "F11".to_string();
        cm.config.phonetic.enable_phrase_prediction = false;
        cm.save();

        // Populate user autocorrect
        let ac_path = cm.get_user_autocorrect_path();
        let mut map = std::collections::HashMap::new();
        map.insert("amr".to_string(), "আমার".to_string());
        let _ = std::fs::write(&ac_path, serde_json::to_string(&map).unwrap());

        // Populate user learned
        let learned_path = cm.get_user_learned_path();
        let mut learner = lekhani_core::AutonomousLearner::new();
        learner.learned_words.insert("বাংলাদেশ".to_string());
        learner.dirty = true;
        learner.save_to_path(&learned_path).unwrap();

        // Export backup
        let backup_path = temp_dir.join("backup.json");
        cm.export_backup(&backup_path)
            .expect("Export should succeed");
        assert!(backup_path.exists());

        // Mutate current state
        cm.config.general.toggle_key = "F12".to_string();
        cm.config.phonetic.enable_phrase_prediction = true;
        cm.save();
        let _ = std::fs::write(&ac_path, "{}");
        let _ = std::fs::write(&learned_path, "{}");

        // Import backup
        cm.import_backup(&backup_path)
            .expect("Import should succeed");

        // Validate restored state
        assert_eq!(cm.config.general.toggle_key, "F11");
        assert!(!cm.config.phonetic.enable_phrase_prediction);

        let restored_ac: std::collections::HashMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(&ac_path).unwrap()).unwrap();
        assert_eq!(restored_ac.get("amr"), Some(&"আমার".to_string()));

        let restored_learner = lekhani_core::AutonomousLearner::load_from_path(&learned_path);
        assert!(restored_learner.learned_words.contains("বাংলাদেশ"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_backup_import_rejects_path_traversal() {
        let temp_dir = std::env::temp_dir().join(format!(
            "lekhani_settings_test_traversal_{}",
            std::process::id()
        ));
        let conf_dir = temp_dir.join("config");
        let data_dir = temp_dir.join("data");
        let _ = std::fs::create_dir_all(&conf_dir);
        let _ = std::fs::create_dir_all(&data_dir);

        let mut cm = ConfigManager {
            config_path: conf_dir.join("config.toml"),
            data_dir: data_dir.clone(),
            config: AppConfig::default(),
            last_config_mtime: None,
            last_autocorrect_mtime: None,
            last_learned_mtime: None,
            last_layout_dir_mtime: None,
        };

        let mut malicious_layouts = std::collections::HashMap::new();
        malicious_layouts.insert("../../evil.json".to_string(), "{}".to_string());

        let bundle = BackupBundle {
            version: "1.0.0".to_string(),
            exported_at: "2026-09-24T00:00:00Z".to_string(),
            config: AppConfig::default(),
            user_autocorrect: std::collections::HashMap::new(),
            user_learned: None,
            custom_layouts: malicious_layouts,
            user_stats: None,
        };

        let backup_path = temp_dir.join("malicious_backup.json");
        std::fs::write(&backup_path, serde_json::to_string(&bundle).unwrap()).unwrap();

        let result = cm.import_backup(&backup_path);
        assert!(
            result.is_err(),
            "Backup import must reject path traversal attempt"
        );
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_lps_layout_selection() {
        assert!(AppConfig::is_lps_layout("Lekhani Phonetic (LPS)"));
        assert!(AppConfig::is_lps_layout("lps"));
        assert!(!AppConfig::is_lps_layout("Avro Phonetic"));
        assert!(!AppConfig::is_lps_layout("Lekhani প্রবাহ (Flow)"));

        let mut cfg = AppConfig::default();
        assert_eq!(
            cfg.to_suggestion_config().phonetic_grammar,
            lekhani_core::PhoneticGrammar::AvroClassic
        );
        cfg.general.active_layout = "Lekhani Phonetic (LPS)".to_string();
        assert_eq!(
            cfg.to_suggestion_config().phonetic_grammar,
            lekhani_core::PhoneticGrammar::Lps
        );
    }

    #[test]
    fn test_layout_overrides_isolation_and_reset() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.effective_classic_mode("Avro Phonetic"));
        assert!(!cfg.effective_classic_mode("Lekhani Phonetic (LPS)"));

        cfg.set_layout_override("Avro Phonetic", |o| {
            o.classic_mode = Some(true);
            o.use_dictionary = Some(false);
        });
        assert!(cfg.has_layout_override("Avro Phonetic"));
        assert!(!cfg.has_layout_override("Lekhani Phonetic (LPS)"));
        assert!(cfg.effective_classic_mode("Avro Phonetic"));
        assert!(!cfg.effective_use_dictionary("Avro Phonetic"));
        assert!(!cfg.effective_classic_mode("Lekhani Phonetic (LPS)"));
        assert!(cfg.effective_use_dictionary("Lekhani Phonetic (LPS)"));

        // Global default remains untouched
        assert!(!cfg.global_classic_mode());
        assert!(cfg.phonetic.use_dictionary);

        // Switching active layout resolves its own override
        cfg.general.active_layout = "Avro Phonetic".to_string();
        let avro_sc = cfg.to_suggestion_config();
        assert!(avro_sc.strict_avro_mode);
        assert!(!avro_sc.use_dictionary);

        cfg.general.active_layout = "Lekhani Phonetic (LPS)".to_string();
        let lps_sc = cfg.to_suggestion_config();
        assert!(!lps_sc.strict_avro_mode);
        assert!(lps_sc.use_dictionary);

        cfg.clear_layout_override("Avro Phonetic");
        assert!(!cfg.has_layout_override("Avro Phonetic"));
        assert!(!cfg.effective_classic_mode("Avro Phonetic"));
    }

    #[test]
    fn test_bigram_memory_record_lookup_and_clear() {
        let _guard = BIGRAM_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        bigram_memory_store().clear();
        record_bigram_choice("আমি", "pora", "পড়া");
        assert_eq!(
            lookup_bigram_choice(Some("আমি"), "pora").as_deref(),
            Some("পড়া")
        );
        // Case-insensitive raw input match
        assert_eq!(
            lookup_bigram_choice(Some("আমি"), "PORA").as_deref(),
            Some("পড়া")
        );
        // Different previous word must NOT leak
        assert_eq!(lookup_bigram_choice(Some("জামা"), "pora"), None);
        assert_eq!(lookup_bigram_choice(None, "pora"), None);
        assert!(bigram_memory_store().is_dirty());

        // Clear wipes memory and resets dirty flag
        bigram_memory_store().clear();
        assert_eq!(lookup_bigram_choice(Some("আমি"), "pora"), None);
        assert!(!bigram_memory_store().is_dirty());
    }

    #[test]
    fn test_ipc_codec_roundtrip_and_fuzz_resilience() {
        let messages = vec![
            TsfIpcMessage::ShowCandidates {
                aux: "amader".to_string(),
                candidates: vec!["আমাদের".into(), "আমার".into(), "😍".into()],
                selected: 0,
                horizontal: true,
                anchor_rect: Some([-1280, -40, -1270, -18]),
            },
            TsfIpcMessage::ShowCandidates {
                aux: String::new(),
                candidates: vec![],
                selected: usize::MAX,
                horizontal: false,
                anchor_rect: None,
            },
            TsfIpcMessage::HideCandidates,
            TsfIpcMessage::Toast {
                title: "সংশোধিত".to_string(),
                subtitle: "আছি → আছে".to_string(),
            },
            TsfIpcMessage::ModeChanged {
                is_bengali: true,
                layout_name: "Avro Phonetic".to_string(),
                show_osd: true,
            },
            TsfIpcMessage::TipFocus {
                fg_hwnd: 0x1234_5678,
                active: true,
            },
        ];

        let mut buf = Vec::new();
        for msg in &messages {
            msg.encode_ipc(&mut buf);
            let decoded = TsfIpcMessage::decode_ipc(&buf);
            assert!(decoded.is_some(), "roundtrip failed for valid IPC frame");
            // Every strict prefix truncation must cleanly return None (never panic)
            for len in 0..buf.len() {
                assert!(TsfIpcMessage::decode_ipc(&buf[..len]).is_none());
            }
        }

        // Deterministic PRNG fuzz: 500 random / hostile byte slices must never panic
        let mut seed: u64 = 0xCAFE_BABE_1234_5678;
        let mut next_u8 = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 33) as u8
        };
        for i in 0..500usize {
            let len = (i * 17) % 128;
            let noise: Vec<u8> = (0..len).map(|_| next_u8()).collect();
            let _ = TsfIpcMessage::decode_ipc(&noise);
        }
        // Oversized length prefix must not OOM or panic
        let evil = [1u8, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF];
        assert!(TsfIpcMessage::decode_ipc(&evil).is_none());
    }

    #[test]
    fn test_bigram_memory_capacity_and_unicode_fuzz() {
        let _guard = BIGRAM_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        bigram_memory_store().clear();
        for i in 0..700 {
            let prev = format!("পূর্ব_{i}");
            let raw = format!("InPut_{i}");
            let choice = format!("শব্দ_{i}\u{200D}😀");
            record_bigram_choice(&prev, &raw, &choice);
        }
        // Empty inputs must be safely ignored
        record_bigram_choice("", "ami", "আমি");
        record_bigram_choice("আমি", "", "আমি");
        record_bigram_choice("আমি", "ami", "");
        assert_eq!(lookup_bigram_choice(Some(""), "ami"), None);
        assert_eq!(lookup_bigram_choice(Some("আমি"), ""), None);
        bigram_memory_store().clear();
    }

    static BIGRAM_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn test_config_corrupted_toml_graceful() {
        for bad in [
            "",
            "not valid toml === {{{",
            "general = 12345",
            "[platform.windows]\nprefer_tsf = \"maybe\"",
            "\0\0\0\0",
        ] {
            let parsed = toml::from_str::<AppConfig>(bad);
            // Must return Err cleanly (or default on empty), never panic
            if !bad.is_empty() {
                assert!(parsed.is_err());
            }
        }
    }
}
