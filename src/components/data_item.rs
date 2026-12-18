#![allow(clippy::type_complexity)]

use prism::drawable::Component;
use prism::drawable::text::Align;
use ptsd::layout::{Column, Row, Padding, Offset, Size};
use ptsd::content::{ContentBuilder, ContentChildren};
use prism::Context;
use std::ops::Range;
use ptsd::theme::TextSize;

use crate::components::text::{Text, TextStyle};
use crate::components::button::{QuickActions, ActionData};
use crate::components::list_item::ListItemGroup;
use crate::theme::Theme;

#[derive(Debug, Clone, PartialEq)]
pub struct ValueItem {
    pub title: String,
    pub data: String,
}
impl ValueItem {
    pub fn new(title: &str, data: &str) -> Self {
        ValueItem { title: title.to_string(), data: data.to_string() }
    }

    pub fn collection(ctx: &mut Context, theme: &Theme, items: Vec<ValueItem>) -> ContentChildren {
        ContentChildren::deferred(ctx, Offset::Start, items.into_iter().map(|item| {
            let theme = theme.clone();
            let build: Box<dyn ContentBuilder> = Box::new(move |_: &mut Context, _: Range<usize>| {
                vec![Box::new(Tabular::new(&theme, &item.title, &item.data))]
            });
            (1, vec![], Some(build))
        }).collect(), Column::center(0.0))
    }
}

#[derive(Debug, Component, Clone)]
pub struct DataItem(
    Column,
    Text,
    Option<Text>,
    Option<Text>,
    Option<ContentChildren>,
    Option<ListItemGroup>,
    Option<QuickActions>,
);
impl DataItem {
    pub fn text(theme: &Theme, label: &str, secondary: Option<&str>, description: &str, quick_actions: Option<Vec<ActionData>>) -> Self {
        DataItem(
            Column::new(16.0, Offset::Start, Size::Fill, Padding::default(), None),
            Text::new(theme, label, TextSize::H5, TextStyle::Heading, Align::Left, None).fit(),
            secondary.map(|text| {
                Text::linked(theme, text, TextSize::Md, TextStyle::Primary, Align::Left, None, false)
            }),
            Some(Text::linked(
                theme, description, TextSize::Sm, TextStyle::Secondary, Align::Left, None, false,
            )),
            None,
            None,
            quick_actions.map(|actions| QuickActions::new(theme, Offset::Start, actions)),
        )
    }

    pub fn table(theme: &Theme, label: &str, mut table: ContentChildren, quick_actions: Option<Vec<ActionData>>) -> Self {
        *table.column() = Column::center(0.0);
        DataItem(
            Column::new(16.0, Offset::Start, Size::Fill, Padding::default(), None),
            Text::new(theme, label, TextSize::H5, TextStyle::Heading, Align::Left, None).fit(),
            None, None, Some(table), None,
            quick_actions.map(|actions| QuickActions::new(theme, Offset::Start, actions)),
        )
    }

    /// A labeled list with optional instructions and actions below the rows.
    pub fn list(theme: &Theme, label: &str, description: Option<&str>, items: ContentChildren, quick_actions: Option<Vec<ActionData>>) -> Self {
        DataItem(
            Column::new(16.0, Offset::Start, Size::Fill, Padding::default(), None),
            Text::new(theme, label, TextSize::H5, TextStyle::Heading, Align::Left, None).fit(),
            None,
            description.filter(|text| !text.is_empty()).map(|text| {
                Text::new(theme, text, TextSize::Sm, TextStyle::Secondary, Align::Left, None)
            }),
            None,
            (!items.is_empty()).then(|| ListItemGroup::new(theme, None, items, true)),
            quick_actions.filter(|actions| !actions.is_empty())
                .map(|actions| QuickActions::new(theme, Offset::Start, actions)),
        )
    }
}

#[derive(Debug, Component, Clone)]
pub struct Tabular(Row, Text, Text);
impl Tabular {
    pub fn new(theme: &Theme, name: &str, data: &str) -> Self {
        Tabular(
            Row::new(8.0, Offset::Start, Size::Fit, Padding(0.0, 4.0, 0.0, 4.0)),
            Text::new(theme, name, TextSize::Sm, TextStyle::Primary, Align::Left, Some(1)),
            Text::new(theme, data, TextSize::Sm, TextStyle::Primary, Align::Left, Some(1)).fit(),
        )
    }
}
