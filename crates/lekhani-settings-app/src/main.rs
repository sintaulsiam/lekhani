use iced::widget::{
    button, column, container, row, scrollable, text, text_input, toggler, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Task, Theme};
use lekhani_core::session::InputSession;
use lekhani_settings::{AiProfile, ConfigManager};

pub fn main() -> iced::Result {
    iced::application(
        "Lekhani Settings",
        LekhaniSettingsApp::update,
        LekhaniSettingsApp::view,
    )
    .theme(LekhaniSettingsApp::theme)
    .window_size((780.0, 620.0))
    .run_with(LekhaniSettingsApp::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Layouts,
    Dictionary,
    Preferences,
    About,
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(Tab),
    SelectLayout(String),
    SetClassicMode(bool),
    TogglePredictiveNext(bool),
    ToggleCodeShield(bool),
    ToggleAutoDari(bool),
    ToggleBanglishShorthand(bool),
    ToggleReduplication(bool),
    ToggleColloquialDialects(bool),
    ToggleHorizontalCandidates(bool),
    ToggleDarkMode(bool),
    TestInputChanged(String),
    DictTriggerChanged(String),
    DictReplacementChanged(String),
    AddDictEntry,
    RemoveDictEntry(String),
    ResetLearnedMemory,
}

struct LekhaniSettingsApp {
    config_mgr: ConfigManager,
    session: InputSession,
    active_tab: Tab,
    test_raw: String,
    test_preview: String,
    dict_trigger: String,
    dict_replacement: String,
    user_dict: Vec<(String, String)>,
    status_note: String,
}

impl LekhaniSettingsApp {
    fn new() -> (Self, Task<Message>) {
        let config_mgr = ConfigManager::new();
        let mut session = InputSession::new();
        config_mgr.config.apply_to_session(&mut session);

        let ac_path = config_mgr.get_user_autocorrect_path();
        session.load_user_autocorrect(&ac_path);
        let mut user_dict: Vec<(String, String)> = session
            .phonetic
            .suggestion_engine
            .database
            .get_user_autocorrect()
            .into_iter()
            .collect();
        user_dict.sort_by(|a, b| a.0.cmp(&b.0));

        (
            Self {
                config_mgr,
                session,
                active_tab: Tab::Home,
                test_raw: String::new(),
                test_preview: String::new(),
                dict_trigger: String::new(),
                dict_replacement: String::new(),
                user_dict,
                status_note: String::new(),
            },
            Task::none(),
        )
    }

    fn theme(&self) -> Theme {
        if self.config_mgr.config.ui.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn is_classic(&self) -> bool {
        self.config_mgr.config.phonetic.strict_avro_mode
            || self.config_mgr.config.phonetic.ai_profile == AiProfile::Off
    }

    fn save_and_sync(&mut self) {
        self.config_mgr.config.apply_to_session(&mut self.session);
        let _ = self.config_mgr.save();
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::SelectTab(tab) => {
                self.active_tab = tab;
            }
            Message::SelectLayout(name) => {
                self.config_mgr.config.general.active_layout = name;
                self.save_and_sync();
                self.status_note = format!("Active layout: {}", self.config_mgr.config.general.active_layout);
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
            }
            Message::TogglePredictiveNext(v) => {
                self.config_mgr.config.phonetic.enable_predictive_next_words = v;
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
            Message::ToggleDarkMode(v) => {
                self.config_mgr.config.ui.dark_mode = v;
                self.save_and_sync();
            }
            Message::TestInputChanged(val) => {
                self.test_raw = val;
                let empty = hashbrown::HashMap::new();
                let mut out = Vec::new();
                for word in self.test_raw.split_whitespace() {
                    let (cands, _) = self
                        .session
                        .phonetic
                        .suggestion_engine
                        .suggest(word, true, true, &empty);
                    out.push(cands.first().cloned().unwrap_or_else(|| word.to_string()));
                }
                self.test_preview = out.join(" ");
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
                    db.insert_user_autocorrect(k.clone(), v.clone());
                    let _ = db.save_user_autocorrect(&self.config_mgr.get_user_autocorrect_path());
                    self.user_dict.retain(|(ek, _)| ek != &k);
                    self.user_dict.push((k, v));
                    self.user_dict.sort_by(|a, b| a.0.cmp(&b.0));
                    self.dict_trigger.clear();
                    self.dict_replacement.clear();
                    self.status_note = "Saved custom shortcut".to_string();
                }
            }
            Message::RemoveDictEntry(trigger) => {
                let db = &self.session.phonetic.suggestion_engine.database;
                db.remove_user_autocorrect(&trigger);
                let _ = db.save_user_autocorrect(&self.config_mgr.get_user_autocorrect_path());
                self.user_dict.retain(|(k, _)| k != &trigger);
                self.status_note = format!("Removed '{trigger}'");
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
                self.status_note = "Cleared learned typing memory".to_string();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let nav = column![
            text("Lekhani").size(22),
            text("Desktop Settings").size(12),
            Space::with_height(12),
            self.nav_button("Home", Tab::Home),
            self.nav_button("Layouts", Tab::Layouts),
            self.nav_button("Dictionary", Tab::Dictionary),
            self.nav_button("Preferences", Tab::Preferences),
            self.nav_button("Backup & About", Tab::About),
            Space::with_height(Length::Fill),
            if self.status_note.is_empty() {
                text("100% Offline").size(11)
            } else {
                text(&self.status_note).size(11)
            }
        ]
        .spacing(6)
        .padding(16)
        .width(190);

        let body: Element<'_, Message> = match self.active_tab {
            Tab::Home => self.view_home(),
            Tab::Layouts => self.view_layouts(),
            Tab::Dictionary => self.view_dictionary(),
            Tab::Preferences => self.view_preferences(),
            Tab::About => self.view_about(),
        };

        let content = container(scrollable(container(body).padding(20)))
            .width(Length::Fill)
            .height(Length::Fill);

        row![
            container(nav).height(Length::Fill).style(card_style),
            content
        ]
        .into()
    }

    fn nav_button<'a>(&self, label: &'a str, tab: Tab) -> Element<'a, Message> {
        let active = self.active_tab == tab;
        button(text(label).size(14))
            .width(Length::Fill)
            .padding([10, 12])
            .style(move |theme: &Theme, _| {
                let palette = theme.extended_palette();
                button::Style {
                    background: Some(Background::Color(if active {
                        palette.primary.weak.color
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: if active {
                        palette.primary.weak.text
                    } else {
                        palette.background.base.text
                    },
                    border: Border {
                        radius: 8.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SelectTab(tab))
            .into()
    }

    fn view_home(&self) -> Element<'_, Message> {
        let mode_label = if self.is_classic() {
            "Classic Mode (Zero AI)"
        } else {
            "Smart Mode"
        };
        column![
            text("Home").size(22),
            card(
                column![
                    text(format!(
                        "Active Layout: {}",
                        self.config_mgr.config.general.active_layout
                    ))
                    .size(16),
                    text(format!("Engine Mode: {mode_label}")).size(13),
                    row![
                        button("Smart Mode").on_press(Message::SetClassicMode(false)),
                        button("Classic Mode").on_press(Message::SetClassicMode(true)),
                    ]
                    .spacing(8),
                ]
                .spacing(8)
            ),
            card(
                column![
                    text("Test Phonetic Typing").size(16),
                    text_input("Type e.g. amar sonar bangla, bapar, korom...", &self.test_raw)
                        .on_input(Message::TestInputChanged)
                        .padding(10),
                    text(if self.test_preview.is_empty() {
                        "Preview appears here"
                    } else {
                        &self.test_preview
                    })
                    .size(18),
                ]
                .spacing(8)
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_layouts(&self) -> Element<'_, Message> {
        let layouts = [
            "Lekhani Phonetic (LPS)",
            "Avro Phonetic",
            "Lekhani Probaho",
            "National (Jatiya)",
            "Probhat",
            "UniJoy",
        ];
        let mut list = column![text("Layouts & Mode").size(22)].spacing(10);
        for name in layouts {
            let is_active = self.config_mgr.config.general.active_layout == name;
            list = list.push(card(
                row![
                    column![
                        text(name).size(15),
                        text(if is_active { "Active" } else { "Available" }).size(12),
                    ]
                    .width(Length::Fill),
                    button(if is_active { "Selected" } else { "Use" })
                        .on_press(Message::SelectLayout(name.to_string())),
                ]
                .align_y(Alignment::Center),
            ));
        }
        list = list.push(card(
            row![
                column![
                    text("Classic Mode (Zero AI)").size(15),
                    text("Lock Slot 0 to deterministic rules; keep dictionary suggestions in Slots 1–5").size(12),
                ]
                .width(Length::Fill),
                toggler(self.is_classic()).on_toggle(Message::SetClassicMode),
            ]
            .align_y(Alignment::Center),
        ));
        list.into()
    }

    fn view_dictionary(&self) -> Element<'_, Message> {
        let mut col = column![
            text("Personal Dictionary & Shortcuts").size(22),
            card(
                row![
                    text_input("Shortcut (e.g. bapar)", &self.dict_trigger)
                        .on_input(Message::DictTriggerChanged)
                        .padding(8),
                    text_input("Bengali (e.g. ব্যাপার)", &self.dict_replacement)
                        .on_input(Message::DictReplacementChanged)
                        .padding(8),
                    button("Add").on_press(Message::AddDictEntry),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            ),
        ]
        .spacing(10);

        for (k, v) in self.user_dict.iter().take(40) {
            let key_owned = k.clone();
            col = col.push(card(
                row![
                    text(format!("{k}  ->  {v}")).width(Length::Fill),
                    button("Remove").on_press(Message::RemoveDictEntry(key_owned)),
                ]
                .align_y(Alignment::Center),
            ));
        }
        col.into()
    }

    fn view_preferences(&self) -> Element<'_, Message> {
        let cfg = &self.config_mgr.config;
        column![
            text("Preferences").size(22),
            toggle_row("Classic Mode (Zero AI)", self.is_classic(), Message::SetClassicMode),
            toggle_row(
                "Suggest Next Words",
                cfg.phonetic.enable_predictive_next_words,
                Message::TogglePredictiveNext,
            ),
            toggle_row(
                "Code & URL Shield",
                cfg.phonetic.enable_code_shield,
                Message::ToggleCodeShield,
            ),
            toggle_row(
                "Auto Dari (.)",
                cfg.general.auto_dari,
                Message::ToggleAutoDari,
            ),
            toggle_row(
                "Chat Shorthands",
                cfg.phonetic.enable_banglish_shorthand,
                Message::ToggleBanglishShorthand,
            ),
            toggle_row(
                "Repeated Words",
                cfg.phonetic.enable_reduplication,
                Message::ToggleReduplication,
            ),
            toggle_row(
                "Colloquial & Dialects",
                cfg.phonetic.enable_colloquial_dialects,
                Message::ToggleColloquialDialects,
            ),
            toggle_row(
                "Horizontal Candidate Strip",
                cfg.ui.horizontal_candidates,
                Message::ToggleHorizontalCandidates,
            ),
            toggle_row("Dark Mode", cfg.ui.dark_mode, Message::ToggleDarkMode),
        ]
        .spacing(8)
        .into()
    }

    fn view_about(&self) -> Element<'_, Message> {
        column![
            text("Backup & About").size(22),
            card(
                column![
                    text("Lekhani Desktop").size(16),
                    text("100% Offline • Zero Telemetry • Pure Rust").size(13),
                    text(format!(
                        "Config path: {}",
                        self.config_mgr.get_user_autocorrect_path().display()
                    ))
                    .size(12),
                ]
                .spacing(6)
            ),
            card(
                row![
                    text("Reset Learned Typing Memory").width(Length::Fill),
                    button("Reset").on_press(Message::ResetLearnedMemory),
                ]
                .align_y(Alignment::Center)
            ),
        ]
        .spacing(12)
        .into()
    }
}

fn toggle_row<'a>(
    label: &'a str,
    checked: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    card(
        row![
            text(label).size(14).width(Length::Fill),
            toggler(checked).on_toggle(on_toggle),
        ]
        .align_y(Alignment::Center),
    )
}

fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(14)
        .width(Length::Fill)
        .style(card_style)
        .into()
}

fn card_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.weak.color)),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}
