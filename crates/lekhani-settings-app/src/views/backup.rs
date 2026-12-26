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
            ("Dictionary", "dictionary.bin", false),
            ("Bengali LM", "bengali_lm.bin", false),
            ("English LM", "english_lm.bin", false),
            ("Pragyan Unit LM", "pragyan_unit_lm.bin", false),
            ("MicroGRU Neural", "bengali_gru_v2.bin", false),
            ("Seq2Seq INT8", "seq2seq_transliterator_int8.bin", false),
            ("Embeddings", "bengali_embeddings.bin", false),
            ("Pro Transformer", "transformer_pro_int8.bin", true),
        ];
        let mut active_count = 0usize;
        let mut required_count = 0usize;
        let mut total_bytes = 0u64;
        let mut model_rows: Vec<Element<'_, Message>> = Vec::with_capacity(models.len() + 1);
        for (label, file, is_optional) in &models {
            if !*is_optional {
                required_count += 1;
            }
            let meta = std::fs::metadata(data_dir.join(file)).ok();
            let present = meta.as_ref().is_some_and(|m| m.is_file());
            let size_label = if let Some(m) = meta.filter(|m| m.is_file()) {
                if !*is_optional {
                    active_count += 1;
                }
                total_bytes += m.len();
                let mb = m.len() as f64 / (1024.0 * 1024.0);
                if mb >= 1.0 {
                    format!("{mb:.2} MB")
                } else {
                    format!("{} KB", (m.len() as f64 / 1024.0).round() as u64)
                }
            } else {
                "—".to_string()
            };
            let badge_label = if present {
                "Loaded"
            } else if *is_optional {
                "Optional"
            } else {
                "Missing"
            };
            model_rows.push(
                row![
                    text(*label).size(12.5).width(Length::Fill),
                    text(*file).size(11).color(muted),
                    text(size_label).size(11).color(muted).width(62),
                    container(text(badge_label).size(11))
                        .padding([2, 8])
                        .style(theme::status_badge_style(dark, present)),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        let total_mb = total_bytes as f64 / (1024.0 * 1024.0);
        model_rows.insert(
            0,
            row![
                text(format!(
                    "{active_count} / {required_count} core models active  •  {total_mb:.1} MB total"
                ))
                .size(12)
                .color(if active_count == required_count {
                    theme::accent_for_theme(dark)
                } else {
                    muted
                })
                .width(Length::Fill),
            ]
            .into(),
        );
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
