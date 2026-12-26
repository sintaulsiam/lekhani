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

pub fn toggle_with_desc<'a>(
    dark: bool,
    label: &'a str,
    desc: &'a str,
    checked: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    row![
        column![
            text(label).size(13.5).shaping(text::Shaping::Advanced),
            text(desc)
                .size(12)
                .color(theme::muted_text(dark))
                .shaping(text::Shaping::Advanced),
        ]
        .spacing(3)
        .width(Length::Fill),
        toggler(checked)
            .style(theme::toggler_style(dark))
            .on_toggle(on_toggle),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

pub fn settings_group<'a>(dark: bool, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let total = rows.len();
    let mut col = column![];
    for (idx, item) in rows.into_iter().enumerate() {
        col = col.push(container(item).padding([12, 16]).width(Length::Fill));
        if idx + 1 < total {
            col = col.push(
                container(iced::widget::Space::with_height(1))
                    .width(Length::Fill)
                    .style(theme::hairline_style(dark)),
            );
        }
    }
    container(col)
        .width(Length::Fill)
        .style(theme::group_style(dark))
        .into()
}

pub fn radio_dot<'a>(dark: bool, active: bool) -> Element<'a, Message> {
    let inner: Element<'_, Message> = if active {
        container(iced::widget::Space::new(6, 6))
            .style(theme::radio_fill_style(dark))
            .into()
    } else {
        iced::widget::Space::new(6, 6).into()
    };
    container(inner)
        .width(14)
        .height(14)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::radio_ring_style(dark, active))
        .into()
}

pub fn theme_picker_row<'a>(dark: bool) -> Element<'a, Message> {
    let muted = theme::muted_text(dark);
    let track = container(
        row![
            button(text("Light").size(12))
                .padding([5, 14])
                .style(theme::segment_button_style(dark, !dark))
                .on_press(Message::ToggleDarkMode(false)),
            button(text("Dark").size(12))
                .padding([5, 14])
                .style(theme::segment_button_style(dark, dark))
                .on_press(Message::ToggleDarkMode(true)),
        ]
        .spacing(2),
    )
    .padding(3)
    .style(theme::segmented_track_style(dark));

    row![
        column![
            text("Appearance").size(13.5),
            text("Switch between light and dark surfaces")
                .size(12)
                .color(muted),
        ]
        .spacing(3)
        .width(Length::Fill),
        track,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

pub fn candidate_layout_picker_row<'a>(dark: bool, horizontal: bool) -> Element<'a, Message> {
    let muted = theme::muted_text(dark);

    let h_bar = container(
        row![
            container(text("ami").size(10))
                .padding([2, 5])
                .style(theme::preview_chip_style(dark, false)),
            container(text("1. আমি").size(11).shaping(text::Shaping::Advanced))
                .padding([2, 6])
                .style(theme::preview_chip_style(dark, true)),
            text("2. আমার").size(11).shaping(text::Shaping::Advanced),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([5, 8])
    .style(theme::preview_popup_style(dark));

    let v_list = container(
        column![
            container(text("1. আমি").size(11).shaping(text::Shaping::Advanced))
                .padding([2, 7])
                .width(Length::Fill)
                .style(theme::preview_chip_style(dark, true)),
            container(text("2. আমার").size(11).shaping(text::Shaping::Advanced)).padding([2, 7]),
        ]
        .spacing(2)
        .width(96),
    )
    .padding(4)
    .style(theme::preview_popup_style(dark));

    let make_layout_tile =
        |title: &'a str, graphic: Element<'a, Message>, active: bool, target: bool| {
            button(
                column![
                    container(graphic)
                        .height(60)
                        .width(Length::Fill)
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(theme::preview_stage_style(dark)),
                    row![radio_dot(dark, active), text(title).size(12.5)]
                        .spacing(8)
                        .align_y(Alignment::Center),
                ]
                .spacing(8),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::selectable_tile_style(dark, active))
            .on_press(Message::ToggleHorizontalCandidates(target))
        };

    column![
        column![
            text("Suggestion Layout").size(13.5),
            text("Choose how word choices appear next to your cursor")
                .size(12)
                .color(muted),
        ]
        .spacing(3),
        row![
            make_layout_tile("Horizontal Row", h_bar.into(), horizontal, true),
            make_layout_tile("Vertical List", v_list.into(), !horizontal, false),
        ]
        .spacing(10),
    ]
    .spacing(10)
    .into()
}

#[cfg(target_os = "windows")]
pub fn indicator_mode_picker_row<'a>(
    dark: bool,
    mode: lekhani_settings::WindowsIndicatorMode,
) -> Element<'a, Message> {
    use lekhani_settings::WindowsIndicatorMode;
    let muted = theme::muted_text(dark);

    let chevron_down = theme::sized_svg(r#"<polyline points="6 9 12 15 18 9"/>"#, muted, 10.0);
    let chevron_up = theme::sized_svg(r#"<polyline points="18 15 12 9 6 15"/>"#, muted, 10.0);

    let topbar_graphic = container(
        row![
            container(text("বা").size(10).shaping(text::Shaping::Advanced))
                .padding([2, 6])
                .style(theme::preview_chip_style(dark, true)),
            text("Avro").size(10),
            chevron_down,
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(theme::preview_popup_style(dark));

    let tray_graphic = container(
        row![
            chevron_up,
            container(text("বা").size(10).shaping(text::Shaping::Advanced))
                .padding([2, 6])
                .style(theme::preview_chip_style(dark, true)),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(theme::preview_popup_style(dark));

    let hidden_graphic = container(text("F12 / Ctrl+Space").size(10).color(muted))
        .padding([4, 8])
        .style(theme::preview_popup_style(dark));

    let make_tile = |title: &'a str,
                     graphic: Element<'a, Message>,
                     target: WindowsIndicatorMode|
     -> Element<'a, Message> {
        let active = mode == target;
        button(
            column![
                container(graphic)
                    .height(48)
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::preview_stage_style(dark)),
                row![radio_dot(dark, active), text(title).size(12.5)]
                    .spacing(8)
                    .align_y(Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(10)
        .width(Length::Fill)
        .style(theme::selectable_tile_style(dark, active))
        .on_press(Message::SetWindowsIndicatorMode(target))
        .into()
    };

    column![
        column![
            text("Status Indicator").size(13.5),
            text("Choose where the language switcher appears on screen")
                .size(12)
                .color(muted),
        ]
        .spacing(3),
        row![
            make_tile(
                "Floating Topbar",
                topbar_graphic.into(),
                WindowsIndicatorMode::Topbar
            ),
            make_tile(
                "System Tray",
                tray_graphic.into(),
                WindowsIndicatorMode::Tray
            ),
            make_tile(
                "Hidden",
                hidden_graphic.into(),
                WindowsIndicatorMode::Hidden
            ),
        ]
        .spacing(8),
    ]
    .spacing(10)
    .into()
}

fn guide_chip_pair<'a>(
    dark: bool,
    key: &'a str,
    output: &'a str,
    muted: iced::Color,
) -> Element<'a, Message> {
    row![
        container(
            text(key)
                .size(11)
                .shaping(text::Shaping::Advanced)
                .color(if dark {
                    iced::Color::from_rgb8(0xE2, 0xE8, 0xF0)
                } else {
                    iced::Color::from_rgb8(0x1E, 0x29, 0x3B)
                }),
        )
        .padding([3, 7])
        .style(move |_| container::Style {
            background: Some(
                (if dark {
                    iced::Color::from_rgb8(0x21, 0x28, 0x38)
                } else {
                    iced::Color::from_rgb8(0xE8, 0xED, 0xF4)
                })
                .into(),
            ),
            border: iced::Border {
                color: theme::border_color(dark),
                width: 1.0,
                radius: 5.0.into(),
            },
            ..Default::default()
        }),
        text("→").size(11).color(muted),
        text(clean_bengali_marks(output))
            .size(12)
            .shaping(text::Shaping::Advanced),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn guide_section<'a>(
    dark: bool,
    heading: &'a str,
    pairs: &[(&'a str, &'a str)],
    muted: iced::Color,
) -> Element<'a, Message> {
    let mut col = column![text(heading)
        .size(11)
        .color(muted)]
    .spacing(6);
    for chunk in pairs.chunks(3) {
        let mut r = iced::widget::Row::new().spacing(12);
        for (k, v) in chunk {
            r = r.push(guide_chip_pair(dark, k, v, muted));
        }
        for _ in chunk.len()..3 {
            r = r.push(iced::widget::Space::with_width(Length::Fill));
        }
        col = col.push(r);
    }
    col.into()
}

pub fn layout_reference_view<'a>(
    dark: bool,
    guide_mode: u8,
    expanded: bool,
    muted: iced::Color,
) -> Element<'a, Message> {
    let is_lps = guide_mode == 1;

    let switcher = container(
        row![
            button(text("Avro Phonetic").size(12))
                .padding([5, 12])
                .style(theme::segment_button_style(dark, !is_lps))
                .on_press(Message::SetGuideMode(0)),
            button(text("Lekhani Phonetic").size(12))
                .padding([5, 12])
                .style(theme::segment_button_style(dark, is_lps))
                .on_press(Message::SetGuideMode(1)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(theme::segmented_track_style(dark));

    let toggle_btn = button(text(if expanded { "Hide" } else { "Show" }).size(12))
        .padding([5, 12])
        .style(theme::pill_button_style(dark, false))
        .on_press(Message::ToggleGuideExpanded);

    let header = row![
        column![
            text(if is_lps {
                "Lekhani Phonetic (LPS) Guide"
            } else {
                "Avro Phonetic Guide"
            })
            .size(14),
            text(if is_lps {
                "Zero-case Banglish grammar • apostrophe locks & smart conjuncts"
            } else {
                "Classic OmicronLab Avro phonetic rules"
            })
            .size(11)
            .color(muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        switcher,
        toggle_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if !expanded {
        return header.into();
    }

    let (vowels, shifts, specials, conjuncts): (&[(&str, &str)], &[(&str, &str)], &[(&str, &str)], &[(&str, &str)]) =
        if is_lps {
            (
                &[
                    ("a", "আ / া (ami → আমি)"),
                    ("o", "অ / ও (bhalo → ভালো)"),
                    ("oi", "বই / বৈ (boi)"),
                    ("ou", "বউ / বৌ (bou)"),
                    ("ri'", "ঋ (rishi → ঋষি)"),
                    ("b-i", "বই (split vowels)"),
                ],
                &[
                    ("'", "Variant lock (ghon't'a → ঘণ্টা)"),
                    ("k+s'", "ক্ষ (exact conjunct)"),
                    ("ng", "ং / ঙ (bangla, ongko)"),
                    ("ng''", "Lock ং (bang''la → বাংলা)"),
                    ("r / y", "র/ড়, য/য় via suggestions"),
                    ("chh", "ছ (chhele → ছেলে)"),
                ],
                &[
                    ("^", "ঁ (ca^d → চাঁদ)"),
                    ("\\e...", "Keep English (\\efacebook)"),
                    ("\\u{09CE}", "ৎ (exact codepoint)"),
                    ("user@a.b", "Emails stay verbatim"),
                    ("Alt+1 / 2", "Letter chip swap (opt-in)"),
                    ("Space", "Pick #1 suggestion"),
                ],
                &[
                    ("gg", "জ্ঞ (biggan → বিজ্ঞান)"),
                    ("+", "Force cluster (kor+bo → কর্বো)"),
                    ("-", "Block cluster (kor-bo → করবো)"),
                    ("suur+j'", "সূর্য (exact reph)"),
                    ("k-l-m", "কলম (exact split)"),
                    ("dhormo", "ধর্ম (auto reph)"),
                ],
            )
        } else {
            (
                &[
                    ("o", "অ / ও (tomar → তোমার)"),
                    ("O", "ও / ো"),
                    ("a", "আ / া"),
                    ("i / I", "ই / ঈ"),
                    ("u / U", "উ / ঊ"),
                    ("OI / OU", "ঐ / ঔ"),
                ],
                &[
                    ("T / D", "ট / ড"),
                    ("Th / Dh", "ঠ / ঢ"),
                    ("N", "ণ"),
                    ("S / sh", "শ / ষ"),
                    ("R / Rh", "ড় / ঢ়"),
                    ("Z", "য-ফলা"),
                ],
                &[
                    ("^", "ঁ (chandrabindu)"),
                    ("ng", "ং"),
                    ("Ng", "ঙ"),
                    (":", "ঃ"),
                    ("t``", "ৎ"),
                    ("rri", "ঋ / ৃ"),
                ],
                &[
                    ("kkh / kSh", "ক্ষ"),
                    ("jNG", "জ্ঞ"),
                    ("`", "Force literal / break rule"),
                    (",,", "Explicit hasanta (্)"),
                    ("Tab / 1–5", "Pick suggestion"),
                    (".", "Auto dari (।)"),
                ],
            )
        };

    let sep = || {
        container(iced::widget::Space::with_height(1))
            .width(Length::Fill)
            .style(theme::hairline_style(dark))
    };

    column![
        header,
        sep(),
        guide_section(dark, "VOWELS & KARS", vowels, muted),
        sep(),
        guide_section(
            dark,
            if is_lps {
                "LOCKS & VARIANTS (ZERO-CASE)"
            } else {
                "SHIFT & RETROFLEX"
            },
            shifts,
            muted,
        ),
        sep(),
        guide_section(dark, "NASALS & SPECIAL MARKS", specials, muted),
        sep(),
        guide_section(dark, "CONJUNCTS & OPERATORS", conjuncts, muted),
    ]
    .spacing(12)
    .into()
}

pub fn card<'a>(dark: bool, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(theme::group_style(dark))
        .into()
}
