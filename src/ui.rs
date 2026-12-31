use crate::recents::RecentStore;
use crate::{EmulationState, Message, QuirksMessage};
use chip8_core::Quirks;
use iced::alignment::Vertical;
use iced::widget::{button, checkbox, container, row, rule, text, Button, Checkbox, Radio, radio};
use iced::{Border, Color, Element, Length};
use iced_aw::menu::DrawPath;

type Item<'a> = iced_aw::menu::Item<'a, Message, iced::Theme, iced::Renderer>;
type Menu<'a> = iced_aw::menu::Menu<'a, Message, iced::Theme, iced::Renderer>;
type MenuBar<'a> = iced_aw::menu::MenuBar<'a, Message, iced::Theme, iced::Renderer>;

const SPEED_PRESETS: &[(&str, u32)] = &[
    ("300 Hz", 300),
    ("480 Hz (Default)", 480),
    ("720 Hz", 720),
    ("1200 Hz", 1200),
    ("1800 Hz", 1800),
    ("6000 Hz (XO-CHIP)", 6000),
];

pub fn menu_bar<'a>(
    recents: &'a RecentStore,
    state: &'a EmulationState,
    clock_speed: u32,
    staged_quirks: Quirks,
    active_quirks: Quirks,
) -> Element<'a, Message> {
    let menu_bar = MenuBar::new(vec![
        file_menu(recents),
        emulation_menu(state, clock_speed),
        quirks_menu(staged_quirks, active_quirks),
    ])
    .close_on_item_click(true)
    .close_on_background_click(true)
    .draw_path(DrawPath::Backdrop)
    .width(Length::Fill)
    .style(menu_bar_style);

    let top_bar = container(menu_bar)
        .width(Length::Fill)
        .padding([2, 4])
        .style(|_| container::Style::from(Color::from_rgb(0.11, 0.11, 0.12)));

    top_bar.into()
}

fn file_menu(recents: &RecentStore) -> Item<'_> {
    Item::with_menu(
        menu_header("File"),
        menu(vec![
            Item::new(menu_item("Open").on_press(Message::OpenFilePicker)),
            recent_menu(recents),
            Item::new(menu_divider()),
            Item::new(menu_item("Exit").on_press(Message::Exit)),
        ]),
    )
}

fn emulation_menu(state: &EmulationState, clock_speed: u32) -> Item<'_> {
    let is_active = state.is_active();
    let is_paused = state.is_paused();

    Item::with_menu(
        menu_header("Emulation"),
        menu(vec![
            Item::new(
                menu_checkbox("Pause", is_paused)
                    .on_toggle_maybe(is_active.then_some(Message::TogglePause)),
            ),
            Item::new(
                menu_item("Frame Advance")
                    .on_press_maybe(is_active.then_some(Message::FrameAdvance)),
            ),
            Item::new(menu_item("Reset").on_press_maybe(is_active.then_some(Message::Reset))),
            Item::new(menu_item("Stop").on_press_maybe(is_active.then_some(Message::Stop))),
            Item::new(menu_divider()),
            speed_menu(clock_speed),
        ]),
    )
}


fn quirks_menu(staged_quirks: Quirks, active_quirks: Quirks) -> Item<'static> {
    Item::with_menu(
        menu_header("Quirks"),
        menu(vec![
            Item::new(
                menu_preset("CHIP-8", staged_quirks == Quirks::CHIP8).on_press_maybe(
                    (staged_quirks != Quirks::CHIP8)
                        .then_some(Message::Quirks(QuirksMessage::SetPreset(Quirks::CHIP8))),
                ),
            ),
            Item::new(
                menu_preset("SUPER-CHIP", staged_quirks == Quirks::SCHIP).on_press_maybe(
                    (staged_quirks != Quirks::SCHIP)
                        .then_some(Message::Quirks(QuirksMessage::SetPreset(Quirks::SCHIP))),
                ),
            ),
            Item::new(
                menu_preset("XO-CHIP", staged_quirks == Quirks::XO_CHIP).on_press_maybe(
                    (staged_quirks != Quirks::XO_CHIP)
                        .then_some(Message::Quirks(QuirksMessage::SetPreset(Quirks::XO_CHIP))),
                ),
            ),
            Item::new(menu_divider()),
            Item::new(
                menu_checkbox("VF Reset", staged_quirks.vf_reset)
                    .on_toggle(|b| Message::Quirks(QuirksMessage::ToggleVfReset(b))),
            ),
            Item::new(
                menu_checkbox("Memory", staged_quirks.memory)
                    .on_toggle(|b| Message::Quirks(QuirksMessage::ToggleMemory(b))),
            ),
            Item::new(
                menu_checkbox("Clip", staged_quirks.clip)
                    .on_toggle(|b| Message::Quirks(QuirksMessage::ToggleClip(b))),
            ),
            Item::new(
                menu_checkbox("Shift", staged_quirks.shift)
                    .on_toggle(|b| Message::Quirks(QuirksMessage::ToggleShift(b))),
            ),
            Item::new(
                menu_checkbox("Jump", staged_quirks.jump)
                    .on_toggle(|b| Message::Quirks(QuirksMessage::ToggleJump(b))),
            ),
            Item::new(
                menu_checkbox("Release", staged_quirks.release)
                    .on_toggle(|b| Message::Quirks(QuirksMessage::ToggleRelease(b))),
            ),
            Item::new(menu_divider()),
            Item::new(
                menu_item("Discard Changes").on_press_maybe(
                    (staged_quirks != active_quirks)
                        .then_some(Message::Quirks(QuirksMessage::Discard)),
                ),
            ),
            Item::new(
                menu_item("Apply Changes").on_press_maybe(
                    (staged_quirks != active_quirks)
                        .then_some(Message::Quirks(QuirksMessage::Apply)),
                ),
            ),
        ]),
    )
}

fn recent_menu(recents: &RecentStore) -> Item<'_> {
    let items: Vec<Item<'_>> = if recents.items.is_empty() {
        vec![Item::new(menu_item("No Recent Programs"))]
    } else {
        let mut list: Vec<Item<'_>> = recents
            .items
            .iter()
            .map(|entry| {
                let row_item = row![
                    menu_item(&entry.title).on_press(Message::LoadRecent(entry.path.clone())),
                    button(text("×").size(12))
                        .padding([4, 6])
                        .style(menu_button_style(true))
                        .on_press(Message::RemoveRecent(entry.path.clone())),
                ]
                    .spacing(4)
                    .align_y(Vertical::Center);

                Item::new(row_item)
            })
            .collect();

        list.push(Item::new(menu_divider()));
        list.push(Item::new(
            menu_item("Clear").on_press(Message::ClearRecents),
        ));
        list
    };

    Item::with_menu(
        menu_submenu("Open Recent"),
        Menu::new(items).max_width(240.0).offset(4.0).spacing(4.0),
    )
}

fn speed_menu(clock_speed: u32) -> Item<'static> {
    let items = SPEED_PRESETS
        .iter()
        .map(|&(label, hz)| Item::new(menu_radio(label, hz, Some(clock_speed))))
        .collect();

    Item::with_menu(
        menu_submenu("Speed"),
        Menu::new(items).max_width(185.0).offset(4.0).spacing(4.0),
    )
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

fn menu(items: Vec<Item<'_>>) -> Menu<'_> {
    Menu::new(items).max_width(150.0).offset(4.0).spacing(4.0)
}

fn menu_header(label: &str) -> Button<'_, Message> {
    styled_menu_button(label, false)
        .width(Length::Shrink)
        .on_press(Message::Noop)
}

fn menu_item(label: &str) -> Button<'_, Message> {
    styled_menu_button(label, true).width(Length::Fill)
}

fn menu_submenu(label: &str) -> Button<'_, Message> {
    button(
        row![text(label).size(13).width(Length::Fill), text("›").size(13),]
            .align_y(Vertical::Center),
    )
    .padding([4, 8])
    .width(Length::Fill)
    .style(menu_button_style(false))
    .on_press(Message::Noop)
}

fn menu_preset(label: &str, is_active: bool) -> Button<'_, Message> {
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

fn menu_checkbox(label: &str, is_checked: bool) -> Checkbox<'_, Message> {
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

fn menu_radio(label: &str, value: u32, selected: Option<u32>) -> Radio<'_, Message> {
    radio(label, value, selected, Message::SetClockSpeed)
        .size(14)
        .text_size(13)
        .width(Length::Fill)
        .style(|theme, status| {
            let mut style = radio::default(theme, status);
            style.text_color = Some(Color::from_rgb(0.9, 0.9, 0.9));
            style
        })
}

fn menu_divider<'a>() -> Element<'a, Message> {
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

fn menu_bar_style(_theme: &iced::Theme, _status: iced_aw::style::Status) -> iced_aw::menu::Style {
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
