use iced::widget::{button, column, container, horizontal_rule, row, text, toggler};
use iced::{Alignment, Element, Length};
use lekhani_core::session::InputSession;

use crate::{theme, Message};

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
    items: &[(&'static str, &'static str)],
    muted: iced::Color,
    progress: f32,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(4);
    for (idx, (name, desc)) in items.iter().enumerate() {
        if idx > 0 {
            rows = rows.push(hairline_rule(dark));
        }
        let is_active = active_layout == *name;
        let mut row_content = row![
            container("")
                .width(16)
                .height(16)
                .style(theme::radio_dot_style(dark, is_active, progress)),
            column![text(*name).size(14), text(*desc).size(12).color(muted)]
                .spacing(2)
                .width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        if is_active {
            row_content = row_content.push(
                container(text("Active").size(11))
                    .padding([3, 8])
                    .style(theme::active_badge_style(dark)),
            );
        }
        rows = rows.push(
            button(row_content)
                .padding([8, 6])
                .width(Length::Fill)
                .style(theme::layout_row_button_style(dark, is_active))
                .on_press(Message::SelectLayout((*name).to_string())),
        );
    }
    rows.into()
}

pub fn hairline_rule<'a>(dark: bool) -> Element<'a, Message> {
    horizontal_rule(1).style(theme::rule_style(dark)).into()
}

pub fn section_label<'a>(dark: bool, label: &'a str) -> Element<'a, Message> {
    text(label)
        .size(11)
        .color(theme::muted_text(dark))
        .into()
}

pub fn toggle_inline<'a>(
    dark: bool,
    label: &'a str,
    checked: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    row![
        text(label).size(14).width(Length::Fill),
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
            ("o  vs  w / O", "o = অ (mon -> মন),  w / O = ো (twmar -> তোমার)"),
            ("y  (য-ফলা)", "byapar -> ব্যাপার  (Smart Mode also recovers bapar)"),
            ("-  and  +", "t-a -> তআ (separate vowels),  k+ -> ক্ (hasanta)"),
            ("^  and  Shift", "^ -> ঁ (chandrabindu),  T/D/N/S/R -> ট/ড/ণ/শ/ড়"),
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
            ("Shift layer", "Use Shift for aspirated consonants & long vowels"),
            ("Hasanta link", "Join consonants with the Hasanta / link key"),
            ("Switch shortcut", "Use your configured Switch Shortcut to cycle layouts"),
        ]
    };

    let mut col = column![text(format!("{layout_name} — Key Guide")).size(14)].spacing(8);
    for (k, desc) in lines {
        col = col.push(
            row![
                text(*k).size(12).width(120),
                text(*desc).size(12).color(muted).width(Length::Fill),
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
