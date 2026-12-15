use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

pub fn build_theme(dark: bool) -> Theme {
    let palette = if dark {
        iced::theme::Palette {
            background: Color::from_rgba8(0x09, 0x0D, 0x13, 0.92),
            text: Color::from_rgb8(0xEE, 0xF2, 0xF6),
            primary: Color::from_rgb8(0x10, 0xB9, 0x81),
            success: Color::from_rgb8(0x10, 0xB9, 0x81),
            danger: Color::from_rgb8(0xF8, 0x71, 0x71),
        }
    } else {
        iced::theme::Palette {
            background: Color::from_rgba8(0xF1, 0xF5, 0xF9, 0.94),
            text: Color::from_rgb8(0x0F, 0x17, 0x2A),
            primary: Color::from_rgb8(0x05, 0x96, 0x69),
            success: Color::from_rgb8(0x05, 0x96, 0x69),
            danger: Color::from_rgb8(0xDC, 0x26, 0x26),
        }
    };
    Theme::custom(
        if dark {
            "Lekhani Frosted Dark"
        } else {
            "Lekhani Frosted Light"
        }
        .to_string(),
        palette,
    )
}

pub fn glass_surface(dark: bool) -> Color {
    if dark {
        Color::from_rgba8(0x15, 0x1C, 0x26, 0.78)
    } else {
        Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.84)
    }
}

pub fn glass_border(dark: bool) -> Color {
    if dark {
        Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.09)
    } else {
        Color::from_rgba8(0x0F, 0x17, 0x2A, 0.09)
    }
}

pub fn muted_text(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x8E, 0x9B, 0xAB)
    } else {
        Color::from_rgb8(0x64, 0x74, 0x8B)
    }
}

pub fn accent_color() -> Color {
    Color::from_rgb8(0x10, 0xB9, 0x81)
}

pub fn sidebar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgba8(0x0C, 0x10, 0x17, 0.92)
        } else {
            Color::from_rgba8(0xE8, 0xEE, 0xF5, 0.92)
        })),
        ..Default::default()
    }
}

pub fn glass_card_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(glass_surface(dark))),
        border: Border {
            color: glass_border(dark),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: if dark {
                Color::from_rgba8(0x00, 0x00, 0x00, 0.32)
            } else {
                Color::from_rgba8(0x0F, 0x17, 0x2A, 0.06)
            },
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..Default::default()
    }
}

pub fn hero_glass_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgba8(0x14, 0x1B, 0x24, 0.86)
        } else {
            Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.92)
        })),
        border: Border {
            color: Color::from_rgba8(0x10, 0xB9, 0x81, 0.30),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: if dark {
                Color::from_rgba8(0x00, 0x00, 0x00, 0.30)
            } else {
                Color::from_rgba8(0x0F, 0x17, 0x2A, 0.06)
            },
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn stat_tile_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgba8(0x0C, 0x11, 0x18, 0.80)
        } else {
            Color::from_rgba8(0xF8, 0xFA, 0xFC, 0.90)
        })),
        border: Border {
            color: glass_border(dark),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn action_tile_style(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                if dark {
                    Color::from_rgba8(0x1C, 0x25, 0x32, 0.88)
                } else {
                    Color::from_rgba8(0xF1, 0xF5, 0xF9, 0.95)
                }
            } else {
                glass_surface(dark)
            })),
            text_color: if dark {
                Color::from_rgb8(0xEE, 0xF2, 0xF6)
            } else {
                Color::from_rgb8(0x0F, 0x17, 0x2A)
            },
            border: Border {
                color: if hovered {
                    Color::from_rgba8(0x10, 0xB9, 0x81, 0.45)
                } else {
                    glass_border(dark)
                },
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn segmented_track_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgba8(0x09, 0x0D, 0x13, 0.75)
        } else {
            Color::from_rgba8(0xE2, 0xE8, 0xF0, 0.85)
        })),
        border: Border {
            color: glass_border(dark),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn chip_style(dark: bool, primary: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if primary {
            Color::from_rgba8(0x10, 0xB9, 0x81, if dark { 0.22 } else { 0.16 })
        } else if dark {
            Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.06)
        } else {
            Color::from_rgba8(0x0F, 0x17, 0x2A, 0.05)
        })),
        border: Border {
            color: if primary {
                Color::from_rgba8(0x10, 0xB9, 0x81, 0.55)
            } else {
                glass_border(dark)
            },
            width: 1.0,
            radius: 18.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav_button_style(dark: bool, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            Color::from_rgba8(0x10, 0xB9, 0x81, if dark { 0.18 } else { 0.14 })
        } else if hovered {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.06)
            } else {
                Color::from_rgba8(0x0F, 0x17, 0x2A, 0.05)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if active {
            if dark {
                Color::from_rgb8(0x34, 0xD3, 0x99)
            } else {
                Color::from_rgb8(0x04, 0x78, 0x57)
            }
        } else if dark {
            Color::from_rgb8(0xCB, 0xD5, 0xE1)
        } else {
            Color::from_rgb8(0x33, 0x41, 0x55)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active {
                    Color::from_rgba8(0x10, 0xB9, 0x81, 0.35)
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 10.0.into(),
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
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.10)
            } else {
                Color::from_rgba8(0x0F, 0x17, 0x2A, 0.08)
            }
        } else if dark {
            Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.05)
        } else {
            Color::from_rgba8(0x0F, 0x17, 0x2A, 0.04)
        };
        let fg = if active {
            Color::from_rgb8(0x04, 0x23, 0x19)
        } else if dark {
            Color::from_rgb8(0xE2, 0xE8, 0xF0)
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
                    glass_border(dark)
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
                Color::from_rgba8(0xEF, 0x44, 0x44, 0.13)
            })),
            text_color: if dark {
                Color::from_rgb8(0xFC, 0xA5, 0xA5)
            } else {
                Color::from_rgb8(0xB9, 0x1C, 0x1C)
            },
            border: Border {
                color: Color::from_rgba8(0xEF, 0x44, 0x44, 0.35),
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
                Color::from_rgba8(0x09, 0x0D, 0x13, 0.78)
            } else {
                Color::from_rgba8(0xF8, 0xFA, 0xFC, 0.90)
            }),
            border: Border {
                color: if focused {
                    accent_color()
                } else {
                    glass_border(dark)
                },
                width: if focused { 1.5 } else { 1.0 },
                radius: 10.0.into(),
            },
            icon: muted_text(dark),
            placeholder: muted_text(dark),
            value: if dark {
                Color::from_rgb8(0xEE, 0xF2, 0xF6)
            } else {
                Color::from_rgb8(0x0F, 0x17, 0x2A)
            },
            selection: Color::from_rgba8(0x10, 0xB9, 0x81, 0.28),
        }
    }
}
