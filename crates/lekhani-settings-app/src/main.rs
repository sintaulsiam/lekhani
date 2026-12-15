mod theme;

use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, svg, text, text_input, toggler,
    vertical_rule, Space,
};
use iced::{window, Alignment, Element, Length, Task, Theme};
use lekhani_core::conjuncts::{ConjunctCatalog, ConjunctInfo};
use lekhani_core::converter::bijoy::{bijoy_to_unicode, unicode_to_bijoy};
use lekhani_core::session::InputSession;
use lekhani_settings::{AiProfile, AppConfig, ConfigManager};

pub fn main() -> iced::Result {
    iced::application(
        "Lekhani Settings",
        LekhaniSettingsApp::update,
        LekhaniSettingsApp::view,
    )
    .theme(LekhaniSettingsApp::theme)
    .subscription(LekhaniSettingsApp::subscription)
    .window(window::Settings {
        size: iced::Size::new(760.0, 520.0),
        transparent: false,
        icon: window::icon::from_file_data(include_bytes!("../../../data/icons/128.png"), None)
            .ok(),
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
    ToggleHorizontalCandidates(bool),
    ToggleShowOsd(bool),
    ToggleCheckUpdates(bool),
    ToggleDarkMode(bool),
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
    DictTriggerChanged(String),
    DictReplacementChanged(String),
    AddDictEntry,
    RemoveDictEntry(String),
    BijoyInputChanged(String),
    ConvertUnicodeToBijoy,
    ConvertBijoyToUnicode,
    ConjunctQueryChanged(String),
    ExportBackup,
    ImportBackup,
    ResetLearnedMemory,
    RestoreDefaults,
}

struct LekhaniSettingsApp {
    config_mgr: ConfigManager,
    session: InputSession,
    active_tab: Tab,
    dict_search: String,
    dict_trigger: String,
    dict_replacement: String,
    user_dict: Vec<(String, String)>,
    bijoy_input: String,
    bijoy_output: String,
    conjunct_query: String,
    conjunct_results: Vec<ConjunctInfo>,
    learned_words_count: usize,
    learned_bigrams_count: usize,
    status_note: String,
    tab_anim: f32,
    layout_anim: f32,
    status_anim: f32,
    last_tick: Option<std::time::Instant>,
}

impl LekhaniSettingsApp {
    fn new() -> (Self, Task<Message>) {
        let config_mgr = ConfigManager::new();
        let mut session = InputSession::new();
        config_mgr.config.apply_to_session(&mut session);

        let ac_path = config_mgr.get_user_autocorrect_path();
        session.load_user_autocorrect(&ac_path);
        let user_dict = read_sorted_user_dict(&session);
        let (learned_words_count, learned_bigrams_count) = {
            let db = &session.phonetic.suggestion_engine.database;
            if let Ok(l) = db.learner.read() {
                (l.learned_words.len(), l.user_bigrams.len())
            } else {
                (0, 0)
            }
        };
        (
            Self {
                config_mgr,
                session,
                active_tab: match std::env::var("LEKHANI_TAB").as_deref() {
                    Ok("layouts") => Tab::Layouts,
                    Ok("tools") => Tab::Tools,
                    Ok("dictionary") => Tab::Dictionary,
                    Ok("preferences") => Tab::Preferences,
                    Ok("backup") => Tab::Backup,
                    _ => Tab::Home,
                },
                dict_search: String::new(),
                dict_trigger: String::new(),
                dict_replacement: String::new(),
                user_dict,
                bijoy_input: String::new(),
                bijoy_output: String::new(),
                conjunct_query: String::new(),
                conjunct_results: ConjunctCatalog::all(),
                learned_words_count,
                learned_bigrams_count,
                status_note: String::new(),
                tab_anim: 1.0,
                layout_anim: 1.0,
                status_anim: 1.0,
                last_tick: None,
            },
            Task::none(),
        )
    }

    fn dark(&self) -> bool {
        self.config_mgr.config.ui.dark_mode
    }

    fn theme(&self) -> Theme {
        theme::build_theme(self.dark())
    }

    fn is_classic(&self) -> bool {
        self.config_mgr.config.global_classic_mode()
    }

    fn is_active_classic(&self) -> bool {
        let active = &self.config_mgr.config.general.active_layout;
        self.config_mgr.config.effective_classic_mode(active)
    }

    fn save_and_sync(&mut self) {
        self.config_mgr.config.apply_to_session(&mut self.session);
        self.config_mgr.save();
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        if self.tab_anim < 1.0 || self.layout_anim < 1.0 || self.status_anim < 1.0 {
            window::frames().map(Message::Tick)
        } else {
            iced::Subscription::none()
        }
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
                let global = self.config_mgr.config.phonetic.enter_key_closes_candidate_window;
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
            Message::ToggleHorizontalCandidates(v) => {
                self.config_mgr.config.ui.horizontal_candidates = v;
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
            Message::ResetLearnedMemory => {
                if let Ok(mut l) = self
                    .session
                    .phonetic
                    .suggestion_engine
                    .database
                    .learner
                    .write()
                {
                    l.clear_user_data();
                }
                self.learned_words_count = 0;
                self.learned_bigrams_count = 0;
                self.status_note = "Cleared learned typing memory".to_string();
            }
            Message::RestoreDefaults => {
                self.config_mgr.config = AppConfig::default();
                self.save_and_sync();
                self.status_note = "Restored default settings".to_string();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);

        let logo = svg(svg::Handle::from_memory(
            include_bytes!("../../../data/icons/lekhani.svg").as_slice(),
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
            self.nav_btn("Tools & Conjuncts", Tab::Tools, r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>"#),
            self.nav_btn("Dictionary", Tab::Dictionary, r#"<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>"#),
            self.nav_btn("Preferences", Tab::Preferences, r#"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"#),
            self.nav_btn("Backup & About", Tab::Backup, r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#),
            Space::with_height(Length::Fill),
            text(if self.status_note.is_empty() {
                "Version 1.2.0"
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
            Tab::Tools => self.view_tools(),
            Tab::Dictionary => self.view_dictionary(),
            Tab::Preferences => self.view_preferences(),
            Tab::Backup => self.view_backup(),
        };

        let glide_offset = (1.0 - ease_out_cubic(self.tab_anim)) * 12.0;
        let animated_body = column![Space::with_height(glide_offset), body];

        row![
            container(nav)
                .height(Length::Fill)
                .style(theme::sidebar_style(dark)),
            vertical_rule(1),
            container(scrollable(container(animated_body).padding(24)))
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
        let indicator = container(Space::new(3, ind_height))
            .style(theme::nav_indicator_style(active, eased));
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

    fn view_home(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let classic = self.is_active_classic();

        let segmented_mode = container(
            row![
                button(text("Smart").size(12))
                    .padding([5, 12])
                    .style(theme::pill_button_style(dark, !classic))
                    .on_press(Message::OverrideClassicMode(false)),
                button(text("Classic").size(12))
                    .padding([5, 12])
                    .style(theme::pill_button_style(dark, classic))
                    .on_press(Message::OverrideClassicMode(true)),
            ]
            .spacing(3),
        )
        .padding(3)
        .style(theme::segmented_track_style(dark));

        column![
            text("Home").size(22),
            section_label(dark, "ACTIVE INPUT"),
            card(
                dark,
                column![
                    row![
                        column![
                            text("Active Layout").size(13).color(muted),
                            text(self.config_mgr.config.general.active_layout.clone()).size(16),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(text("Change").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Layouts)),
                    ]
                    .align_y(Alignment::Center),
                    hairline_rule(dark),
                    row![
                        column![
                            text("Engine Mode").size(14),
                            text(if classic {
                                "Exact phonetic rules • No AI autocorrect"
                            } else {
                                "Context-aware spelling & suggestions"
                            })
                            .size(12)
                            .color(muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        segmented_mode,
                    ]
                    .align_y(Alignment::Center),
                    hairline_rule(dark),
                    text(format!(
                        "{} shortcuts  •  {} learned words  •  {} phrases",
                        self.user_dict.len(),
                        self.learned_words_count,
                        self.learned_bigrams_count
                    ))
                    .size(12)
                    .color(muted),
                ]
                .spacing(12)
            ),
            section_label(dark, "QUICK ACCESS"),
            card(
                dark,
                column![
                    row![
                        column![
                            text("Bijoy Converter & Conjuncts").size(14),
                            text("Convert Bijoy/Unicode or browse যুক্তবর্ণ").size(12).color(muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(text("Open Tools").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Tools)),
                    ]
                    .align_y(Alignment::Center),
                    hairline_rule(dark),
                    row![
                        column![
                            text("Personal Dictionary").size(14),
                            text("Manage custom Banglish shortcuts").size(12).color(muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(text("Open Dictionary").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Dictionary)),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(12)
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_layouts(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let phonetic_layouts = [
            ("Lekhani Phonetic (LPS)", "Zero-case mobile/PC phonetic with letter chips"),
            ("Avro Phonetic", "Classic Avro Phonetic muscle memory"),
        ];
        let fixed_layouts = [
            ("Lekhani Probaho", "Ergonomic fixed layout"),
            ("National (Jatiya)", "Official BBS National fixed layout"),
            ("Probhat", "Popular fixed layout"),
            ("UniJoy", "Traditional Bijoy-style fixed layout"),
        ];

        let layout_progress = ease_out_cubic(self.layout_anim);
        let mut list = column![
            text("Layouts & Fixed").size(22),
            section_label(dark, "PHONETIC"),
            card(
                dark,
                layout_group_view(
                    dark,
                    &self.config_mgr.config.general.active_layout,
                    &phonetic_layouts,
                    muted,
                    layout_progress,
                ),
            ),
            section_label(dark, "FIXED & ERGONOMIC"),
            card(
                dark,
                layout_group_view(
                    dark,
                    &self.config_mgr.config.general.active_layout,
                    &fixed_layouts,
                    muted,
                    layout_progress,
                ),
            ),
        ]
        .spacing(10);

        let active_layout = &self.config_mgr.config.general.active_layout;
        let cfg = &self.config_mgr.config;
        let has_override = cfg.has_layout_override(active_layout);
        let override_header: Element<'_, Message> = if has_override {
            row![
                text("Custom override active for this layout")
                    .size(12)
                    .color(theme::accent())
                    .width(Length::Fill),
                button(text("Reset to Global").size(11))
                    .padding([4, 10])
                    .style(theme::pill_button_style(dark, false))
                    .on_press(Message::ResetLayoutOverride),
            ]
            .align_y(Alignment::Center)
            .into()
        } else {
            text("Inheriting global defaults from Preferences")
                .size(12)
                .color(muted)
                .into()
        };

        if active_layout.contains("LPS") {
            list = list.push(section_label(dark, "ACTIVE LAYOUT SETTINGS (LPS)"));
            list = list.push(card(
                dark,
                column![
                    override_header,
                    hairline_rule(dark),
                    toggle_inline(
                        dark,
                        "Classic Mode (Zero AI)",
                        cfg.effective_classic_mode(active_layout),
                        Message::OverrideClassicMode,
                    ),
                    toggle_inline(
                        dark,
                        "Use Dictionary",
                        cfg.effective_use_dictionary(active_layout),
                        Message::OverrideUseDict,
                    ),
                    toggle_inline(
                        dark,
                        "Include English Suggestions",
                        cfg.effective_include_english(active_layout),
                        Message::OverrideIncludeEng,
                    ),
                    toggle_inline(
                        dark,
                        "Suggest Next Words",
                        cfg.effective_predictive_next_words(active_layout),
                        Message::OverridePredictiveNext,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Dari (.)",
                        cfg.effective_auto_dari(active_layout),
                        Message::OverrideAutoDari,
                    ),
                ]
                .spacing(10),
            ));
        } else if active_layout.contains("Avro") {
            list = list.push(section_label(dark, "ACTIVE LAYOUT SETTINGS (AVRO)"));
            list = list.push(card(
                dark,
                column![
                    override_header,
                    hairline_rule(dark),
                    toggle_inline(
                        dark,
                        "Classic Mode (Zero AI)",
                        cfg.effective_classic_mode(active_layout),
                        Message::OverrideClassicMode,
                    ),
                    toggle_inline(
                        dark,
                        "Use Dictionary",
                        cfg.effective_use_dictionary(active_layout),
                        Message::OverrideUseDict,
                    ),
                    toggle_inline(
                        dark,
                        "Include English Suggestions",
                        cfg.effective_include_english(active_layout),
                        Message::OverrideIncludeEng,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Dari (.)",
                        cfg.effective_auto_dari(active_layout),
                        Message::OverrideAutoDari,
                    ),
                    toggle_inline(
                        dark,
                        "Enter Closes Candidate Window",
                        cfg.effective_enter_closes(active_layout),
                        Message::OverrideEnterCloses,
                    ),
                ]
                .spacing(10),
            ));
        } else {
            let fixed = &cfg.fixed;
            list = list.push(section_label(dark, "ACTIVE LAYOUT SETTINGS (FIXED)"));
            list = list.push(card(
                dark,
                column![
                    override_header,
                    hairline_rule(dark),
                    toggle_inline(
                        dark,
                        "Auto Vowel Forming",
                        fixed.auto_vowel_forming,
                        Message::ToggleFixedAutoVowel,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Chandra Position",
                        fixed.auto_chandra_position,
                        Message::ToggleFixedAutoChandra,
                    ),
                    toggle_inline(
                        dark,
                        "Traditional Kar",
                        fixed.traditional_kar,
                        Message::ToggleFixedTraditionalKar,
                    ),
                    toggle_inline(dark, "Old Reph", fixed.old_reph, Message::ToggleFixedOldReph),
                    toggle_inline(
                        dark,
                        "Bengali Numberpad",
                        fixed.numberpad,
                        Message::ToggleFixedNumberpad,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Dari (.)",
                        cfg.effective_auto_dari(active_layout),
                        Message::OverrideAutoDari,
                    ),
                ]
                .spacing(10),
            ));
        }

        list = list.push(section_label(dark, "KEYBOARD QUICK REFERENCE"));
        list = list.push(card(
            dark,
            layout_reference_view(&self.config_mgr.config.general.active_layout, muted),
        ));

        let toggle_keys = ["Ctrl+Space", "Shift+Space", "Right Alt", "F12"];
        let mut key_row = row![text("Switch Shortcut").size(14).width(Length::Fill)].spacing(6);
        for tk in toggle_keys {
            let active = self.config_mgr.config.general.toggle_key == tk;
            key_row = key_row.push(
                button(text(tk).size(12))
                    .padding([6, 10])
                    .style(theme::pill_button_style(dark, active))
                    .on_press(Message::SetToggleKey(tk.to_string())),
            );
        }
        list = list.push(section_label(dark, "SWITCH SHORTCUT"));
        list = list.push(card(dark, key_row.align_y(Alignment::Center)));
        list.into()
    }

    fn view_tools(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);

        let mut conj_col = column![].spacing(8);
        for c in self.conjunct_results.iter().take(40) {
            conj_col = conj_col.push(card(
                dark,
                row![
                    text(&c.conjunct).size(22).width(44),
                    column![
                        text(format!("{}   •   {}", c.breakdown, c.phonetic)).size(13),
                        text(&c.examples).size(12).color(muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .align_y(Alignment::Center),
            ));
        }

        column![
            text("Tools & Reference").size(22),
            card(
                dark,
                column![
                    text("Bijoy <-> Unicode Converter").size(16),
                    text_input("Paste Unicode or Bijoy ANSI text...", &self.bijoy_input)
                        .style(theme::input_style(dark))
                        .on_input(Message::BijoyInputChanged)
                        .padding(10),
                    row![
                        button(text("Unicode -> Bijoy").size(13))
                            .padding([7, 14])
                            .style(theme::pill_button_style(dark, true))
                            .on_press(Message::ConvertUnicodeToBijoy),
                        button(text("Bijoy -> Unicode").size(13))
                            .padding([7, 14])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::ConvertBijoyToUnicode),
                    ]
                    .spacing(8),
                    text_input("Converted output...", &self.bijoy_output)
                        .style(theme::input_style(dark))
                        .padding(10),
                ]
                .spacing(10)
            ),
            card(
                dark,
                column![
                    text("Conjuncts (যুক্তবর্ণ) Reference").size(16),
                    text_input(
                        "Search conjuncts (e.g. kkh, ক্ষ, ন্দ, শিক্ষা)...",
                        &self.conjunct_query
                    )
                    .style(theme::input_style(dark))
                    .on_input(Message::ConjunctQueryChanged)
                    .padding(10),
                ]
                .spacing(8)
            ),
            conj_col,
        ]
        .spacing(12)
        .into()
    }

    fn view_dictionary(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let query = self.dict_search.trim().to_lowercase();
        let mut col = column![
            text("Personal Dictionary & Shortcuts").size(22),
            card(
                dark,
                column![
                    row![
                        text_input("Shortcut (e.g. bapar)", &self.dict_trigger)
                            .style(theme::input_style(dark))
                            .on_input(Message::DictTriggerChanged)
                            .padding(8),
                        text_input("Bengali (e.g. ব্যাপার)", &self.dict_replacement)
                            .style(theme::input_style(dark))
                            .on_input(Message::DictReplacementChanged)
                            .padding(8),
                        button(text("Add").size(13))
                            .padding([8, 16])
                            .style(theme::pill_button_style(dark, true))
                            .on_press(Message::AddDictEntry),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text_input("Search shortcuts...", &self.dict_search)
                        .style(theme::input_style(dark))
                        .on_input(Message::DictSearchChanged)
                        .padding(8),
                ]
                .spacing(8)
            ),
        ]
        .spacing(10);

        for (k, v) in self
            .user_dict
            .iter()
            .filter(|(k, v)| query.is_empty() || k.to_lowercase().contains(&query) || v.contains(&query))
            .take(50)
        {
            let key_owned = k.clone();
            col = col.push(card(
                dark,
                row![
                    text(format!("{k}   ->   {v}")).size(14).width(Length::Fill),
                    button(text("Remove").size(12))
                        .padding([5, 10])
                        .style(theme::danger_button_style(dark))
                        .on_press(Message::RemoveDictEntry(key_owned)),
                ]
                .align_y(Alignment::Center),
            ));
        }
        col.into()
    }

    fn view_preferences(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let cfg = &self.config_mgr.config;
        column![
            text("Preferences").size(22),
            section_label(dark, "GLOBAL ENGINE DEFAULTS"),
            card(
                dark,
                column![
                    toggle_inline(dark, "Classic Mode (Zero AI)", self.is_classic(), Message::SetClassicMode),
                    toggle_inline(dark, "Use Dictionary", cfg.phonetic.use_dictionary, Message::ToggleUseDict),
                    toggle_inline(dark, "Include English Suggestions", cfg.phonetic.include_english, Message::ToggleIncludeEng),
                    toggle_inline(dark, "Suggest Next Words", cfg.phonetic.enable_predictive_next_words, Message::TogglePredictiveNext),
                    toggle_inline(dark, "Common Phrase Completion", cfg.phonetic.enable_phrase_prediction, Message::TogglePhrasePrediction),
                    toggle_inline(dark, "Repeated Words (দ্বিরুক্ত)", cfg.phonetic.enable_reduplication, Message::ToggleReduplication),
                    toggle_inline(dark, "Quick Math & Date Tools", cfg.phonetic.enable_dynamic_macros, Message::ToggleDynamicMacros),
                ]
                .spacing(10)
            ),
            section_label(dark, "SMART ASSISTANCE"),
            card(
                dark,
                column![
                    toggle_inline(dark, "Code & URL Shield", cfg.phonetic.enable_code_shield, Message::ToggleCodeShield),
                    toggle_inline(dark, "Auto-Separate Joined Words", cfg.phonetic.enable_word_segmentation, Message::ToggleWordSegmentation),
                    toggle_inline(dark, "Colloquial & Dialects", cfg.phonetic.enable_colloquial_dialects, Message::ToggleColloquialDialects),
                    toggle_inline(dark, "Chat Shortcuts", cfg.phonetic.enable_banglish_shorthand, Message::ToggleBanglishShorthand),
                    toggle_inline(dark, "Auto Dari (.)", cfg.general.auto_dari, Message::ToggleAutoDari),
                    toggle_inline(dark, "Enter Closes Candidate Window", cfg.phonetic.enter_key_closes_candidate_window, Message::ToggleEnterCloses),
                ]
                .spacing(10)
            ),
            section_label(dark, "APPEARANCE & SYSTEM"),
            card(
                dark,
                column![
                    toggle_inline(dark, "Horizontal Candidate Strip", cfg.ui.horizontal_candidates, Message::ToggleHorizontalCandidates),
                    toggle_inline(dark, "Show On-Screen Indicator (OSD)", cfg.general.show_osd, Message::ToggleShowOsd),
                    toggle_inline(dark, "Check for Updates", cfg.general.check_updates, Message::ToggleCheckUpdates),
                    toggle_inline(dark, "Dark Mode", cfg.ui.dark_mode, Message::ToggleDarkMode),
                ]
                .spacing(10)
            ),
        ]
        .spacing(10)
        .into()
    }

    fn view_backup(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        column![
            text("Backup & About").size(22),
            card(
                dark,
                column![
                    text("Backup & Restore").size(15),
                    text("Export or restore your layouts, shortcuts, and preferences as JSON.")
                        .size(12)
                        .color(muted),
                    row![
                        button(text("Export Backup...").size(13))
                            .padding([8, 14])
                            .style(theme::pill_button_style(dark, true))
                            .on_press(Message::ExportBackup),
                        button(text("Import & Restore...").size(13))
                            .padding([8, 14])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::ImportBackup),
                    ]
                    .spacing(8),
                ]
                .spacing(10)
            ),
            card(
                dark,
                column![
                    row![
                        text("Clear Learned Typing Memory").size(14).width(Length::Fill),
                        button(text("Reset Memory").size(12))
                            .padding([6, 12])
                            .style(theme::danger_button_style(dark))
                            .on_press(Message::ResetLearnedMemory),
                    ]
                    .align_y(Alignment::Center),
                    hairline_rule(dark),
                    row![
                        text("Restore Default Settings").size(14).width(Length::Fill),
                        button(text("Restore Defaults").size(12))
                            .padding([6, 12])
                            .style(theme::danger_button_style(dark))
                            .on_press(Message::RestoreDefaults),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(10)
            ),
            card(
                dark,
                column![
                    text("Lekhani Desktop").size(16),
                    text("Version 1.2.0 • Bengali Keyboard").size(13).color(muted),
                ]
                .spacing(4)
            ),
        ]
        .spacing(12)
        .into()
    }
}

fn read_sorted_user_dict(session: &InputSession) -> Vec<(String, String)> {
    let mut dict: Vec<(String, String)> = session
        .phonetic
        .suggestion_engine
        .database
        .get_user_autocorrect()
        .into_iter()
        .collect();
    dict.sort_by(|a, b| a.0.cmp(&b.0));
    dict
}

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn layout_group_view<'a>(
    dark: bool,
    active_layout: &str,
    items: &[(&'static str, &'static str)],
    muted: iced::Color,
    progress: f32,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(4);
    for (idx, (name, desc)) in items.iter().enumerate() {
        if idx > 0 {
            rows = rows.push(hairline_rule(dark));
        }
        let is_active = active_layout == *name;
        let mut row_content = row![
            container("")
                .width(16)
                .height(16)
                .style(theme::radio_dot_style(dark, is_active, progress)),
            column![text(*name).size(14), text(*desc).size(12).color(muted)]
                .spacing(2)
                .width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        if is_active {
            row_content = row_content.push(
                container(text("Active").size(11))
                    .padding([3, 8])
                    .style(theme::active_badge_style(dark)),
            );
        }
        rows = rows.push(
            button(row_content)
                .padding([8, 6])
                .width(Length::Fill)
                .style(theme::layout_row_button_style(dark, is_active))
                .on_press(Message::SelectLayout((*name).to_string())),
        );
    }
    rows.into()
}

fn hairline_rule<'a>(dark: bool) -> Element<'a, Message> {
    horizontal_rule(1).style(theme::rule_style(dark)).into()
}

fn section_label<'a>(dark: bool, label: &'a str) -> Element<'a, Message> {
    text(label)
        .size(11)
        .color(theme::muted_text(dark))
        .into()
}

fn toggle_inline<'a>(
    dark: bool,
    label: &'a str,
    checked: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    row![
        text(label).size(14).width(Length::Fill),
        toggler(checked)
            .style(theme::toggler_style(dark))
            .on_toggle(on_toggle),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn layout_reference_view<'a>(layout_name: &'a str, muted: iced::Color) -> Element<'a, Message> {
    let lines: &[(&str, &str)] = if layout_name.contains("LPS") {
        &[
            ("o  vs  w / O", "o = অ (mon -> মন),  w / O = ো (twmar -> তোমার)"),
            ("y  (য-ফলা)", "byapar -> ব্যাপার  (Smart Mode also recovers bapar)"),
            ("-  and  +", "t-a -> তআ (separate vowels),  k+ -> ক্ (hasanta)"),
            ("^  and  Shift", "^ -> ঁ (chandrabindu),  T/D/N/S/R -> ট/ড/ণ/শ/ড়"),
            ("Alt+1 / Alt+2", "Swap active letter chip mid-word on PC"),
        ]
    } else if layout_name.contains("Avro") {
        &[
            ("o  vs  a", "o = ও / ো (tomar -> তোমার),  a = আ / া"),
            ("Shift keys", "T/D/N/S/Sh -> ট/ড/ণ/শ/ষ,  ng -> ং,  Ng -> ঙ"),
            ("Conjuncts", "kkh / kSh -> ক্ষ,  rri -> ঋ / ৃ,  ^ -> ঁ"),
            ("Operators", "` forces literal rule,  ,, adds hasanta"),
        ]
    } else {
        &[
            ("Shift layer", "Use Shift for aspirated consonants & long vowels"),
            ("Hasanta link", "Join consonants with the Hasanta / link key"),
            ("Switch shortcut", "Use your configured Switch Shortcut to cycle layouts"),
        ]
    };

    let mut col = column![text(format!("{layout_name} — Key Guide")).size(14)].spacing(8);
    for (k, desc) in lines {
        col = col.push(
            row![
                text(*k).size(12).width(120),
                text(*desc).size(12).color(muted).width(Length::Fill),
            ]
            .align_y(Alignment::Center),
        );
    }
    col.into()
}

fn card<'a>(dark: bool, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(theme::group_style(dark))
        .into()
}
