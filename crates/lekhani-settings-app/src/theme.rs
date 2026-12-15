use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Theme};

pub fn build_theme(dark: bool) -> Theme {
    let palette = if dark {
        iced::theme::Palette {
            background: Color::from_rgb8(0x0B, 0x0F, 0x14),
            text: Color::from_rgb8(0xE6, 0xED, 0xF3),
            primary: Color::from_rgb8(0x10, 0xB9, 0x81),
            success: Color::from_rgb8(0x10, 0xB9, 0x81),
            danger: Color::from_rgb8(0xEF, 0x44, 0x44),
        }
    } else {
        iced::theme::Palette {
            background: Color::from_rgb8(0xF5, 0xF7, 0xFA),
            text: Color::from_rgb8(0x11, 0x18, 0x27),
            primary: Color::from_rgb8(0x05, 0x96, 0x69),
            success: Color::from_rgb8(0x05, 0x96, 0x69),
            danger: Color::from_rgb8(0xDC, 0x26, 0x26),
        }
    };
    Theme::custom(if dark { "Lekhani Dark" } else { "Lekhani Light" }.to_string(), palette)
}

pub fn surface_color(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x14, 0x19, 0x20)
    } else {
        Color::WHITE
    }
}

pub fn border_color(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x22, 0x2B, 0x36)
    } else {
        Color::from_rgb8(0xE2, 0xE8, 0xF0)
    }
}

pub fn muted_text(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x8B, 0x94, 0x9E)
    } else {
        Color::from_rgb8(0x64, 0x74, 0x8B)
    }
}

pub fn sidebar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x0F, 0x14, 0x1B)
        } else {
            Color::from_rgb8(0xEE, 0xF2, 0xF6)
        })),
        border: Border {
            color: border_color(dark),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(surface_color(dark))),
        border: Border {
            color: border_color(dark),
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn chip_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgba8(0x10, 0xB9, 0x81, 0.14)
        } else {
            Color::from_rgba8(0x05, 0x96, 0x69, 0.10)
        })),
        border: Border {
            color: Color::from_rgba8(0x10, 0xB9, 0x81, 0.35),
            width: 1.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav_button_style(dark: bool, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if dark {
                Color::from_rgba8(0x10, 0xB9, 0x81, 0.16)
            } else {
                Color::from_rgba8(0x05, 0x96, 0x69, 0.12)
            }
        } else if hovered {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.05)
            } else {
                Color::from_rgba8(0x00, 0x00, 0x00, 0.04)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if active {
            Color::from_rgb8(0x10, 0xB9, 0x81)
        } else if dark {
            Color::from_rgb8(0xC9, 0xD1, 0xD9)
        } else {
            Color::from_rgb8(0x33, 0x41, 0x55)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn pill_button_style(
    dark: bool,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            Color::from_rgb8(0x10, 0xB9, 0x81)
        } else if hovered {
            if dark {
                Color::from_rgb8(0x1E, 0x26, 0x31)
            } else {
                Color::from_rgb8(0xE2, 0xE8, 0xF0)
            }
        } else if dark {
            Color::from_rgb8(0x18, 0x1F, 0x28)
        } else {
            Color::from_rgb8(0xF1, 0xF5, 0xF9)
        };
        let fg = if active {
            Color::from_rgb8(0x06, 0x22, 0x18)
        } else if dark {
            Color::from_rgb8(0xE6, 0xED, 0xF3)
        } else {
            Color::from_rgb8(0x1E, 0x29, 0x3B)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active {
                    Color::from_rgb8(0x10, 0xB9, 0x81)
                } else {
                    border_color(dark)
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_button_style(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.24)
            } else {
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.14)
            })),
            text_color: if dark {
                Color::from_rgb8(0xFC, 0xA5, 0xA5)
            } else {
                Color::from_rgb8(0xB9, 0x1C, 0x1C)
            },
            border: Border {
                color: Color::from_rgba8(0xEF, 0x44, 0x44, 0.4),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn input_style(dark: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let focused = matches!(status, text_input::Status::Focused);
        text_input::Style {
            background: Background::Color(if dark {
                Color::from_rgb8(0x0D, 0x11, 0x17)
            } else {
                Color::from_rgb8(0xF8, 0xFA, 0xFC)
            }),
            border: Border {
                color: if focused {
                    Color::from_rgb8(0x10, 0xB9, 0x81)
                } else {
                    border_color(dark)
                },
                width: if focused { 1.5 } else { 1.0 },
                radius: 8.0.into(),
            },
            icon: muted_text(dark),
            placeholder: muted_text(dark),
            value: if dark {
                Color::from_rgb8(0xE6, 0xED, 0xF3)
            } else {
                Color::from_rgb8(0x11, 0x18, 0x27)
            },
            selection: Color::from_rgba8(0x10, 0xB9, 0x81, 0.3),
        }
    }
}
