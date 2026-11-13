//! One searchable list selector for contacts and application-owned item keys.
use prism::drawable::text::Align;
use prism::air::Name;
use prism::drawable::Component;
use prism::events::{DynEvent, OnEvent, on_event};
use ptsd::layout::{Column, Offset, Stack, Wrap};
use uuid::Uuid;
pub use ptsd::selection::{SelectorItem, SelectionChange, SelectionEvent};

use std::collections::HashMap;
use std::rc::Rc;

use crate::{Context, Callback};
use crate::components::{TextInput, TextInputEvent, SearchbarEvent};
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
            limit: usize::MAX,
            actions: vec![],
            chip_subtitles: false,
            sort_by_title: false,
        }
    }

    pub fn from_parts(id: Uuid, label: String, items: Vec<(SelectorItem, String)>, limit: usize, chip_subtitles: bool, sort_by_title: bool) -> Self {
        Self { id, label, items, limit, actions: vec![], chip_subtitles, sort_by_title }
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
    rows: Rows,
    status: Option<Text>,
    #[skip] selector: Selector,
    #[skip] selection: Selection,
    #[skip] theme: Theme,
    #[skip] form: Option<Uuid>,
    #[skip] legacy_names: bool,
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
        let mut result = Self {
            layout: Column::start(12.0),
            input: TextInput::new(
                theme, selector.id, None, None,
                Some(&format!("Search {}...", selector.label.to_lowercase())), None, None,
            ),
            actions,
            pills: Pills(Wrap::start(8.0, 8.0), vec![], vec![]),
            rows: Rows(Column::default(), vec![], vec![]),
            status: None,
            selection: Selection { selected: vec![], limit: selector.limit },
            selector,
            theme: theme.clone(),
            form: None,
            legacy_names: false,
        };
        result.refresh(None);
        result
    }

    pub fn legacy<I: Into<SelectorItem>>(theme: &Theme, id: Uuid, label: &str, items: Vec<(I, Name)>, actions: Vec<ActionData>) -> Self {
        let mut selector = Selector::new(
            label, items.into_iter().map(|(item, name)| (item, name.to_string())).collect(),
        );
        selector.id = id;

        let mut selector: Selector = selector;

        let mut seen = std::collections::HashSet::new();
        selector.items.retain(|(_, key)| !key.is_empty() && seen.insert(key.clone()));
        let actions =
            (!actions.is_empty()).then(|| QuickActions::new(theme, Offset::Start, actions));
        let mut result = Self {
            layout: Column::start(12.0),
            input: TextInput::new(
                theme, selector.id, None, None,
                Some(&format!("Search {}...", selector.label.to_lowercase())), None, None,
            ),
            actions,
            pills: Pills(Wrap::start(8.0, 8.0), vec![], vec![]),
            rows: Rows(Column::default(), vec![], vec![]),
            status: None,
            selection: Selection { selected: vec![], limit: selector.limit },
            selector,
            theme: theme.clone(),
            form: None,
            legacy_names: true,
        };
        result.refresh(None);
        result
    }

    pub fn with_actions(theme: &Theme, mut selector: Selector, actions: Vec<ActionData>, legacy_names: bool) -> Self {
        let mut seen = std::collections::HashSet::new();
        selector.items.retain(|(_, key)| !key.is_empty() && seen.insert(key.clone()));
        let actions =
            (!actions.is_empty()).then(|| QuickActions::new(theme, Offset::Start, actions));
        let mut result = Self {
            layout: Column::start(12.0),
            input: TextInput::new(
                theme, selector.id, None, None,
                Some(&format!("Search {}...", selector.label.to_lowercase())), None, None,
            ),
            actions,
            pills: Pills(Wrap::start(8.0, 8.0), vec![], vec![]),
            rows: Rows(Column::default(), vec![], vec![]),
            status: None,
            selection: Selection { selected: vec![], limit: selector.limit },
            selector,
            theme: theme.clone(),
            form: None,
            legacy_names,
        };
        result.refresh(None);
        result
    }

    pub fn results(&self) -> Vec<String> {self.selection.selected.clone()}

    pub fn uses_names(&self) -> bool {self.legacy_names}

    pub fn refresh(&mut self, changed: Option<&str>) {
        let mut pills = self.pills.take_unchanged(changed);
        (self.pills.2, self.pills.1) = self.selection.selected.iter()
            .filter_map(|key| {
                if let Some(pill) = pills.remove(key) {return Some((key.clone(), pill));}
                let (item, _) = self.selector.items.iter().find(|(_, id)| id == key)?;
                let (title, subtitle) = (item.title.as_str(), item.subtitle.as_str());
                let label = if self.selector.chip_subtitles && !subtitle.is_empty() {
                    format!("{title} · {subtitle}")
                } else {title.to_owned()};
                let event = SelectionEvent(self.selector.id, SelectionChange::Toggle(key.clone()));
                let pill = SecondaryButton::medium(
                    &self.theme, Icons::Close, &label, None, Stack::default(),
                    move |ctx, _| ctx.emit(event.clone()),
                );
                Some((key.clone(), pill))
            })
            .unzip();
        self.refresh_rows(&self.input.value(), changed);
    }

    pub fn refresh_rows(&mut self, query: &str, changed: Option<&str>) {
        let mut rows = self.rows.take_unchanged(changed);
        if self.selection.selected.len() >= self.selector.limit {
            self.set_status(
                (self.selector.limit > 1)
                    .then(|| format!("Choose up to {} items.", self.selector.limit)),
            );
            return;
        }
        let mut items: Vec<_> = self.selector.items.iter()
            .filter(|(_, key)| !self.selection.selected.contains(key))
            .filter(|(item, _)| {
                let (title, subtitle) = (item.title.as_str(), item.subtitle.as_str());
                query.to_lowercase().split_whitespace().all(|term| {
                    title.to_lowercase().contains(term) || subtitle.to_lowercase().contains(term)
                })
            })
            .collect();
        if self.selector.sort_by_title {
            items.sort_by_cached_key(|(item, key)| (item.title.to_lowercase(), key.clone()));
        }
        (self.rows.2, self.rows.1) = items.into_iter()
            .map(|(item, key)| {
                if let Some(row) = rows.remove(key) {return (key.clone(), row);}
                let event = SelectionEvent(self.selector.id, SelectionChange::Toggle(key.clone()));
                let callback: Box<dyn Callback> =
                    Box::new(move |ctx: &mut Context, _: &Theme| ctx.emit(event.clone()));
                (key.clone(), Row::selection(item, &self.theme, callback))
            })
            .unzip();
        let status = if self.selector.items.is_empty() {
            Some("No items available.".into())
        } else if self.rows.1.is_empty() && !query.trim().is_empty() {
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

    pub fn refresh_form(&mut self, ctx: &mut Context, changed: &str) {
        self.refresh(Some(changed));
        if let Some(form) = self.form {ctx.emit(FormEvent::Refresh(form));}
    }
}
#[on_event]
impl OnEvent<TextInputEvent> for SelectionInput {
    fn on(&mut self, _: &mut Context, event: TextInputEvent) -> Vec<Box<dyn DynEvent>> {
        // The child applies the event afterward. Keep that text input, focus and cursor intact.
        if let TextInputEvent::Changed { id, value } | TextInputEvent::Set { id, value } = &event
            && *id == self.selector.id
        {
            self.refresh_rows(value, None);
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<SelectionEvent> for SelectionInput {
    fn on(&mut self, ctx: &mut Context, event: SelectionEvent) -> Vec<Box<dyn DynEvent>> {
        if event.0 != self.selector.id {return prism::events![event];}
        if let Some(changed) = self.change(event.1) {self.refresh_form(ctx, &changed);}
        vec![]
    }
}
#[on_event]
impl OnEvent<SearchbarEvent> for SelectionInput {
    fn on(&mut self, ctx: &mut Context, event: SearchbarEvent) -> Vec<Box<dyn DynEvent>> {
        // Compatibility for Action::choose_search; generic selectors never consume contact events.
        if !self.legacy_names {return prism::events![event];}
        if let SearchbarEvent::Select(name) = &event {
            let key = name.to_string();
            let item = self.selector.items.iter().find(|(_, id)| id == &key)
                .map(|(item, _)| item.clone())
                .unwrap_or_else(|| {
                    let title = format!("{}...{}", &key[..7], &key[key.len() - 3..]);
                    SelectorItem::plain(&title, "")
                });
            if let Some(changed) = self.change(SelectionChange::Select(item, key)) {
                self.refresh_form(ctx, &changed);
            }
            return vec![];
        }
        prism::events![event]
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
struct Pills(Wrap, Vec<SecondaryButton>, #[skip] Vec<String>);
impl Pills {
    pub fn take_unchanged(&mut self, changed: Option<&str>) -> HashMap<String, SecondaryButton> {
        std::mem::take(&mut self.2).into_iter().zip(std::mem::take(&mut self.1))
            .filter(|(key, _)| Some(key.as_str()) != changed)
            .collect()
    }
}

#[derive(Clone, Debug, Component)]
struct Rows(Column, Vec<Row>, #[skip] Vec<String>);
impl Rows {
    pub fn take_unchanged(&mut self, changed: Option<&str>) -> HashMap<String, Row> {
        std::mem::take(&mut self.2).into_iter().zip(std::mem::take(&mut self.1))
            .filter(|(key, _)| Some(key.as_str()) != changed)
            .collect()
    }
}
