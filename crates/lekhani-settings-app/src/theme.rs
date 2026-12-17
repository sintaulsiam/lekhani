use iced::widget::{button, container, rule, svg, text_input, toggler};
use iced::{Background, Border, Color, Theme};

pub fn build_theme(dark: bool) -> Theme {
    let palette = if dark {
        iced::theme::Palette {
            background: Color::from_rgb8(0x0D, 0x10, 0x15),
            text: Color::from_rgb8(0xED, 0xF0, 0xF5),
            primary: Color::from_rgb8(0x10, 0xB9, 0x81),
            success: Color::from_rgb8(0x10, 0xB9, 0x81),
            danger: Color::from_rgb8(0xEF, 0x44, 0x44),
        }
    } else {
        iced::theme::Palette {
            background: Color::from_rgb8(0xF4, 0xF5, 0xF7),
            text: Color::from_rgb8(0x11, 0x18, 0x27),
            primary: Color::from_rgb8(0x05, 0x96, 0x69),
            success: Color::from_rgb8(0x05, 0x96, 0x69),
            danger: Color::from_rgb8(0xDC, 0x26, 0x26),
        }
    };
    Theme::custom(
        if dark {
            "Lekhani Modern Dark"
        } else {
            "Lekhani Modern Light"
        }
        .to_string(),
        palette,
    )
}

pub fn accent() -> Color {
    Color::from_rgb8(0x10, 0xB9, 0x81)
}


pub fn group_surface(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x17, 0x1B, 0x24)
    } else {
        Color::WHITE
    }
}

pub fn muted_text(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x8A, 0x93, 0xA2)
    } else {
        Color::from_rgb8(0x64, 0x74, 0x8B)
    }
}

pub fn sidebar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x10, 0x13, 0x19)
        } else {
            Color::from_rgb8(0xEA, 0xED, 0xF2)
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
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn segmented_track_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x0E, 0x11, 0x17)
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

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub fn nav_indicator_style(active: bool, progress: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let mut c = accent();
        c.a = progress.clamp(0.0, 1.0);
        container::Style {
            background: Some(Background::Color(if active { c } else { Color::TRANSPARENT })),
            border: Border {
                radius: 2.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}


pub fn nav_button_style(dark: bool, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.06)
            } else {
                Color::from_rgba8(0x0F, 0x17, 0x2A, 0.06)
            }
        } else if hovered {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.035)
            } else {
                Color::from_rgba8(0x0F, 0x17, 0x2A, 0.035)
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
                radius: 8.0.into(),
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
            Color::from_rgb8(0x05, 0x96, 0x69)
        } else if hovered {
            if dark {
                Color::from_rgb8(0x2B, 0x32, 0x3F)
            } else {
                Color::from_rgb8(0xD1, 0xD5, 0xDB)
            }
        } else if dark {
            Color::from_rgb8(0x22, 0x27, 0x32)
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
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.22)
            } else {
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.12)
            })),
            text_color: if dark {
                Color::from_rgb8(0xFC, 0xA5, 0xA5)
            } else {
                Color::from_rgb8(0xB9, 0x1C, 0x1C)
            },
            border: Border {
                color: Color::from_rgba8(0xEF, 0x44, 0x44, 0.28),
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn toggler_style(dark: bool) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_, status| {
        let is_toggled = matches!(
            status,
            toggler::Status::Active { is_toggled: true }
                | toggler::Status::Hovered { is_toggled: true }
        );
        let bg = if is_toggled {
            accent()
        } else if dark {
            Color::from_rgb8(0x27, 0x2C, 0x36)
        } else {
            Color::from_rgb8(0xCB, 0xD5, 0xE1)
        };
        let knob = if is_toggled {
            Color::from_rgb8(0x05, 0x26, 0x1B)
        } else if dark {
            Color::from_rgb8(0xD1, 0xD5, 0xDB)
        } else {
            Color::WHITE
        };
        toggler::Style {
            background: bg,
            background_border_width: 0.0,
            background_border_color: Color::TRANSPARENT,
            foreground: knob,
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
        }
    }
}

pub fn input_style(dark: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let focused = matches!(status, text_input::Status::Focused);
        text_input::Style {
            background: Background::Color(if dark {
                Color::from_rgb8(0x0D, 0x10, 0x15)
            } else {
                Color::from_rgb8(0xF4, 0xF5, 0xF7)
            }),
            border: Border {
                color: if focused { accent() } else { Color::TRANSPARENT },
                width: if focused { 1.5 } else { 0.0 },
                radius: 8.0.into(),
            },
            icon: muted_text(dark),
            placeholder: muted_text(dark),
            value: if dark {
                Color::from_rgb8(0xED, 0xF0, 0xF5)
            } else {
                Color::from_rgb8(0x11, 0x18, 0x27)
            },
            selection: Color::from_rgba8(0x10, 0xB9, 0x81, 0.25),
        }
    }
}

pub fn rule_style(dark: bool) -> impl Fn(&Theme) -> rule::Style {
    move |_| rule::Style {
        color: if dark {
            Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.06)
        } else {
            Color::from_rgba8(0x0F, 0x17, 0x2A, 0.07)
        },
        width: 1,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
    }
}

pub fn selectable_tile_style(
    dark: bool,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if dark {
                Color::from_rgba8(0x10, 0xB9, 0x81, 0.14)
            } else {
                Color::from_rgba8(0x05, 0x96, 0x69, 0.10)
            }
        } else if hovered {
            if dark {
                Color::from_rgb8(0x1D, 0x22, 0x2D)
            } else {
                Color::from_rgb8(0xF8, 0xFA, 0xFC)
            }
        } else {
            group_surface(dark)
        };
        let border_color = if active {
            accent()
        } else if hovered {
            if dark {
                Color::from_rgb8(0x2D, 0x35, 0x45)
            } else {
                Color::from_rgb8(0xCB, 0xD5, 0xE1)
            }
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if dark {
                Color::from_rgb8(0xED, 0xF0, 0xF5)
            } else {
                Color::from_rgb8(0x11, 0x18, 0x27)
            },
            border: Border {
                color: border_color,
                width: if active { 1.5 } else if hovered { 1.0 } else { 0.0 },
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn radio_dot_style(
    dark: bool,
    active: bool,
    progress: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let p = progress.clamp(0.0, 1.0);
        container::Style {
            background: Some(Background::Color(if active {
                if dark {
                    Color::from_rgb8(0x0D, 0x10, 0x15)
                } else {
                    Color::WHITE
                }
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                color: if active {
                    lerp_color(muted_text(dark), accent(), p)
                } else if dark {
                    Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.28)
                } else {
                    Color::from_rgba8(0x0F, 0x17, 0x2A, 0.28)
                },
                width: if active { 1.5 + 3.0 * p } else { 1.5 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn active_badge_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba8(
            0x10,
            0xB9,
            0x81,
            if dark { 0.16 } else { 0.14 },
        ))),
        text_color: Some(if dark {
            Color::from_rgb8(0x6E, 0xE7, 0xB7)
        } else {
            Color::from_rgb8(0x04, 0x78, 0x57)
        }),
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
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
