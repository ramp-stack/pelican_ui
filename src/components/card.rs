use prism::Context;
use prism::drawable::{Color as CanvasColor, Component, text::Align};
use ptsd::display::Bin;
use ptsd::interactions;
use ptsd::layout::{Column, Offset, Padding, Size, Stack};

use crate::components::Rectangle;
use crate::components::avatar::{Avatar, AvatarContent, AvatarSize};
use crate::components::text::{Text, TextSize, TextStyle};
use crate::theme::{Color, Theme};

type CardContent = Bin<Column, (Avatar, Text, Text, Bin<Stack, Rectangle>, Text)>;
type CardBody = Bin<Stack, (Rectangle, CardContent)>;

#[derive(Debug, Clone, Component)]
pub struct Card(Stack, interactions::Button);

impl Card {
    pub fn new(
        theme: &Theme, avatar: AvatarContent, title: &str, subtitle: &str, description: &str,
        mut on_click: impl FnMut(&mut Context, &Theme) + Clone + 'static,
    ) -> Card {
        let CanvasColor(r, g, b, _) = theme.colors().get(ptsd::Outline::Secondary).into();
        let outline = Color::from_canvas(CanvasColor(r, g, b, 102));
        let body = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::custom(|sizes| sizes[1]),
                Padding::default(),
            ),
            (
                Rectangle::new(Color::transparent(), 16.0, Some((1.0, outline))),
                Bin(
                    Column::new(16.0, Offset::Center, Size::Fill, Padding(16.0, 24.0, 16.0, 24.0), None),
                    (
                        Avatar::new(theme, avatar, None, AvatarSize::Lg, None),
                        Text::new(theme, title, TextSize::H4, TextStyle::Heading, Align::Center, None),
                        Text::new(theme, subtitle, TextSize::Sm, TextStyle::Secondary, Align::Center, None),
                        Bin(
                            Stack::new(
                                Offset::Center, Offset::Center, Size::Fill, Size::Static(1.0),
                                Padding::default(),
                            ),
                            Rectangle::new(outline, 0.0, None),
                        ),
                        Text::new(theme, description, TextSize::Sm, TextStyle::Primary, Align::Center, None),
                    ),
                ),
            ),
        );
        let theme = theme.clone();
        let callback = Box::new(move |ctx: &mut Context| (on_click)(ctx, &theme));
        let button = interactions::Button::new(
            body, None::<CardBody>, None::<CardBody>, None::<CardBody>, None::<CardBody>,
            callback, false,
        );
        Card(Stack::default(), button)
    }
}
