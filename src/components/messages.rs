#![allow(clippy::large_enum_variant)]
use prism::air::Name;
use prism::drawable::{Component, Drawable, Instruction, Item, LayoutTree, Rect};
use prism::events::{
    DynEvent, ListenCallback, ListenFuture, MouseButton, MouseEvent, MouseState,
    OnChange, OnEvent, on_change, on_event,
};
use prism::drawable::text::{Align, Font};
use prism::drawable::shape::Variant;
use prism::Context;
use maverick_os::{Data, Image, Pixel};
use ptsd::layout::{Stack, Column, Row, Offset, Size, Padding};
use ptsd::display::Bin;
use ptsd::utils::Timestamp;
use ptsd::{colors, emitters, events, Watch};
use unicode_segmentation::UnicodeSegmentation;
pub use ptsd::media::{SendEvent, AttachmentEvent};
use ptsd::media::Gif;

use std::sync::Arc;

use crate::Callback;
use crate::theme::Theme;
use crate::components::{Rectangle, MaskedImage, StickerView, GifPlayer, PhotoView, VideoView};
use crate::components::{CheckedMediaPlayer, PlaybackState};
use crate::components::avatar::{AvatarSize, AvatarContent, Avatar};
use crate::components::text::{Text, TextSize, TextStyle};

#[derive(Clone, Debug)]
pub enum MessageContent {Data(Data), Gif(Gif), System(String), Sending}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Direction {Received, Sent,}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Room {
    Group(Direction),
    Direct(Direction),
    Room,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub username: String,
    pub name: Name,
    pub pfp: AvatarContent,
}
impl Profile {
    pub fn new(username: &str, pfp: &str, name: Name) -> Self {
        Profile { username: username.to_string(), name, pfp: AvatarContent::from_string(pfp) }
    }

    pub fn is_me(&self, ctx: &mut Context) -> bool {self.name == ctx.air.me()}
}

#[derive(Clone, Debug)]
pub struct Message {
    pub body: MessageContent,
    pub timestamp: Timestamp,
    pub author: Profile,
    pub status: Option<String>,
    pub show_info: bool,
    pub media: Watch<(bool, bool, Option<PlaybackState>)>,
    pub on_click: Box<dyn Callback>,
}

#[derive(Debug, Clone, Component)]
pub struct MessageGroups(Column, Vec<Box<dyn Drawable>>);
impl MessageGroups {
    pub fn new(ctx: &mut Context, theme: &Theme, messages: Vec<Message>, is_group: bool, is_room: bool) -> Self {
        if messages.is_empty() {return MessageGroups(Column::center(0.0), vec![]);}

        let mut new: Vec<Box<dyn Drawable>> = vec![];
        let mut collection: Vec<Message> = vec![];
        let me = ctx.air.me();
        let flush = |collection: &mut Vec<Message>, new: &mut Vec<Box<dyn Drawable>>| {
            if !collection.is_empty() {
                let a = collection[0].author.clone();
                let t = collection.last().unwrap().timestamp.clone();
                let direction = if a.name == me { Direction::Sent } else { Direction::Received };
                let room_type = match is_room {
                    true => Room::Room,
                    false if is_group => Room::Group(direction),
                    false => Room::Direct(direction),
                };
                new.push(Box::new(MessageGroup::new(
                    theme, std::mem::take(collection), t, a, room_type,
                )));
            }
        };
        for message in messages {
            if let MessageContent::System(notice) = &message.body {
                flush(&mut collection, &mut new);
                // System entries are plain, noninteractive text, separate from
                // sender groups. CHK supplies the affected member's profile.
                new.push(Box::new(SystemMessageView::new(
                    theme, notice,
                )));
                continue;
            }
            if collection.last().is_some_and(|prev| {
                prev.author != message.author
                    || prev.status != message.status || prev.show_info != message.show_info
                    || prev.timestamp.as_local().unwrap()
                        .signed_duration_since(message.timestamp.as_local().unwrap())
                        .num_seconds()
                        .abs()
                        > 60
            }) {
                flush(&mut collection, &mut new);
            }
            collection.push(message);
        }
        flush(&mut collection, &mut new);

        MessageGroups(Column::center(24.0), new)
    }
}

#[derive(Debug, Clone, Component)]
pub struct SystemMessageView(Column, Text);
impl SystemMessageView {
    pub fn new(theme: &Theme, text: &str) -> Self {
        Self(
            Column::center(0.0),
            Text::new(theme, text, TextSize::Sm, TextStyle::Secondary, Align::Center, None),
        )
    }
}

#[derive(Debug, Clone, Component)]
pub struct MessageGroup(Stack, _MessageGroup);
impl MessageGroup {
    pub fn new(theme: &Theme, messages: Vec<Message>, timestamp: Timestamp, profile: Profile, room: Room) -> Self {
        MessageGroup(Stack::default(), _MessageGroup::new(theme, messages, timestamp, profile, room))
    }
}

#[derive(Debug, Clone, Component)]
pub enum _MessageGroup {
    Group { layout: Column, msg: _TextMessages, info: Option<MessageInfo> },
    ReceivedGroup { layout: Column, msg: _TextMessages, info: Option<Bin<Row, (Avatar, MessageInfo)>> },
    Direct { layout: Column, msg: _TextMessages, info: Option<MessageInfo> },
    Room { layout: Column, info: Option<MessageInfo>, msg: _TextMessages },
}
impl _MessageGroup {
    pub fn new(theme: &Theme, messages: Vec<Message>, timestamp: Timestamp, profile: Profile, room: Room) -> Self {
        let info = messages.last().filter(|message| message.show_info).map(|message| {
            MessageInfo::new(theme, profile.username, timestamp, room, message.status.as_deref())
        });
        match room {
            Room::Room => {
                let mut header = Some((Avatar::new(theme, profile.pfp, None, AvatarSize::Xs, None), info));
                _MessageGroup::Room {
                    layout: Column::start(0.0), info: None,
                    msg: _TextMessages(Bin(Column::start(8.0), messages.into_iter().map(|message| {
                        emitters::Button::new(MessageButton::new(theme, message, room, header.take()))
                    }).collect())),
                }
            }
            Room::Direct(direction) => _MessageGroup::Direct {
                layout: if direction == Direction::Sent {Column::end(8.0)} else {Column::start(8.0)},
                msg: _TextMessages::new(theme, messages, room), info,
            },
            Room::Group(Direction::Sent) => _MessageGroup::Group {
                layout: Column::end(8.0), msg: _TextMessages::new(theme, messages, room), info,
            },
            Room::Group(Direction::Received) => _MessageGroup::ReceivedGroup {
                layout: Column::start(8.0), msg: _TextMessages::new(theme, messages, room),
                info: info.map(|info| Bin(Row::center(8.0), (
                    Avatar::new(theme, profile.pfp, None, AvatarSize::Xs, None), info,
                ))),
            },
        }
    }

    pub fn messages(&mut self) -> &mut _TextMessages {
        match self {
            _MessageGroup::Room { msg, .. }
            | _MessageGroup::Direct { msg, .. }
            | _MessageGroup::Group { msg, .. }
            | _MessageGroup::ReceivedGroup { msg, .. } => msg,
        }
    }
}

#[derive(Debug, Clone, Component)]
pub struct MessageInfo(Row, Option<Text>, Option<Text>, Text);
impl MessageInfo {
    pub fn new(theme: &Theme, name: String, timestamp: Timestamp, room: Room, status: Option<&str>) -> Self {
        let name = match room {
            Room::Room => Some(
                Text::new(theme, &name, TextSize::H5, TextStyle::Heading, Align::Left, None).fit(),
            ),
            Room::Group(Direction::Received) => Some(
                Text::new(theme, &name, TextSize::Sm, TextStyle::Secondary, Align::Left, None).fit(),
            ),
            Room::Group(Direction::Sent) => Some(
                Text::new(theme, "You", TextSize::Sm, TextStyle::Secondary, Align::Left, None).fit(),
            ),
            Room::Direct(_) => None,
        };

        let timestamp = match status {
            Some(status) => format!("{} · {status}", timestamp.precise()),
            None => timestamp.precise(),
        };
        let timestamp = Text::new(
            theme, &timestamp, TextSize::Sm, TextStyle::Secondary, Align::Left, None,
        )
        .fit();
        let divider = name.is_some().then_some(
            Text::new(theme, "·", TextSize::Sm, TextStyle::Secondary, Align::Left, None).fit(),
        );

        MessageInfo(Row::center(4.0), name, divider, timestamp)
    }
}

#[derive(Debug, Clone)]
pub struct _TextMessages(Bin<Column, Vec<emitters::Button<MessageButton>>>);
impl _TextMessages {
    pub fn new(theme: &Theme, messages: Vec<Message>, room: Room) -> _TextMessages {
        let layout = match room {
            Room::Group(Direction::Sent) | Room::Direct(Direction::Sent) => Column::end(8.0),
            Room::Group(Direction::Received) => Column::new(
                8.0, Offset::Start, Size::Fill, Padding(AvatarSize::Xs.get() + 8.0, 0.0, 0.0, 0.0), None,
            ),
            Room::Direct(Direction::Received) | Room::Room => Column::start(8.0),
        };
        _TextMessages(Bin(layout, messages.into_iter().map(|message| {
            emitters::Button::new(MessageButton::new(theme, message, room, None))
        }).collect()))
    }
}

#[derive(Debug, Clone, Component)]
struct MessageButton {
    layout: Row,
    avatar: Option<Avatar>,
    content: Bin<Column, (Option<MessageInfo>, _TextMessage)>,
    #[skip] on_click: Box<dyn Callback>,
    #[skip] media: Watch<(bool, bool, Option<PlaybackState>)>,
    #[skip] state: (bool, bool, Option<PlaybackState>),
    #[skip] playback: Watch<PlaybackState>,
    #[skip] body: MessageContent,
    #[skip] room: Room,
    #[skip] theme: Theme,
}
impl MessageButton {
    pub fn new(theme: &Theme, mut message: Message, room: Room, header: Option<(Avatar, Option<MessageInfo>)>) -> MessageButton {
        let state = message.media.value();
        let playback = Watch::shared(state.2.clone().unwrap_or_default());
        let (layout, avatar, info) = match header {
            Some((avatar, info)) => (Row::start(12.0), Some(avatar), info),
            None if room == Room::Room => (
                Row::new(0.0, Offset::Start, Size::Fit, Padding(AvatarSize::Xs.get() + 12.0, 0.0, 0.0, 0.0)),
                None, None,
            ),
            None => (Row::default(), None, None),
        };
        MessageButton {
            layout, avatar,
            content: Bin(
                if room == Room::Room {Column::start(8.0)}
                else {Column::new(0.0, Offset::Start, Size::Fit, Padding::default(), None)},
                (info, _TextMessage::media(theme, &message.body, room,
                    &(state.0, state.1, state.2.as_ref().map(|_| playback.clone())))),
            ),
            on_click: message.on_click,
            media: message.media, state, playback, body: message.body, room, theme: theme.clone(),
        }
    }
}

#[on_event]
impl OnEvent<events::Button> for MessageButton {
    fn on(&mut self, ctx: &mut Context, event: events::Button) -> Vec<Box<dyn DynEvent>> {
        if event == events::Button::Pressed(true) && !self.state.0
            && !matches!(self.body, MessageContent::Sending)
        {
            ctx.hardware.trigger_haptic();
            (self.on_click)(ctx, &self.theme);
        }
        vec![]
    }
}

#[on_change(self.media.changed())]
impl OnChange<(bool, bool, Option<PlaybackState>)> for MessageButton {
    fn on_change(&mut self, _: &mut Context, state: (bool, bool, Option<PlaybackState>)) {
        let retain = if state.1 || self.state.1 {state.1 == self.state.1}
        else {
            match (&self.state.2, &state.2) {
                (Some(previous), Some(next)) => match (&previous.source, &next.source) {
                    (None, _) => true,
                    (Some(previous), Some(next)) => Arc::ptr_eq(previous, next),
                    (Some(_), None) => false,
                },
                (None, None) => self.state.0 == state.0,
                _ => false,
            }
        };
        self.playback.set(state.2.clone().unwrap_or_default());
        if !retain {
            self.content.inner().1 = _TextMessage::media(
                &self.theme, &self.body, self.room,
                &(state.0, state.1, state.2.as_ref().map(|_| self.playback.clone())),
            );
        }
        self.state = state;
    }
}

impl Drawable for _TextMessages {
    fn request_width(&mut self) -> (f32, f32) {self.0.request_width()}
    fn request_height(&mut self, width: f32) -> (f32, f32) {self.0.request_height(width)}
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {Drawable::layout(&mut self.0, size)}
    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        self.0.draw(layout, offset, bound)
    }
    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        // Resolve a link before the enclosing message button opens its details.
        // Mobile scroll containers only deliver this press after accepting a tap.
        if let Some(MouseEvent {position: Some((x, y)), state: MouseState::Pressed(MouseButton::Left)})
            = event.downcast_ref::<MouseEvent>()
        {
            for (button, &(offset, ref row)) in self.0.iter().zip(&layout.1) {
                let (width, height) = row.0;
                if *x < offset.0 || *x >= offset.0 + width || *y < offset.1 || *y >= offset.1 + height {
                    continue;
                }
                if !matches!(button.1.body, MessageContent::Data(Data::Text(_))) {break;}
                let bound = (offset.0, offset.1, width, height);
                let body = button.draw(row, offset, bound).into_iter().rev().find_map(|item| {
                    if let Item::Text(text) = item.item {Some((text, item.offset))} else {None}
                });
                if let Some((text, origin)) = body
                    && let Some(url) = Text::link_at(&text, (x - origin.0, y - origin.1))
                {
                    Text::open_link(&url);
                    return;
                }
                break;
            }
        }
        self.0.event(ctx, layout, event);
    }
    fn changed(&mut self) -> ListenFuture<'_> {
        Box::pin(async move {
            let callback = self.0.changed().await;
            Box::new(move |target: &mut dyn std::any::Any, ctx: &mut Context| {
                callback(&mut target.downcast_mut::<_TextMessages>().unwrap().0, ctx);
            }) as ListenCallback
        })
    }
}

#[derive(Debug, Clone, Component)]
pub enum _TextMessage {
    Text { layout: Stack, background: Option<Rectangle>, text: Bin<Stack, Text> },
    Emoji { layout: Stack, text: Text },
    Sticker { layout: Stack, sticker: StickerView },
    Gif { layout: Stack, gif: GifPlayer },
    Photo { layout: Stack, photo: PhotoView },
    Video { layout: Stack, video: VideoView },
    System { layout: Stack, text: SystemMessageView },
    Checking { layout: Stack, background: Rectangle, preview: Option<MaskedImage> },
    Progressive { layout: Stack, player: CheckedMediaPlayer },
    Covered {
        layout: Stack,
        background: Rectangle,
        preview: Option<MaskedImage>,
        labels: Bin<Stack, Bin<Column, (Text, Text)>>,
    },
}
impl _TextMessage {
    pub fn media(theme: &Theme, body: &MessageContent, room: Room, state: &(bool, bool, Option<Watch<PlaybackState>>)) -> Self {
        if matches!(body, MessageContent::Sending) {_TextMessage::new(theme, body, room)}
        else if state.1 {_TextMessage::covered(theme, body)}
        else if state.0 || state.2.is_some() {_TextMessage::checking(theme, body, state.2.as_ref())}
        else {_TextMessage::new(theme, body, room)}
    }

    pub fn checking(theme: &Theme, message: &MessageContent, playback: Option<&Watch<PlaybackState>>) -> Self {
        let (width, height, max_width, max_height) = match message {
            MessageContent::Data(Data::Image(image)) if StickerView::is_sticker(image) => {
                (1, 1, 120.0, 120.0)
            }
            MessageContent::Data(Data::Image(image)) => {
                let (width, height) = image.dimensions;
                (width, height, 240.0, 320.0)
            }
            MessageContent::Data(Data::Media(media)) => {
                let (width, height) = media.video.dimensions().unwrap_or((240, 96));
                (width, height, 240.0, 320.0)
            }
            MessageContent::Gif(gif) => (gif.width, gif.height, 200.0, 280.0),
            _ => (1, 1, 120.0, 120.0),
        };
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let scale = (max_width / width).min(max_height / height);
        let size = if matches!(message, MessageContent::Data(Data::Media(_))) {
            (240.0, (height * scale).round().max(96.0))
        } else {((width * scale).round(), (height * scale).round())};
        let background = theme.colors().get(colors::Background::Secondary);
        let preview = _TextMessage::obscured_image(message, background.into());
        if let Some(playback) = playback {
            return _TextMessage::Progressive {
                layout: Stack::default(),
                player: CheckedMediaPlayer::new(theme, playback.clone(), size, 16.0, preview.map(|image| image.0)),
            };
        }
        _TextMessage::Checking {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::Static(size.0), Size::Static(size.1),
                Padding::default(),
            ),
            background: Rectangle::new(background, 16.0, None),
            preview,
        }
    }

    pub fn covered(theme: &Theme, message: &MessageContent) -> Self {
        let background = theme.colors().get(colors::Background::Secondary);
        let preview = _TextMessage::obscured_image(message, background.into());
        let labels = Bin(
            Stack::new(
                Offset::Center, Offset::Center, Size::Fill, Size::Fit, Padding::new(16.0),
            ),
            Bin(
                Column::new(8.0, Offset::Center, Size::Fit, Padding::default(), None),
                (
                    Text::new(theme, "Media hidden", TextSize::Md, TextStyle::Heading, Align::Center, None),
                    Text::new(theme, "Tap to review", TextSize::Sm, TextStyle::Secondary, Align::Center, None),
                ),
            ),
        );
        _TextMessage::Covered {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::custom(|_| (0.0, 240.0)),
                Size::custom(|children| {
                    let height = children.last().map_or(160.0, |size| size.1.max(160.0));
                    (height, height)
                }), Padding::default(),
            ),
            background: Rectangle::new(background, 16.0, None),
            preview,
            labels,
        }
    }

    pub fn obscured_image(message: &MessageContent, background: prism::drawable::Color) -> Option<MaskedImage> {
        let image = match message {
            MessageContent::Data(Data::Image(image)) => image.clone(),
            MessageContent::Data(Data::Media(media)) => media.video.cursor().video()?.image.clone(),
            _ => return None,
        };
        let (width, height) = image.dimensions;
        let thumbnail = image::imageops::thumbnail(
            &image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, image.as_ref())?, 8, 8,
        );
        let blurred = image::imageops::blur(&thumbnail, 3.0);
        let backdrop = [background.0, background.1, background.2];
        let pixels = blurred.pixels().map(|pixel| {
            let alpha = pixel[3] as u32;
            let [red, green, blue] = [0, 1, 2].map(|index| {
                let base = backdrop[index] as u32;
                let channel = (pixel[index] as u32 * alpha + base * (255 - alpha)) / 255;
                ((channel + base * 3) / 4) as u8
            });
            Pixel {red, green, blue, alpha: 255}
        }).collect();
        Some(MaskedImage(
            Image::new(blurred.dimensions(), pixels), Variant::RoundedRectangle(16.0),
        ))
    }

    pub fn new(theme: &Theme, message: &MessageContent, style: Room) -> Self {
        match message {
            MessageContent::Sending => _TextMessage::Checking {
                layout: Stack::new(
                    Offset::Center, Offset::Center, Size::Static(240.0), Size::Static(160.0),
                    Padding::default(),
                ),
                background: Rectangle::new(
                    theme.colors().get(colors::Background::Secondary), 16.0, None,
                ),
                preview: None,
            },
            MessageContent::Data(Data::Text(message)) => {
                if message.graphemes(true).count() == 1 && Font::is_emoji_grapheme(message) {
                    let text = Text::new(
                        theme, message, TextSize::H1, TextStyle::Primary, Align::Left, None,
                    )
                    .fit();
                    _TextMessage::Emoji { layout: Stack::center(), text }
                } else {
                    let mut text = Text::linked(
                        theme, message, TextSize::Md, TextStyle::Primary, Align::Left, None,
                        style != Room::Room,
                    );
                    let (layout, background, offset, width) = match style {
                        Room::Room => (Stack::start(), None, Offset::Start, Size::Fill),
                        Room::Direct(direction) | Room::Group(direction) => {
                            let color = match direction {
                                Direction::Sent => theme.colors().get(colors::Brand),
                                Direction::Received => theme.colors().get(colors::Background::Secondary),
                            };
                            let bubble = Stack::new(
                                Offset::Center, Offset::Center,
                                Size::custom(|sizes| (sizes[1].0, (sizes[1].1 + 24.0).max(42.0))),
                                Size::custom(|sizes| sizes[1]), Padding::default(),
                            );
                            // Wrap at the original limit before fitting the bubble to the longest line.
                            let (_, natural) = text.request_width();
                            let limit = natural.min(250.0) + 4.0;
                            text.width = Some(limit.min(natural));
                            let width = Size::Static((text.size().0.ceil() + 4.0).min(limit));
                            (bubble, Some(Rectangle::new(color, 18.0, None)), Offset::Center, width)
                        }
                    };
                    _TextMessage::Text {
                        layout, background,
                        text: Bin(
                            Stack::new(offset, Offset::Center, width, Size::Fit, Padding(0.0, 8.0, 0.0, 8.0)),
                            text,
                        ),
                    }
                }
            }
            MessageContent::Gif(gif) => {
                _TextMessage::Gif { layout: Stack::default(), gif: GifPlayer::message(theme, gif) }
            }
            MessageContent::Data(Data::Image(image)) if StickerView::is_sticker(image) => {
                _TextMessage::Sticker {
                    layout: Stack::default(), sticker: StickerView::message(image),
                }
            }
            MessageContent::Data(Data::Image(image)) => _TextMessage::Photo {
                layout: Stack::default(), photo: PhotoView::message(image),
            },
            MessageContent::Data(Data::Media(media)) => _TextMessage::Video {
                layout: Stack::default(), video: VideoView::message(theme, media),
            },
            MessageContent::Data(Data::File(path)) => _TextMessage::Text {
                layout: Stack::default(), background: None,
                text: Bin(Stack::default(), Text::new(
                    theme, &path.display().to_string(), TextSize::Md, TextStyle::Primary, Align::Left, None,
                )),
            },
            MessageContent::System(notice) => _TextMessage::System {
                layout: Stack::default(),
                text: SystemMessageView::new(theme, notice),
            },
        }
    }
}
