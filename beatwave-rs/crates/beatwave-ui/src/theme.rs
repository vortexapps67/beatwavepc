//! BeatWave PC Theme

use iced::widget::{button, container, slider};
use iced::{Border, Color, Theme};

/// Base colors
pub const BG_BASE: Color = Color::from_rgb(0.055, 0.058, 0.075);
pub const BG_SIDEBAR: Color = Color::from_rgb(0.075, 0.08, 0.105);
pub const BG_SURFACE: Color = Color::from_rgb(0.105, 0.112, 0.145);
pub const BG_SURFACE_HOVER: Color = Color::from_rgb(0.145, 0.155, 0.20);
pub const BG_PLAYER: Color = Color::from_rgb(0.07, 0.074, 0.098);
pub const ACCENT: Color = Color::from_rgb(0.42, 0.56, 1.0);
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.94, 0.95, 0.98);
pub const TEXT_MUTED: Color = Color::from_rgb(0.58, 0.61, 0.70);
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.16, 0.17, 0.22);

/// Custom theme
pub fn beatwave_theme() -> Theme {
    Theme::custom(
        "BeatWave".to_string(),
        iced::theme::Palette {
            background: BG_BASE,
            text: TEXT_PRIMARY,
            primary: ACCENT,
            success: Color::from_rgb(0.2, 0.8, 0.4),
            danger: Color::from_rgb(0.9, 0.3, 0.3),
            // ... other palette colors
        },
    )
}

/// Container styles
pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SIDEBAR.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn player_bar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_PLAYER.into()),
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
        background: Some(BG_SURFACE.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

/// Button styles
pub fn nav_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            ACCENT.scale_alpha(0.18)
        } else if matches!(status, button::Status::Hovered) {
            BG_SURFACE_HOVER
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if active { ACCENT } else { TEXT_PRIMARY },
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn track_row_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            ACCENT.scale_alpha(0.15)
        } else if matches!(status, button::Status::Hovered) {
            BG_SURFACE_HOVER
        } else {
            BG_SURFACE.scale_alpha(0.45)
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if active { ACCENT } else { TEXT_PRIMARY },
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn accent_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb(0.50, 0.63, 1.0),
        button::Status::Pressed => Color::from_rgb(0.35, 0.48, 0.92),
        _ => ACCENT,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: Color::WHITE,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Slider style
pub fn slider_style(_theme: &Theme, _status: slider::Status) -> slider::Style {
    slider::Style {
        rail: slider::Rail {
            backgrounds: (ACCENT.into(), BG_SURFACE.into()),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            width: 6.0,
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 8.0 },
            background: ACCENT.into(),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}