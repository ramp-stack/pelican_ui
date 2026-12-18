use prism::{Context, drawable::{Component, text::Align}};
use prism::events::{Timer, OnChange, on_change};
use ptsd::{
    display::Bin,
    layout::{Column, Row, Stack, Offset, Size, Padding},
    number::Watch,
};

use std::time::Duration;

use crate::{
    theme::Theme,
    components::{
        Circle, Rectangle,
        text::{Text, TextSize, TextStyle},
    },
};

/// Layout and live presentation of typing activity supplied by the application.
#[derive(Clone, Debug, Component)]
pub struct TypingPanel {
    layout: Column,
    indicators: Vec<TypingIndicator>,
    #[skip] names: Watch<Vec<Option<String>>>,
    #[skip] theme: Theme,
}
impl TypingPanel {
    pub fn new(theme: &Theme, mut names: Watch<Vec<Option<String>>>) -> Self {
        let indicators = names.value().iter()
            .map(|name| TypingIndicator::new(theme, name.as_deref())).collect();
        TypingPanel {layout: Column::start(12.0), indicators, names, theme: theme.clone()}
    }
}
#[on_change(self.names.changed())]
impl OnChange<Vec<Option<String>>> for TypingPanel {
    fn on_change(&mut self, _: &mut Context, names: Vec<Option<String>>) {
        self.indicators = names.iter()
            .map(|name| TypingIndicator::new(&self.theme, name.as_deref())).collect();
    }
}

/// Received-style typing bubble. Pass a name only for group conversations.
#[derive(Clone, Debug, Component)]
pub struct TypingIndicator(Column, TypingBubble, Option<Text>);
impl TypingIndicator {
    pub fn new(theme: &Theme, name: Option<&str>) -> Self {
        TypingIndicator(
            Column::start(6.0),
            TypingBubble::new(theme),
            name.map(|name| {
                Text::new(
                    theme, &format!("{name} is typing..."), TextSize::Sm, TextStyle::Secondary,
                    Align::Left, None,
                )
                .fit()
            }),
        )
    }
}

#[derive(Clone, Debug, Component)]
struct TypingBubble {
    layout: Stack,
    background: Rectangle,
    dots: Bin<Stack, Bin<Row, Vec<Circle>>>,
    #[skip] timer: Timer,
    #[skip] phase: usize,
    #[skip] theme: Theme,
}
impl TypingBubble {
    pub fn new(theme: &Theme) -> Self {
        TypingBubble {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::Static(54.0), Size::Static(32.0),
                Padding::default(),
            ),
            background: Rectangle::new(
                theme.colors().get(ptsd::Background::Secondary), 32.0 / 2.0, None,
            ),
            dots: Bin(Stack::center(), Bin(Row::center(4.0), (0..3).map(|index| {
                let color = if index == 0 {theme.colors().get(ptsd::Text::Primary)}
                    else {theme.colors().get(ptsd::Text::Secondary)};
                Circle::new(6.0, color, false)
            }).collect())),
            timer: Timer::new(Duration::from_millis(180)),
            phase: 0,
            theme: theme.clone(),
        }
    }
}
#[on_change(self.timer.next())]
impl OnChange<()> for TypingBubble {
    fn on_change(&mut self, _: &mut Context, _: ()) {
        self.phase = (self.phase + 1) % 3;
        self.dots.1.1 = (0..3)
            .map(|index| {
                let color = if index == self.phase {
                    self.theme.colors().get(ptsd::Text::Primary)
                } else {self.theme.colors().get(ptsd::Text::Secondary)};
                Circle::new(6.0, color, false)
            })
            .collect();
        self.timer.reset(Duration::from_millis(180));
    }
}
