#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod theme;
mod views;
mod widgets;

use iced::widget::{button, column, container, row, scrollable, svg, text, Space};
use iced::{window, Alignment, Element, Length, Task, Theme};
use lekhani_core::conjuncts::{ConjunctCatalog, ConjunctInfo};
use lekhani_core::converter::bijoy::{bijoy_to_unicode, unicode_to_bijoy};
use lekhani_core::session::InputSession;
#[cfg(target_os = "windows")]
use lekhani_settings::WindowsIndicatorMode;
use lekhani_settings::{
    detect_platform_diagnostics, AiProfile, AppConfig, ConfigManager, LayoutManager,
    PlatformDiagnostics,
};
#[cfg(target_os = "linux")]
use lekhani_settings::{
    reload_linux_ime, set_linux_tray_autostart, toggle_linux_tray, LinuxImeBackend, LinuxWaylandCsd,
};
use widgets::{ease_out_cubic, read_sorted_user_dict};

#[cfg(target_os = "windows")]
fn parse_tab_name(name: &str) -> Tab {
    match name.trim() {
        "layouts" => Tab::Layouts,
        "viewer" => Tab::Viewer,
        "tools" => Tab::Tools,
        "dictionary" => Tab::Dictionary,
        "preferences" => Tab::Preferences,
        "backup" => Tab::Backup,
        _ => Tab::Home,
    }
}

#[cfg(target_os = "windows")]
fn notify_existing_settings_and_exit(mutex: windows_sys::Win32::Foundation::HANDLE) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    unsafe {
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
        let tab_req = if std::env::args().any(|a| a == "--setup") {
            Some("setup".to_string())
        } else {
            std::env::var("LEKHANI_TAB").ok()
        };
        lekhani_settings::write_settings_tab_request(tab_req.as_deref());
        let ev_name: Vec<u16> = lekhani_settings::WINDOWS_SETTINGS_WAKE_EVENT
            .encode_utf16()
            .collect();
        let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
        if !ev.is_null() {
            SetEvent(ev);
            CloseHandle(ev);
        }
        let title: Vec<u16> = format!("{}\0", lekhani_settings::WINDOWS_SETTINGS_WINDOW_TITLE)
            .encode_utf16()
            .collect();
        let existing = FindWindowW(std::ptr::null(), title.as_ptr());
        if existing != 0 as _ {
            ShowWindow(
                existing,
                if IsIconic(existing) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(existing);
        }
    }
}

pub fn main() -> iced::Result {
    #[cfg(target_os = "windows")]
    let _singleton_guard = {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        struct MutexGuard(windows_sys::Win32::Foundation::HANDLE);
        impl Drop for MutexGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe { CloseHandle(self.0) };
                }
            }
        }

        let mutex_name: Vec<u16> = lekhani_settings::WINDOWS_SETTINGS_MUTEX
            .encode_utf16()
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
        if !handle.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            notify_existing_settings_and_exit(handle);
            return Ok(());
        }
        MutexGuard(handle)
    };

    iced::application(
        lekhani_settings::WINDOWS_SETTINGS_WINDOW_TITLE,
        LekhaniSettingsApp::update,
        LekhaniSettingsApp::view,
    )
    .theme(LekhaniSettingsApp::theme)
    .subscription(LekhaniSettingsApp::subscription)
    .window(window::Settings {
        size: iced::Size::new(920.0, 640.0),
        min_size: Some(iced::Size::new(720.0, 500.0)),
        resizable: true,
        transparent: false,
        icon: {
            #[cfg(target_os = "windows")]
            {
                window::icon::from_file_data(include_bytes!("../../../data/icons/24.png"), None)
                    .ok()
            }
            #[cfg(not(target_os = "windows"))]
            {
                window::icon::from_file_data(include_bytes!("../../../data/icons/128.png"), None)
                    .ok()
            }
        },
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: "io.github.lekhani.settings".to_string(),
            ..Default::default()
        },
        ..Default::default()
    })
    .run_with(LekhaniSettingsApp::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Layouts,
    Viewer,
    Tools,
    Dictionary,
    Preferences,
    Backup,
}

#[derive(Debug, Clone)]
enum Message {
    Tick(std::time::Instant),
    SelectTab(Tab),
    SelectLayout(String),
    SetClassicMode(bool),
    SetAiProfile(AiProfile),
    TogglePragyan(bool),
    ToggleBilingualClitic(bool),
    SetToggleKey(String),
    ToggleUseDict(bool),
    ToggleIncludeEng(bool),
    TogglePredictiveNext(bool),
    TogglePhrasePrediction(bool),
    ToggleDynamicMacros(bool),
    ToggleWordSegmentation(bool),
    ToggleCodeShield(bool),
    ToggleAutoDari(bool),
    ToggleEnterCloses(bool),
    ToggleBanglishShorthand(bool),
    ToggleReduplication(bool),
    ToggleColloquialDialects(bool),
    ToggleLpsChipShortcut(bool),
    ToggleRetroCorrection(bool),
    ToggleHorizontalCandidates(bool),
    ToggleShowOsd(bool),
    ToggleCheckUpdates(bool),
    ToggleShowCandidates(bool),
    ToggleDarkMode(bool),
    #[cfg(target_os = "linux")]
    SetLinuxImeBackend(LinuxImeBackend),
    #[cfg(target_os = "linux")]
    SetLinuxWaylandCsd(LinuxWaylandCsd),
    #[cfg(target_os = "linux")]
    ToggleLinuxAutostart(bool),
    #[cfg(target_os = "linux")]
    ToggleLinuxTrayNow,
    #[cfg(target_os = "linux")]
    ReloadLinuxIme,
    #[cfg(target_os = "windows")]
    ToggleWindowsAutostart(bool),
    #[cfg(target_os = "windows")]
    ToggleWindowsPreferTsf(bool),
    #[cfg(target_os = "windows")]
    ToggleWindowsRememberWindowMode(bool),
    #[cfg(target_os = "windows")]
    SetWindowsIndicatorMode(WindowsIndicatorMode),
    RefreshPlatformDiagnostics,
    ToggleFixedAutoVowel(bool),
    ToggleFixedAutoChandra(bool),
    ToggleFixedTraditionalKar(bool),
    ToggleFixedOldReph(bool),
    ToggleFixedNumberpad(bool),
    OverrideClassicMode(bool),
    OverrideUseDict(bool),
    OverrideIncludeEng(bool),
    OverridePredictiveNext(bool),
    OverrideEnterCloses(bool),
    OverrideAutoDari(bool),
    ResetLayoutOverride,
    DictSearchChanged(String),
    LearnedSearchChanged(String),
    DictTriggerChanged(String),
    DictReplacementChanged(String),
    AddDictEntry,
    RemoveDictEntry(String),
    RemoveLearnedWord(String),
    RefreshStats,
    RequestResetStats,
    ResetStats,
    BijoyInputChanged(String),
    ConvertUnicodeToBijoy,
    ConvertBijoyToUnicode,
    ConjunctQueryChanged(String),
    ExportBackup,
    ImportBackup,
    ResetLearnedMemory,
    RequestResetMemory,
    RestoreDefaults,
    RequestRestoreDefaults,
    ResetPreferences,
    RequestResetPreferences,
    ClearDictionary,
    RequestClearDictionary,
    CancelDangerConfirm,
    OpenUrl(String),
    PrefSearchChanged(String),
    TestInputChanged(String),
    SetViewerLayout(String),
    SetViewerMode(i32),
    #[cfg(target_os = "windows")]
    ExternalActivate(Option<String>),
    #[cfg(target_os = "windows")]
    WindowNativeInit(u64),
    #[cfg(target_os = "windows")]
    ToggleWindowsServiceNow,
    #[cfg(target_os = "windows")]
    LaunchWindowsTopbarNow,
    #[cfg(target_os = "windows")]
    OpenWindowsKeyboardSettings,
    OpenSetup,
    SetupStep(usize),
    CompleteSetup,
    SetGuideMode(u8),
    ToggleGuideExpanded,
}

#[cfg(target_os = "windows")]
fn apply_native_windows_titlebar_theme(hwnd: windows_sys::Win32::Foundation::HWND, dark: bool) {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    if hwnd == 0 as _ {
        return;
    }
    unsafe {
        let lib = LoadLibraryA(c"dwmapi.dll".as_ptr() as *const u8);
        if lib != 0 as _ {
            if let Some(fn_ptr) =
                GetProcAddress(lib, c"DwmSetWindowAttribute".as_ptr() as *const u8)
            {
                type DwmSetAttrFn = unsafe extern "system" fn(
                    windows_sys::Win32::Foundation::HWND,
                    u32,
                    *const std::ffi::c_void,
                    u32,
                ) -> i32;
                let set_attr: DwmSetAttrFn = std::mem::transmute(fn_ptr);
                let dark_val: u32 = if dark { 1 } else { 0 };
                let _ = set_attr(
                    hwnd,
                    20,
                    &dark_val as *const _ as *const std::ffi::c_void,
                    std::mem::size_of::<u32>() as u32,
                );
            }
            FreeLibrary(lib);
        }
    }
}

#[cfg(target_os = "windows")]
fn apply_native_windows_icons(hwnd: windows_sys::Win32::Foundation::HWND, dark: bool) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED,
        SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, WM_SETICON,
    };

    if hwnd == 0 as _ {
        return;
    }
    unsafe {
        let hmod = GetModuleHandleW(std::ptr::null());
        let sm_w = GetSystemMetrics(SM_CXSMICON).max(16);
        let sm_h = GetSystemMetrics(SM_CYSMICON).max(16);
        let big_w = GetSystemMetrics(SM_CXICON).max(32);
        let big_h = GetSystemMetrics(SM_CYICON).max(32);

        let h_sm = LoadImageW(hmod, 1 as _, IMAGE_ICON, sm_w, sm_h, LR_SHARED);
        if h_sm != 0 as _ {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as _, h_sm as _);
        }
        let h_big = LoadImageW(hmod, 1 as _, IMAGE_ICON, big_w, big_h, LR_SHARED);
        if h_big != 0 as _ {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as _, h_big as _);
        }
    }
    apply_native_windows_titlebar_theme(hwnd, dark);
}

struct LekhaniSettingsApp {
    config_mgr: ConfigManager,
    session: InputSession,
    active_tab: Tab,
    dict_search: String,
    learned_search: String,
    dict_trigger: String,
    dict_replacement: String,
    user_dict: Vec<(String, String)>,
    bijoy_input: String,
    bijoy_output: String,
    conjunct_query: String,
    conjunct_results: Vec<ConjunctInfo>,
    pub pref_search: String,
    pub test_input: String,
    pub test_output: String,
    pub test_candidates: Vec<String>,
    pub layout_mgr: LayoutManager,
    pub viewer_layout: String,
    pub viewer_mode: i32,
    pub confirm_reset_memory: bool,
    pub confirm_reset_stats: bool,
    pub confirm_restore_defaults: bool,
    pub confirm_reset_prefs: bool,
    pub confirm_clear_dict: bool,
    learned_words_count: usize,
    learned_bigrams_count: usize,
    pub learned_words: Vec<String>,
    pub observing_words: Vec<(String, u32)>,
    pub auto_learn_threshold: u32,
    pub stats_keystrokes: u64,
    pub stats_words: u64,
    pub stats_saved: u64,
    pub stats_top_words: Vec<(String, u64)>,
    pub stats_top_chars: Vec<(char, u64)>,
    pub stats_recent_words: Vec<String>,
    pub stats_emoji_count: u64,
    platform_diag: PlatformDiagnostics,
    status_note: String,
    tab_anim: f32,
    layout_anim: f32,
    status_anim: f32,
    last_tick: Option<std::time::Instant>,
    setup_mode: bool,
    setup_step: usize,
    pub guide_mode: u8,
    pub guide_expanded: bool,
    #[cfg(target_os = "windows")]
    native_hwnd: Option<windows_sys::Win32::Foundation::HWND>,
}

fn is_pure_emoji(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.chars().all(|c| {
        let cp = c as u32;
        (0x1F300..=0x1FAFF).contains(&cp)
            || (0x2600..=0x27BF).contains(&cp)
            || (0xFE00..=0xFE0F).contains(&cp)
            || cp == 0x200D
    })
}

type StatsSnapshot = (
    u64,
    u64,
    u64,
    Vec<(String, u64)>,
    Vec<(char, u64)>,
    Vec<String>,
    u64,
);

fn baseline_bigram_count() -> usize {
    static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *COUNT.get_or_init(|| {
        let mut l = lekhani_core::phonetic::AutonomousLearner::new();
        l.pretrain_baseline();
        l.user_bigrams.len()
    })
}

fn extract_stats_snapshot(stats: &lekhani_core::ngram::UserStats) -> StatsSnapshot {
    let mut emoji_count = 0u64;
    let mut top_words: Vec<(String, u64)> = Vec::new();
    for (w, &cnt) in &stats.top_words {
        if w.trim().is_empty() {
            continue;
        }
        if is_pure_emoji(w) {
            emoji_count += cnt;
            continue;
        }
        top_words.push((w.clone(), cnt));
    }
    top_words.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_words.truncate(8);

    let mut top_chars: Vec<(char, u64)> = stats
        .char_frequencies
        .iter()
        .filter(|(c, _)| !c.is_whitespace())
        .map(|(&c, &cnt)| (c, cnt))
        .collect();
    top_chars.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_chars.truncate(8);

    let mut recent: Vec<(String, u64)> = stats
        .word_last_seen
        .iter()
        .filter(|(w, _)| !w.trim().is_empty() && !is_pure_emoji(w))
        .map(|(w, &ts)| (w.clone(), ts))
        .collect();
    recent.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let recent_words: Vec<String> = recent.into_iter().take(6).map(|(w, _)| w).collect();

    (
        stats.total_keystrokes,
        stats.total_words_typed,
        stats.keystrokes_saved,
        top_words,
        top_chars,
        recent_words,
        emoji_count,
    )
}

impl LekhaniSettingsApp {
    fn new() -> (Self, Task<Message>) {
        let config_mgr = ConfigManager::new();
        let mut session = InputSession::new();
        config_mgr.config.apply_to_session(&mut session);

        let ac_path = config_mgr.get_user_autocorrect_path();
        session.load_user_autocorrect(&ac_path);
        session.load_user_learned(config_mgr.get_user_learned_path());
        session.load_stats(config_mgr.get_user_stats_path());
        let user_dict = read_sorted_user_dict(&session);
        let (
            learned_words_count,
            learned_bigrams_count,
            learned_words,
            observing_words,
            auto_learn_threshold,
        ) = {
            let db = &session.phonetic.suggestion_engine.database;
            if let Ok(l) = db.learner.read() {
                snapshot_learner_memory(&l)
            } else {
                (0, 0, Vec::new(), Vec::new(), 3)
            }
        };
        let stats =
            lekhani_core::ngram::UserStats::load_from_path(config_mgr.get_user_stats_path());
        let (
            stats_keystrokes,
            stats_words,
            stats_saved,
            stats_top_words,
            stats_top_chars,
            stats_recent_words,
            stats_emoji_count,
        ) = extract_stats_snapshot(&stats);
        let mut layout_mgr = LayoutManager::new();
        layout_mgr.discover_layouts(
            ConfigManager::get_system_layout_dir(),
            config_mgr.get_user_layout_dir(),
        );
        let viewer_layout = config_mgr.config.general.active_layout.clone();

        let platform_diag = detect_platform_diagnostics(&config_mgr.config);
        let setup_mode =
            std::env::args().any(|a| a == "--setup") || !config_mgr.config.general.setup_completed;
        let guide_mode =
            if lekhani_settings::AppConfig::is_lps_layout(&config_mgr.config.general.active_layout)
            {
                1
            } else {
                0
            };
        (
            Self {
                config_mgr,
                session,
                active_tab: match std::env::var("LEKHANI_TAB").as_deref() {
                    Ok("layouts") => Tab::Layouts,
                    Ok("viewer") => Tab::Viewer,
                    Ok("tools") => Tab::Tools,
                    Ok("dictionary") => Tab::Dictionary,
                    Ok("preferences") => Tab::Preferences,
                    Ok("backup") => Tab::Backup,
                    _ => Tab::Home,
                },
                dict_search: String::new(),
                learned_search: String::new(),
                dict_trigger: String::new(),
                dict_replacement: String::new(),
                user_dict,
                bijoy_input: String::new(),
                bijoy_output: String::new(),
                conjunct_query: String::new(),
                conjunct_results: ConjunctCatalog::all(),
                learned_words_count,
                learned_bigrams_count,
                learned_words,
                observing_words,
                auto_learn_threshold,
                stats_keystrokes,
                stats_words,
                stats_saved,
                stats_top_words,
                stats_top_chars,
                stats_recent_words,
                stats_emoji_count,
                pref_search: String::new(),
                test_input: String::new(),
                test_output: String::new(),
                test_candidates: Vec::new(),
                layout_mgr,
                viewer_layout,
                viewer_mode: 0,
                confirm_reset_memory: false,
                confirm_reset_stats: false,
                confirm_restore_defaults: false,
                confirm_reset_prefs: false,
                confirm_clear_dict: false,
                platform_diag,
                status_note: String::new(),
                tab_anim: 1.0,
                layout_anim: 1.0,
                status_anim: 1.0,
                last_tick: None,
                setup_mode,
                setup_step: 0,
                guide_mode,
                guide_expanded: false,
                #[cfg(target_os = "windows")]
                native_hwnd: None,
            },
            {
                #[cfg(target_os = "windows")]
                {
                    window::get_latest()
                        .and_then(window::get_raw_id::<Message>)
                        .map(Message::WindowNativeInit)
                }
                #[cfg(not(target_os = "windows"))]
                {
                    Task::none()
                }
            },
        )
    }

    fn reload_insights_snapshot(&mut self) {
        self.session
            .load_user_learned(self.config_mgr.get_user_learned_path());
        if let Ok(l) = self
            .session
            .phonetic
            .suggestion_engine
            .database
            .learner
            .read()
        {
            let (lw_count, lb_count, words, obs, thr) = snapshot_learner_memory(&l);
            self.learned_words_count = lw_count;
            self.learned_bigrams_count = lb_count;
            self.learned_words = words;
            self.observing_words = obs;
            self.auto_learn_threshold = thr;
        }
        let stats =
            lekhani_core::ngram::UserStats::load_from_path(self.config_mgr.get_user_stats_path());
        if let Ok(mut lock) = self.session.phonetic.stats.lock() {
            *lock = stats.clone();
        }
        let (ks, ws, sv, tw, tc, rw, ec) = extract_stats_snapshot(&stats);
        self.stats_keystrokes = ks;
        self.stats_words = ws;
        self.stats_saved = sv;
        self.stats_top_words = tw;
        self.stats_top_chars = tc;
        self.stats_recent_words = rw;
        self.stats_emoji_count = ec;
    }

    pub fn dark(&self) -> bool {
        self.config_mgr.config.ui.dark_mode
    }

    fn theme(&self) -> Theme {
        theme::build_theme(self.dark())
    }

    fn is_classic(&self) -> bool {
        self.config_mgr.config.global_classic_mode()
    }

    pub fn is_active_classic(&self) -> bool {
        let active = &self.config_mgr.config.general.active_layout;
        self.config_mgr.config.effective_classic_mode(active)
    }

    fn save_and_sync(&mut self) {
        self.config_mgr.config.apply_to_session(&mut self.session);
        self.config_mgr.save();
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        let mut subs = Vec::new();
        if self.tab_anim < 1.0 || self.layout_anim < 1.0 || self.status_anim < 1.0 {
            subs.push(window::frames().map(Message::Tick));
        }
        #[cfg(target_os = "windows")]
        subs.push(iced::Subscription::run(windows_wake_subscription));
        iced::Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Tick(now) => {
                let dt = self
                    .last_tick
                    .map(|prev| now.duration_since(prev).as_secs_f32().min(0.05))
                    .unwrap_or(1.0 / 60.0);
                self.last_tick = Some(now);
                self.tab_anim = (self.tab_anim + dt / 0.18).min(1.0);
                self.layout_anim = (self.layout_anim + dt / 0.16).min(1.0);
                self.status_anim = (self.status_anim + dt / 0.65).min(1.0);
                if self.tab_anim >= 1.0 && self.layout_anim >= 1.0 && self.status_anim >= 1.0 {
                    self.last_tick = None;
                }
            }
            Message::SelectTab(tab) => {
                if self.active_tab != tab {
                    self.active_tab = tab;
                    self.tab_anim = 0.0;
                    self.last_tick = None;
                    if tab == Tab::Home {
                        self.reload_insights_snapshot();
                    }
                }
            }
            Message::SelectLayout(name) => {
                self.config_mgr.config.general.active_layout = name;
                self.save_and_sync();
                self.status_note = format!(
                    "Active layout: {}",
                    self.config_mgr.config.general.active_layout
                );
                self.layout_anim = 0.0;
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            Message::SetClassicMode(classic) => {
                self.config_mgr.config.phonetic.strict_avro_mode = classic;
                self.config_mgr.config.phonetic.ai_profile = if classic {
                    AiProfile::Off
                } else {
                    AiProfile::Balanced
                };
                self.save_and_sync();
                self.status_note = if classic {
                    "Classic Mode (Zero AI) enabled".to_string()
                } else {
                    "Smart Mode enabled".to_string()
                };
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            Message::SetAiProfile(profile) => {
                self.config_mgr.config.phonetic.ai_profile = profile;
                self.config_mgr.config.phonetic.strict_avro_mode = profile == AiProfile::Off;
                self.save_and_sync();
            }
            Message::TogglePragyan(v) => {
                self.config_mgr.config.phonetic.enable_pragyan = v;
                self.save_and_sync();
            }
            Message::ToggleBilingualClitic(v) => {
                self.config_mgr.config.phonetic.enable_bilingual_clitic = v;
                self.save_and_sync();
            }
            Message::SetToggleKey(k) => {
                self.config_mgr.config.general.toggle_key = k;
                self.save_and_sync();
            }
            Message::OverrideClassicMode(v) => {
                let active = self.config_mgr.config.general.active_layout.clone();
                let global = self.config_mgr.config.global_classic_mode();
                self.config_mgr.config.set_layout_override(&active, |o| {
                    o.classic_mode = if v == global { None } else { Some(v) };
                });
                self.save_and_sync();
                self.status_note = if v {
                    format!("{active}: Classic Mode")
                } else {
                    format!("{active}: Smart Mode")
                };
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            Message::OverrideUseDict(v) => {
                let active = self.config_mgr.config.general.active_layout.clone();
                let global = self.config_mgr.config.phonetic.use_dictionary;
                self.config_mgr.config.set_layout_override(&active, |o| {
                    o.use_dictionary = if v == global { None } else { Some(v) };
                });
                self.save_and_sync();
            }
            Message::OverrideIncludeEng(v) => {
                let active = self.config_mgr.config.general.active_layout.clone();
                let global = self.config_mgr.config.phonetic.include_english;
                self.config_mgr.config.set_layout_override(&active, |o| {
                    o.include_english = if v == global { None } else { Some(v) };
                });
                self.save_and_sync();
            }
            Message::OverridePredictiveNext(v) => {
                let active = self.config_mgr.config.general.active_layout.clone();
                let global = self.config_mgr.config.phonetic.enable_predictive_next_words;
                self.config_mgr.config.set_layout_override(&active, |o| {
                    o.enable_predictive_next_words = if v == global { None } else { Some(v) };
                });
                self.save_and_sync();
            }
            Message::OverrideEnterCloses(v) => {
                let active = self.config_mgr.config.general.active_layout.clone();
                let global = self
                    .config_mgr
                    .config
                    .phonetic
                    .enter_key_closes_candidate_window;
                self.config_mgr.config.set_layout_override(&active, |o| {
                    o.enter_key_closes_candidate_window = if v == global { None } else { Some(v) };
                });
                self.save_and_sync();
            }
            Message::OverrideAutoDari(v) => {
                let active = self.config_mgr.config.general.active_layout.clone();
                let global = self.config_mgr.config.general.auto_dari;
                self.config_mgr.config.set_layout_override(&active, |o| {
                    o.auto_dari = if v == global { None } else { Some(v) };
                });
                self.save_and_sync();
            }
            Message::ResetLayoutOverride => {
                let active = self.config_mgr.config.general.active_layout.clone();
                self.config_mgr.config.clear_layout_override(&active);
                self.save_and_sync();
                self.status_note = format!("{active}: reset to global defaults");
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            Message::ToggleUseDict(v) => {
                self.config_mgr.config.phonetic.use_dictionary = v;
                self.save_and_sync();
            }
            Message::ToggleIncludeEng(v) => {
                self.config_mgr.config.phonetic.include_english = v;
                self.save_and_sync();
            }
            Message::TogglePredictiveNext(v) => {
                self.config_mgr.config.phonetic.enable_predictive_next_words = v;
                self.save_and_sync();
            }
            Message::TogglePhrasePrediction(v) => {
                self.config_mgr.config.phonetic.enable_phrase_prediction = v;
                self.save_and_sync();
            }
            Message::ToggleDynamicMacros(v) => {
                self.config_mgr.config.phonetic.enable_dynamic_macros = v;
                self.save_and_sync();
            }
            Message::ToggleWordSegmentation(v) => {
                self.config_mgr.config.phonetic.enable_word_segmentation = v;
                self.save_and_sync();
            }
            Message::ToggleCodeShield(v) => {
                self.config_mgr.config.phonetic.enable_code_shield = v;
                self.save_and_sync();
            }
            Message::ToggleAutoDari(v) => {
                self.config_mgr.config.general.auto_dari = v;
                self.save_and_sync();
            }
            Message::ToggleEnterCloses(v) => {
                self.config_mgr
                    .config
                    .phonetic
                    .enter_key_closes_candidate_window = v;
                self.save_and_sync();
            }
            Message::ToggleBanglishShorthand(v) => {
                self.config_mgr.config.phonetic.enable_banglish_shorthand = v;
                self.save_and_sync();
            }
            Message::ToggleReduplication(v) => {
                self.config_mgr.config.phonetic.enable_reduplication = v;
                self.save_and_sync();
            }
            Message::ToggleColloquialDialects(v) => {
                self.config_mgr.config.phonetic.enable_colloquial_dialects = v;
                self.save_and_sync();
            }
            Message::ToggleLpsChipShortcut(v) => {
                self.config_mgr.config.phonetic.enable_lps_chip_shortcut = v;
                self.save_and_sync();
            }
            Message::ToggleRetroCorrection(v) => {
                self.config_mgr.config.phonetic.enable_retro_correction = v;
                self.save_and_sync();
            }
            Message::ToggleHorizontalCandidates(v) => {
                self.config_mgr.config.ui.horizontal_candidates = v;
                self.save_and_sync();
            }
            Message::ToggleShowCandidates(v) => {
                self.config_mgr.config.ui.show_candidates = v;
                self.save_and_sync();
            }
            Message::ToggleShowOsd(v) => {
                self.config_mgr.config.general.show_osd = v;
                self.save_and_sync();
            }
            Message::ToggleCheckUpdates(v) => {
                self.config_mgr.config.general.check_updates = v;
                self.save_and_sync();
            }
            Message::ToggleDarkMode(v) => {
                self.config_mgr.config.ui.dark_mode = v;
                self.save_and_sync();
                #[cfg(target_os = "windows")]
                if let Some(hwnd) = self.native_hwnd {
                    apply_native_windows_titlebar_theme(hwnd, v);
                }
            }
            #[cfg(target_os = "linux")]
            Message::SetLinuxImeBackend(backend) => {
                self.config_mgr.config.platform.linux.ime_backend = backend;
                self.save_and_sync();
            }
            #[cfg(target_os = "linux")]
            Message::SetLinuxWaylandCsd(csd) => {
                self.config_mgr.config.platform.linux.wayland_csd = csd;
                self.save_and_sync();
            }
            #[cfg(target_os = "linux")]
            Message::ToggleLinuxAutostart(v) => {
                self.config_mgr.config.platform.linux.autostart = v;
                self.save_and_sync();
                if let Err(err) = set_linux_tray_autostart(v) {
                    self.status_note = err;
                } else {
                    self.status_note = if v {
                        "Tray autostart enabled".to_string()
                    } else {
                        "Tray autostart disabled".to_string()
                    };
                }
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "linux")]
            Message::ToggleLinuxTrayNow => {
                match toggle_linux_tray() {
                    Ok(running) => {
                        self.status_note = if running {
                            "Tray started".to_string()
                        } else {
                            "Tray stopped".to_string()
                        };
                    }
                    Err(err) => self.status_note = err,
                }
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "linux")]
            Message::ReloadLinuxIme => {
                match reload_linux_ime(self.config_mgr.config.platform.linux.ime_backend) {
                    Ok(msg) => self.status_note = msg.to_string(),
                    Err(err) => self.status_note = err,
                }
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "windows")]
            Message::ToggleWindowsAutostart(v) => {
                self.config_mgr.config.platform.windows.start_with_windows = v;
                self.save_and_sync();
                match lekhani_settings::set_windows_autostart(v) {
                    Ok(_) => {
                        self.status_note = if v {
                            "Startup enabled".to_string()
                        } else {
                            "Startup disabled".to_string()
                        };
                    }
                    Err(err) => self.status_note = err,
                }
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "windows")]
            Message::ToggleWindowsPreferTsf(v) => {
                if v && !lekhani_settings::is_windows_tsf_registered() {
                    self.status_note =
                        "TSF is not registered — staying in Compatibility Hook".to_string();
                    self.status_anim = 0.0;
                    self.last_tick = None;
                    return Task::none();
                }
                self.config_mgr.config.platform.windows.prefer_tsf = v;
                self.save_and_sync();
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                // Switching between Pure TSF Shell (no WH_KEYBOARD_LL) and Compatibility Hook
                // requires restarting lekhani-gui so the right input thread is spawned.
                if lekhani_settings::is_windows_service_running() {
                    let _ = std::thread::Builder::new()
                        .name("lekhani-restart-gui".to_string())
                        .spawn(|| {
                            let _ = lekhani_settings::stop_windows_service();
                            std::thread::sleep(std::time::Duration::from_millis(350));
                            let _ = lekhani_settings::start_windows_service();
                        });
                }
                self.status_note = if v {
                    "Switched to Windows TSF — restarted Lekhani".to_string()
                } else {
                    "Switched to Compatibility Hook — restarted Lekhani".to_string()
                };
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "windows")]
            Message::ToggleWindowsRememberWindowMode(v) => {
                self.config_mgr.config.platform.windows.remember_window_mode = v;
                self.save_and_sync();
            }
            #[cfg(target_os = "windows")]
            Message::SetWindowsIndicatorMode(mode) => {
                self.config_mgr.config.platform.windows.indicator_mode = mode;
                self.save_and_sync();
                self.status_note = match mode {
                    WindowsIndicatorMode::Topbar => "Switched indicator to Floating Topbar",
                    WindowsIndicatorMode::Tray => "Switched indicator to System Tray",
                    WindowsIndicatorMode::Hidden => "Indicator hidden",
                }
                .to_string();
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "windows")]
            Message::ToggleWindowsServiceNow => {
                let res = if lekhani_settings::is_windows_service_running() {
                    lekhani_settings::stop_windows_service().map(|_| "Lekhani bar stopped")
                } else {
                    lekhani_settings::start_windows_service().map(|_| "Lekhani bar started")
                };
                match res {
                    Ok(msg) => self.status_note = msg.to_string(),
                    Err(err) => self.status_note = err,
                }
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            #[cfg(target_os = "windows")]
            Message::LaunchWindowsTopbarNow => {
                self.config_mgr.config.platform.windows.indicator_mode =
                    WindowsIndicatorMode::Topbar;
                self.save_and_sync();
                let res = if lekhani_settings::is_windows_service_running() {
                    Ok("Floating Topbar shown")
                } else {
                    lekhani_settings::start_windows_service().map(|_| "Floating Topbar launched")
                };
                match res {
                    Ok(msg) => self.status_note = msg.to_string(),
                    Err(err) => self.status_note = err,
                }
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            Message::RefreshPlatformDiagnostics => {
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_note = "Refreshed platform status".to_string();
                self.status_anim = 0.0;
                self.last_tick = None;
            }
            Message::ToggleFixedAutoVowel(v) => {
                self.config_mgr.config.fixed.auto_vowel_forming = v;
                self.save_and_sync();
            }
            Message::ToggleFixedAutoChandra(v) => {
                self.config_mgr.config.fixed.auto_chandra_position = v;
                self.save_and_sync();
            }
            Message::ToggleFixedTraditionalKar(v) => {
                self.config_mgr.config.fixed.traditional_kar = v;
                self.save_and_sync();
            }
            Message::ToggleFixedOldReph(v) => {
                self.config_mgr.config.fixed.old_reph = v;
                self.save_and_sync();
            }
            Message::ToggleFixedNumberpad(v) => {
                self.config_mgr.config.fixed.numberpad = v;
                self.save_and_sync();
            }
            Message::DictSearchChanged(v) => {
                self.dict_search = v;
            }
            Message::DictTriggerChanged(v) => {
                self.dict_trigger = v;
            }
            Message::DictReplacementChanged(v) => {
                self.dict_replacement = v;
            }
            Message::AddDictEntry => {
                let k = self.dict_trigger.trim().to_string();
                let v = self.dict_replacement.trim().to_string();
                if !k.is_empty() && !v.is_empty() {
                    let db = &self.session.phonetic.suggestion_engine.database;
                    db.insert_user_autocorrect(k, v);
                    let _ = db.save_user_autocorrect(self.config_mgr.get_user_autocorrect_path());
                    self.user_dict = read_sorted_user_dict(&self.session);
                    self.dict_trigger.clear();
                    self.dict_replacement.clear();
                    self.status_note = "Saved custom shortcut".to_string();
                }
            }
            Message::RemoveDictEntry(trigger) => {
                let db = &self.session.phonetic.suggestion_engine.database;
                db.remove_user_autocorrect(&trigger);
                let _ = db.save_user_autocorrect(self.config_mgr.get_user_autocorrect_path());
                self.user_dict = read_sorted_user_dict(&self.session);
                self.status_note = format!("Removed '{trigger}'");
            }
            Message::BijoyInputChanged(v) => {
                self.bijoy_input = v;
            }
            Message::ConvertUnicodeToBijoy => {
                self.bijoy_output = unicode_to_bijoy(&self.bijoy_input);
                self.status_note = "Converted Unicode -> Bijoy".to_string();
            }
            Message::ConvertBijoyToUnicode => {
                self.bijoy_output = bijoy_to_unicode(&self.bijoy_input);
                self.status_note = "Converted Bijoy -> Unicode".to_string();
            }
            Message::ConjunctQueryChanged(q) => {
                self.conjunct_query = q;
                let trimmed = self.conjunct_query.trim();
                self.conjunct_results = if trimmed.is_empty() {
                    ConjunctCatalog::all()
                } else {
                    ConjunctCatalog::search(trimmed)
                };
            }
            Message::ExportBackup => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("lekhani_backup.json")
                    .add_filter("JSON Backup", &["json"])
                    .save_file()
                {
                    match self.config_mgr.export_backup(&path) {
                        Ok(_) => self.status_note = "Backup exported".to_string(),
                        Err(e) => self.status_note = format!("Export failed: {e}"),
                    }
                }
            }
            Message::ImportBackup => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON Backup", &["json"])
                    .pick_file()
                {
                    match self.config_mgr.import_backup(&path) {
                        Ok(_) => {
                            self.config_mgr.config.apply_to_session(&mut self.session);
                            let ac_path = self.config_mgr.get_user_autocorrect_path();
                            self.session.load_user_autocorrect(&ac_path);
                            self.user_dict = read_sorted_user_dict(&self.session);
                            self.status_note = "Backup restored".to_string();
                        }
                        Err(e) => self.status_note = format!("Import failed: {e}"),
                    }
                }
            }
            Message::RequestResetMemory => {
                self.confirm_reset_memory = true;
                self.confirm_restore_defaults = false;
                self.confirm_reset_prefs = false;
                self.confirm_clear_dict = false;
            }
            Message::RequestRestoreDefaults => {
                self.confirm_restore_defaults = true;
                self.confirm_reset_memory = false;
                self.confirm_reset_prefs = false;
                self.confirm_clear_dict = false;
            }
            Message::RequestResetPreferences => {
                self.confirm_reset_prefs = true;
                self.confirm_reset_memory = false;
                self.confirm_restore_defaults = false;
                self.confirm_clear_dict = false;
            }
            Message::RequestClearDictionary => {
                self.confirm_clear_dict = true;
                self.confirm_reset_memory = false;
                self.confirm_restore_defaults = false;
                self.confirm_reset_prefs = false;
            }
            Message::CancelDangerConfirm => {
                self.confirm_reset_memory = false;
                self.confirm_reset_stats = false;
                self.confirm_restore_defaults = false;
                self.confirm_reset_prefs = false;
                self.confirm_clear_dict = false;
            }
            Message::RequestResetStats => {
                self.confirm_reset_stats = true;
                self.confirm_reset_memory = false;
                self.confirm_restore_defaults = false;
                self.confirm_reset_prefs = false;
                self.confirm_clear_dict = false;
            }
            Message::ResetStats => {
                self.confirm_reset_stats = false;
                let stats_path = self.config_mgr.get_user_stats_path();
                let _ = std::fs::remove_file(&stats_path);
                self.reload_insights_snapshot();
                self.status_note = "Typing stats reset (learned words kept)".to_string();
            }
            Message::OpenUrl(url) => {
                #[cfg(target_os = "linux")]
                let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", &url])
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                }
            }
            Message::SetViewerLayout(name) => {
                self.viewer_layout = name;
            }
            Message::SetViewerMode(mode) => {
                self.viewer_mode = mode;
            }
            Message::PrefSearchChanged(s) => {
                self.pref_search = s;
            }
            Message::TestInputChanged(s) => {
                self.test_input = s;
                let trimmed = self.test_input.trim();
                if trimmed.is_empty() {
                    self.test_output.clear();
                    self.test_candidates.clear();
                } else {
                    let words: Vec<String> = trimmed
                        .split_whitespace()
                        .map(|w| self.session.phonetic.suggestion_engine.convert_phonetic(w))
                        .collect();
                    self.test_output = words.join(" ");
                    let last_word = trimmed.split_whitespace().last().unwrap_or("");
                    if last_word.is_empty() {
                        self.test_candidates.clear();
                    } else {
                        let active = self.config_mgr.config.general.active_layout.clone();
                        let include_eng = self.config_mgr.config.effective_include_english(&active);
                        let use_dict = self.config_mgr.config.effective_use_dictionary(&active);
                        let (cands, _) = self.session.phonetic.suggestion_engine.suggest(
                            last_word,
                            include_eng,
                            use_dict,
                            &Default::default(),
                        );
                        self.test_candidates = cands.into_iter().take(5).collect();
                    }
                }
            }
            Message::ResetLearnedMemory => {
                self.confirm_reset_memory = false;
                if let Ok(mut l) = self
                    .session
                    .phonetic
                    .suggestion_engine
                    .database
                    .learner
                    .write()
                {
                    l.clear_user_data();
                    let _ = l.save_to_path(self.config_mgr.get_user_learned_path());
                }
                lekhani_settings::bigram_memory_store().clear();
                let learned_path = self.config_mgr.get_user_learned_path();
                if let Some(parent) = learned_path.parent() {
                    let _ = std::fs::remove_file(parent.join("user_bigram_memory.json"));
                }
                self.learned_words_count = 0;
                self.learned_bigrams_count = 0;
                self.learned_words.clear();
                self.observing_words.clear();
                self.status_note = "Cleared learned typing memory".to_string();
            }
            Message::RemoveLearnedWord(word) => {
                let learned_path = self.config_mgr.get_user_learned_path();
                if let Ok(mut l) = self
                    .session
                    .phonetic
                    .suggestion_engine
                    .database
                    .learner
                    .write()
                {
                    if l.delete_user_word(&word) {
                        let _ = l.save_to_path(&learned_path);
                    }
                    let (lw_count, lb_count, words, obs, thr) = snapshot_learner_memory(&l);
                    self.learned_words_count = lw_count;
                    self.learned_bigrams_count = lb_count;
                    self.learned_words = words;
                    self.observing_words = obs;
                    self.auto_learn_threshold = thr;
                }
                self.status_note = format!("Removed learned word: {word}");
            }
            Message::RefreshStats => {
                self.reload_insights_snapshot();
                self.status_note = "Stats refreshed".to_string();
            }
            Message::LearnedSearchChanged(val) => {
                self.learned_search = val;
            }
            Message::RestoreDefaults => {
                self.confirm_restore_defaults = false;
                self.config_mgr.config = AppConfig::default();
                self.save_and_sync();
                self.status_note = "Restored default settings".to_string();
            }
            Message::ResetPreferences => {
                self.confirm_reset_prefs = false;
                let active_layout = self.config_mgr.config.general.active_layout.clone();
                self.config_mgr.config.general = Default::default();
                self.config_mgr.config.general.active_layout = active_layout;
                self.config_mgr.config.phonetic = Default::default();
                self.config_mgr.config.ui = Default::default();
                self.config_mgr.config.platform = Default::default();
                self.save_and_sync();
                self.platform_diag = detect_platform_diagnostics(&self.config_mgr.config);
                self.status_note = "Reset preferences to defaults".to_string();
            }
            Message::ClearDictionary => {
                self.confirm_clear_dict = false;
                let db = &self.session.phonetic.suggestion_engine.database;
                for (k, _) in self.user_dict.drain(..) {
                    db.remove_user_autocorrect(&k);
                }
                let _ = db.save_user_autocorrect(self.config_mgr.get_user_autocorrect_path());
                self.status_note = "Cleared personal dictionary".to_string();
            }
            #[cfg(target_os = "windows")]
            Message::ExternalActivate(tab_opt) => {
                self.config_mgr.check_and_reload();
                if let Some(tab_name) = tab_opt {
                    if tab_name.eq_ignore_ascii_case("setup") {
                        self.setup_step = 0;
                        self.setup_mode = true;
                    } else {
                        self.setup_mode = false;
                        let target = parse_tab_name(&tab_name);
                        if self.active_tab != target {
                            self.active_tab = target;
                            self.tab_anim = 0.0;
                            self.last_tick = None;
                        }
                    }
                }
                if let Some(hwnd) = self.native_hwnd {
                    unsafe {
                        use windows_sys::Win32::UI::WindowsAndMessaging::{
                            IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
                        };
                        ShowWindow(
                            hwnd,
                            if IsIconic(hwnd) != 0 {
                                SW_RESTORE
                            } else {
                                SW_SHOW
                            },
                        );
                        SetForegroundWindow(hwnd);
                    }
                }
                return window::get_latest().and_then(window::gain_focus);
            }
            #[cfg(target_os = "windows")]
            Message::OpenWindowsKeyboardSettings => {
                lekhani_settings::open_windows_keyboard_settings();
            }
            Message::OpenSetup => {
                self.setup_step = 0;
                self.setup_mode = true;
            }
            Message::SetupStep(step) => {
                self.setup_step = step.min(3);
            }
            Message::CompleteSetup => {
                self.config_mgr.config.general.setup_completed = true;
                self.config_mgr.save();
                self.setup_mode = false;
                self.setup_step = 0;
                self.status_note = "Setup complete".to_string();
            }
            Message::SetGuideMode(mode) => {
                self.guide_mode = mode;
                self.guide_expanded = true;
            }
            Message::ToggleGuideExpanded => {
                self.guide_expanded = !self.guide_expanded;
            }
            #[cfg(target_os = "windows")]
            Message::WindowNativeInit(raw_hwnd) => {
                let hwnd = raw_hwnd as windows_sys::Win32::Foundation::HWND;
                self.native_hwnd = Some(hwnd);
                apply_native_windows_icons(hwnd, self.dark());
            }
        }
        Task::none()
    }

    fn view_setup(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let accent = theme::accent_for_theme(dark);
        let cfg = &self.config_mgr.config;
        let step = self.setup_step.min(3);

        let logo = svg(svg::Handle::from_memory(
            include_bytes!("../../../data/icons/ui/logo.svg").as_slice(),
        ))
        .width(36)
        .height(36);

        let step_titles = [
            "Choose your layout",
            "Shortcut & smart typing",
            #[cfg(target_os = "windows")]
            "Appearance & Windows setup",
            #[cfg(target_os = "linux")]
            "Appearance & Linux IME setup",
            #[cfg(not(any(target_os = "windows", target_os = "linux")))]
            "Appearance & preferences",
            "Try typing",
        ];

        // Step slide dots
        let dots = iced::widget::Row::with_children(
            (0..4)
                .map(|i| {
                    let active = i == step;
                    let w = if active { 22.0 } else { 8.0 };
                    container(Space::with_width(0))
                        .width(w)
                        .height(8.0)
                        .style(move |_| container::Style {
                            background: Some(
                                (if active {
                                    accent
                                } else if dark {
                                    iced::Color::from_rgb8(0x3B, 0x3B, 0x45)
                                } else {
                                    iced::Color::from_rgb8(0xD4, 0xD4, 0xDC)
                                })
                                .into(),
                            ),
                            border: iced::Border {
                                radius: 4.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .into()
                })
                .collect::<Vec<Element<'_, Message>>>(),
        )
        .spacing(6)
        .align_y(Alignment::Center);

        let slide: Element<'_, Message> = match step {
            0 => {
                let layouts = [
                    ("Avro Phonetic", "Classic phonetic • ami → আমি"),
                    (
                        "Lekhani Phonetic (LPS)",
                        "Zero-case phonetic • ' locks & clusters",
                    ),
                    ("Probhat", "Fixed keymap • classic"),
                    ("National (Jatiya)", "Fixed keymap • Bangladesh standard"),
                    ("Unijoy", "Fixed keymap • Bijoy-style"),
                    ("Lekhani Probaho", "Fixed keymap • ergonomic"),
                ];
                let mut grid = column![].spacing(9);
                for pair in layouts.chunks(2) {
                    let row_el = iced::widget::Row::with_children(
                        pair.iter()
                            .map(|(name, desc)| {
                                let active = lekhani_settings::layouts_match(
                                    name,
                                    &cfg.general.active_layout,
                                );
                                button(
                                    row![
                                        crate::widgets::radio_dot(dark, active),
                                        column![
                                            text(*name).size(13),
                                            text(*desc)
                                                .size(11)
                                                .shaping(iced::widget::text::Shaping::Advanced)
                                                .color(muted),
                                        ]
                                        .spacing(2),
                                    ]
                                    .spacing(10)
                                    .align_y(Alignment::Center),
                                )
                                .width(Length::Fill)
                                .padding([11, 13])
                                .style(theme::selectable_tile_style(dark, active))
                                .on_press(Message::SelectLayout((*name).to_string()))
                                .into()
                            })
                            .collect::<Vec<Element<'_, Message>>>(),
                    )
                    .spacing(10);
                    grid = grid.push(row_el);
                }

                column![
                    text("Pick the Bengali keyboard layout you're most comfortable with.")
                        .size(13)
                        .color(muted),
                    grid,
                    text("You can switch layouts anytime with Ctrl+F12.")
                        .size(11.5)
                        .color(muted),
                ]
                .spacing(10)
                .into()
            }
            1 => {
                let shortcut_opts = [
                    ("F12", "Fast single-key toggle"),
                    ("Ctrl+Space", "Classic IME shortcut"),
                    ("Shift+Space", "Easy thumb toggle"),
                    ("Right Alt", "One-hand switch"),
                ];
                let mut shortcut_grid = column![].spacing(8);
                for pair in shortcut_opts.chunks(2) {
                    let row_el = iced::widget::Row::with_children(
                        pair.iter()
                            .map(|(key, desc)| {
                                let active = cfg.general.toggle_key.eq_ignore_ascii_case(key);
                                button(
                                    row![
                                        crate::widgets::radio_dot(dark, active),
                                        column![
                                            text(*key).size(13),
                                            text(*desc).size(11).color(muted),
                                        ]
                                        .spacing(2),
                                    ]
                                    .spacing(10)
                                    .align_y(Alignment::Center),
                                )
                                .width(Length::Fill)
                                .padding([10, 12])
                                .style(theme::selectable_tile_style(dark, active))
                                .on_press(Message::SetToggleKey(key.to_string()))
                                .into()
                            })
                            .collect::<Vec<Element<'_, Message>>>(),
                    )
                    .spacing(10);
                    shortcut_grid = shortcut_grid.push(row_el);
                }

                let classic = self.is_classic();
                let mode_seg = container(
                    row![
                        button(text("Smart AI").size(12))
                            .padding([5, 14])
                            .style(theme::segment_button_style(dark, !classic))
                            .on_press(Message::SetClassicMode(false)),
                        button(text("Classic").size(12))
                            .padding([5, 14])
                            .style(theme::segment_button_style(dark, classic))
                            .on_press(Message::SetClassicMode(true)),
                    ]
                    .spacing(2),
                )
                .padding(2)
                .style(theme::segmented_track_style(dark));

                column![
                    text("Choose how to switch between English and Bengali.")
                        .size(13)
                        .color(muted),
                    shortcut_grid,
                    container(Space::with_height(1))
                        .width(Length::Fill)
                        .style(theme::hairline_style(dark)),
                    row![
                        column![
                            text("Typing Engine").size(13),
                            text(if classic {
                                "Strict phonetic rules only (zero AI)"
                            } else {
                                "Context-aware ranking & neural predictions"
                            })
                            .size(11)
                            .color(muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        mode_seg,
                    ]
                    .align_y(Alignment::Center),
                    crate::widgets::toggle_with_desc(
                        dark,
                        "Suggest Next Words",
                        "Show word predictions after pressing Space",
                        cfg.phonetic.enable_predictive_next_words,
                        Message::TogglePredictiveNext,
                    ),
                ]
                .spacing(10)
                .into()
            }
            2 => {
                #[cfg(target_os = "windows")]
                {
                    let mode = cfg.platform.windows.indicator_mode;
                    let per_app_row: Element<'_, Message> = if cfg.platform.windows.prefer_tsf {
                        let win_per_app =
                            lekhani_settings::is_windows_per_app_input_method_enabled();
                        row![
                            column![
                                text("Remember input mode per window").size(13),
                                text("Controlled by Windows Settings in TSF mode")
                                    .size(11)
                                    .color(muted),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                            container(
                                text(if win_per_app {
                                    "ON in Windows"
                                } else {
                                    "OFF in Windows"
                                })
                                .size(11),
                            )
                            .padding([3, 8])
                            .style(theme::status_badge_style(dark, win_per_app)),
                            button(text("Open Windows Settings").size(11.5))
                                .padding([5, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::OpenWindowsKeyboardSettings),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into()
                    } else {
                        crate::widgets::toggle_with_desc(
                            dark,
                            "Remember input mode per window",
                            "Keep separate Bengali / English state for each app window",
                            cfg.platform.windows.remember_window_mode,
                            Message::ToggleWindowsRememberWindowMode,
                        )
                    };
                    let win_col = column![
                        crate::widgets::indicator_mode_picker_row(dark, mode),
                        container(Space::with_height(1))
                            .width(Length::Fill)
                            .style(theme::hairline_style(dark)),
                        crate::widgets::toggle_with_desc(
                            dark,
                            "Start Lekhani with Windows",
                            "Launch automatically when you sign in",
                            cfg.platform.windows.start_with_windows,
                            Message::ToggleWindowsAutostart,
                        ),
                        crate::widgets::toggle_with_desc(
                            dark,
                            "Show Mode Toast (OSD)",
                            "Briefly flash বাংলা / English on mode switch",
                            cfg.general.show_osd,
                            Message::ToggleShowOsd,
                        ),
                        per_app_row,
                        text(format!("Input engine: {}", self.platform_diag.active_ime))
                            .size(11)
                            .color(muted),
                    ]
                    .spacing(10);
                    win_col.into()
                }
                #[cfg(target_os = "linux")]
                {
                    let backends = [
                        (LinuxImeBackend::Auto, "Auto"),
                        (LinuxImeBackend::Fcitx5, "Fcitx5"),
                        (LinuxImeBackend::IBus, "IBus"),
                    ];
                    let backend_row = iced::widget::Row::with_children(
                        backends
                            .iter()
                            .map(|(b, label)| {
                                button(text(*label).size(12))
                                    .padding([8, 14])
                                    .style(theme::pill_button_style(
                                        dark,
                                        cfg.platform.linux.ime_backend == *b,
                                    ))
                                    .on_press(Message::SetLinuxImeBackend(*b))
                                    .into()
                            })
                            .collect::<Vec<Element<'_, Message>>>(),
                    )
                    .spacing(8);

                    column![
                        text("Input Method Framework").size(13),
                        backend_row,
                        crate::widgets::toggle_with_desc(
                            dark,
                            "Show Mode Toast (OSD)",
                            "Briefly flash বাংলা / English on mode switch",
                            cfg.general.show_osd,
                            Message::ToggleShowOsd,
                        ),
                        crate::widgets::toggle_with_desc(
                            dark,
                            "Start optional standalone tray on login",
                            "Leave off when using Fcitx5's built-in tray icon",
                            cfg.platform.linux.autostart,
                            Message::ToggleLinuxAutostart,
                        ),
                        row![
                            text("Restart Fcitx5 / IBus after changing backend.")
                                .size(12)
                                .color(muted)
                                .width(Length::Fill),
                            button(text("Reload IME").size(12))
                                .padding([6, 12])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::ReloadLinuxIme),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(10)
                    .into()
                }
                #[cfg(not(any(target_os = "windows", target_os = "linux")))]
                {
                    text("No extra platform setup required.")
                        .size(13)
                        .color(muted)
                        .into()
                }
            }
            _ => {
                let samples = ["ami bangla", "amar desh", "biggan", "bhalobashi"];
                let sample_row = iced::widget::Row::with_children(
                    samples
                        .iter()
                        .map(|s| {
                            button(text(*s).size(11.5))
                                .padding([4, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::TestInputChanged((*s).to_string()))
                                .into()
                        })
                        .collect::<Vec<Element<'_, Message>>>(),
                )
                .spacing(6);

                column![
                    text("Test phonetic typing right here — click a sample or type your own.")
                        .size(13)
                        .color(muted),
                    row![text("Try:").size(11.5).color(muted), sample_row]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    iced::widget::text_input("Type 'ami bangla' to preview...", &self.test_input)
                        .style(theme::input_style(dark))
                        .on_input(Message::TestInputChanged)
                        .padding([10, 12])
                        .size(14),
                    container(
                        text(if self.test_output.is_empty() {
                            "Preview appears here"
                        } else {
                            &self.test_output
                        })
                        .size(22)
                        .shaping(iced::widget::text::Shaping::Advanced)
                        .color(if self.test_output.is_empty() {
                            muted
                        } else {
                            accent
                        }),
                    )
                    .padding([14, 16])
                    .width(Length::Fill)
                    .style(theme::group_style(dark)),
                    if !self.test_candidates.is_empty() {
                        let cand_pills = iced::widget::Row::with_children(
                            self.test_candidates
                                .iter()
                                .take(5)
                                .enumerate()
                                .map(|(i, c)| {
                                    container(
                                        text(format!("{} {}", i + 1, c))
                                            .size(12)
                                            .shaping(iced::widget::text::Shaping::Advanced),
                                    )
                                    .padding([4, 10])
                                    .style(theme::preview_chip_style(dark, i == 0))
                                    .into()
                                })
                                .collect::<Vec<Element<'_, Message>>>(),
                        )
                        .spacing(6);
                        Element::from(cand_pills)
                    } else {
                        Space::with_height(0).into()
                    },
                ]
                .spacing(10)
                .into()
            }
        };

        let back_btn: Element<'_, Message> = if step > 0 {
            button(text("Back").size(13))
                .padding([8, 16])
                .style(theme::pill_button_style(dark, false))
                .on_press(Message::SetupStep(step - 1))
                .into()
        } else {
            button(text("Skip").size(13))
                .padding([8, 16])
                .style(theme::pill_button_style(dark, false))
                .on_press(Message::CompleteSetup)
                .into()
        };

        let next_btn: Element<'_, Message> = if step < 3 {
            button(text("Next").size(13))
                .padding([8, 22])
                .style(theme::pill_button_style(dark, true))
                .on_press(Message::SetupStep(step + 1))
                .into()
        } else {
            button(text("Start Typing").size(13))
                .padding([8, 22])
                .style(theme::pill_button_style(dark, true))
                .on_press(Message::CompleteSetup)
                .into()
        };

        let frame = column![
            row![
                logo,
                column![
                    text("Welcome to Lekhani").size(22),
                    text(step_titles[step]).size(13).color(muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                text(format!("{} / 4", step + 1)).size(12).color(muted),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            crate::widgets::card(dark, container(slide).padding([8, 4])),
            row![
                back_btn,
                Space::with_width(Length::Fill),
                dots,
                Space::with_width(Length::Fill),
                next_btn,
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(22)
        .max_width(600);

        container(
            column![
                Space::with_height(Length::Fill),
                container(frame).center_x(Length::Fill),
                Space::with_height(Length::Fill),
            ]
            .padding(28),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        if self.setup_mode {
            return self.view_setup();
        }
        let dark = self.dark();
        let muted = theme::muted_text(dark);

        let logo = svg(svg::Handle::from_memory(
            include_bytes!("../../../data/icons/ui/logo.svg").as_slice(),
        ))
        .width(30)
        .height(30);

        let nav = column![
            row![
                logo,
                column![
                    text("Lekhani").size(17),
                    text("Settings").size(11).color(muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            Space::with_height(12),
            self.nav_btn("Home", Tab::Home, r#"<path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/>"#),
            self.nav_btn("Layouts & Fixed", Tab::Layouts, r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M6 8h.01M10 8h.01M14 8h.01M18 8h.01M8 12h.01M12 12h.01M16 12h.01M7 16h10"/>"#),
            self.nav_btn("Layout Viewer", Tab::Viewer, r#"<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 9h2M11 9h2M15 9h2M7 13h10"/>"#),
            self.nav_btn("Tools & Conjuncts", Tab::Tools, r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>"#),
            self.nav_btn("Dictionary", Tab::Dictionary, r#"<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>"#),
            self.nav_btn("Preferences", Tab::Preferences, r#"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"#),
            self.nav_btn("Backup & About", Tab::Backup, r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#),
            Space::with_height(Length::Fill),
            text(if self.status_note.is_empty() {
                concat!("Version ", env!("CARGO_PKG_VERSION"))
            } else {
                &self.status_note
            })
            .size(11)
            .color(if self.status_note.is_empty() {
                muted
            } else {
                theme::lerp_color(theme::accent(), muted, ease_out_cubic(self.status_anim))
            }),
        ]
        .spacing(4)
        .padding(14)
        .width(200);

        let body: Element<'_, Message> = match self.active_tab {
            Tab::Home => self.view_home(),
            Tab::Layouts => self.view_layouts(),
            Tab::Viewer => self.view_viewer(),
            Tab::Tools => self.view_tools(),
            Tab::Dictionary => self.view_dictionary(),
            Tab::Preferences => self.view_preferences(),
            Tab::Backup => self.view_backup(),
        };

        let glide_offset = (1.0 - ease_out_cubic(self.tab_anim)) * 12.0;
        let animated_body = container(column![Space::with_height(glide_offset), body])
            .max_width(720)
            .width(Length::Fill);

        row![
            container(nav)
                .height(Length::Fill)
                .style(theme::sidebar_style(dark)),
            container(Space::with_width(1))
                .height(Length::Fill)
                .style(theme::hairline_style(dark)),
            scrollable(
                container(animated_body)
                    .padding(24)
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
            )
            .style(theme::scrollable_style(dark))
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .into()
    }

    fn nav_btn<'a>(&self, label: &'a str, tab: Tab, svg_path: &str) -> Element<'a, Message> {
        let active = self.active_tab == tab;
        let dark = self.dark();
        let icon_color = if active {
            if dark {
                iced::Color::WHITE
            } else {
                iced::Color::from_rgb8(0x11, 0x18, 0x27)
            }
        } else {
            theme::muted_text(dark)
        };
        let eased = ease_out_cubic(self.tab_anim);
        let ind_height = if active { 4.0 + 12.0 * eased } else { 16.0 };
        let indicator =
            container(Space::new(3, ind_height)).style(theme::nav_indicator_style(active, eased));
        button(
            row![
                indicator,
                theme::nav_svg(svg_path, icon_color),
                text(label).size(13),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::nav_button_style(dark, active))
        .on_press(Message::SelectTab(tab))
        .into()
    }
}

#[cfg(target_os = "windows")]
fn windows_wake_subscription() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(8, |mut tx| async move {
        std::thread::spawn(move || {
            use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
            use windows_sys::Win32::System::Threading::{
                CreateEventW, WaitForSingleObject, INFINITE,
            };

            let ev_name: Vec<u16> = lekhani_settings::WINDOWS_SETTINGS_WAKE_EVENT
                .encode_utf16()
                .collect();
            let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, ev_name.as_ptr()) };
            if ev.is_null() {
                return;
            }
            loop {
                let res = unsafe { WaitForSingleObject(ev, INFINITE) };
                if res != WAIT_OBJECT_0 {
                    break;
                }
                let tab = lekhani_settings::take_settings_tab_request();
                if tx.try_send(Message::ExternalActivate(tab)).is_err() {
                    break;
                }
            }
            unsafe { CloseHandle(ev) };
        });
        std::future::pending::<()>().await;
    })
}

fn snapshot_learner_memory(
    l: &lekhani_core::phonetic::learner::AutonomousLearner,
) -> (usize, usize, Vec<String>, Vec<(String, u32)>, u32) {
    let threshold = l.auto_learn_threshold.max(1);
    let mut learned: Vec<String> = l
        .learned_words
        .iter()
        .filter(|w| !l.custom_user_words.contains(*w))
        .cloned()
        .collect();
    learned.sort();
    let mut observing: Vec<(String, u32)> = l
        .observed_counts
        .iter()
        .filter(|(w, &count)| {
            count > 0
                && count < threshold
                && !l.learned_words.contains(*w)
                && !l.custom_user_words.contains(*w)
        })
        .map(|(w, &count)| (w.clone(), count))
        .collect();
    observing.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    (
        learned.len(),
        l.user_bigrams.len().saturating_sub(baseline_bigram_count()),
        learned,
        observing,
        threshold,
    )
}
