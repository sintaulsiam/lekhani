use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, hairline_rule};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_backup(&self) -> Element<'_, Message> {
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
