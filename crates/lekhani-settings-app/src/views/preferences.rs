use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};
#[cfg(target_os = "linux")]
use lekhani_settings::{LinuxImeBackend, LinuxWaylandCsd};

use crate::widgets::{card, hairline_rule, section_label, toggle_inline};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_preferences(&self) -> Element<'_, Message> {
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
            self.view_platform_settings(),
        ]
        .spacing(10)
        .into()
    }

    fn view_platform_settings(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let cfg = &self.config_mgr.config;

        #[cfg(target_os = "linux")]
        {
            let backend = cfg.platform.linux.ime_backend;
            let csd = cfg.platform.linux.wayland_csd;
            column![
                section_label(dark, "LINUX INTEGRATION"),
                card(
                    dark,
                    column![
                        row![
                            column![
                                text(format!("Display: {}", self.platform_diag.display_server)).size(13),
                                text(format!("IME Daemon: {}", self.platform_diag.active_ime))
                                    .size(12)
                                    .color(muted),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                            button(text("Refresh").size(12))
                                .padding([6, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::RefreshPlatformDiagnostics),
                            button(text("Reload IME").size(12))
                                .padding([6, 10])
                                .style(theme::pill_button_style(dark, true))
                                .on_press(Message::ReloadLinuxIme),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        hairline_rule(dark),
                        row![
                            text("Preferred IME Backend").size(13).width(Length::Fill),
                            row![
                                button(text("Auto").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, backend == LinuxImeBackend::Auto))
                                    .on_press(Message::SetLinuxImeBackend(LinuxImeBackend::Auto)),
                                button(text("Fcitx5").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, backend == LinuxImeBackend::Fcitx5))
                                    .on_press(Message::SetLinuxImeBackend(LinuxImeBackend::Fcitx5)),
                                button(text("IBus").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, backend == LinuxImeBackend::IBus))
                                    .on_press(Message::SetLinuxImeBackend(LinuxImeBackend::IBus)),
                            ]
                            .spacing(6),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text("Window Decorations (Wayland)").size(13).width(Length::Fill),
                            row![
                                button(text("Auto").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, csd == LinuxWaylandCsd::Auto))
                                    .on_press(Message::SetLinuxWaylandCsd(LinuxWaylandCsd::Auto)),
                                button(text("System").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, csd == LinuxWaylandCsd::System))
                                    .on_press(Message::SetLinuxWaylandCsd(LinuxWaylandCsd::System)),
                                button(text("Client").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, csd == LinuxWaylandCsd::ClientSide))
                                    .on_press(Message::SetLinuxWaylandCsd(LinuxWaylandCsd::ClientSide)),
                            ]
                            .spacing(6),
                        ]
                        .align_y(Alignment::Center),
                        toggle_inline(
                            dark,
                            "Start Lekhani Toolbar on Login",
                            cfg.platform.linux.autostart,
                            Message::ToggleLinuxAutostart
                        ),
                    ]
                    .spacing(10)
                ),
            ]
            .spacing(10)
            .into()
        }

        #[cfg(target_os = "windows")]
        {
            column![
                section_label(dark, "WINDOWS INTEGRATION"),
                card(
                    dark,
                    column![
                        row![
                            column![
                                text(format!("Input Mode: {}", self.platform_diag.active_ime)).size(13),
                                text("TSF works natively in UWP, Office, and Chromium; Compatibility Hook is a fallback.")
                                    .size(12)
                                    .color(muted),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                            button(text("Refresh").size(12))
                                .padding([6, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::RefreshPlatformDiagnostics),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        hairline_rule(dark),
                        toggle_inline(
                            dark,
                            "Start with Windows",
                            cfg.platform.windows.start_with_windows,
                            Message::ToggleWindowsAutostart
                        ),
                        toggle_inline(
                            dark,
                            "Use Windows TSF (Recommended)",
                            cfg.platform.windows.prefer_tsf,
                            Message::ToggleWindowsPreferTsf
                        ),
                        toggle_inline(
                            dark,
                            "Show System Tray Icon",
                            cfg.platform.windows.show_tray_icon,
                            Message::ToggleWindowsTrayIcon
                        ),
                        toggle_inline(
                            dark,
                            "Show Floating Topbar",
                            cfg.platform.windows.show_floating_topbar,
                            Message::ToggleWindowsFloatingTopbar
                        ),
                    ]
                    .spacing(10)
                ),
            ]
            .spacing(10)
            .into()
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            iced::widget::Space::with_height(0).into()
        }
    }
}
