use prism::events::{KeyboardState, KeyboardEvent, Key, Modifiers};
use ptsd::layout::{Stack, Column, Row, Offset, Size, Padding};
use ptsd::display::Bin;
use prism::drawable::{Drawable, Component};
use prism::drawable::text::Align;
use prism::Context;
use ptsd::interactions;

use crate::theme::{self, Theme, Icons};
use crate::components::Icon;
use crate::components::text::{Text, TextStyle};
use crate::components::button::{ButtonWidth, ButtonSize, Button};

#[derive(Debug, Component, Clone)]
pub struct Keypad(Column, Vec<GhostButtonRow>);
impl Keypad {
    pub fn new(theme: &Theme) -> Self {
        Keypad(
            Column::center(0.0),
            vec![
                GhostButtonRow::new(
                    theme,
                    Padding(0.0, 0.0, 0.0, 8.0),
                    vec![
                        (Some('1'), None, Key::Character("1".into())),
                        (Some('2'), None, Key::Character("2".into())),
                        (Some('3'), None, Key::Character("3".into())),
                    ],
                ),
                GhostButtonRow::new(
                    theme,
                    Padding(0.0, 8.0, 0.0, 8.0),
                    vec![
                        (Some('4'), None, Key::Character("4".into())),
                        (Some('5'), None, Key::Character("5".into())),
                        (Some('6'), None, Key::Character("6".into())),
                    ],
                ),
                GhostButtonRow::new(
                    theme,
                    Padding(0.0, 8.0, 0.0, 8.0),
                    vec![
                        (Some('7'), None, Key::Character("7".into())),
                        (Some('8'), None, Key::Character("8".into())),
                        (Some('9'), None, Key::Character("9".into())),
                    ],
                ),
                GhostButtonRow::new(
                    theme,
                    Padding(0.0, 8.0, 0.0, 0.0),
                    vec![
                        (Some('.'), None, Key::Character(".".into())),
                        (Some('0'), None, Key::Character("0".into())),
                        (None, Some(Icons::Back), Key::Delete),
                    ],
                ),
            ],
        )
    }
}

#[derive(Debug, Component, Clone)]
pub struct GhostButtonRow(Row, Vec<GhostButton>);
impl GhostButtonRow {
    pub fn new(theme: &Theme, padding: Padding, data: Vec<(Option<char>, Option<Icons>, Key)>) -> Self {
        GhostButtonRow(
            Row::center(16.0),
            data.into_iter()
                .map(|(c, i, key)| {
                    let label = c.map(|character| character.to_string());
                    GhostButton::new(
                        theme,
                        label.as_deref(),
                        i,
                        padding,
                        move |ctx: &mut Context, _: &Theme| {
                            ctx.emit(KeyboardEvent {
                                state: KeyboardState::Pressed,
                                key: key.clone(),
                                modifiers: Modifiers::default(),
                            });
                        },
                    )
                })
                .collect::<Vec<GhostButton>>(),
        )
    }
}

#[derive(Debug, Component, Clone)]
struct GhostButton(Stack, interactions::Button);
impl GhostButton {
    pub fn new(
        theme: &Theme, label: Option<&str>, icon: Option<Icons>, padding: Padding,
        mut on_click: impl FnMut(&mut Context, &Theme) + Clone + 'static,
    ) -> Self {
        let colors = theme::ButtonColorSet::new(theme.colors(), theme::Variant::Ghost);
        let default = {
            let font_size = ButtonSize::Large.font();
            let icon_size = ButtonSize::Large.icon();
            let mut drawables: Vec<Box<dyn Drawable>> = Vec::new();
            if let Some(label) = label {
                drawables.push(Box::new(
                    Text::new(
                        theme, label, font_size, TextStyle::Label(colors.default.label),
                        Align::Left, None,
                    )
                    .fit(),
                ));
            }
            if let Some(icon) = icon {
                drawables.push(Box::new(Icon::new(
                    theme, icon, Some(colors.default.label), icon_size,
                )));
            }
            Button::new(
                drawables, ButtonSize::Large, ButtonWidth::Fill, Offset::Center,
                colors.default.background, colors.default.outline,
            )
        };

        let default =
            Bin(Stack::new(Offset::Center, Offset::Center, Size::Fit, Size::Fit, padding), default);
        let theme = theme.clone();
        let callback = Box::new(move |ctx: &mut Context| (on_click)(ctx, &theme));
        GhostButton(
            Stack::default(),
            interactions::Button::new(
                default, None::<Bin<Stack, Button>>, None::<Bin<Stack, Button>>,
                None::<Bin<Stack, Button>>, None::<Bin<Stack, Button>>, callback, false,
            ),
        )
    }
}
