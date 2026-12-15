use iced::widget::{button, container, svg, text_input};
use iced::{Background, Border, Color, Theme};

pub fn build_theme(dark: bool) -> Theme {
    let palette = if dark {
        iced::theme::Palette {
            background: Color::from_rgb8(0x11, 0x13, 0x17),
            text: Color::from_rgb8(0xEC, 0xEF, 0xF4),
            primary: Color::from_rgb8(0x3B, 0x82, 0xF6),
            success: Color::from_rgb8(0x10, 0xB9, 0x81),
            danger: Color::from_rgb8(0xEF, 0x44, 0x44),
        }
    } else {
        iced::theme::Palette {
            background: Color::from_rgb8(0xF3, 0xF4, 0xF6),
            text: Color::from_rgb8(0x11, 0x18, 0x27),
            primary: Color::from_rgb8(0x25, 0x63, 0xEB),
            success: Color::from_rgb8(0x05, 0x96, 0x69),
            danger: Color::from_rgb8(0xDC, 0x26, 0x26),
        }
    };
    Theme::custom(
        if dark {
            "Lekhani Desktop Dark"
        } else {
            "Lekhani Desktop Light"
        }
        .to_string(),
        palette,
    )
}

pub fn group_surface(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x19, 0x1C, 0x22)
    } else {
        Color::WHITE
    }
}

pub fn muted_text(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x8E, 0x96, 0xA4)
    } else {
        Color::from_rgb8(0x6B, 0x72, 0x80)
    }
}

pub fn sidebar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x14, 0x17, 0x1C)
        } else {
            Color::from_rgb8(0xEB, 0xED, 0xF0)
        })),
        ..Default::default()
    }
}

pub fn group_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(group_surface(dark))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn segmented_track_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x11, 0x13, 0x17)
        } else {
            Color::from_rgb8(0xE5, 0xE7, 0xEB)
        })),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn chip_style(dark: bool, primary: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if primary {
            Color::from_rgba8(0x3B, 0x82, 0xF6, if dark { 0.22 } else { 0.14 })
        } else if dark {
            Color::from_rgb8(0x22, 0x26, 0x2E)
        } else {
            Color::from_rgb8(0xE5, 0xE7, 0xEB)
        })),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav_button_style(dark: bool, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if dark {
                Color::from_rgb8(0x25, 0x2A, 0x33)
            } else {
                Color::from_rgb8(0xDC, 0xE0, 0xE6)
            }
        } else if hovered {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.04)
            } else {
                Color::from_rgba8(0x00, 0x00, 0x00, 0.04)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if active {
            if dark {
                Color::WHITE
            } else {
                Color::from_rgb8(0x11, 0x18, 0x27)
            }
        } else if dark {
            Color::from_rgb8(0xB4, 0xBC, 0xC8)
        } else {
            Color::from_rgb8(0x4B, 0x55, 0x63)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                radius: 7.0.into(),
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
            if dark {
                Color::from_rgb8(0x3B, 0x82, 0xF6)
            } else {
                Color::from_rgb8(0x25, 0x63, 0xEB)
            }
        } else if hovered {
            if dark {
                Color::from_rgb8(0x2A, 0x2F, 0x3A)
            } else {
                Color::from_rgb8(0xD1, 0xD5, 0xDB)
            }
        } else if dark {
            Color::from_rgb8(0x22, 0x26, 0x2E)
        } else {
            Color::from_rgb8(0xE5, 0xE7, 0xEB)
        };
        let fg = if active {
            Color::WHITE
        } else if dark {
            Color::from_rgb8(0xE5, 0xE7, 0xEB)
        } else {
            Color::from_rgb8(0x1F, 0x29, 0x37)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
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
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.25)
            } else {
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.14)
            })),
            text_color: if dark {
                Color::from_rgb8(0xFC, 0xA5, 0xA5)
            } else {
                Color::from_rgb8(0xB9, 0x1C, 0x1C)
            },
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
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
                Color::from_rgb8(0x11, 0x13, 0x17)
            } else {
                Color::from_rgb8(0xF3, 0xF4, 0xF6)
            }),
            border: Border {
                color: if focused {
                    Color::from_rgb8(0x3B, 0x82, 0xF6)
                } else {
                    Color::TRANSPARENT
                },
                width: if focused { 1.5 } else { 0.0 },
                radius: 7.0.into(),
            },
            icon: muted_text(dark),
            placeholder: muted_text(dark),
            value: if dark {
                Color::from_rgb8(0xEC, 0xEF, 0xF4)
            } else {
                Color::from_rgb8(0x11, 0x18, 0x27)
            },
            selection: Color::from_rgba8(0x3B, 0x82, 0xF6, 0.28),
        }
    }
}

pub fn nav_svg(path_d: &str, color: Color) -> svg::Svg<'static> {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        to_hex(color),
        path_d
    );
    svg::Svg::new(svg::Handle::from_memory(data.into_bytes()))
        .width(15)
        .height(15)
}

fn to_hex(c: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.r * 255.0) as u8,
        (c.g * 255.0) as u8,
        (c.b * 255.0) as u8
    )
}
