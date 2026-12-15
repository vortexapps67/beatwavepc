//! Reusable UI Components

use iced::widget::{button, column, container, image, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Theme};
use crate::theme::*;

/// Track row component
pub fn track_row<'a, Message: 'a + Clone>(
    title: &'a str,
    artist: &str,
    album: &str,
    duration: &'a str,
    active: bool,
    liked: bool,
    on_press: Message,
    on_like: Message,
) -> Element<'a, Message> {
    row![
        button(
            row![
                column![
                    text(title).size(14),
                    text(format!("{} • {}", artist, album))
                        .size(12)
                        .color(TEXT_MUTED),
                ]
                .width(Length::Fill),
                text(duration)
                    .size(13)
                    .color(TEXT_MUTED),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(track_row_style(active))
        .on_press(on_press),
        button(text(if liked { "♥" } else { "♡" }).size(15).color(if liked { ACCENT } else { TEXT_MUTED }))
            .padding([10, 12])
            .on_press(on_like),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// Navigation button
pub fn nav_button<'a, Message: 'a + Clone>(
    label: &'static str,
    active: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(label).size(15))
        .width(Length::Fill)
        .padding([10, 14])
        .style(nav_button_style(active))
        .on_press(on_press)
        .into()
}

/// Accent button
pub fn accent_button<'a, Message: 'a + Clone>(
    label: &'a str,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(label).size(14))
        .padding([10, 16])
        .style(accent_button_style)
        .on_press(on_press)
        .into()
}

/// Card container
pub fn card<'a, Message: 'a + Clone>(
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    container(content)
        .padding(18)
        .width(Length::Fill)
        .style(card_style)
        .into()
}

/// Sidebar container
pub fn sidebar<'a, Message: 'a + Clone>(
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    container(content)
        .width(215)
        .height(Length::Fill)
        .padding(16)
        .style(sidebar_style)
        .into()
}

/// Player bar container
pub fn player_bar<'a, Message: 'a + Clone>(
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding([12, 20])
        .style(player_bar_style)
        .into()
}

/// Search input
pub fn search_input<'a, Message: 'a + Clone>(
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Message,
) -> Element<'a, Message> {
    text_input(placeholder, value)
        .on_input(on_input)
        .on_submit(on_submit)
        .padding(10)
        .width(Length::Fill)
        .into()
}

/// Scrollable container
pub fn scrollable_container<'a, Message: 'a + Clone>(
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    scrollable(content).height(Length::Fill).into()
}

/// Section header
pub fn section_header<'a, Message: 'a + Clone>(
    label: &'a str,
) -> Element<'a, Message> {
    text(label).size(16).color(ACCENT).into()
}

/// Empty state
pub fn empty_state<'a, Message: 'a + Clone>(
    message: &'a str,
) -> Element<'a, Message> {
    container(text(message).size(14).color(TEXT_MUTED))
        .padding(18)
        .style(card_style)
        .into()
}

/// Loading state
pub fn loading_state<'a, Message: 'a + Clone>(
    message: &'a str,
) -> Element<'a, Message> {
    container(text(message).size(14).color(TEXT_MUTED))
        .padding(18)
        .style(card_style)
        .into()
}