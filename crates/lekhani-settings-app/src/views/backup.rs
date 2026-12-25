use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, section_label, settings_group};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_backup(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let data_dir = lekhani_settings::ConfigManager::get_system_data_dir();
        let models = [
            ("Dictionary", "dictionary.bin"),
            ("Bengali LM", "bengali_lm.bin"),
            ("English LM", "english_lm.bin"),
            ("Pragyan Unit LM", "pragyan_unit_lm.bin"),
            ("MicroGRU Neural", "bengali_gru_v2.bin"),
            ("Seq2Seq INT8", "seq2seq_transliterator_int8.bin"),
            ("Embeddings", "bengali_embeddings.bin"),
        ];
        let model_rows: Vec<Element<'_, Message>> = models
            .iter()
            .map(|(label, file)| {
                let present = data_dir.join(file).is_file();
                row![
                    text(*label).size(12.5).width(Length::Fill),
                    text(*file).size(11).color(muted),
                    container(text(if present { "Loaded" } else { "Missing" }).size(11))
                        .padding([2, 8])
                        .style(theme::status_badge_style(dark, present)),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into()
            })
            .collect();
        column![
            text("Backup & About").size(22),
            section_label(dark, "AI Models Status"),
            settings_group(dark, model_rows),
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
