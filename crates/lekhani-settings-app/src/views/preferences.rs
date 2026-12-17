use iced::widget::{button, column, row, text, text_input};
use iced::{Alignment, Element, Length};
#[cfg(target_os = "windows")]
use lekhani_settings::WindowsIndicatorMode;
#[cfg(target_os = "linux")]
use lekhani_settings::{is_linux_tray_running, LinuxImeBackend, LinuxWaylandCsd};

use crate::widgets::{card, section_label, toggle_inline};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_preferences(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let cfg = &self.config_mgr.config;
        let q = self.pref_search.trim().to_lowercase();
        let matches = |text_val: &str| q.is_empty() || text_val.to_lowercase().contains(&q);

        let mut engine_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("classic mode zero ai") {
            engine_items.push(toggle_inline(
                dark,
                "Classic Mode (Zero AI)",
                self.is_classic(),
                Message::SetClassicMode,
            ));
        }
        if matches("use dictionary") {
            engine_items.push(toggle_inline(
                dark,
                "Use Dictionary",
                cfg.phonetic.use_dictionary,
                Message::ToggleUseDict,
            ));
        }
        if matches("include english suggestions") {
            engine_items.push(toggle_inline(
                dark,
                "Include English Suggestions",
                cfg.phonetic.include_english,
                Message::ToggleIncludeEng,
            ));
        }
        if matches("suggest next words") {
            engine_items.push(toggle_inline(
                dark,
                "Suggest Next Words",
                cfg.phonetic.enable_predictive_next_words,
                Message::TogglePredictiveNext,
            ));
        }
        if matches("common phrase completion") {
            engine_items.push(toggle_inline(
                dark,
                "Common Phrase Completion",
                cfg.phonetic.enable_phrase_prediction,
                Message::TogglePhrasePrediction,
            ));
        }
        if matches("repeated words") {
            engine_items.push(toggle_inline(
                dark,
                "Repeated Words (দ্বিরুক্ত)",
                cfg.phonetic.enable_reduplication,
                Message::ToggleReduplication,
            ));
        }
        if matches("quick math date tools") {
            engine_items.push(toggle_inline(
                dark,
                "Quick Math & Date Tools",
                cfg.phonetic.enable_dynamic_macros,
                Message::ToggleDynamicMacros,
            ));
        }

        let mut assist_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("code url shield") {
            assist_items.push(toggle_inline(
                dark,
                "Code & URL Shield",
                cfg.phonetic.enable_code_shield,
                Message::ToggleCodeShield,
            ));
        }
        if matches("auto-separate joined words") {
            assist_items.push(toggle_inline(
                dark,
                "Auto-Separate Joined Words",
                cfg.phonetic.enable_word_segmentation,
                Message::ToggleWordSegmentation,
            ));
        }
        if matches("colloquial dialects") {
            assist_items.push(toggle_inline(
                dark,
                "Colloquial & Dialects",
                cfg.phonetic.enable_colloquial_dialects,
                Message::ToggleColloquialDialects,
            ));
        }
        if matches("chat shortcuts") {
            assist_items.push(toggle_inline(
                dark,
                "Chat Shortcuts",
                cfg.phonetic.enable_banglish_shorthand,
                Message::ToggleBanglishShorthand,
            ));
        }
        if matches("auto dari") {
            assist_items.push(toggle_inline(
                dark,
                "Auto Dari (.)",
                cfg.general.auto_dari,
                Message::ToggleAutoDari,
            ));
        }
        if matches("enter closes candidate window") {
            assist_items.push(toggle_inline(
                dark,
                "Enter Closes Candidate Window",
                cfg.phonetic.enter_key_closes_candidate_window,
                Message::ToggleEnterCloses,
            ));
        }

        let mut sys_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("horizontal candidate strip") {
            sys_items.push(toggle_inline(
                dark,
                "Horizontal Candidate Strip",
                cfg.ui.horizontal_candidates,
                Message::ToggleHorizontalCandidates,
            ));
        }
        if matches("show on-screen indicator osd") {
            sys_items.push(toggle_inline(
                dark,
                "Show On-Screen Indicator (OSD)",
                cfg.general.show_osd,
                Message::ToggleShowOsd,
            ));
        }
        if matches("check for updates") {
            sys_items.push(toggle_inline(
                dark,
                "Check for Updates",
                cfg.general.check_updates,
                Message::ToggleCheckUpdates,
            ));
        }
        if matches("dark mode theme") {
            sys_items.push(toggle_inline(
                dark,
                "Dark Mode",
                cfg.ui.dark_mode,
                Message::ToggleDarkMode,
            ));
        }

        let show_platform =
            q.is_empty() || matches("linux fcitx5 ibus wayland autostart windows tsf tray topbar");

        let mut col = column![
            text("Preferences").size(22),
            text_input("Filter preferences...", &self.pref_search)
                .style(theme::input_style(dark))
                .on_input(Message::PrefSearchChanged)
                .padding(9),
        ]
        .spacing(10);

        let any_matched = !engine_items.is_empty()
            || !assist_items.is_empty()
            || !sys_items.is_empty()
            || show_platform;

        if !engine_items.is_empty() {
            col = col.push(section_label(dark, "Global Engine Defaults"));
            col = col.push(card(dark, column(engine_items).spacing(10)));
        }
        if !assist_items.is_empty() {
            col = col.push(section_label(dark, "Smart Assistance"));
            col = col.push(card(dark, column(assist_items).spacing(10)));
        }
        if !sys_items.is_empty() {
            col = col.push(section_label(dark, "Appearance & System"));
            col = col.push(card(dark, column(sys_items).spacing(10)));
        }
        if show_platform {
            col = col.push(self.view_platform_settings());
        }
        if q.is_empty() || matches("reset preferences defaults") {
            col = col.push(card(
                dark,
                row![
                    column![
                        text("Reset Preferences").size(13),
                        text("Restore AI, behavior, appearance, and platform options to defaults.")
                            .size(11)
                            .color(muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    if self.confirm_reset_prefs {
                        row![
                            button(text("Cancel").size(12))
                                .padding([6, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::CancelDangerConfirm),
                            button(text("Confirm Reset").size(12))
                                .padding([6, 12])
                                .style(theme::danger_button_style(dark))
                                .on_press(Message::ResetPreferences),
                        ]
                        .spacing(6)
                    } else {
                        row![button(text("Reset Preferences").size(12))
                            .padding([6, 12])
                            .style(theme::danger_button_style(dark))
                            .on_press(Message::RequestResetPreferences)]
                    },
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ));
        }
        if q.is_empty() || any_matched || matches("reset preferences defaults") {
            col.into()
        } else {
            col.push(card(
                dark,
                row![
                    text("No preferences match your filter.")
                        .size(13)
                        .color(muted)
                        .width(Length::Fill),
                    button(text("Clear").size(12))
                        .padding([5, 10])
                        .style(theme::pill_button_style(dark, false))
                        .on_press(Message::PrefSearchChanged(String::new())),
                ]
                .align_y(Alignment::Center),
            ))
            .into()
        }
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
                section_label(dark, "Linux Integration"),
                card(
                    dark,
                    column![
                        row![
                            column![
                                text(format!("Display: {}", self.platform_diag.display_server))
                                    .size(13),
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
                        row![
                            text("Preferred IME Backend").size(13).width(Length::Fill),
                            row![
                                button(text("Auto").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(
                                        dark,
                                        backend == LinuxImeBackend::Auto
                                    ))
                                    .on_press(Message::SetLinuxImeBackend(LinuxImeBackend::Auto)),
                                button(text("Fcitx5").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(
                                        dark,
                                        backend == LinuxImeBackend::Fcitx5
                                    ))
                                    .on_press(Message::SetLinuxImeBackend(LinuxImeBackend::Fcitx5)),
                                button(text("IBus").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(
                                        dark,
                                        backend == LinuxImeBackend::IBus
                                    ))
                                    .on_press(Message::SetLinuxImeBackend(LinuxImeBackend::IBus)),
                            ]
                            .spacing(6),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text("Window Decorations (Wayland)")
                                .size(13)
                                .width(Length::Fill),
                            row![
                                button(text("Auto").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(
                                        dark,
                                        csd == LinuxWaylandCsd::Auto
                                    ))
                                    .on_press(Message::SetLinuxWaylandCsd(LinuxWaylandCsd::Auto)),
                                button(text("System").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(
                                        dark,
                                        csd == LinuxWaylandCsd::System
                                    ))
                                    .on_press(Message::SetLinuxWaylandCsd(LinuxWaylandCsd::System)),
                                button(text("Client").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(
                                        dark,
                                        csd == LinuxWaylandCsd::ClientSide
                                    ))
                                    .on_press(Message::SetLinuxWaylandCsd(
                                        LinuxWaylandCsd::ClientSide
                                    )),
                            ]
                            .spacing(6),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text("Start Lekhani Tray on Login")
                                .size(14)
                                .width(Length::Fill),
                            button(
                                text(if is_linux_tray_running() {
                                    "Stop Tray"
                                } else {
                                    "Launch Tray"
                                })
                                .size(12)
                            )
                            .padding([5, 10])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::ToggleLinuxTrayNow),
                            iced::widget::toggler(cfg.platform.linux.autostart)
                                .style(theme::toggler_style(dark))
                                .on_toggle(Message::ToggleLinuxAutostart),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(10)
                ),
            ]
            .spacing(10)
            .into()
        }

        #[cfg(target_os = "windows")]
        {
            let mode = cfg.platform.windows.indicator_mode;
            column![
                section_label(dark, "Windows Integration"),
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
                        row![
                            text("Status Indicator").size(13).width(Length::Fill),
                            row![
                                button(text("Floating Topbar").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, mode == WindowsIndicatorMode::Topbar))
                                    .on_press(Message::SetWindowsIndicatorMode(WindowsIndicatorMode::Topbar)),
                                button(text("System Tray").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, mode == WindowsIndicatorMode::Tray))
                                    .on_press(Message::SetWindowsIndicatorMode(WindowsIndicatorMode::Tray)),
                                button(text("Hidden").size(12))
                                    .padding([5, 10])
                                    .style(theme::pill_button_style(dark, mode == WindowsIndicatorMode::Hidden))
                                    .on_press(Message::SetWindowsIndicatorMode(WindowsIndicatorMode::Hidden)),
                            ]
                            .spacing(6),
                        ]
                        .align_y(Alignment::Center),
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
