use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use crate::widgets::{
    card, ease_out_cubic, layout_group_view, layout_reference_view, section_label, toggle_inline,
};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_layouts(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);
        let mut phonetic_layouts: Vec<(String, String)> = vec![
            (
                "Lekhani Phonetic (LPS)".to_string(),
                "Zero-case mobile/PC phonetic with letter chips".to_string(),
            ),
            (
                "Avro Phonetic".to_string(),
                "Classic Avro Phonetic muscle memory".to_string(),
            ),
        ];
        let mut fixed_layouts: Vec<(String, String)> = vec![
            (
                "Lekhani Probaho".to_string(),
                "Ergonomic fixed layout".to_string(),
            ),
            (
                "National (Jatiya)".to_string(),
                "Official BBS National fixed layout".to_string(),
            ),
            ("Probhat".to_string(), "Popular fixed layout".to_string()),
            (
                "UniJoy".to_string(),
                "Traditional Bijoy-style fixed layout".to_string(),
            ),
        ];

        for name in self.layout_mgr.get_layout_list() {
            let already_listed = phonetic_layouts
                .iter()
                .chain(fixed_layouts.iter())
                .any(|(n, _)| lekhani_settings::layouts_match(n, &name));
            if already_listed {
                continue;
            }
            let info = self.layout_mgr.get_layout(&name);
            let is_phonetic = info.is_some_and(|i| i.layout_type == "phonetic");
            let desc = match name.as_str() {
                "Avro Easy" => "Beginner-friendly Avro fixed layout".to_string(),
                "Borno" => "Traditional Borno fixed layout".to_string(),
                "Munir Optima" => "Classic Munir Optima fixed layout".to_string(),
                _ => info
                    .and_then(|i| {
                        let first = i.comment.lines().next().unwrap_or("").trim();
                        if first.is_empty() {
                            None
                        } else {
                            Some(first.to_string())
                        }
                    })
                    .unwrap_or_else(|| {
                        if is_phonetic {
                            "Custom phonetic layout".to_string()
                        } else {
                            "Installed fixed layout".to_string()
                        }
                    }),
            };
            if is_phonetic {
                phonetic_layouts.push((name, desc));
            } else {
                fixed_layouts.push((name, desc));
            }
        }

        let layout_progress = ease_out_cubic(self.layout_anim);
        let mut list = column![
            text("Layouts & Fixed").size(22),
            section_label(dark, "Phonetic"),
            layout_group_view(
                dark,
                &self.config_mgr.config.general.active_layout,
                &phonetic_layouts,
                muted,
                layout_progress,
            ),
            section_label(dark, "Fixed & Ergonomic"),
            layout_group_view(
                dark,
                &self.config_mgr.config.general.active_layout,
                &fixed_layouts,
                muted,
                layout_progress,
            ),
        ]
        .spacing(12);

        let active_layout = &self.config_mgr.config.general.active_layout;
        let cfg = &self.config_mgr.config;
        let has_override = cfg.has_layout_override(active_layout);
        let override_header: Element<'_, Message> = if has_override {
            row![
                text("Custom override active for this layout")
                    .size(12)
                    .color(theme::accent())
                    .width(Length::Fill),
                button(text("Reset to Global").size(11))
                    .padding([4, 10])
                    .style(theme::pill_button_style(dark, false))
                    .on_press(Message::ResetLayoutOverride),
            ]
            .align_y(Alignment::Center)
            .into()
        } else {
            text("Inheriting global defaults from Preferences")
                .size(12)
                .color(muted)
                .into()
        };

        if active_layout.contains("LPS") {
            list = list.push(section_label(dark, "Active Layout Settings (LPS)"));
            list = list.push(card(
                dark,
                column![
                    override_header,
                    toggle_inline(
                        dark,
                        "Classic Mode (Zero AI)",
                        cfg.effective_classic_mode(active_layout),
                        Message::OverrideClassicMode,
                    ),
                    toggle_inline(
                        dark,
                        "Use Dictionary",
                        cfg.effective_use_dictionary(active_layout),
                        Message::OverrideUseDict,
                    ),
                    toggle_inline(
                        dark,
                        "Include English Suggestions",
                        cfg.effective_include_english(active_layout),
                        Message::OverrideIncludeEng,
                    ),
                    toggle_inline(
                        dark,
                        "Suggest Next Words",
                        cfg.effective_predictive_next_words(active_layout),
                        Message::OverridePredictiveNext,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Dari (.)",
                        cfg.effective_auto_dari(active_layout),
                        Message::OverrideAutoDari,
                    ),
                ]
                .spacing(10),
            ));
        } else if active_layout.contains("Avro") && !active_layout.contains("Easy") {
            list = list.push(section_label(dark, "Active Layout Settings (Avro)"));
            list = list.push(card(
                dark,
                column![
                    override_header,
                    toggle_inline(
                        dark,
                        "Classic Mode (Zero AI)",
                        cfg.effective_classic_mode(active_layout),
                        Message::OverrideClassicMode,
                    ),
                    toggle_inline(
                        dark,
                        "Use Dictionary",
                        cfg.effective_use_dictionary(active_layout),
                        Message::OverrideUseDict,
                    ),
                    toggle_inline(
                        dark,
                        "Include English Suggestions",
                        cfg.effective_include_english(active_layout),
                        Message::OverrideIncludeEng,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Dari (.)",
                        cfg.effective_auto_dari(active_layout),
                        Message::OverrideAutoDari,
                    ),
                    toggle_inline(
                        dark,
                        "Enter Closes Candidate Window",
                        cfg.effective_enter_closes(active_layout),
                        Message::OverrideEnterCloses,
                    ),
                ]
                .spacing(10),
            ));
        } else {
            let fixed = &cfg.fixed;
            list = list.push(section_label(dark, "Active Layout Settings (Fixed)"));
            list = list.push(card(
                dark,
                column![
                    override_header,
                    toggle_inline(
                        dark,
                        "Auto Vowel Forming",
                        fixed.auto_vowel_forming,
                        Message::ToggleFixedAutoVowel,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Chandra Position",
                        fixed.auto_chandra_position,
                        Message::ToggleFixedAutoChandra,
                    ),
                    toggle_inline(
                        dark,
                        "Traditional Kar",
                        fixed.traditional_kar,
                        Message::ToggleFixedTraditionalKar,
                    ),
                    toggle_inline(
                        dark,
                        "Old Reph",
                        fixed.old_reph,
                        Message::ToggleFixedOldReph
                    ),
                    toggle_inline(
                        dark,
                        "Bengali Numberpad",
                        fixed.numberpad,
                        Message::ToggleFixedNumberpad,
                    ),
                    toggle_inline(
                        dark,
                        "Auto Dari (.)",
                        cfg.effective_auto_dari(active_layout),
                        Message::OverrideAutoDari,
                    ),
                ]
                .spacing(10),
            ));
        }

        list = list.push(section_label(dark, "Quick Reference"));
        list = list.push(card(
            dark,
            layout_reference_view(&self.config_mgr.config.general.active_layout, muted),
        ));

        let toggle_keys = ["Ctrl+Space", "Shift+Space", "Right Alt", "F12"];
        let mut key_row = row![text("Switch Shortcut").size(14).width(Length::Fill)].spacing(6);
        for tk in toggle_keys {
            let active = self.config_mgr.config.general.toggle_key == tk;
            key_row = key_row.push(
                button(text(tk).size(12))
                    .padding([6, 10])
                    .style(theme::pill_button_style(dark, active))
                    .on_press(Message::SetToggleKey(tk.to_string())),
            );
        }
        list = list.push(section_label(dark, "Switch Shortcut"));
        list = list.push(card(dark, key_row.align_y(Alignment::Center)));
        list.into()
    }
}
