use iced::widget::{button, column, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::widgets::{card, clean_bengali_marks, settings_group};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_tools(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);

        let conj_list: Element<'_, Message> = if self.conjunct_results.is_empty() {
            card(
                dark,
                text("No matching conjuncts found. Try searching by Bengali character or phonetic key (e.g. kkh, nd, tr).")
                    .size(13)
                    .color(muted),
            )
        } else {
            let items: Vec<Element<'_, Message>> = self
                .conjunct_results
                .iter()
                .take(40)
                .map(|c| {
                    row![
                        text(clean_bengali_marks(&c.conjunct))
                            .size(20)
                            .width(44)
                            .shaping(text::Shaping::Advanced),
                        column![
                            text(clean_bengali_marks(&format!(
                                "{}   •   {}",
                                c.breakdown, c.phonetic
                            )))
                            .size(13)
                            .shaping(text::Shaping::Advanced),
                            text(clean_bengali_marks(&c.examples))
                                .size(11)
                                .color(muted)
                                .shaping(text::Shaping::Advanced),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                })
                .collect();
            settings_group(dark, items)
        };

        column![
            text("Tools & Reference").size(22),
            card(
                dark,
                column![
                    text("Bijoy <-> Unicode Converter").size(16),
                    text_input("Paste Unicode or Bijoy ANSI text...", &self.bijoy_input)
                        .style(theme::input_style(dark))
                        .on_input(Message::BijoyInputChanged)
                        .padding(10),
                    row![
                        button(text("Unicode -> Bijoy").size(13))
                            .padding([7, 14])
                            .style(theme::pill_button_style(dark, true))
                            .on_press(Message::ConvertUnicodeToBijoy),
                        button(text("Bijoy -> Unicode").size(13))
                            .padding([7, 14])
                            .style(theme::pill_button_style(dark, false))
                            .on_press(Message::ConvertBijoyToUnicode),
                    ]
                    .spacing(8),
                    text_input("Converted output...", &self.bijoy_output)
                        .style(theme::input_style(dark))
                        .padding(10),
                ]
                .spacing(10)
            ),
            card(
                dark,
                column![
                    text("Conjuncts (যুক্তবর্ণ) Reference")
                        .size(16)
                        .shaping(text::Shaping::Advanced),
                    text_input(
                        "Search conjuncts (e.g. kkh, ক্ষ, ন্দ, শিক্ষা)...",
                        &self.conjunct_query
                    )
                    .style(theme::input_style(dark))
                    .on_input(Message::ConjunctQueryChanged)
                    .padding(10),
                ]
                .spacing(8)
            ),
            conj_list,
        ]
        .spacing(12)
        .into()
    }

    pub fn view_dictionary(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let query = self.dict_search.trim().to_lowercase();
        let mut col = column![
            text("Personal Dictionary & Shortcuts").size(22),
            card(
                dark,
                column![
                    row![
                        text_input("Shortcut (e.g. bapar)", &self.dict_trigger)
                            .style(theme::input_style(dark))
                            .on_input(Message::DictTriggerChanged)
                            .padding(8),
                        text_input("Bengali (e.g. ব্যাপার)", &self.dict_replacement)
                            .style(theme::input_style(dark))
                            .on_input(Message::DictReplacementChanged)
                            .padding(8),
                        button(text("Add").size(13))
                            .padding([8, 16])
                            .style(theme::pill_button_style(dark, true))
                            .on_press(Message::AddDictEntry),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text_input("Search shortcuts...", &self.dict_search)
                            .style(theme::input_style(dark))
                            .on_input(Message::DictSearchChanged)
                            .padding(8),
                        if !self.user_dict.is_empty() {
                            if self.confirm_clear_dict {
                                row![
                                    button(text("Cancel").size(12))
                                        .padding([6, 10])
                                        .style(theme::pill_button_style(dark, false))
                                        .on_press(Message::CancelDangerConfirm),
                                    button(text("Confirm Clear").size(12))
                                        .padding([6, 12])
                                        .style(theme::danger_button_style(dark))
                                        .on_press(Message::ClearDictionary),
                                ]
                                .spacing(6)
                            } else {
                                row![button(text("Clear All").size(12))
                                    .padding([6, 12])
                                    .style(theme::danger_button_style(dark))
                                    .on_press(Message::RequestClearDictionary)]
                            }
                        } else {
                            row![]
                        },
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(8)
            ),
        ]
        .spacing(10);

        let filtered: Vec<&(String, String)> = self
            .user_dict
            .iter()
            .filter(|(k, v)| {
                query.is_empty() || k.to_lowercase().contains(&query) || v.contains(&query)
            })
            .take(50)
            .collect();

        if filtered.is_empty() {
            let msg = if self.user_dict.is_empty() {
                "No custom shortcuts yet. Add a Banglish trigger and Bengali word above."
            } else {
                "No shortcuts match your search."
            };
            col = col.push(card(
                dark,
                text(msg).size(13).color(theme::muted_text(dark)),
            ));
        } else {
            let items: Vec<Element<'_, Message>> = filtered
                .into_iter()
                .map(|(k, v)| {
                    let key_owned = k.clone();
                    row![
                        text(clean_bengali_marks(&format!("{k}   ->   {v}")))
                            .size(13)
                            .shaping(text::Shaping::Advanced)
                            .width(Length::Fill),
                        button(text("Remove").size(12))
                            .padding([5, 10])
                            .style(theme::danger_button_style(dark))
                            .on_press(Message::RemoveDictEntry(key_owned)),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                })
                .collect();
            col = col.push(settings_group(dark, items));
        }

        col = col.push(crate::widgets::section_label(
            dark,
            "Learned Words (On-Device Memory)",
        ));
        col = col.push(
            text_input("Filter learned words...", &self.learned_search)
                .style(theme::input_style(dark))
                .on_input(Message::LearnedSearchChanged)
                .padding(8),
        );
        let learned_query = self.learned_search.trim().to_lowercase();
        if self.learned_words.is_empty() {
            col = col.push(card(
                dark,
                text("No learned words saved yet. Words you pick often will appear here so you can review or remove them.")
                    .size(12.5)
                    .color(theme::muted_text(dark)),
            ));
        } else {
            let mut learned_items: Vec<Element<'_, Message>> = self
                .learned_words
                .iter()
                .filter(|w| learned_query.is_empty() || w.to_lowercase().contains(&learned_query))
                .take(40)
                .map(|w| {
                    let word_owned = w.clone();
                    row![
                        text(clean_bengali_marks(w))
                            .size(13)
                            .shaping(text::Shaping::Advanced)
                            .width(Length::Fill),
                        button(text("Remove").size(12))
                            .padding([5, 10])
                            .style(theme::danger_button_style(dark))
                            .on_press(Message::RemoveLearnedWord(word_owned)),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                })
                .collect();
            if learned_items.is_empty() {
                col = col.push(card(
                    dark,
                    text("No learned words match your search.")
                        .size(12.5)
                        .color(theme::muted_text(dark)),
                ));
            } else {
                learned_items.shrink_to_fit();
                col = col.push(settings_group(dark, learned_items));
            }
        }

        if !self.observing_words.is_empty() {
            let threshold = self.auto_learn_threshold.max(1);
            col = col.push(crate::widgets::section_label(
                dark,
                "Observing (Pending Auto-Learn)",
            ));
            let mut obs_items: Vec<Element<'_, Message>> = self
                .observing_words
                .iter()
                .filter(|(w, _)| {
                    learned_query.is_empty() || w.to_lowercase().contains(&learned_query)
                })
                .take(40)
                .map(|(w, count)| {
                    row![
                        text(clean_bengali_marks(w))
                            .size(13)
                            .shaping(text::Shaping::Advanced)
                            .width(Length::Fill),
                        text(format!("{count}/{threshold}"))
                            .size(12)
                            .color(theme::muted_text(dark)),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                })
                .collect();
            if !obs_items.is_empty() {
                obs_items.shrink_to_fit();
                col = col.push(settings_group(dark, obs_items));
            }
        }
        col.into()
    }
}
