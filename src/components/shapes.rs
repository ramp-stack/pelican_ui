use prism::Context;
use prism::drawable::{Component, Drawable, Shape, shape::Variant};
use prism::events::{on_change, OnChange};
use ptsd::display::{Bin, Opt};
use ptsd::layout::{Stack, Size, Offset, Padding};
use ptsd::Watch;

use crate::theme::{Color, Theme};

#[derive(Debug, Component, Clone)]
pub struct Rectangle(Stack, Shape, Option<Shape>);
impl Rectangle {
    pub fn new(background: Color, radius: f32, outline: Option<(f32, Color)>) -> Self {
        Rectangle(
            Stack::default(),
            Shape::new(background.into(), Variant::RoundedRectangle(radius)),
            outline.map(|(stroke, color)| Shape {
                stroke,
                ..Shape::new(color.into(), Variant::RoundedRectangle(radius))
            }),
        )
    }

    pub fn background(&mut self) -> &mut prism::drawable::Color {&mut self.1.color}
    pub fn outline(&mut self) -> Option<&mut prism::drawable::Color> {
        self.2.as_mut().map(|shape| &mut shape.color)
    }
}

#[derive(Debug, Component, Clone)]
pub struct Circle(Stack, Shape);
impl Circle {
    pub fn new(size: f32, color: Color, outlined: bool) -> Self {
        let stroke = if outlined { size * 0.06 } else { 0.0 };
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(size), Size::Static(size),
            Padding::default(),
        );
        Circle(layout, Shape {stroke,..Shape::new(color.into(), Variant::Ellipse)})
    }
}
impl Default for Circle {
    fn default() -> Self {
        Circle(
            Stack::new(Offset::Center, Offset::Center, Size::Static(48.0), Size::Static(48.0),
                Padding::default()),
            Shape {stroke: 0.0, ..Shape::new(Color::white().into(), Variant::Ellipse)},
        )
    }
}

#[derive(Debug, Component, Clone)]
pub struct NotificationBadge(
    Stack, Box<dyn Drawable>, Opt<Bin<Stack, (Circle, Circle)>>, #[skip] Watch<bool>,
);
impl NotificationBadge {
    pub fn new(theme: &Theme, content: impl Drawable, mut badge: Watch<bool>) -> NotificationBadge {
        let visible = badge.value();
        let dot = Bin(Stack::center(), (
            Circle::new(12.0, theme.colors().get(ptsd::Background::Primary), false),
            Circle::new(8.0, theme.colors().get(ptsd::Brand), false),
        ));
        NotificationBadge(
            Stack::new(Offset::End, Offset::Start, Size::Fit, Size::Fit, Padding::default()),
            Box::new(content), Opt::new(dot, visible), badge,
        )
    }
}
#[on_change(self.3.changed())]
impl OnChange<bool> for NotificationBadge {
    fn on_change(&mut self, _: &mut Context, visible: bool) {self.2.display(visible);}
}
