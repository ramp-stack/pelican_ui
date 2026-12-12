use prism::Context;
use prism::drawable::{Component, Drawable, Layout};
use prism::events::{OnEvent, on_event, DynEvent, ListenCallback, ListenFuture};
use uuid::Uuid;
use ptsd::content::{ContentBuilder, ContentChildren};
use ptsd::layout::{Column, Stack};
use ptsd::interactions;

use std::ops::Range;

use crate::Callback;
use crate::theme::{Theme, Icons};
use crate::components::list_item::ListItem;
use crate::components::list_item::ListItemInfoLeft;
use crate::interface::general::FormEvent;

#[derive(Debug, Clone)]
pub struct RadioSelector {
    layout: Stack,
    rows: ContentChildren,
    group: Uuid,
    form: Option<Uuid>,
    index: usize,
    actions: Vec<Box<dyn Callback>>,
    theme: Theme,
}
impl RadioSelector {
    pub fn new(theme: &Theme, index: usize, items: Vec<(&str, &str, Box<dyn Callback>)>) -> Self {
        assert!(items.is_empty() || index < items.len(), "Selected option must exist");
        let group = Uuid::new_v4();
        let (labels, actions) = items.into_iter()
            .map(|(title, subtitle, action)| ((title, subtitle), action)).unzip();
        RadioSelector {
            layout: Stack::default(), rows: RadioSelector::rows(theme, group, labels),
            group, form: None, index, actions, theme: theme.clone(),
        }
    }

    pub fn default(theme: &Theme) -> Self {
        let items: Vec<(&str, &str, Box<dyn Callback>)> = vec![
            (
                "Option A",
                "Press this to select option A",
                Box::new(|_: &mut Context, _: &Theme| println!("Option A Selected"))
                    as Box<dyn Callback>,
            ),
            (
                "Option B",
                "Press this to select option B",
                Box::new(|_: &mut Context, _: &Theme| println!("Option B Selected"))
                    as Box<dyn Callback>,
            ),
            (
                "Option C",
                "Press this to select option C",
                Box::new(|_: &mut Context, _: &Theme| println!("Option C Selected"))
                    as Box<dyn Callback>,
            ),
        ];
        let group = Uuid::new_v4();
        let (labels, actions) = items.into_iter()
            .map(|(title, subtitle, action)| ((title, subtitle), action)).unzip();
        RadioSelector {
            layout: Stack::default(), rows: RadioSelector::rows(theme, group, labels),
            group, form: None, index: 0, actions, theme: theme.clone(),
        }
    }

    pub fn rows(theme: &Theme, group: Uuid, labels: Vec<(&str, &str)>) -> ContentChildren {
        let builders = labels.into_iter().map(|(title, subtitle)| {
            let (theme, title, subtitle) = (theme.clone(), title.to_owned(), subtitle.to_owned());
            Box::new(move |_: &mut Context, _: Range<usize>| {
                let selected = ListItem::new(
                    &theme, None, ListItemInfoLeft::new(&title, Some(&subtitle), None, None),
                    None, Some(Icons::RadioFilled), None, |_, _| {},
                );
                let default = ListItem::new(
                    &theme, None, ListItemInfoLeft::new(&title, Some(&subtitle), None, None),
                    None, Some(Icons::Radio), None, |_, _| {},
                );
                vec![Box::new(interactions::Selectable::new(
                    default, selected, false, false, |_: &mut Context| {}, group,
                )) as Box<dyn Drawable>]
            }) as Box<dyn ContentBuilder>
        }).collect();
        ContentChildren::recycled(builders, Column::center(0.0))
    }

    pub fn value(&self) -> usize {self.index}

    pub fn refresh_selection(&mut self) {
        let start = self.rows.showing().start;
        for (index, row) in self.rows.iter_mut().enumerate() {
            let row = row.downcast_mut::<interactions::Selectable>().unwrap();
            let selected = start + index == self.index;
            if row.is_selected() != selected {row.set_selected(selected);}
        }
    }
}

impl Component for RadioSelector {
    fn children_mut(&mut self) -> Vec<&mut dyn Drawable> {
        self.refresh_selection();
        vec![&mut self.rows]
    }
    fn children(&self) -> Vec<&dyn Drawable> {vec![&self.rows]}
    fn layout(&mut self) -> &mut dyn Layout {&mut self.layout}
    fn listen(&mut self) -> ListenFuture<'_, RadioSelector> {
        Box::pin(async move {
            let callback = self.rows.changed().await;
            Box::new(move |target: &mut RadioSelector, ctx: &mut Context| {
                callback(&mut target.rows, ctx);
                target.refresh_selection();
            }) as ListenCallback<RadioSelector>
        })
    }
}
#[on_event]
impl OnEvent<FormEvent> for RadioSelector {
    fn on(&mut self, _ctx: &mut Context, event: FormEvent) -> Vec<Box<dyn DynEvent>> {
        if let FormEvent::Bind(id) = event {self.form = Some(id);}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<ptsd::events::Selectable> for RadioSelector {
    fn on(&mut self, ctx: &mut Context, event: ptsd::events::Selectable) -> Vec<Box<dyn DynEvent>> {
        if let ptsd::events::Selectable::Pressed(id, group) = &event && *group == self.group.to_string()
            && let Some(index) = self.rows.iter().position(|row| {
                row.downcast_ref::<interactions::Selectable>().unwrap().id().to_string() == *id
            }) {
            self.index = self.rows.showing().start + index;
            (self.actions[self.index])(ctx, &self.theme);
            if let Some(form) = self.form {ctx.emit(FormEvent::Refresh(form));}
        }
        prism::events![event]
    }
}
