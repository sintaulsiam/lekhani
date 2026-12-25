use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, settings_group};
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
            settings_group(
                dark,
                vec![
                    row![
                        text("Clear Learned Typing Memory").size(13).width(Length::Fill),
                        if self.confirm_reset_memory {
                            row![
                                button(text("Cancel").size(12))
                                    .padding([6, 10])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::CancelDangerConfirm),
                                button(text("Confirm Reset").size(12))
                                    .padding([6, 12])
                                    .style(theme::danger_button_style(dark))
                                    .on_press(Message::ResetLearnedMemory),
                            ]
                            .spacing(6)
                        } else {
                            row![button(text("Reset Memory").size(12))
                                .padding([6, 12])
                                .style(theme::danger_button_style(dark))
                                .on_press(Message::RequestResetMemory)]
                        },
                    ]
                    .align_y(Alignment::Center)
                    .into(),
                    row![
                        text("Restore Default Settings").size(13).width(Length::Fill),
                        if self.confirm_restore_defaults {
                            row![
                                button(text("Cancel").size(12))
                                    .padding([6, 10])
                                    .style(theme::pill_button_style(dark, false))
                                    .on_press(Message::CancelDangerConfirm),
                                button(text("Confirm Restore").size(12))
                                    .padding([6, 12])
                                    .style(theme::danger_button_style(dark))
                                    .on_press(Message::RestoreDefaults),
                            ]
                            .spacing(6)
                        } else {
                            row![button(text("Restore Defaults").size(12))
                                .padding([6, 12])
                                .style(theme::danger_button_style(dark))
                                .on_press(Message::RequestRestoreDefaults)]
                        },
                    ]
                    .align_y(Alignment::Center)
                    .into(),
                ],
            ),
            card(
                dark,
                column![
                    row![
                        column![
                            text("Lekhani Desktop").size(16),
                            text(concat!("Version ", env!("CARGO_PKG_VERSION"), " • Bengali Keyboard"))
                                .size(13)
                                .color(muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(text("Setup Guide").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::OpenSetup),
                        button(text("GitHub Repository").size(12))
                            .padding([6, 12])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::OpenUrl(
                                "https://github.com/sintaulsiam/lekhani".to_string()
                            )),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text("Developer: Sintaul Mahdi Siam • Syntenieum")
                        .size(12)
                        .color(muted),
                    text("License: GPL-3.0-or-later • Credits: Avro Keyboard (OmicronLab) & OpenBangla Keyboard")
                        .size(12)
                        .color(muted),
                ]
                .spacing(6)
            ),
        ]
        .spacing(12)
        .into()
    }
}
