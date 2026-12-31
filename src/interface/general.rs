use prism::Context;
use prism::events::DynEvent;
use prism::events::{MouseEvent, WindowEvent, OnEvent, on_event};
use prism::drawable::{Drawable, Component};
use prism::drawable::text::Align;
use ptsd::display::Bin;
use ptsd::Watch;
use ptsd::layout::{Column, Stack, Row, Padding, Offset, Size};
use ptsd::interfaces::{Body, Navigator as PTSDNavigator, ShowKeyboard};
use ptsd::navigation::{NavigationChanged, NavigationEvent, AppPage};
pub use ptsd::content::{Content, ContentInner, ContentChildren, FormEvent, AdjustScrollEvent};
pub use ptsd::navigation::Pages;

use crate::Callback;
use crate::theme::{Theme, Icons};
use crate::components::{Rectangle, ValidFn, Profile};
use crate::components::text::{TextStyle, TextSize, Text};
use crate::components::button::{GhostIconButton, PrimaryButton, SecondaryButton};
use crate::components::avatar::{Avatar, AvatarGroup, AvatarSize};
use crate::interface::system::CustomKeyboard;
use crate::interface::message_bar::MessageBar;
use crate::interface::navigation::{RootInfo, Navigator};
use crate::components::Alert;

#[derive(Component, Debug, Clone)]
pub struct Interface {
    layout: Stack,
    inner: ptsd::interfaces::Interface,
}
impl Interface {
    pub fn new(ctx: &mut Context, theme: &Theme, mut roots: Vec<RootInfo>, keyboard: Option<Box<dyn Drawable>>) -> Self {
        ctx.background = theme.colors().get(ptsd::Background::Primary).into();
        let pages: Vec<(String, Box<dyn AppPage>)> = roots.iter_mut()
            .map(|r| (r.label.to_string(), r.page.take().unwrap() as Box<dyn AppPage>))
            .collect();
        Interface {
            layout: Stack::new(
                Offset::Start, Offset::Start, Size::Fill, Size::Fill, Padding::default(),
            ),
            inner: if ctx.window.is_mobile {
                let navigator = (pages.len() > 1)
                    .then_some(Box::new(Navigator::mobile(theme, roots)) as Box<dyn PTSDNavigator>);
                ptsd::interfaces::Interface::mobile(
                    navigator, Screen::mobile(Pages::new(pages)), keyboard,
                )
            } else {
                let navigator = (pages.len() > 1).then_some(
                        Box::new(Navigator::desktop(theme, roots)) as Box<dyn PTSDNavigator>
                    );
                ptsd::interfaces::Interface::desktop(
                    navigator, Screen::desktop(theme, Pages::new(pages)),
                )
            },
        }
    }

    pub fn web(ctx: &mut Context, theme: &Theme, mut roots: Vec<RootInfo>) -> Self {
        ctx.background = theme.colors().get(ptsd::Background::Primary).into();
        let pages = roots.iter_mut()
            .map(|root| (root.label.to_string(), root.page.take().unwrap() as Box<dyn AppPage>))
            .collect();
        let navigator = (roots.len() > 1)
            .then_some(Box::new(Navigator::web(theme, roots)) as Box<dyn PTSDNavigator>);
        Self {
            layout: Stack::new(
                Offset::Start, Offset::Start, Size::Fill, Size::Fill, Padding::default(),
            ),
            inner: ptsd::interfaces::Interface::web(navigator, Screen::web(Pages::new(pages))),
        }
    }

    pub fn custom_keyboard(&mut self) -> Option<(&mut CustomKeyboard, bool)> {
        let ptsd::interfaces::Interface::Mobile { keyboard: Some(keyboard), .. } = &mut self.inner
        else {return None;};
        let showing = keyboard.is_showing();
        keyboard.inner().downcast_mut::<CustomKeyboard>().map(|keyboard| (keyboard, showing))
    }
}
#[on_event]
impl OnEvent<MouseEvent> for Interface {
    fn on(&mut self, ctx: &mut Context, event: MouseEvent) -> Vec<Box<dyn DynEvent>> {
        if let Some((keyboard, showing)) = self.custom_keyboard() {
            keyboard.observe_mouse(ctx.window, event.clone(), showing);
        }
        if matches!(event.state, prism::events::MouseState::Scroll(..)) {
            return crate::components::text::InputScroll::route(event);
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<WindowEvent> for Interface {
    fn on(&mut self, _ctx: &mut Context, event: WindowEvent) -> Vec<Box<dyn DynEvent>> {
        if let Some((keyboard, showing)) = self.custom_keyboard() {
            keyboard.on_window_event(event, showing);
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<NavigationChanged> for Interface {
    fn on(&mut self, _ctx: &mut Context, event: NavigationChanged) -> Vec<Box<dyn DynEvent>> {
        if let Some((keyboard, _)) = self.custom_keyboard() {keyboard.reset();}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<ShowKeyboard> for Interface {
    fn on(&mut self, _ctx: &mut Context, event: ShowKeyboard) -> Vec<Box<dyn DynEvent>> {
        if let Some((keyboard, _)) = self.custom_keyboard() {keyboard.reset();}
        prism::events![event]
    }
}

/// A full-window page with controls either over its content or outside its viewport.
#[derive(Debug, Component, Clone)]
pub struct FullScreen<C: Drawable + Clone, F: Drawable + Clone = Bin<Stack, Option<Rectangle>>> {
    layout: FullScreenLayout,
    background: Rectangle,
    pub content: C,
    pub header: FullScreenOverlay<Header>,
    pub footer: FullScreenOverlay<F>,
}
impl<C: Drawable + Clone, F: Drawable + Clone> AppPage for FullScreen<C, F> {}

impl<C: Drawable + Clone, F: Drawable + Clone> FullScreen<C, F> {
    pub fn new(theme: &Theme, header: Header, content: C, footer: F) -> Self {
        Self {
            layout: FullScreenLayout::default(),
            background: Rectangle::new(crate::theme::Color::black(), 0.0, None),
            content,
            header: FullScreenOverlay::new(theme, header),
            footer: FullScreenOverlay::new(theme, footer),
        }
    }
}
impl<C: Drawable + Clone> FullScreen<C> {
    pub fn without_footer(theme: &Theme, header: Header, content: C, inset: bool) -> Self {
        let footer = Bin(Stack::default(), None);
        Self {
            layout: FullScreenLayout { inset, ..FullScreenLayout::default() },
            background: Rectangle::new(crate::theme::Color::black(), 0.0, None),
            content,
            header: FullScreenOverlay::new(theme, header),
            footer: FullScreenOverlay::new(theme, footer),
        }
    }
}

/// A translucent surface keeps controls readable over both light and dark media.
#[derive(Debug, Component, Clone)]
pub struct FullScreenOverlay<D: Drawable + Clone> {
    layout: Stack,
    background: Rectangle,
    pub content: D,
}
impl<D: Drawable + Clone> FullScreenOverlay<D> {
    pub fn new(theme: &Theme, content: D) -> Self {
        let mut color: prism::drawable::Color =
            theme.colors().get(ptsd::Background::Primary).into();
        color.3 = 200;
        Self {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::custom(|_| (0.0, f32::MAX)),
                Size::custom(|children| (children[1].0, children[1].0)),
                Padding::default(),
            ),
            background: Rectangle::new(crate::theme::Color::from_canvas(color), 0.0, None),
            content,
        }
    }
}

#[derive(Debug, Component, Clone)]
pub struct Page {
    layout: Column,
    pub header: Header,
    pub content: Bin<Stack, Content>,
    pub bumper: Option<Bumper>,
}
impl Page {
    pub fn new(header: Header, content: Content, bumper: Option<Bumper>) -> Self {
        Page {
            layout: Column::prioritized(12.0, Offset::Center, Size::Fill, Padding::default(), None, 2),
            header,
            content: Bin(Stack::new(
                Offset::Center, Offset::Center,
                Size::custom(|widths| (widths[0].0.min(375.0), 375.0)), Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ), content),
            bumper,
        }
    }

    pub fn edge_to_edge(header: Header, content: Content, bumper: Option<Bumper>) -> Self {
        Page {
            layout: Column::prioritized(0.0, Offset::Center, Size::Fill, Padding::default(), None, 2),
            header, content: Bin(Stack::fill(), content), bumper,
        }
    }
}
#[on_event]
impl OnEvent<FormEvent> for Page {
    fn on(&mut self, _ctx: &mut Context, event: FormEvent) -> Vec<Box<dyn DynEvent>> {
        if let FormEvent::Validated {id, valid} = event && id == self.content.id()
            && let Some(bumper) = &mut self.bumper
        {
            bumper.disable(!valid);
        }
        prism::events![event]
    }
}

#[derive(Debug, Component, Clone)]
pub struct Header {
    layout: Row,
    pub left: HeaderIcon,
    pub center: Box<dyn Drawable>,
    pub right: HeaderIcon,
}
impl Header {
    pub fn home(theme: &Theme, title: &str, icon: Option<(Icons, Box<dyn Callback>)>) -> Self {
        Header::home_with_badge(theme, title, icon, false.into())
    }

    pub fn home_with_badge(theme: &Theme, title: &str, icon: Option<(Icons, Box<dyn Callback>)>, badge: Watch<bool>) -> Header {
        let text =
            Text::new(theme, title, TextSize::H3, TextStyle::Heading, Align::Center, None);


        let right: Option<(Icons, Box<dyn Callback>)> = icon;
        let height =
            Size::custom(|heights| (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0));
        Header {
            layout: Row::new(0.0, Offset::Center, height, Padding::default()),
            left: HeaderIcon::new(theme, None, Padding(24.0, 16.0, 16.0, 16.0)),
            center: Box::new(text),
            right: HeaderIcon::with_badge(theme, right, Padding(16.0, 16.0, 24.0, 16.0), badge),
        }
    }

    pub fn home_leading(theme: &Theme, title: &str, icon: Option<(Icons, Box<dyn Callback>)>) -> Self {
        Header::home_leading_with_badge(theme, title, icon, false.into())
    }

    pub fn home_leading_with_badge(theme: &Theme, title: &str, icon: Option<(Icons, Box<dyn Callback>)>, badge: Watch<bool>) -> Header {
        let text =
            Text::new(theme, title, TextSize::H3, TextStyle::Heading, Align::Center, None);

        let left: Option<(Icons, Box<dyn Callback>)> = icon;

        let height =
            Size::custom(|heights| (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0));
        Header {
            layout: Row::new(0.0, Offset::Center, height, Padding::default()),
            left: HeaderIcon::with_badge(theme, left, Padding(24.0, 16.0, 16.0, 16.0), badge),
            center: Box::new(text),
            right: HeaderIcon::new(theme, None, Padding(16.0, 16.0, 24.0, 16.0)),
        }
    }

    pub fn stack(theme: &Theme, title: &str, icon: Option<(Icons, Box<dyn Callback>)>) -> Self {
        Header::stack_with_badge(theme, title, icon, false.into())
    }

    pub fn stack_with_badge(theme: &Theme, title: &str, icon: Option<(Icons, Box<dyn Callback>)>, badge: Watch<bool>) -> Header {
        let closure = |ctx: &mut Context, _: &Theme| ctx.emit(NavigationEvent::Pop);
        let text =
            Text::new(theme, title, TextSize::H4, TextStyle::Heading, Align::Center, None);

        let left: Option<(Icons, Box<dyn Callback>)> = Some((Icons::Left, Box::new(closure)));
        let right: Option<(Icons, Box<dyn Callback>)> = icon;
        let height =
            Size::custom(|heights| (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0));
        Header {
            layout: Row::new(0.0, Offset::Center, height, Padding::default()),
            left: HeaderIcon::new(theme, left, Padding(24.0, 16.0, 16.0, 16.0)),
            center: Box::new(text),
            right: HeaderIcon::with_badge(theme, right, Padding(16.0, 16.0, 24.0, 16.0), badge),
        }
    }

    pub fn stack_end(theme: &Theme, title: &str) -> Self {
        let closure = move |ctx: &mut Context, _: &Theme| ctx.emit(NavigationEvent::Reset);
        let text =
            Text::new(theme, title, TextSize::H4, TextStyle::Heading, Align::Center, None);

        let left: Option<(Icons, Box<dyn Callback>)> = Some((Icons::Close, Box::new(closure)));

        let height =
            Size::custom(|heights| (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0));
        Header {
            layout: Row::new(0.0, Offset::Center, height, Padding::default()),
            left: HeaderIcon::new(theme, left, Padding(24.0, 16.0, 16.0, 16.0)),
            center: Box::new(text),
            right: HeaderIcon::new(theme, None, Padding(16.0, 16.0, 24.0, 16.0)),
        }
    }

    pub fn messaging(theme: &Theme, title: String, profiles: Vec<Profile>, exact_len: usize, info: Option<Box<dyn Callback>>) -> Self {
        let closure = move |ctx: &mut Context, _: &Theme| {
            (0..exact_len).for_each(|_| ctx.emit(NavigationEvent::Pop))
        };

        let center = MessageHeader::new(theme, title, profiles);
        let left: Option<(Icons, Box<dyn Callback>)> = Some((Icons::Left, Box::new(closure)));
        let right: Option<(Icons, Box<dyn Callback>)> = info.map(|action| (Icons::Info, action));
        let height =
            Size::custom(|heights| (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0));
        Header {
            layout: Row::new(0.0, Offset::Center, height, Padding::default()),
            left: HeaderIcon::new(theme, left, Padding(24.0, 16.0, 16.0, 16.0)),
            center: Box::new(center),
            right: HeaderIcon::new(theme, right, Padding(16.0, 16.0, 24.0, 16.0)),
        }
    }

    pub fn messaging_with_avatar(
        theme: &Theme, title: String, profiles: Vec<Profile>,
        avatar: Option<crate::components::avatar::AvatarContent>, exact_len: usize,
        info: Option<Box<dyn Callback>>,
    ) -> Self {
        let center: Box<dyn Drawable> = match avatar {
            Some(avatar) => Box::new(Bin(
                Column::center(8.0),
                (
                    Avatar::new(theme, avatar, None, AvatarSize::Sm, None),
                    Text::new(
                        theme, &title, TextSize::H4, TextStyle::Heading, Align::Center, None,
                    ),
                ),
            )),
            None => Box::new(MessageHeader::new(theme, title, profiles)),
        };
        Header {
            layout: Row::new(0.0, Offset::Center, Size::custom(|heights| {
                (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0)
            }), Padding::default()),
            left: HeaderIcon::new(theme, Some((Icons::Left, Box::new(move |ctx: &mut Context, _: &Theme| {
                (0..exact_len).for_each(|_| ctx.emit(NavigationEvent::Pop));
            }))), Padding(24.0, 16.0, 16.0, 16.0)),
            center,
            right: HeaderIcon::new(theme, info.map(|action| (Icons::Info, action)),
                Padding(16.0, 16.0, 24.0, 16.0)),
        }
    }

    pub fn new(theme: &Theme, center: impl Drawable, left: Option<(Icons, Box<dyn Callback>)>, right: Option<(Icons, Box<dyn Callback>)>) -> Self {
        let height =
            Size::custom(|heights| (heights[1].0.max(48.0) + 32.0, heights[1].1.max(48.0) + 32.0));
        Header {
            layout: Row::new(0.0, Offset::Center, height, Padding::default()),
            left: HeaderIcon::new(theme, left, Padding(24.0, 16.0, 16.0, 16.0)),
            center: Box::new(center),
            right: HeaderIcon::new(theme, right, Padding(16.0, 16.0, 24.0, 16.0)),
        }
    }
}

#[derive(Debug, Clone, Component)]
pub struct MessageHeader(Column, AvatarGroup, Text);
impl MessageHeader {
    pub fn new(theme: &Theme, title: String, profiles: Vec<Profile>) -> Self {
        let text =
            Text::new(theme, &title, TextSize::H4, TextStyle::Heading, Align::Center, None);
        let avatars = profiles.iter().map(|p| p.pfp.clone()).collect::<Vec<_>>();
        MessageHeader(Column::center(8.0), AvatarGroup::new(theme, avatars), text)
    }
}

#[derive(Debug, Component, Clone)]
pub struct HeaderIcon {
    layout: Stack,
    pub icon: Option<GhostIconButton>,
}
impl HeaderIcon {
    pub fn new(theme: &Theme, icon: Option<(Icons, Box<dyn Callback>)>, padding: Padding) -> Self {
        HeaderIcon::with_badge(theme, icon, padding, false.into())
    }

    pub fn with_badge(theme: &Theme, icon: Option<(Icons, Box<dyn Callback>)>, padding: Padding, badge: Watch<bool>) -> HeaderIcon {
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(48.0), Size::custom(|_| (48.0, f32::MAX)),
            padding,
        );
        let icon = icon.map(|(icon, action)| {
            GhostIconButton::with_badge(theme, icon, layout.clone(), action, badge)
        });
        HeaderIcon { layout: if icon.is_some() { Stack::default() } else { layout }, icon }
    }
}

#[derive(Component, Debug, Clone)]
pub struct Bumper {
    layout: Stack,
    background: Bin<Stack, Rectangle>,
    content: BumperContent,
}
impl Bumper {
    pub fn home(
        theme: &Theme, first: Option<(String, Box<dyn Callback>)>,
        second: Option<(String, Box<dyn Callback>)>, disabled: bool,
    ) -> Self {
        let actions: Vec<_> = [first, second].into_iter().flatten().collect();
        let count = actions.len();
        let content = actions.into_iter().enumerate()
            .map(|(index, (label, action))| {
                Box::new(PrimaryButton::new(
                    theme,
                    &label,
                    Stack::new(
                        Offset::Center,
                        Offset::Center,
                        Size::Fit,
                        Size::Fit,
                        Padding(
                            if index == 0 {24.0} else {8.0}, 16.0,
                            if index + 1 == count {24.0} else {8.0}, 16.0,
                        ),
                    ),
                    action, disabled,
                )) as Box<dyn Drawable>
            })
            .collect();
        let background = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ),
            Rectangle::new(theme.colors().get(ptsd::Background::Primary), 0.0, None),
        );
        let width = Size::custom(|widths| (widths[0].0.min(423.0), 423.0));
        let height = Size::custom(|heights| heights[1]);
        let layout = Stack::new(Offset::Center, Offset::Start, width, height, Padding::default());
        Bumper { layout, background, content: BumperContent::new(content, Padding::default()) }
    }

    pub fn stack(
        theme: &Theme, label: Option<&str>,
        on_click: impl FnMut(&mut Context, &Theme) + Clone + 'static,
        secondary: Option<(String, Box<dyn Callback>)>, disabled: bool,
    ) -> Self {
        let count = if secondary.is_some() { 2 } else { 1 };
        let mut content = vec![Box::new(PrimaryButton::new(
            theme,
            label.unwrap_or("Continue"),
            Stack::new(
                Offset::Center,
                Offset::Center,
                Size::Fit,
                Size::Fit,
                Padding(24.0, 16.0, if count == 1 { 24.0 } else { 8.0 }, 16.0),
            ),
            on_click, disabled,
        )) as Box<dyn Drawable>];
        if let Some((label, action)) = secondary {
            content.push(Box::new(SecondaryButton::large(
                theme,
                &label,
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                    Padding(8.0, 16.0, 24.0, 16.0),
                ),
                action,
            )));
        }
        let background = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ),
            Rectangle::new(theme.colors().get(ptsd::Background::Primary), 0.0, None),
        );
        let width = Size::custom(|widths| (widths[0].0.min(423.0), 423.0));
        let height = Size::custom(|heights| heights[1]);
        let layout = Stack::new(Offset::Center, Offset::Start, width, height, Padding::default());
        Bumper { layout, background, content: BumperContent::new(content, Padding::default()) }
    }

    pub fn stack_end(theme: &Theme, exact_pages: Option<usize>) -> Self {
        let closure = move |ctx: &mut Context, _: &Theme| match exact_pages {
            Some(num) => (0..num).for_each(|_| ctx.emit(NavigationEvent::Pop)),
            None => ctx.emit(NavigationEvent::Reset),
        };

        let content = SecondaryButton::large(
            theme,
            "Done",
            Stack::new(
                Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                Padding(24.0, 16.0, 24.0, 16.0),
            ),
            closure,
        );
        let background = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ),
            Rectangle::new(theme.colors().get(ptsd::Background::Primary), 0.0, None),
        );
        let width = Size::custom(|widths| (widths[0].0.min(423.0), 423.0));
        let height = Size::custom(|heights| heights[1]);
        let layout = Stack::new(Offset::Center, Offset::Start, width, height, Padding::default());
        Bumper {
            layout,
            background,
            content: BumperContent::new(vec![Box::new(content)], Padding::default()),
        }
    }

    pub fn input(
        theme: &Theme, placeholder: &str, prepare: Option<ptsd::input::PrepareFn>,
        on_submit: impl ptsd::input::SendFn, valid: impl ValidFn,
    ) -> Self {
        Bumper::composer(theme, placeholder, prepare, on_submit, valid, true)
    }

    pub fn text_input(
        theme: &Theme, placeholder: &str,
        on_submit: impl ptsd::input::SendFn, valid: impl ValidFn,
    ) -> Self {
        Bumper::composer(theme, placeholder, None, on_submit, valid, false)
    }

    pub fn message_bar(&mut self) -> Option<&mut MessageBar> {
        self.content.children.1.first_mut().and_then(|child| child.downcast_mut::<MessageBar>())
    }

    pub fn alert(theme: &Theme, message: &str, action: Option<crate::components::button::ActionData>) -> Self {
        let background = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ),
            Rectangle::new(theme.colors().get(ptsd::Background::Primary), 0.0, None),
        );
        let width = Size::custom(|widths| (widths[0].0.min(423.0), 423.0));
        let height = Size::custom(|heights| heights[1]);
        let layout = Stack::new(Offset::Center, Offset::Start, width, height, Padding::default());
        let alert = Alert::new(theme, message, action);
        Bumper {
            layout,
            background,
            content: BumperContent::new(vec![Box::new(alert)], Padding(24.0, 16.0, 24.0, 16.0)),
        }
    }

    pub fn set_alert(&mut self, alert: Option<Alert>) {
        self.content.alert = alert.map(|alert| Bin(Stack::new(
            Offset::Center, Offset::Center, Size::Fill, Size::Fit,
            Padding(24.0, 0.0, 24.0, 0.0),
        ), alert));
    }

    pub fn on_click(&mut self) -> Vec<&mut Box<dyn ptsd::utils::Callback>> {
        self.content.children.1.iter_mut()
            .filter_map(|child| child.downcast_mut::<PrimaryButton>().map(|b| b.1.on_click()))
            .collect::<Vec<_>>()
    }

    pub fn disable(&mut self, disable: bool) {
        for child in &mut self.content.children.1 {
            if let Some(button) = child.downcast_mut::<PrimaryButton>() {button.1.disable(disable);}
        }
    }

    pub fn default(theme: &Theme) -> Self {
        let first: Option<(String, Box<dyn Callback>)> = Some((
            "Press me".to_string(),
            Box::new(|_: &mut Context, _: &Theme| println!("Pressed....")),
        ));
        let second: Option<(String, Box<dyn Callback>)> = Some((
            "No Press me".to_string(),
            Box::new(|_: &mut Context, _: &Theme| println!("Pressed....")),
        ));
        let actions: Vec<_> = [first, second].into_iter().flatten().collect();
        let count = actions.len();
        let content = actions.into_iter().enumerate()
            .map(|(index, (label, action))| {
                Box::new(PrimaryButton::new(
                    theme,
                    &label,
                    Stack::new(
                        Offset::Center,
                        Offset::Center,
                        Size::Fit,
                        Size::Fit,
                        Padding(
                            if index == 0 {24.0} else {8.0}, 16.0,
                            if index + 1 == count {24.0} else {8.0}, 16.0,
                        ),
                    ),
                    action, false,
                )) as Box<dyn Drawable>
            })
            .collect();
        let background = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ),
            Rectangle::new(theme.colors().get(ptsd::Background::Primary), 0.0, None),
        );
        let width = Size::custom(|widths| (widths[0].0.min(423.0), 423.0));
        let height = Size::custom(|heights| heights[1]);
        let layout = Stack::new(Offset::Center, Offset::Start, width, height, Padding::default());
        Bumper { layout, background, content: BumperContent::new(content, Padding::default()) }
    }

    fn composer(
        theme: &Theme, placeholder: &str, prepare: Option<ptsd::input::PrepareFn>,
        on_submit: impl ptsd::input::SendFn,
        valid: impl ValidFn, attachments: bool,
    ) -> Self {
        let padding = Padding(24.0, 16.0, 24.0, 8.0);
        let bar = if attachments {MessageBar::new(theme, placeholder, padding.3, prepare, on_submit, valid)}
            else {MessageBar::text_input(theme, placeholder, padding.3, on_submit, valid)};
        let background = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fill,
                Padding(24.0, 0.0, 24.0, 0.0),
            ),
            Rectangle::new(theme.colors().get(ptsd::Background::Primary), 0.0, None),
        );
        let width = Size::custom(|widths| (widths[0].0.min(423.0), 423.0));
        let height = Size::custom(|heights| heights[1]);
        let layout = Stack::new(Offset::Center, Offset::Start, width, height, Padding::default());
        let content = BumperContent::new(vec![Box::new(bar)], padding);
        Bumper { layout, background, content }
    }
}

#[derive(Debug, Component, Clone)]
pub struct BumperContent {
    layout: Column,
    alert: Option<Bin<Stack, Alert>>,
    children: Bin<Row, Vec<Box<dyn Drawable>>>,
}
impl BumperContent {
    pub fn new(children: Vec<Box<dyn Drawable>>, padding: Padding) -> Self {
        BumperContent {
            layout: Column::new(0.0, Offset::Center, Size::Fit, Padding::default(), None),
            alert: None,
            children: Bin(Row::new(0.0, Offset::Center, Size::Fit, padding), children),
        }
    }
}

#[derive(Debug, Clone)]
pub enum InterfaceEvent {FocusTextInput(bool),}
impl prism::events::Event for InterfaceEvent {
    fn pass(&self, _ctx: &mut Context, children: &mut [prism::events::ChildEvent<'_, Self>]) {
        for child in children {*child.event = Some(self.clone());}
    }
}

#[derive(Debug, Component, Clone)]
pub struct Screen(Stack, Pages, Option<Bin<Stack, Rectangle>>);
impl Screen {
    pub fn desktop(theme: &Theme, pages: Pages) -> Self {
        let color = theme.colors().get(ptsd::Outline::Secondary);
        let line_layout = Stack::new(
            Offset::default(), Offset::default(), Size::Static(1.0), Size::Fill, Padding::default(),
        );
        let border = Bin(line_layout, Rectangle::new(color, 0.0, None));

        Screen(Stack::default(), pages, Some(border))
    }

    pub fn mobile(pages: Pages) -> Self {Screen(Stack::default(), pages, None)}

    pub fn web(pages: Pages) -> Self {Screen(Stack::default(), pages, None)}
}
#[on_event]
impl OnEvent<NavigationEvent> for Screen {
    fn on(&mut self, _ctx: &mut Context, mut event: NavigationEvent) -> Vec<Box<dyn DynEvent>> {
        if let NavigationEvent::Push(_, excluded) = &mut event {*excluded = vec![1];}
        prism::events![event]
    }
}
impl Body for Screen {
    fn pages(&mut self) -> &mut Pages {&mut self.1}
}

#[derive(Debug, Clone, Default)]
struct FullScreenLayout {
    header: f32,
    footer: f32,
    inset: bool,
}
impl prism::drawable::Layout for FullScreenLayout {
    fn request_width(&mut self, _: Vec<(f32, f32)>) -> (f32, f32) {(0.0, f32::MAX)}
    fn assign_width(&mut self, width: f32) -> Vec<f32> {vec![width; 4]}
    fn request_height(&mut self, _: f32, children: Vec<(f32, f32)>) -> (f32, f32) {
        self.header = children[2].0;
        self.footer = children[3].0;
        (0.0, f32::MAX)
    }
    fn layout(&mut self, size: (f32, f32)) -> Vec<prism::drawable::Area> {
        let header = self.header.min(size.1);
        let footer = self.footer.min((size.1 - header).max(0.0));
        let content = match self.inset {
            true => prism::drawable::Area {
                offset: (0.0, header), size: (size.0, size.1 - header - footer),
            },
            false => prism::drawable::Area { offset: (0.0, 0.0), size },
        };
        // Restrict overlay hit areas to their strips so media still receives pointer events.
        vec![
            prism::drawable::Area { offset: (0.0, 0.0), size },
            content,
            prism::drawable::Area { offset: (0.0, 0.0), size: (size.0, header) },
            prism::drawable::Area { offset: (0.0, size.1 - footer), size: (size.0, footer) },
        ]
    }
}
