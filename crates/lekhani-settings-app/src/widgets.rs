use iced::widget::{button, column, container, row, text, toggler};
use iced::{Alignment, Element, Length};
use lekhani_core::session::InputSession;

use crate::{theme, Message};

pub fn clean_bengali_marks(input: &str) -> String {
    let is_bengali_base = |c: char| {
        matches!(
            c,
            '\u{0980}'
                | '\u{0985}'..='\u{09B9}'
                | '\u{09DC}'..='\u{09E1}'
                | '\u{09F0}'..='\u{09F1}'
                | '\u{00A0}'
                | '\u{25CC}'
        )
    };
    let is_bengali_mark = |c: char| {
        matches!(
            c,
            '\u{0981}'..='\u{0983}'
                | '\u{09BC}'
                | '\u{09BE}'..='\u{09C4}'
                | '\u{09C7}'..='\u{09C8}'
                | '\u{09CB}'..='\u{09CD}'
                | '\u{09D7}'
                | '\u{09E2}'..='\u{09E3}'
                | '\u{09FE}'
        )
    };

    let mut out = String::with_capacity(input.len() + 8);
    let mut in_cluster = false;
    for ch in input.chars() {
        if is_bengali_base(ch) {
            in_cluster = true;
            out.push(ch);
        } else if is_bengali_mark(ch) {
            if !in_cluster {
                out.push('\u{00A0}');
                in_cluster = true;
            }
            out.push(ch);
        } else {
            in_cluster = false;
            out.push(ch);
        }
    }
    out
}

pub fn read_sorted_user_dict(session: &InputSession) -> Vec<(String, String)> {
    let mut dict: Vec<(String, String)> = session
        .phonetic
        .suggestion_engine
        .database
        .get_user_autocorrect()
        .into_iter()
        .collect();
    dict.sort_by(|a, b| a.0.cmp(&b.0));
    dict
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

pub fn layout_group_view<'a>(
    dark: bool,
    active_layout: &str,
    items: &[(String, String)],
    muted: iced::Color,
    _progress: f32,
) -> Element<'a, Message> {
    let mut grid = column![].spacing(10);
    for pair in items.chunks(2) {
        let mut r = row![].spacing(10);
        for (name, desc) in pair {
            let is_active = lekhani_settings::layouts_match(active_layout, name);
            let mut header = row![text(name.clone()).size(14).width(Length::Fill)]
                .align_y(Alignment::Center)
                .spacing(8);
            if is_active {
                header = header.push(
                    container(text("Active").size(11))
                        .padding([2, 8])
                        .style(theme::active_badge_style(dark)),
                );
            }
            let content = column![header, text(desc.clone()).size(12).color(muted)].spacing(4);
            r = r.push(
                button(content)
                    .padding([12, 14])
                    .width(Length::Fill)
                    .style(theme::selectable_tile_style(dark, is_active))
                    .on_press(Message::SelectLayout(name.clone())),
            );
        }
        if pair.len() == 1 {
            r = r.push(iced::widget::Space::with_width(Length::Fill));
        }
        grid = grid.push(r);
    }
    grid.into()
}

pub fn section_label<'a>(dark: bool, label: &'a str) -> Element<'a, Message> {
    text(label).size(13).color(theme::muted_text(dark)).into()
}

pub fn toggle_inline<'a>(
    dark: bool,
    label: &'a str,
    checked: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(14)
            .shaping(text::Shaping::Advanced)
            .width(Length::Fill),
        toggler(checked)
            .style(theme::toggler_style(dark))
            .on_toggle(on_toggle),
    ]
    .align_y(Alignment::Center)
    .into()
}

pub fn layout_reference_view<'a>(layout_name: &'a str, muted: iced::Color) -> Element<'a, Message> {
    let lines: &[(&str, &str)] = if layout_name.contains("LPS") {
        &[
            (
                "o  vs  w / O",
                "o = অ (mon -> মন),  w / O = ো (twmar -> তোমার)",
            ),
            (
                "y  (য-ফলা)",
                "byapar -> ব্যাপার  (Smart Mode also recovers bapar)",
            ),
            (
                "-  and  +",
                "t-a -> তআ (separate vowels),  k+ -> ক্ (hasanta)",
            ),
            (
                "^  and  Shift",
                "^ -> ঁ (chandrabindu),  T/D/N/S/R -> ট/ড/ণ/শ/ড়",
            ),
            ("Alt+1 / Alt+2", "Swap active letter chip mid-word on PC"),
        ]
    } else if layout_name.contains("Avro") {
        &[
            ("o  vs  a", "o = ও / ো (tomar -> তোমার),  a = আ / া"),
            ("Shift keys", "T/D/N/S/Sh -> ট/ড/ণ/শ/ষ,  ng -> ং,  Ng -> ঙ"),
            ("Conjuncts", "kkh / kSh -> ক্ষ,  rri -> ঋ / ৃ,  ^ -> ঁ"),
            ("Operators", "` forces literal rule,  ,, adds hasanta"),
        ]
    } else {
        &[
            (
                "Shift layer",
                "Use Shift for aspirated consonants & long vowels",
            ),
            (
                "Hasanta link",
                "Join consonants with the Hasanta / link key",
            ),
            (
                "Switch shortcut",
                "Use your configured Switch Shortcut to cycle layouts",
            ),
        ]
    };

    let mut col = column![text(format!("{layout_name} — Key Guide")).size(14)].spacing(8);
    for (k, desc) in lines {
        col = col.push(
            row![
                text(clean_bengali_marks(k))
                    .size(12)
                    .shaping(text::Shaping::Advanced)
                    .width(120),
                text(clean_bengali_marks(desc))
                    .size(12)
                    .color(muted)
                    .shaping(text::Shaping::Advanced)
                    .width(Length::Fill),
            ]
            .align_y(Alignment::Center),
        );
    }
    col.into()
}

pub fn card<'a>(dark: bool, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(theme::group_style(dark))
        .into()
}
