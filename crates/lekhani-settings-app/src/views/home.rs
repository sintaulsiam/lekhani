use iced::widget::{button, column, container, row, text};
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
                            text("Convert Bijoy/Unicode or browse যুক্তবর্ণ")
                                .size(12)
                                .color(muted),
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
}
