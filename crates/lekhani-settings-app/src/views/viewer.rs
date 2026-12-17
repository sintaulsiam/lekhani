use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Length};
use lekhani_settings::get_layout_rows;

use crate::widgets::{card, section_label};
use crate::{theme, LekhaniSettingsApp, Message};

impl LekhaniSettingsApp {
    pub fn view_viewer(&self) -> Element<'_, Message> {
        let dark = self.dark();
        let muted = theme::muted_text(dark);

        let layouts = [
            "Lekhani Phonetic (LPS)",
            "Avro Phonetic",
            "Lekhani Probaho",
            "National (Jatiya)",
            "Probhat",
            "UniJoy",
        ];

        let mut layout_pills = row![].spacing(6);
        for name in layouts {
            let active = self.viewer_layout == name;
            layout_pills = layout_pills.push(
                button(text(name).size(11))
                    .padding([5, 10])
                    .style(theme::pill_button_style(dark, active))
                    .on_press(Message::SetViewerLayout(name.to_string())),
            );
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

        let (r1, r2, r3, r4) = get_layout_rows(&self.layout_mgr, &self.viewer_layout, self.viewer_mode);

        let render_row = |keys: Vec<String>| -> Element<'_, Message> {
            let mut r = row![].spacing(5);
            for k in keys {
                r = r.push(
                    container(text(k).size(13))
                        .padding([8, 4])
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
            card(dark, column![layout_pills, mode_row].spacing(10)),
            section_label(dark, "Keyboard Map"),
            card(
                dark,
                column![
                    text(self.viewer_layout.clone()).size(14),
                    render_row(r1),
                    render_row(r2),
                    render_row(r3),
                    render_row(r4),
                ]
                .spacing(6)
            ),
        ]
        .spacing(12)
        .into()
    }
}
