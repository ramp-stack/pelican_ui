use prism::events::{DynEvent, ListenCallback, OnChange, on_change, OnEvent, on_event};
use prism::events::{KeyboardState, KeyboardEvent, MouseEvent, WindowEvent};
use prism::{Context, Window};
use ptsd::emitters;
use prism::drawable::{Drawable, Component, LayoutTree, Rect, Instruction, Item, Area};
use prism::drawable::shape::{Shape, Variant};
use ptsd::layout::{Stack, Column, Row, Offset, Size, Padding};
use ptsd::display::{Bin, Enum, Dismissible, DismissEdge};
use ptsd::interfaces::ShowKeyboard;
use ptsd::interactions;

use crate::theme::Theme;
use super::key::{InputKey, KeyFace, ButtonState};

#[derive(Component, Debug, Clone)]
pub struct CustomKeyboard {
    layout: Stack,
    panel: Dismissible<KeyboardBody>,
    #[skip] caps: bool,
    #[skip] keys_page: usize,
    #[skip] theme: Theme,
}
impl CustomKeyboard {
    pub fn new(ctx: &Context, theme: &Theme) -> Self {
        let color = theme.colors().get(ptsd::Background::Secondary);
        Self {
            layout: Stack::default(),
            panel: Dismissible::new(
                KeyboardBody {
                    layout: Stack::new(
                        Offset::Start, Offset::Start, Size::Fill,
                        Size::custom(|heights| heights[1]), Padding::default(),
                    ),
                    background: KeyboardBackground { color: color.into(), window: ctx.window },
                    content: Bin(
                        Stack::new(
                            Offset::Center, Offset::Start, Size::Fill, Size::Fit,
                            Padding(8.0, 22.0, 8.0, 8.0),
                        ),
                        KeyRows::new(theme, 0, false),
                    ),
                },
                DismissEdge::Bottom,
            ),
            caps: false,
            keys_page: 0,
            theme: theme.clone(),
        }
    }

    pub fn observe_mouse(&mut self, window: Window, mut event: MouseEvent, showing: bool) {
        let size = self.panel.size();
        let area = showing.then_some(Area {
            offset: (window.insets.1, window.size.1 - window.insets.2 - size.1),
            size,
        });
        if let Some(position) = &mut event.position {
            position.0 += window.insets.1;
            position.1 += window.insets.0;
        }
        // Dismissal updates its own state without cancelling the original pointer event.
        self.panel.observe(&mut event, area, None);
    }

    pub fn on_window_event(&mut self, mut event: WindowEvent, showing: bool) {
        if let WindowEvent::Resized(window) = event {self.panel.child.background.window = window;}
        let window = self.panel.child.background.window;
        let size = self.panel.size();
        let area = showing.then_some(Area {
            offset: (window.insets.1, window.size.1 - window.insets.2 - size.1),
            size,
        });
        self.panel.observe(&mut event, area, None);
    }

    pub fn reset(&mut self) {self.panel.reset();}
}
#[on_event]
impl OnEvent<KeyAction> for CustomKeyboard {
    fn on(&mut self, _ctx: &mut Context, event: KeyAction) -> Vec<Box<dyn DynEvent>> {
        match event {
            KeyAction::Capslock(caps) => self.caps = caps,
            KeyAction::Paginator(page) => self.keys_page = page,
        }
        self.panel.child.content.1 = KeyRows::new(&self.theme, self.keys_page, self.caps);
        vec![Box::new(event)]
    }
}
#[on_event]
impl OnEvent<KeyboardEvent> for CustomKeyboard {
    fn on(&mut self, _ctx: &mut Context, event: KeyboardEvent) -> Vec<Box<dyn DynEvent>> {
        if self.caps
            && matches!(
                event,
                KeyboardEvent {
                    key: prism::events::Key::Character(_),
                    state: KeyboardState::Pressed,
                    ..
                }
            )
        {
            self.caps = false;
            self.panel.child.content.1 = KeyRows::new(&self.theme, self.keys_page, self.caps);
        }
        vec![Box::new(event)]
    }
}
#[on_change(Component::listen(&mut self.panel))]
impl OnChange<ListenCallback<Dismissible<KeyboardBody>>> for CustomKeyboard {
    fn on_change(&mut self, ctx: &mut Context, callback: ListenCallback<Dismissible<KeyboardBody>>) {
        callback(&mut self.panel, ctx);
        if self.panel.advance() {
            ctx.emit(ShowKeyboard::Hide);
            ctx.emit(ptsd::events::TextInput::Focused(false));
        }
    }
}

#[derive(Debug, Clone)]
enum KeyAction {Capslock(bool), Paginator(usize),}
impl prism::events::Event for KeyAction {
    fn pass(&self, _ctx: &mut Context, children: &mut [prism::events::ChildEvent<'_, Self>]) {
        for child in children {*child.event = Some(self.clone());}
    }
}

#[derive(Component, Debug, Clone)]
struct KeyboardBody {
    layout: Stack,
    background: KeyboardBackground,
    content: Bin<Stack, KeyRows>,
}

#[derive(Component, Debug, Clone)]
struct KeyRow(Row, Vec<InputKey>);
impl KeyRow {
    pub fn new(theme: &Theme, keys: Vec<&str>, caps_on: bool) -> Self {
        let keys = keys.iter()
            .map(|k| {
                InputKey::character(
                    theme,
                    match caps_on {true => k.to_uppercase(), false => k.to_lowercase(),}.chars()
                    .next()
                    .unwrap_or_default(),
                )
            })
            .collect();
        KeyRow(Row::center(0.0), keys)
    }
}

#[derive(Component, Debug, Clone)]
struct KeyboardRow(
    Row,
    Option<Capslock>,
    Option<Paginator>,
    Option<KeyRow>,
    Option<InputKey>,
    Option<InputKey>,
);
impl KeyboardRow {
    pub fn top(theme: &Theme, num: usize, caps_on: bool) -> Self {
        let keys = match num {
            0 => vec!["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
            1 => vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
            _ => vec!["[", "]", "{", "}", "(", ")", "<", ">", "+", "="],
        };
        KeyboardRow(
            Row::center(0.0), None, None, Some(KeyRow::new(theme, keys, caps_on)), None, None,
        )
    }

    pub fn middle(theme: &Theme, num: usize, caps_on: bool) -> Self {
        let keys = match num {
            0 => vec!["a", "s", "d", "f", "g", "h", "j", "k", "l"],
            1 => vec!["/", "\\", "\"", "'", "~", ".", ",", "?", "!"],
            _ => vec!["-", ":", ";", "#", "%", "$", "&", "^", "*"],
        };
        KeyboardRow(
            Row::center(0.0), None, None, Some(KeyRow::new(theme, keys, caps_on)), None, None,
        )
    }

    pub fn bottom(theme: &Theme, num: usize, caps_on: bool) -> Self {
        let keys = match num {
            0 => vec!["z", "x", "c", "v", "b", "n", "m"],
            1 => vec!["@", "|", "`", "˚", "€", "£", "¥"],
            _ => vec!["™", "©", "•", "¶", "€", "£", "¥"],
        };
        let capslock = Capslock::new(theme, caps_on);
        let backspace = InputKey::backspace(theme, 48.0);
        KeyboardRow(
            Row::center(6.0), Some(capslock), None, Some(KeyRow::new(theme, keys, caps_on)), None,
            Some(backspace),
        )
    }

    pub fn modifier(theme: &Theme, num: usize, caps_on: bool) -> Self {
        let paginator = Paginator::new(theme, num);
        let spacebar = InputKey::spacebar(theme, caps_on);
        let newline = InputKey::newline(theme, caps_on);
        KeyboardRow(Row::center(6.0), None, Some(paginator), None, Some(spacebar), Some(newline))
    }
}

#[derive(Component, Debug, Clone)]
struct KeyRows(Column, KeyboardRow, KeyboardRow, KeyboardRow, KeyboardRow);
impl KeyRows {
    pub fn new(theme: &Theme, page: usize, caps: bool) -> Self {
        KeyRows(
            Column::new(0.0, Offset::Center, Size::Fit, Padding::default(), None),
            KeyboardRow::top(theme, page, caps), KeyboardRow::middle(theme, page, caps),
            KeyboardRow::bottom(theme, page, caps), KeyboardRow::modifier(theme, page, caps),
        )
    }
}

#[derive(Debug, Component, Clone)]
struct Capslock(Stack, interactions::Selectable);
impl Capslock {
    pub fn new(theme: &Theme, is_on: bool) -> Self {
        let key = |state| {
            interactions::Button::new(
                KeyFace::capslock(theme, state),
                None::<KeyFace>,
                None::<KeyFace>,
                None::<KeyFace>,
                None::<KeyFace>,
                move |ctx: &mut Context| {
                    ctx.emit(KeyAction::Capslock(state != ButtonState::Pressed))
                },
                false,
            )
        };
        let selected = key(ButtonState::Pressed);
        let default = key(ButtonState::Default);

        let selectable = interactions::Selectable::new(
            default, selected, is_on, true, Box::new(|_: &mut Context| {}), uuid::Uuid::new_v4(),
        );

        Capslock(Stack::default(), selectable)
    }
}

#[derive(Debug, Clone)]
struct KeyboardBackground {
    color: prism::drawable::Color,
    window: Window,
}
impl Drawable for KeyboardBackground {
    fn request_width(&mut self) -> (f32, f32) {(0.0, f32::INFINITY)}
    fn request_height(&mut self, _width: f32) -> (f32, f32) {(0.0, f32::INFINITY)}

    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), mut bound: Rect) -> Vec<Instruction> {
        let (width, height) = self.window.size;
        let safe_bottom = height - self.window.insets.2;
        let reaches_bottom = (bound.1 + bound.3 - safe_bottom).abs() <= f32::EPSILON * height;
        let mut size = layout.0;
        if height > width && reaches_bottom {
            // Extend only the paint; layout and key hit areas stay inside the safe area.
            size.1 = height - offset.1;
            bound.3 = height - bound.1;
        }
        let shape = Shape::new(size.0, size.1, self.color, Variant::Rectangle);
        vec![Instruction { offset, bound, item: Item::Shape(shape) }]
    }

    fn event(&mut self, ctx: &mut Context, _layout: &LayoutTree, _event: Box<dyn DynEvent>) {
        self.window = ctx.window;
    }
}

#[derive(Component, Debug, Clone)]
struct Paginator(Stack, emitters::Selectable<_Paginator>);
impl Paginator {
    pub fn new(theme: &Theme, page: usize) -> Self {
        let first = KeyFace::paginator(theme, 0);
        let second = KeyFace::paginator(theme, 1);
        let third = KeyFace::paginator(theme, 2);

        let selectable = _Paginator::new(page, first, second, third);

        Self(Stack::default(), emitters::Selectable::new(selectable, uuid::Uuid::new_v4()))
    }
}

#[derive(Component, Debug, Clone)]
struct _Paginator(Stack, Enum<Box<dyn Drawable>>, #[skip] usize);
impl _Paginator {
    pub fn new(page: usize, first: impl Drawable + 'static, second: impl Drawable + 'static, third: impl Drawable + 'static) -> Self {
        let start = match page {0 => "first", 1 => "second", _ => "third",};

        _Paginator(
            Stack::default(),
            Enum::new(
                vec![
                    ("first".to_string(), Box::new(first)),
                    ("second".to_string(), Box::new(second)),
                    ("third".to_string(), Box::new(third)),
                ],
                start.to_string(),
            ),
            0,
        )
    }
}
#[on_event]
impl OnEvent<ptsd::events::Selectable> for _Paginator {
    fn on(&mut self, ctx: &mut Context, event: ptsd::events::Selectable) -> Vec<Box<dyn DynEvent>> {
        if let ptsd::events::Selectable::Selected(true) = event {
            if &self.1.current() == "first" {
                self.1.display("second");
                self.2 = 1;
            } else if &self.1.current() == "second" {
                self.1.display("third");
                self.2 = 2;
            } else {self.1.display("first"); self.2 = 0;}

            ctx.hardware.trigger_haptic();
            ctx.emit(KeyAction::Paginator(self.2));
        }
        vec![Box::new(event)]
    }
}
