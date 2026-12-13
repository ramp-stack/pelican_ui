//! Native photo, playback, and camera presentation components.
//! Applications own media lifecycles and supply callbacks for user actions.
use prism::drawable::{Component, Drawable, Instruction, LayoutTree, Rect, text::Align};
use prism::events::{
    MouseButton, MouseEvent, MouseState, WindowEvent, on_event, OnEvent,
    DynEvent, ListenCallback, ListenFuture,
};
use prism::hardware::{Image, Player};
use ptsd::{emitters, events};
pub use ptsd::media::{ScrubPhase, PlaybackAction, PlaybackBadge};
use ptsd::display::Bin;
use ptsd::layout::{Stack, Offset, Padding, Row, Column, Size, Slider as SliderLayout};

use std::{
    ops::{Deref, DerefMut},
    any::Any,
};

use crate::{Context, Callback, colors};
use crate::theme::{Theme, Icons, Color};
use crate::components::{MediaViewport, Photo, Icon, Rectangle, Circle};
use crate::components::text::{Text, TextSize, TextStyle};
use crate::components::button::GhostIconButton;
use crate::interface::general::FullScreenOverlay;

crate::closure_trait!(PlaybackCallback, FnMut(&mut Context, PlaybackAction));

/// Shared photo/video overlay used by public viewer components.
#[derive(Debug, Component, Clone)]
pub struct MediaBadge(Stack, Rectangle, Option<Icon>, Option<Text>);
impl MediaBadge {
    pub fn from_badge(theme: &Theme, badge: PlaybackBadge) -> Option<MediaBadge> {
        match badge {
            PlaybackBadge::Loading => Some(MediaBadge::label(theme, "Loading\u{2026}")),
            PlaybackBadge::Unplayable => {
                Some(MediaBadge::label(theme, "This video can't be played here"))
            }
            PlaybackBadge::Play => Some(MediaBadge::play(theme)),
            PlaybackBadge::None => None,
        }
    }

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
pub struct PlaybackView(Stack, VideoScreen, FullScreenOverlay<Controls>);
impl PlaybackView {
    pub fn poster(
        theme: &Theme, poster: &Photo, badge: PlaybackBadge, playing: bool,
        position: u64, duration: u64, progress: f32, on_action: Box<dyn PlaybackCallback>,
    ) -> Self {
        PlaybackView(
            Stack::new(
                Offset::Center, Offset::End, Size::Fill, Size::Fill, Padding::default(),
            ),
            VideoScreen(ScreenBody(
                Stack::fill(), MediaViewport::new(poster),
                MediaBadge::from_badge(theme, badge),
            )),
            FullScreenOverlay::new(theme, Controls::new(theme, playing, position, duration, progress, on_action)),
        )
    }
    pub fn player(
        theme: &Theme, player: Player, size: (u32, u32), badge: PlaybackBadge,
        playing: bool, position: u64, duration: u64, progress: f32,
        on_action: Box<dyn PlaybackCallback>,
    ) -> Self {
        PlaybackView(
            Stack::new(
                Offset::Center, Offset::End, Size::Fill, Size::Fill, Padding::default(),
            ),
            VideoScreen(ScreenBody(
                Stack::fill(), MediaViewport::player(player, size), MediaBadge::from_badge(theme, badge),
            )),
            FullScreenOverlay::new(theme, Controls::new(theme, playing, position, duration, progress, on_action)),
        )
    }
    pub fn set_player(&mut self, player: Player, size: (u32, u32)) {
        self.1.0.1.set_player(player, size);
    }
    pub fn progress(&mut self, value: f32) {self.2.content.scrubber.1.1.value = value;}
    pub fn badge(&mut self, theme: &Theme, badge: PlaybackBadge) {
        self.1.0.2 = MediaBadge::from_badge(theme, badge);
    }
    pub fn playing(&mut self, theme: &Theme, playing: bool) {
        self.2.content.toggle.1.show(theme, playing);
    }
    pub fn position(&mut self, theme: &Theme, seconds: u64) {
        self.2.content.position.1 = Text::playback_time(theme, seconds);
    }
    pub fn duration(&mut self, theme: &Theme, seconds: u64) {
        self.2.content.duration.1 = Text::playback_time(theme, seconds);
    }
}

/// Camera chrome and preview. The application supplies capture and owns the camera.
#[derive(Debug, Clone, Component)]
pub struct CameraView {
    layout: Stack,
    preview: MediaViewport,
    controls: FullScreenOverlay<CaptureControls>,
    #[skip] on_capture: Box<dyn Callback>,
}
impl CameraView {
    pub fn new(theme: &Theme, disabled: bool, on_capture: Box<dyn Callback>) -> Self {
        CameraView {
            layout: Stack::new(
                Offset::Center, Offset::End, Size::Fill, Size::Fill, Padding::default(),
            ),
            preview: MediaViewport::camera(disabled),
            controls: FullScreenOverlay::new(
                theme,
                CaptureControls {
                    layout: Column::new(12.0, Offset::Center, Size::Fill, Padding::new(16.0), None),
                    notice: None,
                    capture: GhostIconButton::capture(theme, disabled, on_capture.clone()),
                },
            ),
            on_capture,
        }
    }
    pub fn disable(&mut self, disabled: bool) {
        self.preview.disable(disabled);
        self.controls.content.capture.1.disable(disabled);
    }
    pub fn zoom(&self) -> f32 {self.preview.zoom()}
    pub fn reset(&mut self, theme: &Theme) {
        self.preview.reset();
        self.controls.content.notice = None;
        self.controls.content.capture = GhostIconButton::capture(theme, true, self.on_capture.clone());
    }
    pub fn preview(&mut self, image: Image) {
        self.preview.preview(image);
    }
    pub fn error(&mut self, theme: &Theme, message: &str, disabled: bool) {
        self.preview.disable(true);
        self.controls.content.notice = Some(Text::new(
            theme, message, TextSize::Sm, TextStyle::Secondary, Align::Center, None,
        ));
        self.controls.content.capture =
            GhostIconButton::capture(theme, disabled, self.on_capture.clone());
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
        // Navigation and state updates can arrive before the screen has a layout.
        let Some((_, player_layout)) = layout.1.first() else {
            self.0.event(ctx, layout, event);
            return;
        };
        // MediaBadges are visual; pointer input belongs to the fitted player.
        self.0.1.event(ctx, player_layout, event);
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
struct ScreenBody(Stack, MediaViewport, Option<MediaBadge>);

#[derive(Debug, Component, Clone)]
struct Controls {
    layout: Row,
    toggle: emitters::Button<Bin<Stack, Toggle>>,
    position: Bin<Stack, Text>,
    scrubber: Bin<Stack, emitters::Slider<Scrubber>>,
    duration: Bin<Stack, Text>,
}
impl Controls {
    pub fn new(
        theme: &Theme, playing: bool, position: u64, duration: u64,
        progress: f32, on_action: Box<dyn PlaybackCallback>,
    ) -> Self {
        Controls {
            layout: Row::new(0.0, Offset::Center, Size::Fit, Padding(0.0, 0.0, 24.0, 0.0)),
            toggle: emitters::Button::new(Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                    Padding(16.0, 4.0, 6.0, 16.0),
                ),
                Toggle::new(theme, playing, on_action.clone()),
            )),
            position: Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fill,
                    Padding(6.0, 4.0, 6.0, 16.0),
                ),
                Text::playback_time(theme, position),
            ),
            scrubber: Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fill,
                    Padding(6.0, 4.0, 6.0, 16.0),
                ),
                emitters::Slider::new(Scrubber::new(theme, progress, on_action)),
            ),
            duration: Bin(
                Stack::new(
                    Offset::Center, Offset::Center, Size::Fit, Size::Fill,
                    Padding(6.0, 4.0, 0.0, 16.0),
                ),
                Text::playback_time(theme, duration),
            ),
        }
    }
}

#[derive(Debug, Component, Clone)]
struct Toggle(Stack, Option<Icon>, Option<PauseBars>, #[skip] Box<dyn PlaybackCallback>);
impl Toggle {
    pub fn new(theme: &Theme, playing: bool, on_action: Box<dyn PlaybackCallback>) -> Self {
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(40.0), Size::Static(40.0),
            Padding::default(),
        );
        let color = theme.colors().get(colors::Text::Heading);
        Toggle(
            layout, (!playing).then(|| Icon::new(theme, Icons::Play, Some(color), 28.0)),
            playing.then(|| PauseBars::new(theme)), on_action,
        )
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
    pub fn new(theme: &Theme, progress: f32, on_action: Box<dyn PlaybackCallback>) -> Self {
        let colors = theme.colors();
        let bar = |width: Size| {
            Stack::new(Offset::Start, Offset::Center, width, Size::Static(4.0), Padding::default())
        };
        Scrubber {
            layout: SliderLayout::new(progress, Size::Static(32.0)),
            background: Bin(
                bar(Size::Fill), Rectangle::new(colors.get(colors::Outline::Primary), 2.0, None),
            ),
            foreground: Bin(bar(Size::Fill), Rectangle::new(colors.get(colors::Brand), 2.0, None)),
            handle: Circle::new(14.0, colors.get(colors::Brand), false),
            dragging: false,
            on_action,
        }
    }

    pub fn finish(&mut self, ctx: &mut Context) {
        if self.dragging {
            self.dragging = false;
            (self.on_action)(ctx, PlaybackAction::Scrub(self.layout.value, ScrubPhase::End));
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
impl OnEvent<events::Slider> for Scrubber {
    fn on(&mut self, ctx: &mut Context, event: events::Slider) -> Vec<Box<dyn DynEvent>> {
        let (x, phase) = match event {
            events::Slider::Start(x) => {
                self.dragging = true;
                (x, ScrubPhase::Start)
            }
            events::Slider::Moved(x) => (x, ScrubPhase::Move),
        };
        self.value = self.layout.position(x).clamp(0.0, 1.0);
        (self.on_action)(ctx, PlaybackAction::Scrub(self.layout.value, phase));
        vec![]
    }
}
#[on_event]
impl OnEvent<MouseEvent> for Scrubber {
    fn on(&mut self, ctx: &mut Context, event: MouseEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event.state, MouseState::Released(MouseButton::Left) | MouseState::ZoomStarted) {
            if self.dragging && event.state == MouseState::Released(MouseButton::Left)
                && let Some((x, _)) = event.position {
                self.value = self.layout.position(x).clamp(0.0, 1.0);
            }
            self.finish(ctx);
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<events::Press> for Scrubber {
    fn on(&mut self, ctx: &mut Context, event: events::Press) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, events::Press::Cancel(_)) {self.finish(ctx);}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<WindowEvent> for Scrubber {
    fn on(&mut self, ctx: &mut Context, event: WindowEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, WindowEvent::Focused(false)) {self.finish(ctx);}
        prism::events![event]
    }
}

#[derive(Debug, Clone, Component)]
struct CaptureControls {
    layout: Column,
    notice: Option<Text>,
    capture: GhostIconButton,
}
