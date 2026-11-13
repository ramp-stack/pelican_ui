use prism::drawable::Component;
use ptsd::layout::{Row, Offset, Size, Padding};
use prism::drawable::text::Align;
use ptsd::theme::TextSize;

use crate::components::text::{Text, TextStyle};
use crate::components::Icon;
use crate::theme::{Theme, Icons, Color};

#[derive(Debug, Component, Clone)]
pub struct Alert(Row, Icon, Text);
impl Alert {
    pub fn new(theme: &Theme, message: &str) -> Self {
        let icon: Icons = Icons::Warning;
        let color: Color = theme.colors().get(ptsd::Status::Warning);
        let message =
            Text::new(theme, message, TextSize::Md, TextStyle::Primary, Align::Left, None).fit();
        let icon = Icon::new(theme, icon, Some(color), 24.0);
        Alert(Row::new(4.0, Offset::Center, Size::Fit, Padding::new(12.0)), icon, message)
    }

    pub fn danger(theme: &Theme, message: &str) -> Self {
        let icon: Icons = Icons::Block;
        let color: Color = theme.colors().get(ptsd::Status::Danger);
        let message =
            Text::new(theme, message, TextSize::Md, TextStyle::Primary, Align::Left, None).fit();
        let icon = Icon::new(theme, icon, Some(color), 24.0);
        Alert(Row::new(4.0, Offset::Center, Size::Fit, Padding::new(12.0)), icon, message)
    }

    pub fn default(theme: &Theme) -> Self {
        let message: &str = "Careful, there's a lot you can do.";

        let icon: Icons = Icons::Warning;
        let color: Color = theme.colors().get(ptsd::Status::Warning);
        let message =
            Text::new(theme, message, TextSize::Md, TextStyle::Primary, Align::Left, None).fit();
        let icon = Icon::new(theme, icon, Some(color), 24.0);
        Alert(Row::new(4.0, Offset::Center, Size::Fit, Padding::new(12.0)), icon, message)
    }
}
