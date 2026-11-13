use prism::Context;
use prism::drawable::text::Align;
use prism::drawable::{Component, Drawable};
use prism::events::{DynEvent, Key, KeyboardEvent, KeyboardState, Modifiers, OnEvent, on_event};
use prism::events::{MouseEvent, MouseState, MouseButton, WindowEvent, Timer, OnChange, on_change};
use ptsd::interactions;
use ptsd::layout::{Stack, Row, Offset, Size, Padding};
use ptsd::display::Bin;

use std::time::{Duration, Instant};

use crate::theme::{Theme, Color, Icons};
use crate::components::{Rectangle, Icon};
use crate::components::text::{Text, TextStyle, TextSize};

#[derive(Debug, Component, Clone)]
pub struct InputKey(Stack, interactions::Button, #[skip] Option<Repeat>);
impl InputKey {
    pub fn press(ctx: &mut Context, key: Key) {
        ctx.emit(KeyboardEvent {
            key,
            state: KeyboardState::Pressed,
            modifiers: Modifiers::default(),
        });
    }

    pub fn backspace(theme: &Theme, height: f32) -> Self {
        let face = |alpha| {
            Backspace(
                Stack::new(
                    Offset::Center, Offset::Center, Size::custom(|widths| (widths[1].0, 42.0)),
                    Size::Static(height), Padding(3.0, 6.0, 3.0, 6.0),
                ),
                Rectangle::new(Color::from_hex("ffffff", alpha), 4.0, None),
                Icon::new(theme, Icons::Backspace, Some(Color::white()), 36.0),
            )
        };

        let default = face(40);
        let pressed = face(57);
        let key: Key = Key::Backspace;

        let held = Some(Repeat {
            started: Instant::now(),
            timer: Timer::default(),
            key: key.clone(),
        });
        Self(
            Stack::default(),
            interactions::Button::new(
                default, None::<Icon>, Some(pressed), None::<Icon>, None::<Icon>,
                move |ctx: &mut Context| InputKey::press(ctx, key.clone()), false,
            ),
            held,
        )
    }
}
#[on_event]
impl OnEvent<MouseEvent> for InputKey {
    fn on(&mut self, _ctx: &mut Context, event: MouseEvent) -> Vec<Box<dyn DynEvent>> {
        if let Some(hold) = &mut self.2 {
            match event.state {
                MouseState::Pressed(MouseButton::Left) if event.position.is_some() => {
                    hold.started = Instant::now();
                    hold.timer.reset(Duration::from_millis(500));
                }
                MouseState::Released(_) => hold.timer.cancel(),
                MouseState::Moved if event.position.is_none() => hold.timer.cancel(),
                _ => {}
            }
        }
        vec![Box::new(event)]
    }
}
#[on_event]
impl OnEvent<WindowEvent> for InputKey {
    fn on(&mut self, _ctx: &mut Context, event: WindowEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, WindowEvent::Focused(false)) && let Some(hold) = &mut self.2
        {
            hold.timer.cancel();
        }
        vec![Box::new(event)]
    }
}
#[on_change(async {
    match &mut self.2 {
        Some(repeat) => repeat.timer.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<()> for InputKey {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {
        let hold = self.2.as_mut().unwrap();
        let interval = if hold.started.elapsed() >= Duration::from_secs(2) { 35 } else { 80 };
        hold.timer.reset(Duration::from_millis(interval));
        InputKey::press(ctx, hold.key.clone());
    }
}
impl InputKey {
    pub fn character(theme: &Theme, character: char) -> Self {
        let default = KeyFace::character(theme, &character.to_string(), ButtonState::Default, true);
        let pressed = KeyFace::character(theme, &character.to_string(), ButtonState::Pressed, true);

        let key: Key = prism::events::Key::Character(character.to_string());

        let held = None;
        Self(
            Stack::default(),
            interactions::Button::new(
                default, None::<Icon>, Some(pressed), None::<Icon>, None::<Icon>,
                move |ctx: &mut Context| InputKey::press(ctx, key.clone()), false,
            ),
            held,
        )
    }

    pub fn spacebar(theme: &Theme, caps: bool) -> Self {
        let default = KeyFace::spacebar(theme, caps, ButtonState::Default);
        let pressed = KeyFace::spacebar(theme, caps, ButtonState::Pressed);
        let key: Key = prism::events::Key::Space;

        let held = None;
        Self(
            Stack::default(),
            interactions::Button::new(
                default, None::<Icon>, Some(pressed), None::<Icon>, None::<Icon>,
                move |ctx: &mut Context| InputKey::press(ctx, key.clone()), false,
            ),
            held,
        )
    }

    pub fn newline(theme: &Theme, caps: bool) -> Self {
        let default = KeyFace::newline(theme, caps, ButtonState::Default, "return");
        let pressed = KeyFace::newline(theme, caps, ButtonState::Pressed, "return");
        let key: Key = prism::events::Key::Enter;

        let held = None;
        Self(
            Stack::default(),
            interactions::Button::new(
                default, None::<Icon>, Some(pressed), None::<Icon>, None::<Icon>,
                move |ctx: &mut Context| InputKey::press(ctx, key.clone()), false,
            ),
            held,
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ButtonState {Default, Pressed,}

#[derive(Component, Debug, Clone)]
pub enum KeyFace {
    Character { layout: Stack, background: Option<Rectangle>, text: Bin<Stack, Text> },
    Spacebar { layout: Stack, background: Rectangle, text: Text },
    Capslock { layout: Stack, background: Rectangle, icon: Icon },
    Paginator { layout: Stack, background: Rectangle, content: Box<dyn Drawable> },
    Newline { layout: Stack, background: Rectangle, text: Text },
}
impl KeyFace {
    pub fn character(theme: &Theme, character: &str, state: ButtonState, background: bool) -> Self {
        KeyFace::Character {
            layout: Stack::new(
                Offset::Center, Offset::End, Size::Static(30.0), Size::Static(48.0),
                Padding(3.0, 6.0, 3.0, 6.0),
            ),
            background: background.then_some(Rectangle::new(
                match state {
                    ButtonState::Default => Color::from_hex("ffffff", 40),
                    ButtonState::Pressed => Color::from_hex("ffffff", 57),
                },
                4.0,
                None,
            )),
            text: Bin(
                Stack::new(
                    Offset::default(), Offset::default(), Size::default(), Size::default(),
                    Padding(0.0, 0.0, 0.0, 10.0),
                ),
                Text::new(theme, character, TextSize::Xl, TextStyle::Keyboard, Align::Left, None)
                    .fit(),
            ),
        }
    }

    pub fn spacebar(theme: &Theme, caps_on: bool, state: ButtonState) -> Self {
        KeyFace::Spacebar {
            layout: Stack::new(
                Offset::Center, Offset::Center,
                Size::custom(|widths: Vec<(f32, f32)>| (widths[1].1, f32::MAX)), Size::Static(48.0),
                Padding(3.0, 6.0, 3.0, 6.0),
            ),
            background: Rectangle::new(
                match state {
                    ButtonState::Default => Color::from_hex("ffffff", 40),
                    ButtonState::Pressed => Color::from_hex("ffffff", 57),
                },
                4.0,
                None,
            ),
            text: Text::new(
                theme, match caps_on {true => "SPACE", false => "space",}, TextSize::Md,
                TextStyle::Keyboard, Align::Left, None,
            )
            .fit(),
        }
    }

    pub fn newline(theme: &Theme, caps_on: bool, state: ButtonState, label: &str) -> Self {
        KeyFace::Newline {
            layout: Stack::new(
                Offset::Center, Offset::Center,
                Size::custom(|widths: Vec<(f32, f32)>| (widths[1].1, 92.0)), Size::Static(48.0),
                Padding(3.0, 6.0, 3.0, 6.0),
            ),
            background: Rectangle::new(
                match state {
                    ButtonState::Default => Color::from_hex("ffffff", 40),
                    ButtonState::Pressed => Color::from_hex("ffffff", 57),
                },
                4.0,
                None,
            ),
            text: Text::new(
                theme, &match caps_on {true => label.to_uppercase(), false => label.to_string(),},
                TextSize::Md, TextStyle::Keyboard, Align::Left, None,
            )
            .fit(),
        }
    }

    pub fn capslock(theme: &Theme, state: ButtonState) -> Self {
        let icon = match state {
            ButtonState::Default => Icons::Capslock,
            ButtonState::Pressed => Icons::CapslockOn,
        };

        KeyFace::Capslock {
            layout: Stack::new(
                Offset::Center, Offset::Center,
                Size::custom(|widths: Vec<(f32, f32)>| (widths[1].0, 42.0)), Size::Static(48.0),
                Padding(3.0, 6.0, 3.0, 6.0),
            ),
            background: Rectangle::new(Color::from_hex("ffffff", 40), 4.0, None),
            icon: Icon::new(theme, icon, Some(Color::white()), 36.0),
        }
    }

    pub fn paginator(theme: &Theme, page: usize) -> Self {
        KeyFace::Paginator {
            layout: Stack::new(
                Offset::Center, Offset::Center,
                Size::custom(|widths: Vec<(f32, f32)>| (widths[1].1, 92.0)), Size::Static(48.0),
                Padding(3.0, 6.0, 3.0, 6.0),
            ),
            background: Rectangle::new(Color::from_hex("ffffff", 40), 4.0, None),
            content: Box::new(PaginatorContent::new(theme, page)),
        }
    }
}

#[derive(Debug, Clone)]
struct Repeat {
    started: Instant,
    timer: Timer,
    key: Key,
}

#[derive(Component, Debug, Clone)]
struct Backspace(Stack, Rectangle, Icon);

#[derive(Debug, Component, Clone)]
struct PaginatorContent(Row, Text, Text, Text);
impl PaginatorContent {
    pub fn new(theme: &Theme, page: usize) -> Self {
        let (highlight, dim) = (TextStyle::Keyboard, TextStyle::Secondary);

        let styles = match page {
            0 => (highlight, dim, dim),
            1 => (dim, highlight, dim),
            _ => (dim, dim, highlight),
        };

        PaginatorContent(
            Row::center(1.0),
            Text::new(theme, "•", TextSize::H2, styles.0, Align::Left, None).fit(),
            Text::new(theme, "•", TextSize::H2, styles.1, Align::Left, None).fit(),
            Text::new(theme, "•", TextSize::H2, styles.2, Align::Left, None).fit(),
        )
    }
}
