use prism::drawable::{Component, text::Align};
use ptsd::layout::{Column, Stack, Size, Offset, Padding};
use ptsd::display::Bin;
use prism::Context;
use ptsd::interactions;

use crate::theme::Theme;
use crate::components::text::{TextSize, TextStyle, Text};
use crate::components::{Rectangle, Circle};

#[derive(Debug, Component, Clone)]
pub struct Toggle(Column, Text, pub interactions::Toggle);
impl Toggle {
    pub fn new(theme: &Theme, label: &str, is_selected: bool, mut on_click: impl FnMut(&mut Context, &Theme, bool) + Send + Sync + 'static) -> Self {
        let label = Text::new(theme, label, TextSize::H5, TextStyle::Heading, Align::Left, None);

        let on = _Toggle::new(theme, true);
        let off = _Toggle::new(theme, false);

        let theme = theme.clone();
        let callback =
            Box::new(move |ctx: &mut Context, is_on: bool| (on_click)(ctx, &theme, is_on));
        Toggle(
            Column::start(16.0), label, interactions::Toggle::new(on, off, is_selected, callback),
        )
    }

    pub fn default(theme: &Theme) -> Self {
        let label: &str = "Toggle";

        let on_click = |_: &mut Context, _: &Theme, is_on: bool| println!("Toggle is now {is_on}");
        let label = Text::new(theme, label, TextSize::H5, TextStyle::Heading, Align::Left, None);

        let on = _Toggle::new(theme, true);
        let off = _Toggle::new(theme, false);

        let theme = theme.clone();
        let callback =
            Box::new(move |ctx: &mut Context, is_on: bool| (on_click)(ctx, &theme, is_on));
        Toggle(
            Column::start(16.0), label, interactions::Toggle::new(on, off, true, callback),
        )
    }
}

#[derive(Debug, Component, Clone)]
struct _Toggle(Stack, Rectangle, Bin<Stack, Circle>);
impl _Toggle {
    pub fn new(theme: &Theme, is_selected: bool) -> Self {
        let height = 32.0;
        let offset = if is_selected { Offset::End } else { Offset::Start };
        let colors = theme.colors();

        let (hc, bc) = match is_selected {
            true => (colors.get(ptsd::Text::Heading), colors.get(ptsd::Brand)),
            false => (colors.get(ptsd::Background::Primary), colors.get(ptsd::Text::Secondary)),
        };

        let background = Rectangle::new(bc, height / 2.0, None);
        let handle = Stack::new(
            Offset::default(), Offset::default(), Size::default(), Size::default(),
            Padding::new(4.0),
        );
        let handle = Bin(handle, Circle::new(height * 0.75, hc, false));
        let layout = Stack::new(
            offset, Offset::Center, Size::Static(height * 2.0), Size::Static(height),
            Padding::default(),
        );

        _Toggle(layout, background, handle)
    }
}
