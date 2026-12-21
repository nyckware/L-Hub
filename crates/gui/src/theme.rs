use iced::gradient;
use iced::overlay::menu;
use iced::widget::{button, container, pick_list, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Gradient, Radians, Shadow, Theme, Vector};

pub const BG_BASE: Color = Color::from_rgb(0.043, 0.051, 0.071); // #0b0d12
pub const BG_SURFACE: Color = Color::from_rgb(0.063, 0.078, 0.114); // #10141d
pub const BG_CARD: Color = Color::from_rgb(0.082, 0.102, 0.149); // #151a26
pub const BG_CARD_HOVER: Color = Color::from_rgb(0.105, 0.133, 0.192);
pub const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.07);
pub const ACCENT_CYAN: Color = Color::from_rgb(0.133, 0.827, 0.933); // #22d3ee
pub const ACCENT_CYAN_DIM: Color = Color::from_rgba(0.133, 0.827, 0.933, 0.16);
pub const ACCENT_RED: Color = Color::from_rgb(0.957, 0.247, 0.369); // #f43f5e
pub const ACCENT_GREEN: Color = Color::from_rgb(0.204, 0.827, 0.600); // #34d399
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.953, 0.961, 0.976);
pub const TEXT_MUTED: Color = Color::from_rgb(0.580, 0.639, 0.722);

pub fn app_bg(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_4))
        .add_stop(0.0, Color::from_rgb(0.035, 0.043, 0.064))
        .add_stop(0.55, BG_BASE)
        .add_stop(1.0, Color::from_rgb(0.052, 0.064, 0.095));
    container::Style {
        background: Some(Background::Gradient(Gradient::Linear(grad))),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn topbar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(ACCENT_CYAN_DIM)),
        border: Border {
            color: Color::from_rgba(0.133, 0.827, 0.933, 0.35),
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(ACCENT_CYAN),
        ..Default::default()
    }
}

pub fn toast_ok_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.055, 0.145, 0.125, 0.96))),
        border: Border {
            color: Color::from_rgba(0.204, 0.827, 0.600, 0.55),
            width: 1.2,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn modal_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.02, 0.03, 0.05, 0.72))),
        ..Default::default()
    }
}

pub fn modal_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: Color::from_rgba(0.133, 0.827, 0.933, 0.35),
            width: 1.2,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 36.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn device_card_btn(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let grad = if hovered {
        gradient::Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, Color::from_rgb(0.118, 0.150, 0.215))
            .add_stop(1.0, BG_CARD)
    } else {
        gradient::Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, Color::from_rgb(0.092, 0.114, 0.165))
            .add_stop(1.0, Color::from_rgb(0.072, 0.090, 0.132))
    };
    button::Style {
        background: Some(Background::Gradient(Gradient::Linear(grad))),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: if hovered {
                Color::from_rgba(0.133, 0.827, 0.933, 0.65)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
            },
            width: if hovered { 1.5 } else { 1.0 },
            radius: 20.0.into(),
        },
        shadow: Shadow {
            color: if hovered {
                Color::from_rgba(0.133, 0.827, 0.933, 0.20)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.35)
            },
            offset: Vector::new(0.0, if hovered { 10.0 } else { 4.0 }),
            blur_radius: if hovered { 24.0 } else { 12.0 },
        },
    }
}

pub fn device_card_offline_btn(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(Color::from_rgba(0.055, 0.068, 0.098, 0.72))),
        text_color: TEXT_MUTED,
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.045),
            width: 1.0,
            radius: 20.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn offline_pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.58, 0.64, 0.72, 0.14))),
        border: Border {
            color: Color::from_rgba(0.58, 0.64, 0.72, 0.30),
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(TEXT_MUTED),
        ..Default::default()
    }
}

pub fn primary_btn(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb(0.30, 0.88, 0.96),
        button::Status::Pressed => Color::from_rgb(0.08, 0.72, 0.84),
        button::Status::Disabled => Color::from_rgba(0.133, 0.827, 0.933, 0.35),
        _ => ACCENT_CYAN,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb(0.04, 0.06, 0.09),
        border: Border {
            radius: 12.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn secondary_btn(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if hovered {
            BG_CARD_HOVER
        } else {
            BG_CARD
        })),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: if hovered {
                Color::from_rgba(0.133, 0.827, 0.933, 0.35)
            } else {
                BORDER_SUBTLE
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn win_ctrl_btn(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.10)
        } else {
            Color::TRANSPARENT
        })),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn win_close_btn(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if hovered {
            Color::from_rgba(0.957, 0.247, 0.369, 0.85)
        } else {
            Color::TRANSPARENT
        })),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn nav_btn(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if active {
                ACCENT_CYAN_DIM
            } else if hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.05)
            } else {
                Color::TRANSPARENT
            })),
            text_color: if active { ACCENT_CYAN } else { TEXT_MUTED },
            border: Border {
                color: if active {
                    Color::from_rgba(0.133, 0.827, 0.933, 0.40)
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_toggle_btn(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if active {
                Color::from_rgba(0.957, 0.247, 0.369, 0.22)
            } else if hovered {
                BG_CARD_HOVER
            } else {
                BG_CARD
            })),
            text_color: if active { ACCENT_RED } else { TEXT_PRIMARY },
            border: Border {
                color: if active {
                    Color::from_rgba(0.957, 0.247, 0.369, 0.5)
                } else {
                    BORDER_SUBTLE
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn swatch_btn(color: Color, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, _status| button::Style {
        background: Some(Background::Color(color)),
        text_color: Color::TRANSPARENT,
        border: Border {
            color: if selected {
                Color::WHITE
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.2)
            },
            width: if selected { 2.5 } else { 1.0 },
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn hub_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let active = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(ACCENT_CYAN),
                Background::Color(Color::from_rgb(0.15, 0.18, 0.25)),
            ),
            width: 5.0,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: if active { 8.5 } else { 7.0 },
            },
            background: Background::Color(ACCENT_CYAN),
            border_width: 2.0,
            border_color: BG_BASE,
        },
    }
}

pub fn hub_pick_list(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let active = matches!(
        status,
        pick_list::Status::Hovered | pick_list::Status::Opened
    );
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_MUTED,
        handle_color: if active { ACCENT_CYAN } else { TEXT_MUTED },
        background: Background::Color(if active { BG_CARD_HOVER } else { BG_SURFACE }),
        border: Border {
            color: if active {
                Color::from_rgba(0.133, 0.827, 0.933, 0.50)
            } else {
                BORDER_SUBTLE
            },
            width: 1.0,
            radius: 10.0.into(),
        },
    }
}

pub fn hub_pick_list_menu(_theme: &Theme) -> menu::Style {
    menu::Style {
        text_color: TEXT_PRIMARY,
        background: Background::Color(BG_SURFACE),
        border: Border {
            color: Color::from_rgba(0.133, 0.827, 0.933, 0.35),
            width: 1.0,
            radius: 10.0.into(),
        },
        selected_text_color: ACCENT_CYAN,
        selected_background: Background::Color(ACCENT_CYAN_DIM),
    }
}

pub fn hub_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let (toggled, hovered) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true),
        toggler::Status::Disabled => (false, false),
    };
    toggler::Style {
        background: if toggled {
            if hovered {
                Color::from_rgb(0.24, 0.87, 0.96)
            } else {
                ACCENT_CYAN
            }
        } else if hovered {
            Color::from_rgb(0.20, 0.24, 0.34)
        } else {
            Color::from_rgb(0.14, 0.17, 0.24)
        },
        background_border_width: 1.0,
        background_border_color: if toggled {
            Color::from_rgba(0.133, 0.827, 0.933, 0.65)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
        },
        foreground: if toggled {
            Color::from_rgb(0.04, 0.06, 0.09)
        } else {
            TEXT_PRIMARY
        },
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

pub fn hub_scrollable(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let active_bar = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        }
    );
    let scroller_color = if active_bar {
        Color::from_rgba(0.133, 0.827, 0.933, 0.72)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                radius: 999.0.into(),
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

pub fn hub_text_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused);
    let hovered = matches!(status, text_input::Status::Hovered);
    text_input::Style {
        background: Background::Color(BG_SURFACE),
        border: Border {
            color: if focused {
                ACCENT_CYAN
            } else if hovered {
                Color::from_rgba(0.133, 0.827, 0.933, 0.45)
            } else {
                BORDER_SUBTLE
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: ACCENT_CYAN_DIM,
    }
}
