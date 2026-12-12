use prism::events::{DynEvent, Key, OnEvent, on_event, OnChange, on_change};
use prism::drawable::{Component, text::Align};
use prism::Context;
use ptsd::{events as event, emitters};
use ptsd::display::{Opt, EitherOr};
use ptsd::layout::{Stack, Row, Padding, Size, Offset, Column};
use ptsd::{colors, TextSize};
use ptsd::navigation::NavigationChanged;
use uuid::Uuid;
pub use ptsd::number::Number;

use crate::components::text::{Text, TextStyle};
use crate::components::Icon;
use crate::theme::{Theme, Icons};
use crate::interface::general::FormEvent;

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SlotType {
    Fixed(char),
    TriggersGhost(char, bool),
    GhostInputWithDefault(String, usize, char),
    TriggeredGhostInputWithDefault(String, usize, char, bool),
    ConditionalVisual(char),
    InputWithDefault(String, usize, char, InputFormat),
    ConditionalInput(Option<char>),
}
impl SlotType {
    pub fn get_visual(&self) -> SlotVisual {
        match self {
            SlotType::Fixed(c) => SlotVisual::Primary(c.to_string()),
            SlotType::TriggersGhost(c, i) => match i {
                true => SlotVisual::Primary(c.to_string()),
                false => SlotVisual::None,
            },
            SlotType::TriggeredGhostInputWithDefault(chars, _, default, is_on) => match is_on {
                true => match chars.to_string().is_empty() {
                    true => SlotVisual::Ghost(default.to_string()),
                    false => SlotVisual::Primary(chars.to_string()),
                },
                false => SlotVisual::None,
            },
            SlotType::GhostInputWithDefault(chars, _, default) => {
                match chars.to_string().is_empty() {
                    true => SlotVisual::Ghost(default.to_string()),
                    false => SlotVisual::Primary(chars.to_string()),
                }
            }
            SlotType::ConditionalVisual(c) => SlotVisual::Primary(c.to_string()),
            SlotType::InputWithDefault(chars, _, default, format) => {
                SlotVisual::Primary(match chars.to_string().is_empty() {
                    true => default.to_string(),
                    false => match format {
                        InputFormat::Numerical => chars.chars().rev().collect::<Vec<char>>()
                            .chunks(3)
                            .map(|c| c.iter().collect::<String>())
                            .collect::<Vec<_>>()
                            .join(",")
                            .chars()
                            .rev()
                            .collect::<String>(),
                        InputFormat::Date => chars.chars().rev().collect::<Vec<char>>().chunks(2)
                            .map(|c| c.iter().collect::<String>())
                            .collect::<Vec<_>>()
                            .join("/")
                            .chars()
                            .rev()
                            .collect::<String>(),
                        _ => chars.to_string(),
                    },
                })
            }
            SlotType::ConditionalInput(c) => match c {
                Some(character) => SlotVisual::Primary(character.to_string()),
                None => SlotVisual::None,
            },
        }
    }
}

pub enum SlotVisual {Ghost(String), Primary(String), None,}

#[derive(Eq, Clone, Debug, PartialEq)]
pub enum InputFormat {Numerical, Date, Time,}

#[derive(Debug, Clone, Component)]
pub struct NumericalInput(Stack, _NumericalInput);
impl NumericalInput {
    pub fn numerical(theme: &Theme, instructions: &str) -> Self {
        let input: SlotDisplay = SlotDisplay::currency(theme, None);
        let input = _NumericalInput::new(theme, instructions, input, true);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fill, Padding::default());
        NumericalInput(layout, input)
    }

    pub fn date(theme: &Theme, instructions: &str) -> Self {
        let input: SlotDisplay = SlotDisplay::date(theme, None);
        let input = _NumericalInput::new(theme, instructions, input, true);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fill, Padding::default());
        NumericalInput(layout, input)
    }

    pub fn time(theme: &Theme, instructions: &str) -> Self {
        let input: SlotDisplay = SlotDisplay::time(theme, None);
        let input = _NumericalInput::new(theme, instructions, input, true);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fill, Padding::default());
        NumericalInput(layout, input)
    }

    pub fn number(theme: &Theme, instructions: &str) -> Self {
        let input: SlotDisplay = SlotDisplay::number(theme, None);
        let input = _NumericalInput::new(theme, instructions, input, true);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fill, Padding::default());
        NumericalInput(layout, input)
    }

    pub fn display_currency(theme: &Theme, amount: impl Into<Number>, instructions: &str) -> Self {
        let input =
            _NumericalInput::new(theme, instructions, SlotDisplay::display_currency(theme, amount), false);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fit, Padding::default());
        NumericalInput(layout, input)
    }

    pub fn display_number(theme: &Theme, amount: impl Into<Number>, instructions: &str) -> Self {
        let input =
            _NumericalInput::new(theme, instructions, SlotDisplay::display_number(theme, amount), false);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fit, Padding::default());
        NumericalInput(layout, input)
    }

    pub fn value(&self) -> String {self.1.inner.1.1.value()}

    pub fn error(&mut self, error: Result<String, String>) {self.1.error(error);}

    pub fn new(theme: &Theme, instructions: &str, input: SlotDisplay, focused: bool) -> Self {
        let input = _NumericalInput::new(theme, instructions, input, focused);
        let layout =
            Stack::new(Offset::Center, Offset::Center, Size::Fill, Size::Fill, Padding::default());
        NumericalInput(layout, input)
    }
}

#[derive(Clone, Debug, Component)]
pub struct _NumericalInput {
    layout: Column,
    inner: emitters::Selectable<emitters::TextInput<SlotDisplay>>,
    _subtext: EitherOr<Text, NumericalInputError>,
    #[skip] error: Option<String>,
    #[skip] subtext: (Option<String>, String),
    #[skip] autofocus: bool,
}
impl _NumericalInput {
    pub fn error(&mut self, error: Result<String, String>) {
        match error {
            Ok(help) => {
                let help = (!help.is_empty()).then_some(help);
                if self.error.is_none() && self.subtext.0 == help {return;}
                self.error = None;
                self.subtext.0 = help;
            }
            Err(error) => {
                if self.error.as_ref() == Some(&error) {return;}
                self.error = Some(error);
            }
        }
        if let Some(error) = self.error.as_ref().filter(|error| !error.is_empty()) {
            self._subtext.right().2.spans[0].text.clone_from(error);
            self._subtext.display_left(false);
        } else {
            let help = if self.error.is_none() { self.subtext.0.as_ref() } else { None };
            self._subtext.left().spans[0].text.clone_from(help.unwrap_or(&self.subtext.1));
            self._subtext.display_left(true);
        }
    }

    pub fn new(theme: &Theme, instructions: &str, input: SlotDisplay, focused: bool) -> Self {
        let layout = Column::new(24.0, Offset::Center, Size::Fit, Padding::new(64.0), None);
        let help =
            Text::new(theme, instructions, TextSize::Lg, TextStyle::Secondary, Align::Center, None);
        let error = NumericalInputError::new(theme);
        _NumericalInput {
            layout,
            inner: emitters::TextInput::new(input, focused),
            _subtext: EitherOr::new(help, error),
            error: None,
            subtext: (None, instructions.to_string()),
            autofocus: focused,
        }
    }
}

#[on_event]
impl OnEvent<NavigationChanged> for _NumericalInput {
    fn on(&mut self, _ctx: &mut Context, event: NavigationChanged) -> Vec<Box<dyn DynEvent>> {
        prism::events![event::TextInput::Focused(self.autofocus), event]
    }
}

#[derive(Clone, Debug, Component)]
pub struct NumericalInputError(Row, Icon, Text);
impl NumericalInputError {
    pub fn new(theme: &Theme) -> Self {
        let error = theme.colors().get(ptsd::Status::Danger);
        let icon = Icon::new(theme, Icons::Error, Some(error), 18.0);
        let text = Text::new(theme, "", TextSize::Lg, TextStyle::Error, Align::Center, None).fit();
        NumericalInputError(Row::center(8.0), icon, text)
    }
}

#[derive(Clone, Debug, Component)]
pub struct SlotDisplay(
    Row,
    Vec<Slot>,
    #[skip] bool,
    #[skip] Option<Number>,
    #[skip] bool,
    #[skip] Theme,
    #[skip] Option<Uuid>,
    #[skip] bool,
);
impl SlotDisplay {
    pub fn currency(theme: &Theme, preset: Option<&str>) -> Self {
        let slots = SlotDisplay::slots(theme, vec![
            SlotType::Fixed('$'),
            SlotType::InputWithDefault(String::new(), 6, '0', InputFormat::Numerical),
            SlotType::TriggersGhost('.', false),
            SlotType::TriggeredGhostInputWithDefault(String::new(), 1, '0', false),
            SlotType::TriggeredGhostInputWithDefault(String::new(), 1, '0', false),
        ], preset);
        SlotDisplay(Row::center(0.0), slots, true, None, false, theme.clone(), None, preset.is_some())
    }

    pub fn number(theme: &Theme, preset: Option<&str>) -> Self {
        let slots = SlotDisplay::slots(theme, vec![
            SlotType::InputWithDefault(String::new(), 6, '0', InputFormat::Numerical),
            SlotType::TriggersGhost('.', false),
            SlotType::TriggeredGhostInputWithDefault(String::new(), 1, '0', false),
            SlotType::TriggeredGhostInputWithDefault(String::new(), 1, '0', false),
        ], preset);
        SlotDisplay(Row::center(0.0), slots, true, None, false, theme.clone(), None, preset.is_some())
    }

    pub fn display_currency(theme: &Theme, amount: impl Into<Number>) -> Self {
        let mut number: Number = amount.into();

        let value = number.value();
        let mut display =
            SlotDisplay(Row::center(0.0), vec![], false, Some(number), true, theme.clone(), None, false);
        display.show(value);
        display
    }

    pub fn display_number(theme: &Theme, number: impl Into<Number>) -> Self {
        let mut number: Number = number.into();

        let value = number.value();
        let mut display =
            SlotDisplay(Row::center(0.0), vec![], false, Some(number), false, theme.clone(), None, false);
        display.show(value);
        display
    }

    pub fn date(theme: &Theme, preset: Option<&str>) -> Self {
        let slots = SlotDisplay::slots(theme, vec![
            SlotType::GhostInputWithDefault(String::new(), 1, 'D'),
            SlotType::GhostInputWithDefault(String::new(), 1, 'D'), SlotType::Fixed('-'),
            SlotType::GhostInputWithDefault(String::new(), 1, 'M'),
            SlotType::GhostInputWithDefault(String::new(), 1, 'M'),
        ], preset);
        SlotDisplay(Row::center(0.0), slots, true, None, false, theme.clone(), None, preset.is_some())
    }

    pub fn time(theme: &Theme, preset: Option<&str>) -> Self {
        let slots = SlotDisplay::slots(theme, vec![
            SlotType::GhostInputWithDefault(String::new(), 1, '0'),
            SlotType::GhostInputWithDefault(String::new(), 1, '0'), SlotType::Fixed(':'),
            SlotType::GhostInputWithDefault(String::new(), 1, '0'),
            SlotType::GhostInputWithDefault(String::new(), 1, '0'),
        ], preset);
        SlotDisplay(Row::center(0.0), slots, true, None, false, theme.clone(), None, preset.is_some())
    }

    pub fn slots(theme: &Theme, mut slots: Vec<SlotType>, preset: Option<&str>) -> Vec<Slot> {
        if let Some(preset) = preset {
            let decimal = slots.iter().any(|slot| matches!(slot, SlotType::TriggersGhost('.', _)));
            for ch in preset.chars() {
                if ch.is_ascii_digit() || ch == '.' && decimal {
                    assert!(SlotDisplay::edit(&mut slots, &Key::Character(ch.to_string())),
                        "Numeric preset does not fit its input");
                } else {
                    assert!(ch == ',' && decimal || slots.contains(&SlotType::Fixed(ch)),
                        "Numeric preset contains unsupported formatting");
                }
            }
        }
        slots.into_iter().map(|slot| Slot::new(theme, slot)).collect()
    }

    pub fn value(&self) -> String {
        let entered = self.1.iter().any(|slot| match &slot.2 {
            SlotType::InputWithDefault(text, ..) | SlotType::GhostInputWithDefault(text, ..)
                | SlotType::TriggeredGhostInputWithDefault(text, ..) => !text.is_empty(),
            SlotType::TriggersGhost(_, enabled) => *enabled,
            _ => false,
        });
        if !entered && (self.7 || self.1.iter().any(|slot| {
            matches!(slot.2, SlotType::GhostInputWithDefault(..))
        })) {return String::new();}
        let mut out = String::new();
        for slot in &self.1 {
            // Partial dates and times must reach validation instead of looking like an empty field.
            if let SlotType::GhostInputWithDefault(inputs, ..) = &slot.2 {
                out.push_str(inputs);
                continue;
            }
            let text = match slot.2.get_visual() {
                SlotVisual::Primary(text) | SlotVisual::Ghost(text) => text,
                SlotVisual::None => continue,
            };
            out.extend(text.chars().map(|ch| {
                if ch.is_ascii_digit() || matches!(ch, '$' | '.' | ',' | '-' | ':' | '/') {ch} else {'0'}
            }));
        }
        out
    }

    pub fn edit(slots: &mut [SlotType], key: &Key) -> bool {
        let deleting = matches!(key, Key::Delete | Key::Backspace);
        let start = if deleting {0} else {slots.iter().rposition(|slot| {
            matches!(slot, SlotType::TriggersGhost(_, true))
        }).unwrap_or(0)};
        let mut changed = false;
        for step in 0..slots.len() {
            let index = if deleting {slots.len() - 1 - step} else {step};
            if !deleting && index < start {continue;}
            match (key, &mut slots[index]) {
                (Key::Delete | Key::Backspace, SlotType::TriggersGhost(_, enabled)) if *enabled => {
                    *enabled = false;
                    changed = true;
                }
                (Key::Delete | Key::Backspace, SlotType::InputWithDefault(text, ..)
                    | SlotType::GhostInputWithDefault(text, ..)
                    | SlotType::TriggeredGhostInputWithDefault(text, ..)) => {
                    changed = text.pop().is_some();
                }
                (Key::Character(text), slot) if text.len() == 1 => {
                    let ch = text.chars().next().unwrap();
                    match slot {
                        SlotType::InputWithDefault(value, limit, _, _) if ch.is_ascii_digit() => {
                            if value == "0" {value.clear();}
                            if value.len() < *limit {value.push(ch); changed = true;}
                        }
                        SlotType::GhostInputWithDefault(value, limit, _)
                            | SlotType::TriggeredGhostInputWithDefault(value, limit, _, true)
                            if ch.is_ascii_digit() && value.len() < *limit => {
                            value.push(ch);
                            changed = true;
                        }
                        SlotType::TriggersGhost(trigger, enabled) if *trigger == ch => {
                            changed = !*enabled;
                            *enabled = true;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            if changed {break;}
        }
        let mut triggered = false;
        for slot in slots {
            match slot {
                SlotType::TriggersGhost(_, enabled) => triggered = *enabled,
                SlotType::TriggeredGhostInputWithDefault(_, _, _, enabled) => *enabled = triggered,
                _ => {}
            }
        }
        changed
    }

}
#[on_change(async {
    match &mut self.3 {
        Some(number) => number.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<f64> for SlotDisplay {
    fn on_change(&mut self, ctx: &mut Context, value: f64) {
        if self.show(value) && let Some(form) = self.6 {ctx.emit(FormEvent::Refresh(form));}
    }
}
impl SlotDisplay {
    pub fn show(&mut self, value: f64) -> bool {
        let text = if self.4 { format!("${value:.2}") } else { value.to_string() };
        if self.1.iter().map(|slot| slot.2.clone()).eq(text.chars().map(SlotType::Fixed)) {
            return false;
        }
        self.1 = text.chars().map(|c| Slot::new(&self.5, SlotType::Fixed(c))).collect();
        true
    }
}
#[on_event]
impl OnEvent<FormEvent> for SlotDisplay {
    fn on(&mut self, _ctx: &mut Context, event: FormEvent) -> Vec<Box<dyn DynEvent>> {
        if let FormEvent::Bind(form) = event {self.6 = Some(form);}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<event::TextInput> for SlotDisplay {
    fn on(&mut self, ctx: &mut Context, event: event::TextInput) -> Vec<Box<dyn DynEvent>> {
        if self.2 && let event::TextInput::Edited(key) = &event {
            let mut values = self.1.iter().map(|slot| slot.2.clone()).collect::<Vec<_>>();
            if SlotDisplay::edit(&mut values, key) {
                for (slot, value) in self.1.iter_mut().zip(values) {
                    if slot.2 == value {continue;}
                    slot.2 = value;
                    match slot.2.get_visual() {
                        SlotVisual::Primary(text) => {
                            slot.1.inner().left().spans[0].text = text;
                            slot.1.inner().display_left(true);
                            slot.1.display(true);
                        }
                        SlotVisual::Ghost(text) => {
                            slot.1.inner().right().spans[0].text = text;
                            slot.1.inner().display_left(false);
                            slot.1.display(true);
                        }
                        SlotVisual::None => slot.1.display(false),
                    }
                }
                if let Some(form) = self.6 {ctx.emit(FormEvent::Refresh(form));}
            }
        }
        prism::events![event]
    }
}

#[derive(Clone, Debug, Component)]
pub struct Slot(Stack, Opt<EitherOr<Text, Text>>, #[skip] SlotType);
impl Slot {
    pub fn new(theme: &Theme, ty: SlotType) -> Self {
        let ghost = theme.colors().get(colors::Text::Secondary);
        let (display_left, show_opt, text) = match ty.get_visual() {
            SlotVisual::Primary(s) => (true, true, s.to_string()),
            SlotVisual::Ghost(s) => (false, true, s.to_string()),
            SlotVisual::None => (true, false, String::new()),
        };

        let mut eo = EitherOr::new(
            Text::new(theme, &text, TextSize::H1, TextStyle::Heading, Align::Left, None).fit(),
            Text::new(theme, &text, TextSize::H1, TextStyle::Label(ghost), Align::Left, None).fit(),
        );

        eo.display_left(display_left);
        Slot(Stack::default(), Opt::new(eo, show_opt), ty)
    }
}
