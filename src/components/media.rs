use prism::Context;
use prism::drawable::{Component, text::Align, shape::Variant};
use prism::events::{Event, DynEvent, OnEvent, on_event, OnChange, on_change};
use maverick_os::{Data, Image, Media};
use prism::hardware::{Picked, Visual};
use ptsd::display::Bin;
use ptsd::interactions;
use ptsd::layout::{Stack, Offset, Size, Padding};

use crate::theme::{Theme, Color, Icons};
use crate::components::{Rectangle, Icon, SendEvent, AttachmentEvent, PlaybackView};
use crate::components::button::GhostIconButton;
use crate::components::images::MaskedImage;
use crate::components::text::{Text, TextSize, TextStyle};

#[derive(Debug, Clone, Component)]
pub struct PhotoView {
    layout: Stack,
    image: MaskedImage,
    #[skip] size: (f32, f32),
}
impl PhotoView {
    pub fn message(photo: &Image) -> PhotoView {
        let (width, height) = (photo.dimensions.0 as f32, photo.dimensions.1 as f32);
        let scale = (240.0 / width).min(320.0 / height);
        let size = ((width * scale).round(), (height * scale).round());
        PhotoView {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::Static(size.0), Size::Static(size.1),
                Padding::default(),
            ),
            image: MaskedImage(photo.clone(), Variant::RoundedRectangle(16.0)),
            size,
        }
    }
}

#[derive(Debug, Clone, Component)]
pub struct VideoView {
    layout: Stack,
    button: Option<interactions::Button>,
    player: Option<PlaybackView>,
    #[skip] id: uuid::Uuid,
    #[skip] video: Media,
    #[skip] theme: Theme,
}
impl VideoView {
    pub fn message(theme: &Theme, video: &Media) -> VideoView {
        let id = uuid::Uuid::new_v4();
        let poster = video.video.cursor().video().map(|frame| PhotoView::message(&frame.image));
        let size = (240.0, poster.as_ref().map_or(96.0, |poster| poster.size.1.max(96.0)));
        let fill = |x: Offset, y: Offset, p: Padding| {
            Stack::new(x, y, Size::Static(size.0 - p.0 - p.2), Size::Static(size.1 - p.1 - p.3), p)
        };
        let seconds = video.duration().as_secs_f64().round() as u64;
        let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        let duration = match h {0 => format!("{m}:{s:02}"), _ => format!("{h}:{m:02}:{s:02}"),};
        let face = VideoFace(
            Stack::new(
                Offset::Start, Offset::Start, Size::Static(size.0), Size::Static(size.1),
                Padding::default(),
            ),
            poster,
            Bin(fill(Offset::Center, Offset::Center, Padding::default()), Badge::play(theme)),
            Bin(
                fill(Offset::Start, Offset::End, Padding(10.0, 10.0, 10.0, 10.0)),
                Badge::label(theme, &duration),
            ),
        );
        let callback = move |ctx: &mut Context| ctx.emit(VideoViewEvent::Play(id));
        VideoView {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::Static(size.0), Size::Static(size.1),
                Padding::default(),
            ),
            button: Some(interactions::Button::new(
                face, None::<VideoFace>, None::<VideoFace>, None::<VideoFace>, None::<VideoFace>,
                callback, false,
            )),
            player: None,
            id,
            video: video.clone(),
            theme: theme.clone(),
        }
    }
}
#[on_event]
impl OnEvent<VideoViewEvent> for VideoView {
    fn on(&mut self, ctx: &mut Context, event: VideoViewEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, VideoViewEvent::Play(id) if id == self.id) {
            self.load(ctx);
        }
        prism::events![event]
    }
}
impl VideoView {
    pub fn load(&mut self, ctx: &mut Context) {
        self.button = None;
        self.player = Some(PlaybackView::new(ctx, &self.theme, self.video.clone()));
    }
}

#[derive(Clone, Component)]
pub struct AttachButton {
    layout: Stack,
    button: GhostIconButton,
    #[skip] id: uuid::Uuid,
    #[skip] picked: Option<Picked<Visual>>,
}
impl AttachButton {
    pub fn pending(&self) -> usize {usize::from(self.picked.is_some())}

    pub fn new(theme: &Theme, layout: Stack) -> Self {
        let id = uuid::Uuid::new_v4();
        let button = GhostIconButton::new(
            theme, Icons::Photos, layout, move |ctx, _| {ctx.emit(AttachButtonEvent::Pick(id))},
        );
        AttachButton {
            layout: Stack::default(),
            button,
            id,
            picked: None,
        }
    }
}
impl std::fmt::Debug for AttachButton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttachButton").field("button", &self.button).finish()
    }
}
#[on_event]
impl OnEvent<AttachButtonEvent> for AttachButton {
    fn on(&mut self, ctx: &mut Context, event: AttachButtonEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, AttachButtonEvent::Pick(id) if id == self.id) {
            self.picked = Some(ctx.hardware.pick::<Visual>());
        }
        prism::events![event]
    }
}
#[on_change(async {
    match &mut self.picked {
        Some(source) => source.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<prism::hardware::PickResult<Visual>> for AttachButton {
    fn on_change(&mut self, ctx: &mut Context, result: prism::hardware::PickResult<Visual>) {
        self.picked = None;
        let data = match result {
            Ok(Visual::Image(image)) => Data::Image(image),
            Ok(Visual::Video(video)) => Data::Media(video),
            Err(_) => return,
        };
        ctx.emit(AttachmentEvent(SendEvent::Data(data)));
    }
}

#[derive(Debug, Clone)]
enum VideoViewEvent {Play(uuid::Uuid),}
impl Event for VideoViewEvent {
    fn pass(&self, _ctx: &mut Context, children: &mut [prism::events::ChildEvent<'_, Self>]) {
        for child in children {*child.event = Some(self.clone());}
    }
}

#[derive(Debug, Clone, Component)]
struct VideoFace(Stack, Option<PhotoView>, Bin<Stack, Badge>, Bin<Stack, Badge>);

#[derive(Debug, Clone, Component)]
struct Badge(Stack, Rectangle, Option<Icon>, Option<Text>);
impl Badge {
    pub fn play(theme: &Theme) -> Self {
        Badge(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(52.0), Size::Static(52.0),
                Padding::default(),
            ),
            Rectangle::new(Color::from_hex("000000", 67), 26.0, None),
            Some(Icon::new(theme, Icons::Play, Some(Color::white()), 32.0)),
            None,
        )
    }

    pub fn label(theme: &Theme, text: &str) -> Self {
        let around_text = |margin: f32| {
            Size::custom(move |children: Vec<(f32, f32)>| {
                let text = children.last().map(|c| c.1).unwrap_or_default() + 2.0 * margin;
                (text, text)
            })
        };
        Badge(
            Stack::new(
                Offset::Center, Offset::Center, around_text(8.0), around_text(3.0),
                Padding::default(),
            ),
            Rectangle::new(Color::from_hex("000000", 67), 10.0, None),
            None,
            Some(
                Text::new(
                    theme, text, TextSize::Sm, TextStyle::Label(Color::white()), Align::Left, None,
                )
                .fit(),
            ),
        )
    }
}

#[derive(Debug, Clone)]
enum AttachButtonEvent {Pick(uuid::Uuid),}
impl Event for AttachButtonEvent {
    fn pass(&self, _ctx: &mut Context, children: &mut [prism::events::ChildEvent<'_, Self>]) {
        for child in children {*child.event = Some(self.clone());}
    }
}
