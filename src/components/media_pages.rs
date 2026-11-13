//! Native photo, playback, and camera presentation components.
//! Applications own media lifecycles and supply callbacks for user actions.
use prism::drawable::{Component, Drawable, Instruction, LayoutTree, Rect, text::Align};
use prism::events::{
    MouseButton, MouseEvent, MouseState, on_event, OnEvent, DynEvent, ListenCallback, ListenFuture,
};
use prism::hardware::{Image, Player};
use ptsd::{emitters, events};
use ptsd::display::Bin;
use ptsd::layout::{Stack, Offset, Padding, Row, Column, Size, Slider as SliderLayout};
use ptsd::navigation::AppPage;

use std::{
    ops::{Deref, DerefMut},
    any::Any,
};

use crate::{Context, Callback, colors};
use crate::theme::{Theme, Icons, Color};
use crate::components::{Photo, Icon, Rectangle, Circle};
use crate::components::text::{Text, TextSize, TextStyle};
use crate::components::button::GhostIconButton;
use crate::interface::general::{Header, FullScreen};
use crate::components::AspectFit as Fit;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrubPhase {Start, Move, End,}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackAction {Toggle, Scrub(f32, ScrubPhase),}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackBadge {Loading, Unplayable, Play, None,}

crate::closure_trait!(PlaybackCallback, FnMut(&mut Context, PlaybackAction));

#[derive(Debug, Component, Clone)]
pub struct PhotoPageView(Stack, FullScreen<FittedPhoto>);
impl AppPage for PhotoPageView {}

impl PhotoPageView {
    pub fn new(theme: &Theme, photo: Photo, header: Option<(Icons, Box<dyn Callback>)>) -> Self {
        let header = Header::stack(theme, "Photo", header);
        Self(Stack::fill(), FullScreen::without_footer(theme, header, FittedPhoto::new(&photo)))
    }
}

#[derive(Debug, Component, Clone)]
pub struct FittedPhoto(Fit, Image);
impl FittedPhoto {
    pub fn new(photo: &Photo) -> Self {Self(Fit::new(photo.size()), photo.image())}
}

/// Shared photo/video overlay used by public viewer components.
#[derive(Debug, Component, Clone)]
pub struct MediaBadge(Stack, Rectangle, Option<Icon>, Option<Text>);
impl MediaBadge {
    pub fn play(theme: &Theme) -> Self {
        Self(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(72.0), Size::Static(72.0),
                Padding::default(),
            ),
            Rectangle::new(Color::from_hex("000000", 67), 36.0, None),
            Some(Icon::new(theme, Icons::Play, Some(Color::white()), 40.0)),
            None,
        )
    }

    pub fn label(theme: &Theme, text: &str) -> Self {
        let around_text = |margin: f32| {
            Size::custom(move |children: Vec<(f32, f32)>| {
                let size = children.last().map(|c| c.1).unwrap_or_default() + 2.0 * margin;
                (size, size)
            })
        };
        Self(
            Stack::new(
                Offset::Center, Offset::Center, around_text(12.0), around_text(6.0),
                Padding::default(),
            ),
            Rectangle::new(Color::from_hex("000000", 67), 14.0, None),
            None,
            Some(
                Text::new(
                    theme, text, TextSize::Md, TextStyle::Label(Color::white()), Align::Left, None,
                )
                .fit(),
            ),
        )
    }
}

#[derive(Debug, Clone, Component)]
pub struct PlaybackView(Stack, FullScreen<VideoScreen, Controls>);
impl PlaybackView {
    pub fn poster(theme: &Theme, poster: &Photo, header: Option<(Icons, Box<dyn Callback>)>, on_action: Box<dyn PlaybackCallback>) -> Self {
        let header = Header::stack(theme, "Video", header);
        Self(
            Stack::fill(),
            FullScreen::new(
                theme,
                header,
                VideoScreen(ScreenBody(
                    Stack::fill(), Box::new(FittedPhoto::new(poster)),
                    Some(MediaBadge::label(theme, "Loading\u{2026}")),
                )),
                Controls::new(theme, on_action),
            ),
        )
    }
    pub fn player(theme: &Theme, title: &str, player: Player, size: (u32, u32), on_action: Box<dyn PlaybackCallback>) -> Self {
        Self(
            Stack::fill(),
            FullScreen::new(
                theme, Header::stack(theme, title, None),
                VideoScreen(ScreenBody(Stack::fill(), Box::new(Bin(Fit::new(size), player)), None)),
                Controls::new(theme, on_action),
            ),
        )
    }
    pub fn set_player(&mut self, player: Player, size: (u32, u32)) {
        self.1.content.0.1 = Box::new(Bin(Fit::new(size), player));
    }
    pub fn progress(&mut self, value: f32) {self.1.footer.content.scrubber.value = value;}
    pub fn badge(&mut self, theme: &Theme, badge: PlaybackBadge) {
        self.1.content.0.2 = match badge {
            PlaybackBadge::Loading => Some(MediaBadge::label(theme, "Loading\u{2026}")),
            PlaybackBadge::Unplayable => {
                Some(MediaBadge::label(theme, "This video can't be played here"))
            }
            PlaybackBadge::Play => Some(MediaBadge::play(theme)),
            PlaybackBadge::None => None,
        };
    }
    pub fn playing(&mut self, theme: &Theme, playing: bool) {
        self.1.footer.content.toggle.1.show(theme, playing);
    }
    pub fn position(&mut self, theme: &Theme, seconds: u64) {
        self.1.footer.content.position.1 = Text::playback_time(theme, seconds);
    }
    pub fn duration(&mut self, theme: &Theme, seconds: u64) {
        self.1.footer.content.duration.1 = Text::playback_time(theme, seconds);
    }
}

/// Camera chrome and preview. The application supplies capture and owns the camera.
#[derive(Debug, Clone, Component)]
pub struct CameraView {
    layout: Stack,
    page: FullScreen<Bin<Fit, Option<Image>>, CaptureControls>,
    #[skip] on_capture: Box<dyn Callback>,
}
impl CameraView {
    pub fn new(theme: &Theme, on_capture: Box<dyn Callback>) -> Self {
        Self {
            layout: Stack::fill(),
            page: FullScreen::new(
                theme,
                Header::stack(theme, "Camera", None),
                Bin(Fit::new((1, 1)), None),
                CaptureControls {
                    layout: Column::new(12.0, Offset::Center, Size::Fill, Padding::new(16.0), None),
                    notice: None,
                    capture: GhostIconButton::capture(theme, on_capture.clone()),
                },
            ),
            on_capture,
        }
    }
    pub fn disable(&mut self, disabled: bool) {
        self.page.footer.content.capture.1.disable(disabled);
    }
    pub fn reset(&mut self, theme: &Theme) {
        self.page.content.1 = None;
        self.page.footer.content.notice = None;
        self.page.footer.content.capture = GhostIconButton::capture(theme, self.on_capture.clone());
        self.disable(true);
    }
    pub fn preview(&mut self, image: Image) {
        self.page.content.0 = Fit::new(image.dimensions);
        self.page.content.1 = Some(image);
    }
    pub fn error(&mut self, theme: &Theme, message: &str, disabled: bool) {
        self.page.footer.content.notice = Some(Text::new(
            theme, message, TextSize::Sm, TextStyle::Secondary, Align::Center, None,
        ));
        self.page.footer.content.capture = GhostIconButton::capture(theme, self.on_capture.clone());
        self.disable(disabled);
    }
}

#[derive(Debug, Clone)]
struct VideoScreen(ScreenBody);
impl Drawable for VideoScreen {
    fn request_width(&mut self) -> (f32, f32) {self.0.request_width()}
    fn request_height(&mut self, width: f32) -> (f32, f32) {self.0.request_height(width)}
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {Drawable::layout(&mut self.0, size)}
    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        self.0.draw(layout, offset, bound)
    }
    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        // MediaBadges are visual; pointer input belongs to the fitted player.
        self.0.1.event(ctx, &layout.1[0].1, event);
    }
    fn changed(&mut self) -> ListenFuture<'_> {
        Box::pin(async move {
            let callback = Component::listen(&mut self.0).await;
            Box::new(move |target: &mut dyn Any, ctx: &mut Context| {
                callback(&mut target.downcast_mut::<Self>().unwrap().0, ctx);
            }) as ListenCallback
        })
    }
}

#[derive(Debug, Component, Clone)]
struct ScreenBody(Stack, Box<dyn Drawable>, Option<MediaBadge>);

#[derive(Debug, Component, Clone)]
struct Controls {
    layout: Row,
    toggle: emitters::Button<Bin<Stack, Toggle>>,
    position: Bin<Stack, Text>,
    scrubber: Bin<Stack, Scrubber>,
    duration: Bin<Stack, Text>,
}
impl Controls {
    pub fn new(theme: &Theme, on_action: Box<dyn PlaybackCallback>) -> Self {
        Self {
            layout: Row::new(0.0, Offset::Center, Size::Fit, Padding(0.0, 0.0, 24.0, 0.0)),
            toggle: emitters::Button::new(Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                    Padding(16.0, 4.0, 6.0, 16.0),
                ),
                Toggle::new(theme, on_action.clone()),
            )),
            position: Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fill,
                    Padding(6.0, 4.0, 6.0, 16.0),
                ),
                Text::playback_time(theme, 0),
            ),
            scrubber: Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fill,
                    Padding(6.0, 4.0, 6.0, 16.0),
                ),
                Scrubber::new(theme, on_action),
            ),
            duration: Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fill,
                    Padding(6.0, 4.0, 0.0, 16.0),
                ),
                Text::playback_time(theme, 0),
            ),
        }
    }
}

#[derive(Debug, Component, Clone)]
struct Toggle(Stack, Option<Icon>, Option<PauseBars>, #[skip] Box<dyn PlaybackCallback>);
impl Toggle {
    pub fn new(theme: &Theme, on_action: Box<dyn PlaybackCallback>) -> Self {
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(40.0), Size::Static(40.0),
            Padding::default(),
        );
        let mut toggle = Self(layout, None, None, on_action);
        toggle.show(theme, false);
        toggle
    }

    pub fn show(&mut self, theme: &Theme, playing: bool) {
        let color = theme.colors().get(colors::Text::Heading);
        self.1 = (!playing).then(|| Icon::new(theme, Icons::Play, Some(color), 28.0));
        self.2 = playing.then(|| PauseBars::new(theme));
    }
}
#[on_event]
impl OnEvent<events::Button> for Toggle {
    fn on(&mut self, ctx: &mut Context, event: events::Button) -> Vec<Box<dyn DynEvent>> {
        if let events::Button::Pressed(false) = event {(self.3)(ctx, PlaybackAction::Toggle);}
        vec![Box::new(event)]
    }
}

#[derive(Debug, Component, Clone)]
struct PauseBars(Row, Bin<Stack, Rectangle>, Bin<Stack, Rectangle>);
impl PauseBars {
    pub fn new(theme: &Theme) -> Self {
        let color = theme.colors().get(colors::Text::Heading);
        let bar = || {
            Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Static(5.0), Size::Static(18.0),
                    Padding::default(),
                ),
                Rectangle::new(color, 1.5, None),
            )
        };
        Self(Row::center(5.0), bar(), bar())
    }
}

#[derive(Debug, Component, Clone)]
struct Scrubber {
    layout: SliderLayout,
    background: Bin<Stack, Rectangle>,
    foreground: Bin<Stack, Rectangle>,
    handle: Circle,
    #[skip] dragging: bool,
    #[skip] on_action: Box<dyn PlaybackCallback>,
}
impl Scrubber {
    pub fn new(theme: &Theme, on_action: Box<dyn PlaybackCallback>) -> Self {
        let colors = theme.colors();
        let bar = |width: Size| {
            Stack::new(Offset::Start, Offset::Center, width, Size::Static(4.0), Padding::default())
        };
        Self {
            layout: SliderLayout::new(0.0, Size::Static(32.0)),
            background: Bin(
                bar(Size::Fill), Rectangle::new(colors.get(colors::Outline::Primary), 2.0, None),
            ),
            foreground: Bin(bar(Size::Fill), Rectangle::new(colors.get(colors::Brand), 2.0, None)),
            handle: Circle::new(14.0, colors.get(colors::Brand), false),
            dragging: false,
            on_action,
        }
    }
}
impl Deref for Scrubber {
    type Target = SliderLayout;
    fn deref(&self) -> &Self::Target {&self.layout}
}
impl DerefMut for Scrubber {
    fn deref_mut(&mut self) -> &mut Self::Target {&mut self.layout}
}
#[on_event]
impl OnEvent<MouseEvent> for Scrubber {
    fn on(&mut self, ctx: &mut Context, event: MouseEvent) -> Vec<Box<dyn DynEvent>> {
        let phase = match (event.state, event.position) {
            (MouseState::Pressed(MouseButton::Left), Some(_)) => {
                self.dragging = true;
                Some(ScrubPhase::Start)
            }
            (MouseState::Moved | MouseState::Scroll(..), Some(_)) if self.dragging => {
                Some(ScrubPhase::Move)
            }
            (MouseState::Released(MouseButton::Left), _) if self.dragging => {
                self.dragging = false;
                Some(ScrubPhase::End)
            }
            _ => None,
        };
        if let Some(phase) = phase {
            if let Some((x, _)) = event.position {
                self.value = self.layout.position(x).clamp(0.0, 1.0);
            }
            let value = self.value;
            (self.on_action)(ctx, PlaybackAction::Scrub(value, phase));
        }
        prism::events![event]
    }
}

#[derive(Debug, Clone, Component)]
struct CaptureControls {
    layout: Column,
    notice: Option<Text>,
    capture: GhostIconButton,
}
