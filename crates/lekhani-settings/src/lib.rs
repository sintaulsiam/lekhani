//! Lekhani Settings & Configuration Engine

pub mod layout;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use layout::{
    get_layout_rows, layouts_match, short_layout_label, LayoutInfo, LayoutManager, FLAGSHIP_LAYOUTS,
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
    #[serde(default)]
    pub indicator_mode: WindowsIndicatorMode,
}

impl Default for WindowsConfig {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            prefer_tsf: true,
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
        let display_server = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
            if desktop.is_empty() {
                "Wayland".to_string()
            } else {
                format!("Wayland ({desktop})")
            }
        } else if std::env::var_os("DISPLAY").is_some() {
            "X11".to_string()
        } else {
            "Unknown".to_string()
        };

        let fcitx_running = std::process::Command::new("fcitx5-remote")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let ibus_running = std::process::Command::new("ibus")
            .arg("address")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        let active_ime = match (fcitx_running, ibus_running) {
            (true, _) => "Fcitx5 (Running)".to_string(),
            (false, true) => "IBus (Running)".to_string(),
            (false, false) => "Not running".to_string(),
        };

        PlatformDiagnostics {
            os_name: "Linux",
            display_server,
            active_ime,
            autostart_enabled: config.platform.linux.autostart,
        }
    }
    #[cfg(target_os = "windows")]
    {
        let tsf_reg = is_windows_tsf_registered();
        let active_ime = match (config.platform.windows.prefer_tsf, tsf_reg) {
            (true, true) => "TSF (Active)".to_string(),
            (true, false) => "Compatibility Hook (TSF Not Registered)".to_string(),
            (false, _) => "Compatibility Hook".to_string(),
        };
        PlatformDiagnostics {
            os_name: "Windows",
            display_server: "Win32 / DWM".to_string(),
            active_ime,
            autostart_enabled: config.platform.windows.start_with_windows,
        }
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

pub fn is_linux_tray_running() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("pgrep")
            .args(["-x", "lekhani-gui"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub fn toggle_linux_tray() -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        if is_linux_tray_running() {
            let _ = std::process::Command::new("pkill")
                .args(["-x", "lekhani-gui"])
                .status();
            Ok(false)
        } else {
            let cmd = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("lekhani-gui")))
                .filter(|p| p.exists())
                .unwrap_or_else(|| PathBuf::from("lekhani-gui"));
            std::process::Command::new(cmd)
                .spawn()
                .map_err(|e| format!("Failed to start lekhani-gui: {e}"))?;
            Ok(true)
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Only supported on Linux".to_string())
    }
}

pub fn set_linux_tray_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let base_dirs = directories::BaseDirs::new()
            .ok_or_else(|| "Could not resolve home directory".to_string())?;
        let autostart_dir = base_dirs.config_dir().join("autostart");
        let desktop_path = autostart_dir.join("io.github.lekhani.tray.desktop");
        if enabled {
            std::fs::create_dir_all(&autostart_dir)
                .map_err(|e| format!("Failed to create autostart dir: {e}"))?;
            let content = "[Desktop Entry]\nType=Application\nName=Lekhani Tray\nExec=lekhani-gui\nIcon=lekhani\nTerminal=false\nX-GNOME-Autostart-enabled=true\n";
            std::fs::write(&desktop_path, content)
                .map_err(|e| format!("Failed to write autostart entry: {e}"))?;
        } else if desktop_path.exists() {
            std::fs::remove_file(&desktop_path)
                .map_err(|e| format!("Failed to remove autostart entry: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = enabled;
        Ok(())
    }
}

pub fn reload_linux_ime(backend: LinuxImeBackend) -> Result<&'static str, String> {
    #[cfg(target_os = "linux")]
    {
        let use_fcitx = match backend {
            LinuxImeBackend::Fcitx5 => true,
            LinuxImeBackend::IBus => false,
            LinuxImeBackend::Auto => std::process::Command::new("fcitx5-remote")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false),
        };
        if use_fcitx {
            let status = std::process::Command::new("fcitx5-remote")
                .arg("-r")
                .status()
                .map_err(|e| format!("fcitx5-remote failed: {e}"))?;
            if status.success() {
                return Ok("Reloaded Fcitx5");
            }
            return Err("fcitx5-remote -r returned non-zero".to_string());
        } else {
            let status = std::process::Command::new("ibus")
                .arg("restart")
                .status()
                .map_err(|e| format!("ibus restart failed: {e}"))?;
            if status.success() {
                return Ok("Restarted IBus");
            }
            return Err("ibus restart returned non-zero".to_string());
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = backend;
        Err("Only supported on Linux".to_string())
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

impl ConfigManager {
    pub fn new() -> Self {
        let proj = ProjectDirs::from("io.github", "lekhani", "lekhani");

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
        let mut changed = false;

        if let Ok(meta) = self.config_path.metadata() {
            if let Ok(mtime) = meta.modified() {
                if let Some(last) = self.last_config_mtime {
                    if mtime > last {
                        changed = true;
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
                        changed = true;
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
                        changed = true;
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
                        changed = true;
                    }
                } else {
                    self.last_layout_dir_mtime = Some(mtime);
                }
            }
        }

        if changed {
            self.load();
        }
        changed
    }

    pub fn save(&self) {
        if let Ok(toml_str) = toml::to_string_pretty(&self.config) {
            let _ = lekhani_core::atomic_write_secure(&self.config_path, toml_str.as_bytes());
        }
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

/// Shared IME session bootstrap helper for desktop backends (Windows TSF, Windows Hook, etc.).
/// Loads dictionary, user autocorrect, user learned weights, applies config, and sets the active layout.
pub fn init_session_from_config(
    config_mgr: &ConfigManager,
    layout_mgr: &LayoutManager,
    layout_name: &str,
) -> lekhani_core::InputSession {
    let mut session = lekhani_core::InputSession::new();
    let system_data = ConfigManager::get_system_data_dir();
    session.load_database(&system_data);
    session.load_user_autocorrect(config_mgr.get_user_autocorrect_path());
    session.load_user_learned(config_mgr.get_user_learned_path());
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

pub const WINDOWS_SETTINGS_MUTEX: &str = "Local\\LekhaniSettingsSingleton\0";
pub const WINDOWS_SETTINGS_WAKE_EVENT: &str = "Local\\LekhaniSettingsWakeEvent\0";
pub const WINDOWS_GUI_MUTEX: &str = "Local\\LekhaniGuiSingleton\0";
pub const WINDOWS_GUI_EXIT_EVENT: &str = "Local\\LekhaniGuiExitEvent\0";
pub const WINDOWS_TSF_IPC_WINDOW: &str = "LekhaniCandidateIpc\0";
pub const WINDOWS_TSF_IPC_MAGIC: usize = 0x4C4B_5453; // 'LKTS'

#[cfg(target_os = "windows")]
fn resolve_windows_gui_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("lekhani-gui.exe")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("lekhani-gui.exe"))
}

/// Returns `true` when the Windows `lekhani-gui.exe` background service is running.
pub fn is_windows_service_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::OpenMutexW;
        const SYNCHRONIZE_ACCESS: u32 = 0x0010_0000;
        let name: Vec<u16> = WINDOWS_GUI_MUTEX.encode_utf16().collect();
        unsafe {
            let h = OpenMutexW(SYNCHRONIZE_ACCESS, 0, name.as_ptr());
            if !h.is_null() {
                CloseHandle(h);
                true
            } else {
                false
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Start `lekhani-gui.exe` on Windows if not already running.
pub fn start_windows_service() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if is_windows_service_running() {
            return Ok(());
        }
        let exe = resolve_windows_gui_exe();
        std::process::Command::new(exe)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to start lekhani-gui.exe: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Only supported on Windows".to_string())
    }
}

/// Gracefully stop the running `lekhani-gui.exe` service on Windows.
pub fn stop_windows_service() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
        let ev_name: Vec<u16> = WINDOWS_GUI_EXIT_EVENT.encode_utf16().collect();
        unsafe {
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
            if ev.is_null() {
                return Err("Lekhani service is not running".to_string());
            }
            let ok = SetEvent(ev) != 0;
            CloseHandle(ev);
            if !ok {
                return Err("Failed to signal Lekhani service exit".to_string());
            }
        }
        for _ in 0..25 {
            if !is_windows_service_running() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Only supported on Windows".to_string())
    }
}

/// Returns `true` if Windows Run-key startup entry for `Lekhani` is present.
pub fn is_windows_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        };
        unsafe {
            let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
                .encode_utf16()
                .collect();
            let value_name: Vec<u16> = "Lekhani\0".encode_utf16().collect();
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey)
                == ERROR_SUCCESS
            {
                let mut data_type = 0;
                let mut data_len = 0;
                let res = RegQueryValueExW(
                    hkey,
                    value_name.as_ptr(),
                    std::ptr::null_mut(),
                    &mut data_type,
                    std::ptr::null_mut(),
                    &mut data_len,
                );
                RegCloseKey(hkey);
                res == ERROR_SUCCESS && data_len > 0
            } else {
                false
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Enable or disable `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Lekhani` pointing to `lekhani-gui.exe`.
pub fn set_windows_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
            KEY_WRITE, REG_SZ,
        };
        unsafe {
            let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
                .encode_utf16()
                .collect();
            let value_name: Vec<u16> = "Lekhani\0".encode_utf16().collect();
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey)
                != ERROR_SUCCESS
            {
                return Err("Could not open Windows startup registry key".to_string());
            }
            let res = if enabled {
                let exe = resolve_windows_gui_exe();
                let path_str = format!("\"{}\" --tray\0", exe.to_string_lossy());
                let path_utf16: Vec<u16> = path_str.encode_utf16().collect();
                if RegSetValueExW(
                    hkey,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    path_utf16.as_ptr() as *const u8,
                    (path_utf16.len() * 2) as u32,
                ) == ERROR_SUCCESS
                {
                    Ok(())
                } else {
                    Err("Failed to write Windows startup entry".to_string())
                }
            } else {
                let _ = RegDeleteValueW(hkey, value_name.as_ptr());
                Ok(())
            };
            RegCloseKey(hkey);
            res
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum TsfIpcMessage {
    ShowCandidates {
        aux: String,
        candidates: Vec<String>,
        selected: usize,
        horizontal: bool,
        anchor_rect: Option<[i32; 4]>,
    },
    HideCandidates,
    ModeChanged {
        is_bengali: bool,
        layout_name: String,
        show_osd: bool,
    },
    CandidateSelected {
        index: usize,
    },
    TipFocus {
        fg_hwnd: usize,
        active: bool,
    },
}

#[cfg(target_os = "windows")]
fn read_reg_sz(root: windows_sys::Win32::System::Registry::HKEY, subkey: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, KEY_READ, REG_EXPAND_SZ, REG_SZ,
    };
    let subkey_w: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut bytes: u32 = (buf.len() * 2) as u32;
        let mut ty: u32 = 0;
        let res = RegQueryValueExW(
            hkey,
            std::ptr::null(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut bytes,
        );
        RegCloseKey(hkey);
        if res != 0 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
            return None;
        }
        let count = (bytes as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..count]);
        Some(s.trim_end_matches('\0').to_string())
    }
}

#[cfg(target_os = "windows")]
fn reg_key_exists(root: windows_sys::Win32::System::Registry::HKEY, subkey: &str) -> bool {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, KEY_READ};
    let subkey_w: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
            RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

/// Returns `true` when `lekhani_tsf.dll` COM server and Windows CTF Bengali profile are registered.
pub fn is_windows_tsf_registered() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        };
        let dll_path = read_reg_sz(
            HKEY_CLASSES_ROOT,
            "CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32",
        )
        .or_else(|| {
            read_reg_sz(
                HKEY_CURRENT_USER,
                "Software\\Classes\\CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32",
            )
        });
        let Some(path) = dll_path else {
            return false;
        };
        if !std::path::Path::new(&path).exists() {
            return false;
        }
        let profile_subkey =
            "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000845\\{9B24D980-A4D2-475C-9A81-A6B4628DF801}";
        reg_key_exists(HKEY_LOCAL_MACHINE, profile_subkey)
            || reg_key_exists(HKEY_CURRENT_USER, profile_subkey)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn settings_tab_request_path() -> PathBuf {
    if let Some(p) = ProjectDirs::from("io.github", "lekhani", "lekhani") {
        let dir = p.data_dir().to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        dir.join("settings_tab.req")
    } else {
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| ".".to_string());
        PathBuf::from(base).join("Lekhani").join("settings_tab.req")
    }
}

/// Write a pending tab navigation request for an already-running Settings window.
pub fn write_settings_tab_request(tab: Option<&str>) {
    let path = settings_tab_request_path();
    let payload = tab.unwrap_or("").trim();
    let _ = std::fs::write(path, payload);
}

/// Consume and clear a pending tab navigation request if present.
pub fn take_settings_tab_request() -> Option<String> {
    let path = settings_tab_request_path();
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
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
}
