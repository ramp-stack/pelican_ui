//! One searchable list selector for contacts and application-owned item keys.
use prism::drawable::text::Align;
use prism::drawable::{Component, Drawable};
use prism::events::{DynEvent, OnEvent, on_event};
use ptsd::content::{ContentBuilder, ContentChildren};
use ptsd::layout::{Column, Offset, Stack, Wrap};
use uuid::Uuid;
pub use ptsd::selection::{SelectorItem, SelectionChange, SelectionEvent};

use std::{ops::Range, rc::Rc};

use crate::{Context, Callback};
use crate::components::{TextInput, TextInputEvent};
use crate::components::button::{ActionData, QuickActions, SecondaryButton};
use crate::components::list_item::ListItem as Row;
use crate::components::text::{Text, TextSize, TextStyle};
use crate::interface::general::FormEvent;
use crate::theme::{Icons, Theme};

/// Supplies an action bound to the selector's text input ID.
pub trait SelectorAction: std::fmt::Debug {
    fn action(&self, id: Uuid) -> ActionData;
}

/// A searchable list of application-owned keys. Clones address the same selector.
/// Create a separate handle for each independent input, including identical lists.
#[derive(Clone, Debug)]
pub struct Selector {
    id: Uuid,
    label: String,
    items: Vec<(SelectorItem, String)>,
    selected: Vec<String>,
    limit: usize,
    actions: Vec<Rc<dyn SelectorAction>>,
    chip_subtitles: bool,
    sort_by_title: bool,
}
impl PartialEq for Selector {
    fn eq(&self, other: &Self) -> bool {self.id == other.id}
}
impl Selector {
    pub fn new<I: Into<SelectorItem>>(label: &str, items: Vec<(I, String)>) -> Self {
        Self {
            id: Uuid::new_v4(),
            label: label.into(),
            items: items.into_iter().map(|(item, key)| (item.into(), key)).collect(),
            selected: vec![],
            limit: usize::MAX,
            actions: vec![],
            chip_subtitles: false,
            sort_by_title: false,
        }
    }

    pub fn from_parts(
        id: Uuid, label: String, items: Vec<(SelectorItem, String)>, selected: Vec<String>,
        limit: usize, chip_subtitles: bool, sort_by_title: bool,
    ) -> Self {
        Selector {id, label, items, selected, limit, actions: vec![], chip_subtitles, sort_by_title}
    }

    pub fn with_limit(mut self, limit: usize) -> Self {self.limit = limit; self}
    pub fn with_actions<A: SelectorAction + 'static>(mut self, actions: Vec<A>) -> Self {
        self.actions =
            actions.into_iter().map(|action| Rc::new(action) as Rc<dyn SelectorAction>).collect();
        self
    }
    pub fn with_chip_subtitles(mut self, show: bool) -> Self {self.chip_subtitles = show; self}
    pub fn with_alphabetical_order(mut self) -> Self {self.sort_by_title = true; self}

    /// Add or update a row and select it, for example after creating a contact.
    /// The action only affects this handle, and never deselects an existing choice.
    pub fn select(&self, item: impl Into<SelectorItem>, key: impl Into<String>) -> Box<dyn Callback> {
        let event = SelectionEvent(self.id, SelectionChange::Select(item.into(), key.into()));
        Box::new(move |ctx: &mut Context, _: &Theme| ctx.emit(event.clone()))
    }
}

#[derive(Clone, Debug, Component)]
pub struct SelectionInput {
    layout: Column,
    input: TextInput,
    actions: Option<QuickActions>,
    pills: Pills,
    rows: ContentChildren,
    status: Option<Text>,
    #[skip] selector: Selector,
    #[skip] selection: Selection,
    #[skip] theme: Theme,
    #[skip] form: Option<Uuid>,
}
impl SelectionInput {
    pub fn new(theme: &Theme, selector: Selector) -> Self {
        let actions: Vec<_> =
            selector.actions.iter().map(|action| action.action(selector.id)).collect();

        let mut selector: Selector = selector;

        let mut seen = std::collections::HashSet::new();
        selector.items.retain(|(_, key)| !key.is_empty() && seen.insert(key.clone()));
        let actions =
            (!actions.is_empty()).then(|| QuickActions::new(theme, Offset::Start, actions));
        let selection = Selection::new(&selector);
        SelectionInput {
            layout: Column::start(12.0),
            input: TextInput::new(
                theme, selector.id, None, None,
                Some(&format!("Search {}...", selector.label.to_lowercase())), None, None,
            ),
            actions,
            pills: Pills::new(theme, &selector, &selection.selected),
            rows: SelectionInput::rows(theme, &selector, &selection.selected, ""),
            status: None,
            selection,
            selector,
            theme: theme.clone(),
            form: None,
        }
    }

    pub fn with_actions(theme: &Theme, mut selector: Selector, actions: Vec<ActionData>) -> Self {
        let mut seen = std::collections::HashSet::new();
        selector.items.retain(|(_, key)| !key.is_empty() && seen.insert(key.clone()));
        let actions =
            (!actions.is_empty()).then(|| QuickActions::new(theme, Offset::Start, actions));
        let selection = Selection::new(&selector);
        SelectionInput {
            layout: Column::start(12.0),
            input: TextInput::new(
                theme, selector.id, None, None,
                Some(&format!("Search {}...", selector.label.to_lowercase())), None, None,
            ),
            actions,
            pills: Pills::new(theme, &selector, &selection.selected),
            rows: SelectionInput::rows(theme, &selector, &selection.selected, ""),
            status: None,
            selection,
            selector,
            theme: theme.clone(),
            form: None,
        }
    }

    pub fn results(&self) -> Vec<String> {self.selection.selected.clone()}

    pub fn rows(theme: &Theme, selector: &Selector, selected: &[String], query: &str) -> ContentChildren {
        let query = query.to_lowercase();
        let mut items = selector.items.iter()
            .filter(|(_, key)| selected.len() < selector.limit && !selected.contains(key))
            .filter(|(item, _)| query.split_whitespace().all(|term| {
                item.title.to_lowercase().contains(term) || item.subtitle.to_lowercase().contains(term)
            })).collect::<Vec<_>>();
        if selector.sort_by_title {
            items.sort_by_cached_key(|(item, key)| (item.title.to_lowercase(), key.clone()));
        }
        let builders = items.into_iter().map(|(item, key)| {
            let theme = theme.clone();
            let item = item.clone();
            let event = SelectionEvent(selector.id, SelectionChange::Toggle(key.clone()));
            Box::new(move |_: &mut Context, _: Range<usize>| {
                let event = event.clone();
                let callback: Box<dyn Callback> =
                    Box::new(move |ctx: &mut Context, _: &Theme| ctx.emit(event.clone()));
                vec![Box::new(Row::selection(&item, &theme, callback)) as Box<dyn Drawable>]
            }) as Box<dyn ContentBuilder>
        }).collect();
        ContentChildren::recycled(builders, Column::default())
    }

    pub fn refresh_rows(&mut self, ctx: &mut Context, query: &str, retain: bool) {
        let mut rows = SelectionInput::rows(&self.theme, &self.selector, &self.selection.selected, query);
        if retain {Component::retain(&mut rows, ctx, &self.rows);}
        self.rows = rows;
        let status = if self.selection.selected.len() >= self.selector.limit && self.selector.limit > 1 {
            Some(format!("Choose up to {} items.", self.selector.limit))
        } else if !self.selector.items.is_empty() && self.rows.is_empty() && !query.trim().is_empty() {
            Some("No matching items.".into())
        } else {None};
        self.set_status(status);
    }

    pub fn set_status(&mut self, message: Option<String>) {
        if self.status.as_ref().and_then(|text| text.spans.first()).map(|span| span.text.as_str())
            == message.as_deref()
        {
            return;
        }
        self.status = message.map(|message| {
            Text::new(
                &self.theme, &message, TextSize::Md, TextStyle::Secondary, Align::Center, None,
            )
        });
    }

    pub fn change(&mut self, change: SelectionChange) -> Option<String> {
        match change {
            SelectionChange::Toggle(key) => (self.selector.items.iter().any(|(_, id)| id == &key)
                && self.selection.toggle(&key))
            .then_some(key),
            SelectionChange::Select(item, key) if !key.is_empty() => {
                if let Some((previous, _)) =
                    self.selector.items.iter_mut().find(|(_, id)| id == &key)
                {
                    *previous = item;
                } else {self.selector.items.push((item, key.clone()));}
                self.selection.select(&key);
                Some(key)
            }
            _ => None,
        }
    }

    pub fn refresh_form(&mut self, ctx: &mut Context) {
        self.pills = Pills::new(&self.theme, &self.selector, &self.selection.selected);
        self.refresh_rows(ctx, &self.input.value(), true);
        if let Some(form) = self.form {ctx.emit(FormEvent::Refresh(form));}
    }
}
#[on_event]
impl OnEvent<TextInputEvent> for SelectionInput {
    fn on(&mut self, ctx: &mut Context, event: TextInputEvent) -> Vec<Box<dyn DynEvent>> {
        // The child applies the event afterward. Keep that text input, focus and cursor intact.
        if let TextInputEvent::Changed { id, value } | TextInputEvent::Set { id, value } = &event
            && *id == self.selector.id
        {
            self.refresh_rows(ctx, value, false);
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<SelectionEvent> for SelectionInput {
    fn on(&mut self, ctx: &mut Context, event: SelectionEvent) -> Vec<Box<dyn DynEvent>> {
        if event.0 != self.selector.id {return prism::events![event];}
        if self.change(event.1).is_some() {self.refresh_form(ctx);}
        vec![]
    }
}
#[on_event]
impl OnEvent<FormEvent> for SelectionInput {
    fn on(&mut self, _: &mut Context, event: FormEvent) -> Vec<Box<dyn DynEvent>> {
        if let FormEvent::Bind(id) = event {self.form = Some(id); return vec![];}
        prism::events![event]
    }
}

#[derive(Clone, Debug, Default)]
struct Selection {
    selected: Vec<String>,
    limit: usize,
}
impl Selection {
    pub fn new(selector: &Selector) -> Self {
        let mut seen = std::collections::HashSet::new();
        assert!(selector.selected.len() <= selector.limit, "Selector preset exceeds its limit");
        for key in &selector.selected {
            assert!(seen.insert(key), "Duplicate selector preset: {key}");
            assert!(selector.items.iter().any(|(_, item)| item == key), "Unknown selector preset: {key}");
        }
        Selection {selected: selector.selected.clone(), limit: selector.limit}
    }

    pub fn select(&mut self, key: &str) -> bool {
        if self.selected.len() >= self.limit || self.selected.iter().any(|value| value == key) {
            return false;
        }
        self.selected.push(key.to_owned());
        true
    }

    pub fn toggle(&mut self, key: &str) -> bool {
        if let Some(index) = self.selected.iter().position(|value| value == key) {
            self.selected.remove(index);
            true
        } else {self.select(key)}
    }
}

#[derive(Clone, Debug, Component)]
struct Pills(Wrap, Vec<SecondaryButton>);
impl Pills {
    pub fn new(theme: &Theme, selector: &Selector, selected: &[String]) -> Self {
        let pills = selected.iter().filter_map(|key| {
            let (item, _) = selector.items.iter().find(|(_, id)| id == key)?;
            let label = if selector.chip_subtitles && !item.subtitle.is_empty() {
                format!("{} · {}", item.title, item.subtitle)
            } else {item.title.clone()};
            let event = SelectionEvent(selector.id, SelectionChange::Toggle(key.clone()));
            Some(SecondaryButton::medium(
                theme, Icons::Close, &label, None, Stack::default(),
                move |ctx, _| ctx.emit(event.clone()),
            ))
        }).collect();
        Pills(Wrap::start(8.0, 8.0), pills)
    }
}
