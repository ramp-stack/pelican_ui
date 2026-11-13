use prism::drawable::text::Align;
use prism::Context;
use prism::drawable::Component;
use ptsd::layout::Column;
use ptsd::interactions;

use crate::theme::Theme;
use crate::components::text::{Text, TextSize, TextStyle};
use crate::components::{Circle, Rectangle};

#[derive(Debug, Component, Clone)]
pub struct Slider(Column, Option<Text>, Option<Text>, interactions::Slider);
impl Slider {
    pub fn new(
        theme: &Theme, start: f32, label: Option<&str>, description: Option<&str>,
        mut on_change: impl FnMut(&mut Context, &Theme, f32) + Clone + Send + Sync + 'static,
    ) -> Self {
        let colors = theme.colors();
        let background = Rectangle::new(colors.get(ptsd::Outline::Primary), 3.0, None);
        let foreground = Rectangle::new(colors.get(ptsd::Brand), 3.0, None);
        let handle = Circle::new(18.0, colors.get(ptsd::Brand), false);
        let label = label.map(|l| {
            Text::new(theme, l, TextSize::H5, TextStyle::Heading, Align::Left, None).fit()
        });
        let description = description.map(|text| {
            Text::new(theme, text, TextSize::Md, TextStyle::Primary, Align::Left, None)
        });

        let theme = theme.clone();
        let callback = Box::new(move |ctx: &mut Context, p: f32| (on_change)(ctx, &theme, p));
        Slider(
            Column::start(8.0), label, description,
            interactions::Slider::new(start, background, foreground, handle, callback),
        )
    }

    pub fn current_value(&self) -> f32 {self.3.value}

    pub fn value(&mut self) -> &mut f32 {&mut self.3.value}

    pub fn default(theme: &Theme) -> Self {
        let colors = theme.colors();
        let background = Rectangle::new(colors.get(ptsd::Outline::Primary), 3.0, None);
        let foreground = Rectangle::new(colors.get(ptsd::Brand), 3.0, None);
        let handle = Circle::new(18.0, colors.get(ptsd::Brand), false);
        let label = Text::new(
            theme, "Slider", TextSize::H5, TextStyle::Heading, Align::Left, None,
        ).fit();
        Slider(
            Column::start(8.0), Some(label), None,
            interactions::Slider::new(0.5, background, foreground, handle,
                |_: &mut Context, p: f32| println!("Slider moved... {p:?}")),
        )
    }

}
