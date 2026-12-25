use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, clean_bengali_marks, section_label, settings_group};
use crate::{theme, LekhaniSettingsApp, Message, Tab};

impl LekhaniSettingsApp {
    pub fn view_home(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let classic = self.is_active_classic();

        let segmented_mode = container(
            row![
                button(text("Smart").size(12))
                    .padding([5, 12])
                    .style(theme::segment_button_style(dark, !classic))
                    .on_press(Message::OverrideClassicMode(false)),
                button(text("Classic").size(12))
                    .padding([5, 12])
                    .style(theme::segment_button_style(dark, classic))
                    .on_press(Message::OverrideClassicMode(true)),
            ]
            .spacing(2),
        )
        .padding(3)
        .style(theme::segmented_track_style(dark));

        let mut try_typing_col = column![text_input(
            "Type Banglish here (e.g. amar sonar bangla)...",
            &self.test_input
        )
        .style(theme::input_style(dark))
        .on_input(Message::TestInputChanged)
        .padding(9),]
        .spacing(8);

        if self.test_output.is_empty() {
            try_typing_col = try_typing_col.push(
                text("Live Bengali preview will appear here.")
                    .size(13)
                    .color(muted),
            );
        } else {
            try_typing_col = try_typing_col.push(
                text(clean_bengali_marks(&self.test_output))
                    .size(16)
                    .shaping(text::Shaping::Advanced),
            );
        }

        if !self.test_candidates.is_empty() {
            let joined = self
                .test_candidates
                .iter()
                .map(|c| clean_bengali_marks(c))
                .collect::<Vec<_>>()
                .join("  •  ");
            try_typing_col = try_typing_col.push(
                text(format!("Suggestions: {joined}"))
                    .size(12)
                    .color(muted)
                    .shaping(text::Shaping::Advanced),
            );
        }

        let home_actions: Element<'_, Message> = {
            #[cfg(target_os = "linux")]
            {
                let tray_running = lekhani_settings::is_linux_tray_running();
                let fcitx_active = self.platform_diag.active_ime.contains("Fcitx5");
                let mut actions = row![].spacing(8);
                if tray_running || !fcitx_active {
                    actions = actions.push(
                        button(
                            text(if tray_running {
                                "Stop Tray"
                            } else {
                                "Launch Tray"
                            })
                            .size(12),
                        )
                        .padding([6, 12])
                        .style(theme::pill_button_style(dark, false))
                        .on_press(Message::ToggleLinuxTrayNow),
                    );
                }
                actions
                    .push(
                        button(text("Change").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Layouts)),
                    )
                    .into()
            }
            #[cfg(target_os = "windows")]
            {
                let running = lekhani_settings::is_windows_service_running();
                let ind_mode = self.config_mgr.config.platform.windows.indicator_mode;
                let (action_label, action_msg, accent_btn) = if !running {
                    ("Launch Topbar", Message::LaunchWindowsTopbarNow, true)
                } else if ind_mode == lekhani_settings::WindowsIndicatorMode::Hidden {
                    ("Show Topbar", Message::LaunchWindowsTopbarNow, false)
                } else if ind_mode == lekhani_settings::WindowsIndicatorMode::Tray {
                    ("Stop Tray", Message::ToggleWindowsServiceNow, false)
                } else {
                    ("Stop Topbar", Message::ToggleWindowsServiceNow, false)
                };
                row![
                    button(text(action_label).size(12))
                        .padding([6, 12])
                        .style(theme::pill_button_style(dark, accent_btn))
                        .on_press(action_msg),
                    button(text("Change").size(12))
                        .padding([6, 12])
                        .style(theme::pill_button_style(dark, false))
                        .on_press(Message::SelectTab(Tab::Layouts)),
                ]
                .spacing(8)
                .into()
            }
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            {
                button(text("Change").size(12))
                    .padding([6, 12])
                    .style(theme::pill_button_style(dark, false))
                    .on_press(Message::SelectTab(Tab::Layouts))
                    .into()
            }
        };

        let status_badge: Element<'_, Message> = {
            #[cfg(target_os = "windows")]
            {
                let running = lekhani_settings::is_windows_service_running();
                container(text(if running { "Running" } else { "Stopped" }).size(11))
                    .padding([3, 8])
                    .style(theme::status_badge_style(dark, running))
                    .into()
            }
            #[cfg(not(target_os = "windows"))]
            {
                iced::widget::Space::with_width(0).into()
            }
        };

        column![
            text("Home").size(22),
            section_label(dark, "Active Input"),
            settings_group(
                dark,
                vec![
                    row![
                        column![
                            text("Active Layout").size(12).color(muted),
                            row![
                                text(self.config_mgr.config.general.active_layout.clone()).size(16),
                                container(text(self.platform_diag.active_ime.clone()).size(11))
                                    .padding([3, 8])
                                    .style(theme::active_badge_style(dark)),
                                status_badge,
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(3)
                        .width(Length::Fill),
                        home_actions,
                    ]
                    .align_y(Alignment::Center)
                    .into(),
                    row![
                        column![
                            text("Engine Mode").size(13),
                            text(if classic {
                                "Strict phonetic rules without smart corrections"
                            } else {
                                "Smart spelling & word suggestions"
                            })
                            .size(11)
                            .color(muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        segmented_mode,
                    ]
                    .align_y(Alignment::Center)
                    .into(),
                    text(format!(
                        "{} shortcuts  •  {} learned words  •  {} phrases",
                        self.user_dict.len(),
                        self.learned_words_count,
                        self.learned_bigrams_count
                    ))
                    .size(12)
                    .color(muted)
                    .into(),
                ],
            ),
            section_label(dark, "Try Typing"),
            card(dark, try_typing_col),
            section_label(dark, "Typing Insights"),
            card(
                dark,
                {
                    let saved_pct = if self.stats_keystrokes > 0 {
                        ((self.stats_saved as f64 / self.stats_keystrokes as f64) * 100.0).round()
                            as u64
                    } else {
                        0
                    };
                    let stat_tile = |label: &'static str, value: String| -> Element<'_, Message> {
                        container(
                            column![
                                text(value).size(18),
                                text(label).size(11).color(muted),
                            ]
                            .spacing(2),
                        )
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(theme::preview_stage_style(dark))
                        .into()
                    };
                    let mut insights = column![
                        row![
                            text("On-device usage summary").size(12).color(muted).width(Length::Fill),
                            button(text("Refresh").size(11))
                                .padding([4, 10])
                                .style(theme::pill_button_style(dark, false))
                                .on_press(Message::RefreshStats),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            stat_tile("Words Typed", self.stats_words.to_string()),
                            stat_tile("Keystrokes", self.stats_keystrokes.to_string()),
                            stat_tile("Saved", format!("{} ({}%)", self.stats_saved, saved_pct)),
                            stat_tile("Learned Words", self.learned_words_count.to_string()),
                            stat_tile("Phrases", self.learned_bigrams_count.to_string()),
                        ]
                        .spacing(8),
                    ]
                    .spacing(10);

                    if !self.stats_top_words.is_empty() {
                        let mut chips = row![].spacing(6).align_y(Alignment::Center);
                        for (w, cnt) in self.stats_top_words.iter().take(6) {
                            chips = chips.push(
                                container(
                                    text(clean_bengali_marks(&format!("{w} · {cnt}")))
                                        .size(11.5)
                                        .shaping(text::Shaping::Advanced),
                                )
                                .padding([4, 8])
                                .style(theme::preview_chip_style(dark, false)),
                            );
                        }
                        if self.stats_emoji_count > 0 {
                            chips = chips.push(
                                text(format!("+ {} emoji", self.stats_emoji_count))
                                    .size(11)
                                    .color(muted),
                            );
                        }
                        insights = insights.push(
                            column![
                                text("Top Words").size(11).color(muted),
                                chips,
                            ]
                            .spacing(5),
                        );
                    }

                    if !self.stats_top_chars.is_empty() {
                        let mut char_chips = row![].spacing(6).align_y(Alignment::Center);
                        for (ch, cnt) in self.stats_top_chars.iter().take(8) {
                            char_chips = char_chips.push(
                                container(
                                    text(clean_bengali_marks(&format!("{ch} · {cnt}")))
                                        .size(11.5)
                                        .shaping(text::Shaping::Advanced),
                                )
                                .padding([3, 8])
                                .style(theme::preview_chip_style(dark, false)),
                            );
                        }
                        insights = insights.push(
                            column![
                                text("Top Characters").size(11).color(muted),
                                char_chips,
                            ]
                            .spacing(5),
                        );
                    }

                    if !self.stats_recent_words.is_empty() {
                        let mut recent_chips = row![].spacing(6).align_y(Alignment::Center);
                        for w in self.stats_recent_words.iter().take(6) {
                            recent_chips = recent_chips.push(
                                container(
                                    text(clean_bengali_marks(w))
                                        .size(11.5)
                                        .shaping(text::Shaping::Advanced),
                                )
                                .padding([3, 8])
                                .style(theme::preview_chip_style(dark, false)),
                            );
                        }
                        insights = insights.push(
                            column![
                                text("Recent Words").size(11).color(muted),
                                recent_chips,
                            ]
                            .spacing(5),
                        );
                    }
                    insights
                },
            ),
            section_label(dark, "Quick Access"),
            row![
                card(
                    dark,
                    column![
                        text("Tools & Conjuncts").size(14),
                        text("Bijoy converter and conjuncts").size(12).color(muted),
                        button(text("Open Tools").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Tools)),
                    ]
                    .spacing(8)
                ),
                card(
                    dark,
                    column![
                        text("Personal Dictionary").size(14),
                        text("Custom Banglish shortcuts").size(12).color(muted),
                        button(text("Open Dictionary").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Dictionary)),
                    ]
                    .spacing(8)
                ),
            ]
            .spacing(12),
        ]
        .spacing(14)
        .into()
    }
}
