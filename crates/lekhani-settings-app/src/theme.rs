use iced::widget::{button, container, scrollable, svg, text_input, toggler};
use iced::{Background, Border, Color, Theme};

pub fn build_theme(dark: bool) -> Theme {
    let palette = if dark {
        iced::theme::Palette {
            background: Color::from_rgb8(0x0D, 0x10, 0x15),
            text: Color::from_rgb8(0xEC, 0xEF, 0xF4),
            primary: Color::from_rgb8(0x12, 0xA1, 0x73),
            success: Color::from_rgb8(0x12, 0xA1, 0x73),
            danger: Color::from_rgb8(0xEF, 0x44, 0x44),
        }
    } else {
        iced::theme::Palette {
            background: Color::from_rgb8(0xF4, 0xF5, 0xF7),
            text: Color::from_rgb8(0x0F, 0x17, 0x2A),
            primary: Color::from_rgb8(0x0A, 0x87, 0x5E),
            success: Color::from_rgb8(0x0A, 0x87, 0x5E),
            danger: Color::from_rgb8(0xDC, 0x26, 0x26),
        }
    };
    Theme::custom(
        if dark {
            "Lekhani Dark"
        } else {
            "Lekhani Light"
        }
        .to_string(),
        palette,
    )
}

pub fn accent() -> Color {
    Color::from_rgb8(0x12, 0xA1, 0x73)
}

pub fn accent_for_theme(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x12, 0xA1, 0x73)
    } else {
        Color::from_rgb8(0x0A, 0x87, 0x5E)
    }
}

pub fn group_surface(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x16, 0x1A, 0x23)
    } else {
        Color::WHITE
    }
}

pub fn border_color(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x25, 0x2B, 0x38)
    } else {
        Color::from_rgb8(0xD8, 0xDF, 0xEA)
    }
}

pub fn divider_color(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x20, 0x26, 0x32)
    } else {
        Color::from_rgb8(0xE6, 0xEB, 0xF2)
    }
}

pub fn muted_text(dark: bool) -> Color {
    if dark {
        Color::from_rgb8(0x90, 0x9A, 0xAC)
    } else {
        Color::from_rgb8(0x47, 0x55, 0x69)
    }
}

pub fn sidebar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x10, 0x13, 0x1A)
        } else {
            Color::from_rgb8(0xEC, 0xEF, 0xF4)
        })),
        ..Default::default()
    }
}

pub fn hairline_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(divider_color(dark))),
        ..Default::default()
    }
}

pub fn group_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(group_surface(dark))),
        border: Border {
            color: border_color(dark),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn segmented_track_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x0E, 0x11, 0x17)
        } else {
            Color::from_rgb8(0xE8, 0xEC, 0xF2)
        })),
        border: Border {
            color: border_color(dark),
            width: 1.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

pub fn segment_button_style(
    dark: bool,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if dark {
                Color::from_rgb8(0x23, 0x2A, 0x37)
            } else {
                Color::WHITE
            }
        } else if hovered {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.04)
            } else {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.55)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if active {
            if dark {
                Color::WHITE
            } else {
                Color::from_rgb8(0x0F, 0x17, 0x2A)
            }
        } else {
            muted_text(dark)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active && !dark {
                    Color::from_rgb8(0xCB, 0xD5, 0xE1)
                } else {
                    Color::TRANSPARENT
                },
                width: if active && !dark { 1.0 } else { 0.0 },
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn scrollable_style(dark: bool) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_, status| {
        let hovered = matches!(
            status,
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
        );
        let thumb_color = if hovered {
            if dark {
                Color::from_rgb8(0x43, 0x4C, 0x60)
            } else {
                Color::from_rgb8(0x94, 0xA3, 0xB8)
            }
        } else if dark {
            Color::from_rgb8(0x2B, 0x32, 0x42)
        } else {
            Color::from_rgb8(0xCB, 0xD5, 0xE1)
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: thumb_color,
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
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
            background: Some(Background::Color(if active {
                c
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                radius: 2.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn nav_button_style(
    dark: bool,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.07)
            } else {
                Color::WHITE
            }
        } else if hovered {
            if dark {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.04)
            } else {
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.65)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if active {
            if dark {
                Color::WHITE
            } else {
                Color::from_rgb8(0x0F, 0x17, 0x2A)
            }
        } else if dark {
            Color::from_rgb8(0xB4, 0xBC, 0xC8)
        } else {
            Color::from_rgb8(0x33, 0x41, 0x55)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active && !dark {
                    border_color(false)
                } else {
                    Color::TRANSPARENT
                },
                width: if active && !dark { 1.0 } else { 0.0 },
                radius: 6.0.into(),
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
            if hovered {
                if dark {
                    Color::from_rgb8(0x0D, 0xA6, 0x74)
                } else {
                    Color::from_rgb8(0x04, 0x78, 0x57)
                }
            } else {
                Color::from_rgb8(0x05, 0x96, 0x69)
            }
        } else if hovered {
            if dark {
                Color::from_rgb8(0x28, 0x2F, 0x3C)
            } else {
                Color::from_rgb8(0xF1, 0xF5, 0xF9)
            }
        } else if dark {
            Color::from_rgb8(0x1F, 0x24, 0x2F)
        } else {
            Color::WHITE
        };
        let fg = if active {
            Color::WHITE
        } else if dark {
            Color::from_rgb8(0xE5, 0xE7, 0xEB)
        } else {
            Color::from_rgb8(0x1E, 0x29, 0x3B)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active {
                    Color::TRANSPARENT
                } else if dark {
                    Color::from_rgb8(0x2E, 0x35, 0x44)
                } else {
                    Color::from_rgb8(0xCB, 0xD5, 0xE1)
                },
                width: if active { 0.0 } else { 1.0 },
                radius: 6.0.into(),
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
                Color::from_rgba8(0xEF, 0x44, 0x44, if dark { 0.22 } else { 0.14 })
            } else {
                Color::from_rgba8(0xEF, 0x44, 0x44, if dark { 0.12 } else { 0.07 })
            })),
            text_color: if dark {
                Color::from_rgb8(0xFC, 0xA5, 0xA5)
            } else {
                Color::from_rgb8(0xB9, 0x1C, 0x1C)
            },
            border: Border {
                color: Color::from_rgba8(0xEF, 0x44, 0x44, if dark { 0.30 } else { 0.28 }),
                width: 1.0,
                radius: 6.0.into(),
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
            accent_for_theme(dark)
        } else if dark {
            Color::from_rgb8(0x2B, 0x33, 0x42)
        } else {
            Color::from_rgb8(0x94, 0xA3, 0xB8)
        };
        let knob = if is_toggled && dark {
            Color::from_rgb8(0x05, 0x26, 0x1B)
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
                Color::from_rgb8(0x0F, 0x12, 0x18)
            } else {
                Color::WHITE
            }),
            border: Border {
                color: if focused {
                    accent_for_theme(dark)
                } else {
                    border_color(dark)
                },
                width: if focused { 1.5 } else { 1.0 },
                radius: 6.0.into(),
            },
            icon: muted_text(dark),
            placeholder: muted_text(dark),
            value: if dark {
                Color::from_rgb8(0xED, 0xF0, 0xF5)
            } else {
                Color::from_rgb8(0x0F, 0x17, 0x2A)
            },
            selection: Color::from_rgba8(0x10, 0xB9, 0x81, 0.25),
        }
    }
}

pub fn selectable_tile_style(
    dark: bool,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if hovered && !active {
            if dark {
                Color::from_rgb8(0x1B, 0x20, 0x2B)
            } else {
                Color::from_rgb8(0xF8, 0xFA, 0xFC)
            }
        } else {
            group_surface(dark)
        };
        let border_col = if active {
            accent_for_theme(dark)
        } else if hovered {
            if dark {
                Color::from_rgb8(0x3B, 0x45, 0x59)
            } else {
                Color::from_rgb8(0x94, 0xA3, 0xB8)
            }
        } else {
            border_color(dark)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if dark {
                Color::from_rgb8(0xED, 0xF0, 0xF5)
            } else {
                Color::from_rgb8(0x0F, 0x17, 0x2A)
            },
            border: Border {
                color: border_col,
                width: if active { 1.5 } else { 1.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn preview_stage_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x0E, 0x11, 0x18)
        } else {
            Color::from_rgb8(0xEC, 0xF0, 0xF5)
        })),
        border: Border {
            color: divider_color(dark),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn radio_ring_style(dark: bool, active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border: Border {
            color: if active {
                accent_for_theme(dark)
            } else if dark {
                Color::from_rgb8(0x47, 0x55, 0x69)
            } else {
                Color::from_rgb8(0x94, 0xA3, 0xB8)
            },
            width: 1.5,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn radio_fill_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(accent_for_theme(dark))),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn status_badge_style(dark: bool, active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        if active {
            container::Style {
                background: Some(Background::Color(Color::from_rgba8(
                    0x10,
                    0xB9,
                    0x81,
                    if dark { 0.16 } else { 0.12 },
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
        } else {
            container::Style {
                background: Some(Background::Color(if dark {
                    Color::from_rgb8(0x22, 0x27, 0x32)
                } else {
                    Color::from_rgb8(0xE8, 0xEC, 0xF2)
                })),
                text_color: Some(muted_text(dark)),
                border: Border {
                    radius: 5.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }
    }
}

pub fn active_badge_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    status_badge_style(dark, true)
}

pub fn preview_popup_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dark {
            Color::from_rgb8(0x16, 0x1B, 0x26)
        } else {
            Color::WHITE
        })),
        text_color: Some(if dark {
            Color::from_rgb8(0xED, 0xF0, 0xF5)
        } else {
            Color::from_rgb8(0x0F, 0x17, 0x2A)
        }),
        border: Border {
            color: if dark {
                Color::from_rgb8(0x2E, 0x36, 0x48)
            } else {
                Color::from_rgb8(0xCB, 0xD5, 0xE1)
            },
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn preview_chip_style(dark: bool, active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if active {
            accent_for_theme(dark)
        } else if dark {
            Color::from_rgb8(0x21, 0x28, 0x38)
        } else {
            Color::from_rgb8(0xE8, 0xED, 0xF4)
        })),
        text_color: Some(if active {
            if dark {
                Color::from_rgb8(0x05, 0x26, 0x1B)
            } else {
                Color::WHITE
            }
        } else if dark {
            Color::from_rgb8(0xCB, 0xD5, 0xE1)
        } else {
            Color::from_rgb8(0x33, 0x41, 0x55)
        }),
        border: Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn nav_svg(path_d: &str, color: Color) -> svg::Svg<'static> {
    sized_svg(path_d, color, 15.0)
}

pub fn sized_svg(path_d: &str, color: Color, px: f32) -> svg::Svg<'static> {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        to_hex(color),
        path_d
    );
    svg::Svg::new(svg::Handle::from_memory(data.into_bytes()))
        .width(px)
        .height(px)
}

fn to_hex(c: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.r * 255.0) as u8,
        (c.g * 255.0) as u8,
        (c.b * 255.0) as u8
    )
}
