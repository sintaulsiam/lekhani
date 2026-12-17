use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Length};
use lekhani_settings::get_layout_rows;

use crate::widgets::{card, clean_bengali_marks, section_label};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_viewer(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);

        let mut layouts = self.layout_mgr.get_layout_list();
        if layouts.is_empty() {
            layouts = lekhani_settings::LayoutManager::canonical_fallback_layouts();
        }

        let resolved_viewer = self
            .layout_mgr
            .get_layout(&self.viewer_layout)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| self.viewer_layout.clone());

        let mut layout_rows = column![].spacing(6);
        for chunk in layouts.chunks(5) {
            let mut r = row![].spacing(6);
            for name in chunk {
                let active = lekhani_settings::layouts_match(&resolved_viewer, name);
                r = r.push(
                    button(text(name.clone()).size(11))
                        .padding([5, 10])
                        .style(theme::pill_button_style(dark, active))
                        .on_press(Message::SetViewerLayout(name.clone())),
                );
            }
            layout_rows = layout_rows.push(r);
        }

        let mode_row = row![
            text("Layer").size(13).color(muted).width(Length::Fill),
            button(text("Normal").size(12))
                .padding([5, 12])
                .style(theme::pill_button_style(dark, self.viewer_mode == 0))
                .on_press(Message::SetViewerMode(0)),
            button(text("Shift").size(12))
                .padding([5, 12])
                .style(theme::pill_button_style(dark, self.viewer_mode == 1))
                .on_press(Message::SetViewerMode(1)),
            button(text("AltGr").size(12))
                .padding([5, 12])
                .style(theme::pill_button_style(dark, self.viewer_mode == 2))
                .on_press(Message::SetViewerMode(2)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let (r1, r2, r3, r4) =
            get_layout_rows(&self.layout_mgr, &resolved_viewer, self.viewer_mode);

        let q1: &[&str] = if self.viewer_mode == 1 {
            &[
                "~", "!", "@", "#", "$", "%", "^", "&", "*", "(", ")", "_", "+",
            ]
        } else {
            &[
                "`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=",
            ]
        };
        let q2: &[&str] = if self.viewer_mode == 1 {
            &[
                "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "{", "}", "|",
            ]
        } else {
            &[
                "q", "w", "e", "r", "t", "y", "u", "i", "o", "p", "[", "]", "\\",
            ]
        };
        let q3: &[&str] = if self.viewer_mode == 1 {
            &["A", "S", "D", "F", "G", "H", "J", "K", "L", ":", "\""]
        } else {
            &["a", "s", "d", "f", "g", "h", "j", "k", "l", ";", "'"]
        };
        let q4: &[&str] = if self.viewer_mode == 1 {
            &["Z", "X", "C", "V", "B", "N", "M", "<", ">", "?"]
        } else {
            &["z", "x", "c", "v", "b", "n", "m", ",", ".", "/"]
        };

        let render_row = |keys: Vec<String>, labels: &[&'static str]| -> Element<'_, Message> {
            let mut r = row![].spacing(5);
            for (k, &lbl) in keys.into_iter().zip(labels.iter()) {
                r = r.push(
                    container(
                        column![
                            text(lbl).size(9).color(muted),
                            text(clean_bengali_marks(&k))
                                .size(14)
                                .shaping(text::Shaping::Advanced),
                        ]
                        .spacing(1)
                        .align_x(Alignment::Center),
                    )
                    .padding([6, 4])
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
                    .style(theme::segmented_track_style(dark)),
                );
            }
            r.into()
        };

        column![
            text("Layout Viewer").size(22),
            section_label(dark, "Select Layout"),
            card(dark, column![layout_rows, mode_row].spacing(10)),
            section_label(dark, "Keyboard Map"),
            card(
                dark,
                column![
                    text(resolved_viewer).size(14),
                    render_row(r1, q1),
                    render_row(r2, q2),
                    render_row(r3, q3),
                    render_row(r4, q4),
                ]
                .spacing(6)
            ),
        ]
        .spacing(12)
        .into()
    }
}
