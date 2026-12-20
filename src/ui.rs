use crate::Message;
use iced::alignment::Vertical;
use iced::widget::{Button, Checkbox, button, checkbox, container, row, rule, text};
use iced::{Border, Color, Element, Length};

pub type Item<'a> = iced_aw::menu::Item<'a, Message, iced::Theme, iced::Renderer>;
pub type Menu<'a> = iced_aw::menu::Menu<'a, Message, iced::Theme, iced::Renderer>;
pub type MenuBar<'a> = iced_aw::menu::MenuBar<'a, Message, iced::Theme, iced::Renderer>;

pub fn menu_bar_style(
    _theme: &iced::Theme,
    _status: iced_aw::style::Status,
) -> iced_aw::menu::Style {
    iced_aw::menu::Style {
        bar_background: Color::TRANSPARENT.into(),
        menu_background: Color::from_rgb(0.14, 0.14, 0.15).into(),
        menu_border: Border {
            color: Color::from_rgb(0.25, 0.25, 0.27),
            width: 1.0,
            radius: 6.0.into(),
        },
        path: Color::from_rgba(1.0, 1.0, 1.0, 0.10).into(),
        path_border: Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn error_banner(err: &str) -> Element<'_, Message> {
    let banner = container(
        row![
            text(err).size(13).color(Color::WHITE).width(Length::Fill),
            button(text("×").size(14).color(Color::WHITE))
                .padding([2, 6])
                .style(|_, status| {
                    let background = match status {
                        button::Status::Hovered => {
                            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.15).into())
                        }
                        button::Status::Pressed => {
                            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.25).into())
                        }
                        _ => None,
                    };
                    button::Style {
                        background,
                        ..button::Style::default()
                    }
                })
                .on_press(Message::DismissError),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .style(|_| container::Style::from(Color::from_rgba(0.65, 0.12, 0.12, 0.92)));

    container(banner)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Vertical::Bottom)
        .into()
}

pub fn menu(items: Vec<Item<'_>>) -> Menu<'_> {
    Menu::new(items).max_width(150.0).offset(4.0).spacing(4.0)
}

pub fn menu_header(label: &str) -> Button<'_, Message> {
    styled_menu_button(label, false)
        .width(Length::Shrink)
        .on_press(Message::Noop)
}

pub fn menu_item(label: &str) -> Button<'_, Message> {
    styled_menu_button(label, true).width(Length::Fill)
}

pub fn menu_preset(label: &str, is_active: bool) -> Button<'_, Message> {
    let indicator = if is_active { "✓" } else { "" };

    button(
        row![
            text(indicator).size(13).width(14),
            text(label).size(13).align_y(Vertical::Center),
        ]
        .align_y(Vertical::Center),
    )
    .padding([4, 8])
    .width(Length::Fill)
    .style(menu_button_style(true))
}

pub fn menu_checkbox(label: &str, is_checked: bool) -> Checkbox<'_, Message> {
    checkbox(is_checked)
        .label(label)
        .size(14)
        .text_size(13)
        .width(Length::Fill)
        .style(|theme, status| {
            let mut style = checkbox::primary(theme, status);
            style.text_color = match status {
                checkbox::Status::Disabled { .. } => Some(Color::from_rgba(1.0, 1.0, 1.0, 0.35)),
                _ => Some(Color::from_rgb(0.9, 0.9, 0.9)),
            };
            style
        })
}

pub fn menu_divider<'a>() -> Element<'a, Message> {
    container(rule::horizontal(1).style(|_| rule::Style {
        color: Color::from_rgb(0.25, 0.25, 0.27),
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }))
    .padding([2, 4])
    .into()
}

fn styled_menu_button(label: &str, dim_when_disabled: bool) -> Button<'_, Message> {
    button(text(label).size(13).align_y(Vertical::Center))
        .padding([4, 8])
        .style(menu_button_style(dim_when_disabled))
}

fn menu_button_style(
    dim_when_disabled: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let (background, text_color) = match status {
            button::Status::Hovered => (
                Some(Color::from_rgba(1.0, 1.0, 1.0, 0.12).into()),
                Color::WHITE,
            ),
            button::Status::Pressed => (
                Some(Color::from_rgba(1.0, 1.0, 1.0, 0.20).into()),
                Color::WHITE,
            ),
            button::Status::Disabled if dim_when_disabled => {
                (None, Color::from_rgba(1.0, 1.0, 1.0, 0.35))
            }
            _ => (None, Color::from_rgb(0.9, 0.9, 0.9)),
        };

        button::Style {
            background,
            text_color,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}
