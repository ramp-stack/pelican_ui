use prism::Context;
use prism::drawable::{Component, Drawable};
use ptsd::content::ContentChildren;
use ptsd::layout::{Stack, Column, Offset};
use ptsd::interactions;

use crate::Callback;
use crate::components::list_item::ListItem;
use crate::components::list_item::ListItemInfoLeft;
use crate::theme::{Theme, Icons};

#[derive(Debug, Component, Clone)]
pub struct Checkbox(Stack, pub interactions::Selectable);
impl Checkbox {
    pub fn new(
        theme: &Theme, title: &str, subtitle: Option<String>, is_selected: bool,
        on_check: Box<dyn Callback>, on_uncheck: Box<dyn Callback>,
    ) -> Self {
        let selected = ListItem::new(
            theme, None, ListItemInfoLeft::new(title, subtitle.as_deref(), None, None), None,
            Some(Icons::Check), None, on_uncheck,
        );
        let default = ListItem::new(
            theme, None, ListItemInfoLeft::new(title, subtitle.as_deref(), None, None), None,
            Some(Icons::Unchecked), None, on_check,
        );
        let selectable = interactions::Selectable::new(
            default, selected, is_selected, true, Box::new(|_: &mut Context| {}),
            uuid::Uuid::new_v4(),
        );

        Checkbox(Stack::default(), selectable)
    }

    pub fn default(theme: &Theme) -> Self {
        let title: &str = "Checkbox";

        let on_check: Box<dyn Callback> = Box::new(|_, _| println!("Checked"));
        let on_uncheck: Box<dyn Callback> = Box::new(|_, _| println!("Un-checked"));
        let selected = ListItem::new(
            theme, None, ListItemInfoLeft::new(title, None, None, None), None,
            Some(Icons::Check), None, on_uncheck,
        );
        let default = ListItem::new(
            theme, None, ListItemInfoLeft::new(title, None, None, None), None,
            Some(Icons::Unchecked), None, on_check,
        );
        let selectable = interactions::Selectable::new(
            default, selected, false, true, Box::new(|_: &mut Context| {}),
            uuid::Uuid::new_v4(),
        );

        Checkbox(Stack::default(), selectable)
    }
}

#[derive(Debug, Component, Clone)]
pub struct CheckboxList(Stack, ContentChildren);
impl CheckboxList {
    pub fn new(items: Vec<Checkbox>) -> Self {
        let groups = (0..items.len()).map(|index| index..index + 1).collect();
        let children = items.into_iter().map(|item| Box::new(item) as Box<dyn Drawable>).collect();
        CheckboxList(Stack::default(), ContentChildren::ready(
            Offset::Start, children, groups, Column::center(0.0),
        ))
    }
}
