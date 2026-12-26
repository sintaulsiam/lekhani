use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};
#[cfg(target_os = "windows")]
use lekhani_settings::WindowsIndicatorMode;
#[cfg(target_os = "linux")]
use lekhani_settings::{is_linux_tray_running, LinuxImeBackend, LinuxWaylandCsd};

#[cfg(target_os = "windows")]
use crate::widgets::indicator_mode_picker_row;
use crate::widgets::{
    candidate_layout_picker_row, card, section_label, settings_group, theme_picker_row,
    toggle_with_desc,
};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_preferences(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let cfg = &self.config_mgr.config;
        let q = self.pref_search.trim().to_lowercase();
        let matches = |text_val: &str| q.is_empty() || text_val.to_lowercase().contains(&q);

        let mut engine_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("classic mode zero ai strict phonetic rules") {
            engine_items.push(toggle_with_desc(
                dark,
                "Classic Mode (Zero AI)",
                "Strict phonetic rules only, without smart word ranking",
                self.is_classic(),
                Message::SetClassicMode,
            ));
        }
        if matches("ai profile balanced lite off speed accuracy") {
            let current = cfg.phonetic.ai_profile;
            let seg = container(
                row![
                    button(text("Balanced").size(12))
                        .padding([5, 10])
                        .style(theme::segment_button_style(
                            dark,
                            current == lekhani_settings::AiProfile::Balanced
                        ))
                        .on_press(Message::SetAiProfile(lekhani_settings::AiProfile::Balanced)),
                    button(text("Lite").size(12))
                        .padding([5, 10])
                        .style(theme::segment_button_style(
                            dark,
                            current == lekhani_settings::AiProfile::Lite
                        ))
                        .on_press(Message::SetAiProfile(lekhani_settings::AiProfile::Lite)),
                    button(text("Off").size(12))
                        .padding([5, 10])
                        .style(theme::segment_button_style(
                            dark,
                            current == lekhani_settings::AiProfile::Off
                        ))
                        .on_press(Message::SetAiProfile(lekhani_settings::AiProfile::Off)),
                ]
                .spacing(2),
            )
            .padding(2)
            .style(theme::segmented_track_style(dark));
            engine_items.push(
                row![
                    column![
                        text("AI Profile").size(13.5),
                        text("Balance ranking intelligence vs ultra-light CPU usage")
                            .size(12)
                            .color(muted),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    seg,
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        if matches("pragyan joint unit lm neural model") {
            engine_items.push(toggle_with_desc(
                dark,
                "Pragyan Joint Unit LM",
                "Use the bundled Order-4 transliteration model for better ranking",
                cfg.phonetic.enable_pragyan,
                Message::TogglePragyan,
            ));
        }
        if matches("bilingual clitic english bengali suffix") {
            engine_items.push(toggle_with_desc(
                dark,
                "Bilingual Clitic Handling",
                "Keep Bengali suffixes natural on mixed English words",
                cfg.phonetic.enable_bilingual_clitic,
                Message::ToggleBilingualClitic,
            ));
        }
        if matches("use dictionary bengali words ranking") {
            engine_items.push(toggle_with_desc(
                dark,
                "Use Dictionary",
                "Suggest real Bengali words while you type",
                cfg.phonetic.use_dictionary,
                Message::ToggleUseDict,
            ));
        }
        if matches("include english suggestions words") {
            engine_items.push(toggle_with_desc(
                dark,
                "Include English Suggestions",
                "Keep English words in the suggestion bar",
                cfg.phonetic.include_english,
                Message::ToggleIncludeEng,
            ));
        }
        if matches("suggest next words predict space") {
            engine_items.push(toggle_with_desc(
                dark,
                "Suggest Next Words",
                "Guess the next word after Space (আমার → সোনার)",
                cfg.phonetic.enable_predictive_next_words,
                Message::TogglePredictiveNext,
            ));
        }
        if matches("common phrase completion") {
            engine_items.push(toggle_with_desc(
                dark,
                "Common Phrase Completion",
                "Finish everyday multi-word phrases quickly",
                cfg.phonetic.enable_phrase_prediction,
                Message::TogglePhrasePrediction,
            ));
        }
        if matches("repeated words দ্বিরুক্ত doubled") {
            engine_items.push(toggle_with_desc(
                dark,
                "Repeated Words (দ্বিরুক্ত)",
                "Match doubled words like দিনদিন or সাথেসাথে",
                cfg.phonetic.enable_reduplication,
                Message::ToggleReduplication,
            ));
        }
        if matches("quick math date tools =12+8 /date") {
            engine_items.push(toggle_with_desc(
                dark,
                "Quick Math & Date Tools",
                "Type =12+8 for ২০, or /date for today's date",
                cfg.phonetic.enable_dynamic_macros,
                Message::ToggleDynamicMacros,
            ));
        }

        let mut assist_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("code url shield links") {
            assist_items.push(toggle_with_desc(
                dark,
                "Code & URL Shield",
                "Pause conversion for website links and code",
                cfg.phonetic.enable_code_shield,
                Message::ToggleCodeShield,
            ));
        }
        if matches("auto-separate joined words split amibangla") {
            assist_items.push(toggle_with_desc(
                dark,
                "Auto-Separate Joined Words",
                "Split joined words (amibangla → আমি বাংলা)",
                cfg.phonetic.enable_word_segmentation,
                Message::ToggleWordSegmentation,
            ));
        }
        if matches("colloquial dialects speech korchhi") {
            assist_items.push(toggle_with_desc(
                dark,
                "Colloquial & Dialects",
                "Recognize casual speech (korchhi → করছি)",
                cfg.phonetic.enable_colloquial_dialects,
                Message::ToggleColloquialDialects,
            ));
        }
        if matches("chat shortcuts kmn tmr") {
            assist_items.push(toggle_with_desc(
                dark,
                "Chat Shortcuts",
                "Expand chat words (kmn → কেমন, tmr → তোমার)",
                cfg.phonetic.enable_banglish_shorthand,
                Message::ToggleBanglishShorthand,
            ));
        }
        if matches("auto dari period . ।") {
            assist_items.push(toggle_with_desc(
                dark,
                "Auto Dari (.)",
                "Pressing the period key (.) inserts ।",
                cfg.general.auto_dari,
                Message::ToggleAutoDari,
            ));
        }
        if matches("enter closes candidate window newline") {
            assist_items.push(toggle_with_desc(
                dark,
                "Enter Closes Candidate Window",
                "Pick the highlighted word on Enter without a new line",
                cfg.phonetic.enter_key_closes_candidate_window,
                Message::ToggleEnterCloses,
            ));
        }
        if matches("retro correction grammar honorific auto fix পশ্চাৎ-শোধন") {
            assist_items.push(toggle_with_desc(
                dark,
                "Retro-Correction (পশ্চাৎ-শোধন)",
                "Fix honorific clashes automatically (আপনি আছো → আপনি আছেন)",
                cfg.phonetic.enable_retro_correction,
                Message::ToggleRetroCorrection,
            ));
        }
        if matches("lps letter chip swap alt+1 alt+2 shortcut") {
            assist_items.push(toggle_with_desc(
                dark,
                "LPS Letter-Chip Swap (Alt+1 / Alt+2)",
                "Use Alt+1 / Alt+2 to swap phonetic letter chips mid-word",
                cfg.phonetic.enable_lps_chip_shortcut,
                Message::ToggleLpsChipShortcut,
            ));
        }

        let mut appearance_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("dark light mode theme appearance") {
            appearance_items.push(theme_picker_row(dark));
        }
        if matches("show suggestion strip candidate popup hide disable") {
            appearance_items.push(toggle_with_desc(
                dark,
                "Show Suggestion Strip",
                "Display word choices near your cursor while typing",
                cfg.ui.show_candidates,
                Message::ToggleShowCandidates,
            ));
        }
        if cfg.ui.show_candidates
            && matches("horizontal candidate strip vertical list suggestion layout")
        {
            appearance_items.push(candidate_layout_picker_row(
                dark,
                cfg.ui.horizontal_candidates,
            ));
        }

        let mut sys_items: Vec<Element<'_, Message>> = Vec::new();
        if matches("show on-screen indicator osd toast") {
            sys_items.push(toggle_with_desc(
                dark,
                "Show On-Screen Indicator (OSD)",
                "Briefly show a banner when switching between বাংলা and English",
                cfg.general.show_osd,
                Message::ToggleShowOsd,
            ));
        }
        if matches("check for updates") {
            sys_items.push(toggle_with_desc(
                dark,
                "Check for Updates",
                "Check for newer Lekhani versions",
                cfg.general.check_updates,
                Message::ToggleCheckUpdates,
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
            || !appearance_items.is_empty()
            || !sys_items.is_empty()
            || show_platform;

        if !appearance_items.is_empty() {
            col = col.push(section_label(dark, "Appearance & Layout"));
            col = col.push(settings_group(dark, appearance_items));
        }
        if !engine_items.is_empty() {
            col = col.push(section_label(dark, "Global Engine Defaults"));
            col = col.push(settings_group(dark, engine_items));
        }
        if !assist_items.is_empty() {
            col = col.push(section_label(dark, "Smart Assistance"));
            col = col.push(settings_group(dark, assist_items));
        }
        if !sys_items.is_empty() {
            col = col.push(section_label(dark, "Notifications & Updates"));
            col = col.push(settings_group(dark, sys_items));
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
                            column![
                                text("Optional Standalone Tray").size(14),
                                text("Not needed with Fcitx5 — use the Fcitx5 panel menu.")
                                    .size(11)
                                    .color(muted),
                            ]
                            .spacing(2)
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
            let running = lekhani_settings::is_windows_service_running();
            let (svc_label, svc_msg, svc_accent) = if !running {
                ("Launch Topbar", Message::LaunchWindowsTopbarNow, true)
            } else if mode == WindowsIndicatorMode::Hidden {
                ("Show Topbar", Message::LaunchWindowsTopbarNow, false)
            } else if mode == WindowsIndicatorMode::Tray {
                ("Stop Tray", Message::ToggleWindowsServiceNow, false)
            } else {
                ("Stop Topbar", Message::ToggleWindowsServiceNow, false)
            };
            column![
                section_label(dark, "Windows Integration"),
                settings_group(
                    dark,
                    vec![
                        row![
                            column![
                                row![
                                    text(format!("Input Mode: {}", self.platform_diag.active_ime))
                                        .size(13),
                                    container(
                                        text(if running { "Running" } else { "Stopped" }).size(11)
                                    )
                                    .padding([2, 7])
                                    .style(theme::status_badge_style(dark, running)),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                text("Built-in Windows typing works best in browsers and Office.")
                                    .size(11)
                                    .color(muted),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            button(text("Refresh").size(12))
                                .padding([6, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::RefreshPlatformDiagnostics),
                            button(text(svc_label).size(12))
                                .padding([6, 10])
                                .style(theme::pill_button_style(dark, svc_accent))
                                .on_press(svc_msg),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into(),
                        toggle_with_desc(
                            dark,
                            "Start with Windows",
                            "Launch the Lekhani bar automatically when you sign in",
                            cfg.platform.windows.start_with_windows,
                            Message::ToggleWindowsAutostart,
                        ),
                        toggle_with_desc(
                            dark,
                            "Use Windows TSF (Recommended)",
                            "Native Windows typing support across apps and browsers",
                            cfg.platform.windows.prefer_tsf,
                            Message::ToggleWindowsPreferTsf,
                        ),
                        if cfg.platform.windows.prefer_tsf {
                            let win_per_app =
                                lekhani_settings::is_windows_per_app_input_method_enabled();
                            row![
                                column![
                                    text("Remember input mode per window").size(13.5),
                                    text("Controlled by Windows Settings in TSF mode")
                                        .size(12)
                                        .color(theme::muted_text(dark)),
                                ]
                                .spacing(3)
                                .width(Length::Fill),
                                container(
                                    text(if win_per_app { "ON in Windows" } else { "OFF in Windows" })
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
                            toggle_with_desc(
                                dark,
                                "Remember input mode per window",
                                "Keep separate Bengali / English state for each app window",
                                cfg.platform.windows.remember_window_mode,
                                Message::ToggleWindowsRememberWindowMode,
                            )
                        },
                        if cfg.platform.windows.remember_window_mode
                            && !lekhani_settings::is_windows_per_app_input_method_enabled()
                        {
                            container(
                                row![
                                    column![
                                        text("Windows is using one global language across all apps.")
                                            .size(12)
                                            .color(if dark {
                                                iced::Color::from_rgb8(0xFD, 0xE6, 0x8A)
                                            } else {
                                                iced::Color::from_rgb8(0x92, 0x40, 0x0E)
                                            }),
                                        text("Enable 'Let me use a different input method for each app window' in Windows.")
                                            .size(11)
                                            .color(theme::muted_text(dark)),
                                    ]
                                    .spacing(2)
                                    .width(Length::Fill),
                                    button(text("Open Windows Settings").size(12))
                                        .padding([6, 12])
                                        .style(theme::pill_button_style(dark, false))
                                        .on_press(Message::OpenWindowsKeyboardSettings),
                                ]
                                .spacing(12)
                                .align_y(Alignment::Center),
                            )
                            .padding([10, 14])
                            .width(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(
                                    (if dark {
                                        iced::Color::from_rgb8(0x2D, 0x24, 0x12)
                                    } else {
                                        iced::Color::from_rgb8(0xFF, 0xFB, 0xEB)
                                    })
                                    .into(),
                                ),
                                border: iced::Border {
                                    color: if dark {
                                        iced::Color::from_rgb8(0x6B, 0x4F, 0x1D)
                                    } else {
                                        iced::Color::from_rgb8(0xFC, 0xD3, 0x4D)
                                    },
                                    width: 1.0,
                                    radius: 8.0.into(),
                                },
                                ..Default::default()
                            })
                            .into()
                        } else {
                            iced::widget::Space::with_height(0).into()
                        },
                        indicator_mode_picker_row(dark, mode),
                    ],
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
