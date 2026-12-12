use iced::widget::{button, container};
use iced::{Border, Color, Theme};

pub const BG_BASE: Color = Color::from_rgb(0.055, 0.058, 0.075);
pub const BG_SIDEBAR: Color = Color::from_rgb(0.075, 0.08, 0.105);
pub const BG_SURFACE: Color = Color::from_rgb(0.105, 0.112, 0.145);
pub const BG_SURFACE_HOVER: Color = Color::from_rgb(0.145, 0.155, 0.20);
pub const BG_PLAYER: Color = Color::from_rgb(0.07, 0.074, 0.098);
pub const ACCENT: Color = Color::from_rgb(0.42, 0.56, 1.0);
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.94, 0.95, 0.98);
pub const TEXT_MUTED: Color = Color::from_rgb(0.58, 0.61, 0.70);
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.16, 0.17, 0.22);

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
