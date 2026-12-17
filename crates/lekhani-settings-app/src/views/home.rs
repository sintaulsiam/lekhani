use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, clean_bengali_marks, section_label};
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

        column![
            text("Home").size(22),
            section_label(dark, "Active Input"),
            card(
                dark,
                column![
                    row![
                        column![
                            text("Active Layout").size(13).color(muted),
                            row![
                                text(self.config_mgr.config.general.active_layout.clone()).size(16),
                                container(text(self.platform_diag.active_ime.clone()).size(11))
                                    .padding([3, 8])
                                    .style(theme::active_badge_style(dark)),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(3)
                        .width(Length::Fill),
                        {
                            #[cfg(target_os = "linux")]
                            {
                                row![
                                    button(
                                        text(if lekhani_settings::is_linux_tray_running() {
                                            "Stop Tray"
                                        } else {
                                            "Launch Tray"
                                        })
                                        .size(12)
                                    )
                                    .padding([6, 12])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::ToggleLinuxTrayNow),
                                    button(text("Change").size(12))
                                        .padding([6, 12])
                                        .style(theme::pill_button_style(dark, false))
                                        .on_press(Message::SelectTab(Tab::Layouts)),
                                ]
                                .spacing(8)
                            }
                            #[cfg(not(target_os = "linux"))]
                            {
                                button(text("Change").size(12))
                                    .padding([6, 12])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::SelectTab(Tab::Layouts))
                            }
                        },
                    ]
                    .align_y(Alignment::Center),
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
                    text(format!(
                        "{} shortcuts  •  {} learned words  •  {} phrases",
                        self.user_dict.len(),
                        self.learned_words_count,
                        self.learned_bigrams_count
                    ))
                    .size(12)
                    .color(muted),
                ]
                .spacing(14)
            ),
            section_label(dark, "Try Typing"),
            card(dark, try_typing_col),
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
