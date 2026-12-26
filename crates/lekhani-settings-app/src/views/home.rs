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
            card(dark, {
                let accent = theme::accent_for_theme(dark);
                let saved_pct = if self.stats_keystrokes > 0 {
                    ((self.stats_saved as f64 / self.stats_keystrokes as f64) * 100.0).round()
                        as u64
                } else {
                    0
                };
                let sep = || {
                    container(iced::widget::Space::with_height(1))
                        .width(Length::Fill)
                        .style(theme::hairline_style(dark))
                };
                let stat_tile =
                    |label: &'static str, value: String, highlight: bool| -> Element<'_, Message> {
                        let val_txt = if highlight {
                            text(value).size(18).color(accent)
                        } else {
                            text(value).size(18)
                        };
                        container(column![val_txt, text(label).size(11).color(muted)].spacing(2))
                            .padding([9, 12])
                            .width(Length::Fill)
                            .style(theme::preview_stage_style(dark))
                            .into()
                    };
                let mut insights = column![
                    row![
                        text("On-device usage summary")
                            .size(12)
                            .color(muted)
                            .width(Length::Fill),
                        if self.confirm_reset_stats {
                            row![
                                button(text("Cancel").size(11))
                                    .padding([4, 8])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::CancelDangerConfirm),
                                button(text("Confirm Reset").size(11))
                                    .padding([4, 10])
                                    .style(theme::danger_button_style(dark))
                                    .on_press(Message::ResetStats),
                            ]
                            .spacing(6)
                        } else {
                            row![
                                button(text("Reset Stats").size(11))
                                    .padding([4, 10])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::RequestResetStats),
                                button(text("Refresh").size(11))
                                    .padding([4, 10])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::RefreshStats),
                            ]
                            .spacing(6)
                        },
                    ]
                    .align_y(Alignment::Center),
                    row![
                        stat_tile("Words Typed", self.stats_words.to_string(), false),
                        stat_tile("Keystrokes", self.stats_keystrokes.to_string(), false),
                        stat_tile(
                            "Saved",
                            format!("{} ({}%)", self.stats_saved, saved_pct),
                            saved_pct > 0,
                        ),
                        stat_tile("Learned", self.learned_words_count.to_string(), false),
                        stat_tile("Phrases", self.learned_bigrams_count.to_string(), false),
                    ]
                    .spacing(8),
                ]
                .spacing(10);

                if !self.stats_top_words.is_empty() {
                    let mut word_rows = column![].spacing(6);
                    for chunk in self
                        .stats_top_words
                        .iter()
                        .take(8)
                        .collect::<Vec<_>>()
                        .chunks(4)
                    {
                        let mut r = row![].spacing(6).align_y(Alignment::Center);
                        for (w, cnt) in chunk {
                            r = r.push(
                                container(
                                    row![
                                        text(clean_bengali_marks(w))
                                            .size(11.5)
                                            .shaping(text::Shaping::Advanced),
                                        text(cnt.to_string()).size(10.5).color(muted),
                                    ]
                                    .spacing(5)
                                    .align_y(Alignment::Center),
                                )
                                .padding([4, 9])
                                .style(theme::preview_chip_style(dark, false)),
                            );
                        }
                        word_rows = word_rows.push(r);
                    }
                    let mut hdr = row![text("Top Words").size(11).color(muted).width(Length::Fill)];
                    if self.stats_emoji_count > 0 {
                        hdr = hdr.push(
                            text(format!("+ {} emoji", self.stats_emoji_count))
                                .size(11)
                                .color(muted),
                        );
                    }
                    insights = insights.push(sep());
                    insights = insights.push(column![hdr, word_rows].spacing(6));
                }

                if !self.stats_top_chars.is_empty() {
                    let mut char_rows = column![].spacing(6);
                    for chunk in self
                        .stats_top_chars
                        .iter()
                        .take(8)
                        .collect::<Vec<_>>()
                        .chunks(8)
                    {
                        let mut r = row![].spacing(6).align_y(Alignment::Center);
                        for (ch, cnt) in chunk {
                            r = r.push(
                                container(
                                    row![
                                        text(clean_bengali_marks(&ch.to_string()))
                                            .size(12)
                                            .shaping(text::Shaping::Advanced),
                                        text(cnt.to_string()).size(10.5).color(muted),
                                    ]
                                    .spacing(4)
                                    .align_y(Alignment::Center),
                                )
                                .padding([3, 8])
                                .style(theme::preview_chip_style(dark, false)),
                            );
                        }
                        char_rows = char_rows.push(r);
                    }
                    insights = insights.push(sep());
                    insights = insights.push(
                        column![text("Top Characters").size(11).color(muted), char_rows].spacing(6),
                    );
                }

                if !self.stats_recent_words.is_empty() {
                    let mut recent_rows = column![].spacing(6);
                    for chunk in self
                        .stats_recent_words
                        .iter()
                        .take(6)
                        .collect::<Vec<_>>()
                        .chunks(6)
                    {
                        let mut r = row![].spacing(6).align_y(Alignment::Center);
                        for w in chunk {
                            r = r.push(
                                container(
                                    text(clean_bengali_marks(w))
                                        .size(11.5)
                                        .shaping(text::Shaping::Advanced),
                                )
                                .padding([3, 8])
                                .style(theme::preview_chip_style(dark, false)),
                            );
                        }
                        recent_rows = recent_rows.push(r);
                    }
                    insights = insights.push(sep());
                    insights = insights.push(
                        column![text("Recent Words").size(11).color(muted), recent_rows].spacing(6),
                    );
                }
                insights
            },),
            section_label(dark, "Quick Access"),
            row![
                container(card(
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
                ))
                .width(Length::Fill),
                container(card(
                    dark,
                    column![
                        text("Personal Dictionary").size(14),
                        text("Custom shortcuts and learned words")
                            .size(12)
                            .color(muted),
                        button(text("Open Dictionary").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::SelectTab(Tab::Dictionary)),
                    ]
                    .spacing(8)
                ))
                .width(Length::Fill),
            ]
            .spacing(12),
        ]
        .spacing(14)
        .into()
    }
}
