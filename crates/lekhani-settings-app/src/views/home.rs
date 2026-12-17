use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, hairline_rule, section_label};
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

        let mut try_typing_col = column![
            text_input("Type Banglish here (e.g. amar sonar bangla)...", &self.test_input)
                .style(theme::input_style(dark))
                .on_input(Message::TestInputChanged)
                .padding(9),
        ]
        .spacing(8);

        if self.test_output.is_empty() {
            try_typing_col = try_typing_col.push(
                text("Live Bengali preview will appear here.")
                    .size(13)
                    .color(muted),
            );
        } else {
            try_typing_col = try_typing_col.push(text(self.test_output.clone()).size(16));
        }

        if !self.test_candidates.is_empty() {
            try_typing_col = try_typing_col.push(
                text(format!("Suggestions: {}", self.test_candidates.join("  •  ")))
                    .size(12)
                    .color(muted),
            );
        }

        column![
            text("Home").size(22),
            section_label(dark, "ACTIVE INPUT"),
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
            section_label(dark, "TRY TYPING"),
            card(dark, try_typing_col),
            section_label(dark, "QUICK ACCESS"),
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
