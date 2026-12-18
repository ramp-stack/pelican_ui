use maverick_os::Media;
use prism::drawable::{Component, Drawable, Instruction, LayoutTree, Rect};
use prism::events::{
    ChildEvent, DynEvent, Event, ListenCallback, ListenFuture, MediaEvent, MouseButton, MouseEvent,
    MouseState, OnChange, OnEvent, WindowEvent, on_change, on_event,
};
use prism::hardware::{Frame, Player};
use ptsd::{emitters, events};
use ptsd::display::Bin;
use ptsd::layout::{Stack, Offset, Padding, Row, Size, Slider as SliderLayout};
use ptsd::navigation::NavigationChanged;
use uuid::Uuid;

use std::{any::Any, ops::{Deref, DerefMut}, sync::Arc, time::{Duration, Instant}};

use crate::{Context, colors};
use crate::theme::{Theme, Icons};
use crate::components::{MediaViewport, MediaBadge, Icon, Rectangle, Circle};
use crate::components::text::Text;
use crate::interface::general::FullScreenOverlay;

#[derive(Clone, Debug, Default)]
pub struct PlaybackState {
    pub source: Option<Arc<maverick_os::Video>>,
    pub available: Duration,
    pub looping: bool,
    pub hidden: bool,
    pub stopped: bool,
}
impl PartialEq for PlaybackState {
    fn eq(&self, other: &PlaybackState) -> bool {
        let source = match (&self.source, &other.source) {
            (Some(source), Some(other)) => Arc::ptr_eq(source, other),
            (None, None) => true,
            _ => false,
        };
        source && self.available == other.available && self.looping == other.looping
            && self.hidden == other.hidden && self.stopped == other.stopped
    }
}
impl Eq for PlaybackState {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrubPhase {Start, Move, End}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackAction {Toggle, Scrub(f32, ScrubPhase)}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackBadge {Loading, Unplayable, Play, None}

crate::closure_trait!(PlaybackCallback, FnMut(&mut Context, PlaybackAction));

#[derive(Debug, Clone, Component)]
pub struct PlaybackView {
    layout: Stack,
    screen: VideoScreen,
    controls: FullScreenOverlay<Controls>,
    #[skip] duration: Duration,
    #[skip] player: Option<Player>,
    #[skip] scrubbing: Option<Scrubbing>,
    #[skip] shown: Shown,
    #[skip] theme: Theme,
    #[skip] token: Uuid,
    #[skip] active: bool,
}
impl PlaybackView {
    pub fn new(ctx: &mut Context, theme: &Theme, media: Media) -> PlaybackView {
        let token = Uuid::new_v4();
        let duration = media.duration();
        let (player, badge) = match ctx.hardware.player(media.player()) {
            Ok(player) => {player.start(); (Some(player), PlaybackBadge::None)}
            Err(_) => (None, PlaybackBadge::Unplayable),
        };
        let shown = Shown::new(player.as_ref(), badge, duration);
        let viewport = match &player {
            Some(player) => media.video.dimensions()
                .map(|size| MediaViewport::player(player.clone(), size)),
            None => media.video.cursor().video().map(|frame| MediaViewport::new(&frame.image)),
        };
        PlaybackView {
            layout: Stack::new(Offset::Center, Offset::End, Size::Fill, Size::Fill, Padding::default()),
            screen: VideoScreen(ScreenBody(
                Stack::fill(), viewport, MediaBadge::from_badge(theme, shown.badge),
            )),
            controls: FullScreenOverlay::new(theme, Controls::new(
                theme, shown.playing, shown.second, shown.duration, shown.progress,
                Box::new(move |ctx: &mut Context, action| ctx.emit(VideoEvent(token, action))),
            )),
            duration, player, scrubbing: None, shown, theme: theme.clone(), token, active: true,
        }
    }

    pub fn player(theme: &Theme, player: Player, size: (u32, u32)) -> Self {
        let token = Uuid::new_v4();
        player.start();
        let duration = player.duration().unwrap();
        let shown = Shown::new(Some(&player), PlaybackBadge::None, duration);
        PlaybackView {
            layout: Stack::new(Offset::Center, Offset::End, Size::Fill, Size::Fill, Padding::default()),
            screen: VideoScreen(ScreenBody(
                Stack::fill(), Some(MediaViewport::player(player.clone(), size)),
                MediaBadge::from_badge(theme, shown.badge),
            )),
            controls: FullScreenOverlay::new(theme, Controls::new(
                theme, shown.playing, shown.second, shown.duration, shown.progress,
                Box::new(move |ctx: &mut Context, action| ctx.emit(VideoEvent(token, action))),
            )),
            duration, player: Some(player), scrubbing: None, shown,
            theme: theme.clone(), token, active: true,
        }
    }

    pub fn update(&mut self) {
        let mut shown = Shown::new(
            self.player.as_ref(), self.shown.badge, self.duration,
        );
        if self.scrubbing.is_some_and(|scrub| scrub.was_playing)
            && self.player.as_ref().is_some_and(|player| player.error().is_none()) {
            shown.playing = true;
            shown.badge = PlaybackBadge::None;
        }
        if self.scrubbing.is_none() {self.controls.content.scrubber.1.1.value = shown.progress;}
        if shown.badge != self.shown.badge {
            self.screen.0.2 = MediaBadge::from_badge(&self.theme, shown.badge);
        }
        if shown.playing != self.shown.playing {self.controls.content.toggle.1.show(&self.theme, shown.playing);}
        if shown.second != self.shown.second {
            self.controls.content.position.1 = Text::playback_time(&self.theme, shown.second);
        }
        if shown.duration != self.shown.duration {
            self.controls.content.duration.1 = Text::playback_time(&self.theme, shown.duration);
        }
        self.shown = shown;
    }

    pub fn act(&mut self, action: PlaybackAction) {
        let Some(player) = &self.player else {return;};
        if !self.active {return;}
        match action {
            PlaybackAction::Toggle if player.is_playing() => player.stop(),
            PlaybackAction::Toggle => player.start(),
            PlaybackAction::Scrub(value, phase) => {
                let to = player.duration().unwrap().mul_f64(value.clamp(0.0, 1.0) as f64);
                match phase {
                    ScrubPhase::Start => {
                        self.scrubbing = Some(Scrubbing {
                            was_playing: player.is_playing(), last_seek: Instant::now(),
                        });
                        player.stop();
                        player.seek(to);
                    }
                    ScrubPhase::Move => {
                        if let Some(scrub) = &mut self.scrubbing
                            && scrub.last_seek.elapsed() >= Duration::from_millis(100) {
                            scrub.last_seek = Instant::now();
                            player.seek(to);
                        }
                    }
                    ScrubPhase::End => {
                        player.seek(to);
                        if self.scrubbing.take().is_some_and(|scrub| scrub.was_playing) {player.start();}
                    }
                }
            }
        }
        self.update();
    }

    pub fn pause(&mut self) {
        self.active = false;
        self.scrubbing = None;
        self.controls.content.scrubber.1.1.dragging = false;
        if let Some(player) = &self.player {player.stop();}
        self.update();
    }
}
#[on_event]
impl OnEvent<VideoEvent> for PlaybackView {
    fn on(&mut self, _: &mut Context, event: VideoEvent) -> Vec<Box<dyn DynEvent>> {
        if event.0 != self.token {return prism::events![event];}
        self.act(event.1);
        vec![]
    }
}
#[on_event]
impl OnEvent<MediaEvent> for PlaybackView {
    fn on(&mut self, _: &mut Context, event: MediaEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, MediaEvent::Pause) {self.pause();}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<WindowEvent> for PlaybackView {
    fn on(&mut self, _: &mut Context, event: WindowEvent) -> Vec<Box<dyn DynEvent>> {
        if let WindowEvent::Focused(focused) = event {
            if focused {self.active = true;} else {self.pause();}
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<NavigationChanged> for PlaybackView {
    fn on(&mut self, _: &mut Context, event: NavigationChanged) -> Vec<Box<dyn DynEvent>> {
        self.active = true;
        prism::events![event]
    }
}
#[on_change(async {
    match &mut self.player {
        Some(player) => player.next_frame().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<Frame> for PlaybackView {
    fn on_change(&mut self, _: &mut Context, _: Frame) {self.update();}
}

#[derive(Debug, Clone, Copy)]
struct Scrubbing {
    was_playing: bool,
    last_seek: Instant,
}

#[derive(Debug, Clone)]
struct Shown {
    badge: PlaybackBadge,
    playing: bool,
    second: u64,
    duration: u64,
    progress: f32,
}
impl Shown {
    pub fn new(player: Option<&Player>, badge: PlaybackBadge, duration: Duration) -> Self {
        let Some(player) = player else {
            return Shown {badge, playing: false, second: 0, duration: duration.as_secs_f64().round() as u64, progress: 0.0};
        };
        let frame = player.frame();
        let duration = frame.duration.unwrap();
        let playing = player.error().is_none() && frame.playing;
        Shown {
            badge: if player.error().is_some() {PlaybackBadge::Unplayable}
                else if playing {PlaybackBadge::None} else {PlaybackBadge::Play},
            playing, second: frame.position.as_secs(), duration: duration.as_secs_f64().round() as u64,
            progress: if duration.is_zero() {0.0} else {
                (frame.position.as_secs_f64() / duration.as_secs_f64()).clamp(0.0, 1.0) as f32
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct VideoEvent(Uuid, PlaybackAction);
impl Event for VideoEvent {
    fn pass(&self, _: &mut Context, children: &mut [ChildEvent<'_, Self>]) {
        for child in children {*child.event = Some(*self);}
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
        if let Some(viewport) = &mut self.0.1 {viewport.event(ctx, player_layout, event);}
    }
    fn changed(&mut self) -> ListenFuture<'_> {
        Box::pin(async move {
            let callback = Component::listen(&mut self.0).await;
            Box::new(move |target: &mut dyn Any, ctx: &mut Context| {
                callback(&mut target.downcast_mut::<VideoScreen>().unwrap().0, ctx);
            }) as ListenCallback
        })
    }
}

#[derive(Debug, Component, Clone)]
struct ScreenBody(Stack, Option<MediaViewport>, Option<MediaBadge>);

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
        PauseBars(Row::center(5.0), bar(), bar())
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
