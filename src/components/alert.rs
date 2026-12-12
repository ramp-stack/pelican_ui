use prism::drawable::Component;
use ptsd::display::Bin;
use ptsd::layout::{Column, Row, Offset, Size, Padding};
use prism::drawable::text::Align;
use ptsd::theme::TextSize;

use crate::components::text::{Text, TextStyle};
use crate::components::button::{ActionData, QuickActions};
use crate::components::Icon;
use crate::theme::{Theme, Icons, Color};

#[derive(Debug, Component, Clone)]
pub struct Alert(Column, Bin<Row, (Icon, Text)>, Option<QuickActions>);
impl Alert {
    pub fn new(theme: &Theme, message: &str, action: Option<ActionData>) -> Self {
        let icon: Icons = Icons::Warning;
        let color: Color = theme.colors().get(ptsd::Status::Warning);
        let message =
            Text::new(theme, message, TextSize::Md, TextStyle::Primary, Align::Left, None).fit();
        let icon = Icon::new(theme, icon, Some(color), 24.0);
        Alert(
            Column::new(0.0, Offset::Center, Size::Fit, Padding::default(), None),
            Bin(Row::new(4.0, Offset::Center, Size::Fit, Padding::new(12.0)), (icon, message)),
            action.map(|action| QuickActions::new(theme, Offset::Center, vec![action])),
        )
    }

    pub fn danger(theme: &Theme, message: &str, action: Option<ActionData>) -> Self {
        let icon: Icons = Icons::Block;
        let color: Color = theme.colors().get(ptsd::Status::Danger);
        let message =
            Text::new(theme, message, TextSize::Md, TextStyle::Primary, Align::Left, None).fit();
        let icon = Icon::new(theme, icon, Some(color), 24.0);
        Alert(
            Column::new(0.0, Offset::Center, Size::Fit, Padding::default(), None),
            Bin(Row::new(4.0, Offset::Center, Size::Fit, Padding::new(12.0)), (icon, message)),
            action.map(|action| QuickActions::new(theme, Offset::Center, vec![action])),
        )
    }

}
