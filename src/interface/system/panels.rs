use prism::drawable::Component;
use ptsd::display::{Bin, Opt};
use ptsd::layout::{Stack, Offset, Size, Padding};
pub use ptsd::input::Panel;

use crate::theme::Theme;
use crate::components::Rectangle;
use super::{EmojiPanel, StickerPanel, GifPanel};

#[derive(Component, Debug, Clone)]
pub struct Panels {
    layout: Stack,
    background: Rectangle,
    emoji: Opt<Bin<Stack, EmojiPanel>>,
    stickers: Opt<Bin<Stack, StickerPanel>>,
    gifs: Opt<Bin<Stack, GifPanel>>,
}
impl Panels {
    pub fn new(theme: &Theme) -> Self {
        let room = Padding::new(8.0);
        Self {
            layout: Stack::new(
                Offset::Start,
                Offset::Start,
                Size::Fill,
                Size::custom(|heights| {
                    heights.iter().skip(1)
                        .fold((0.0_f32, 0.0_f32), |size, h| (size.0.max(h.0), size.1.max(h.1)))
                }),
                Padding::default(),
            ),
            background: Rectangle::new(theme.colors().get(ptsd::Background::Secondary), 12.0, None),
            emoji: Opt::new(
                Bin(
                    Stack::new(Offset::Start, Offset::Start, Size::Fill, Size::Fit, room),
                    EmojiPanel::new(theme),
                ),
                true,
            ),
            stickers: Opt::new(
                Bin(
                    Stack::new(Offset::Start, Offset::Start, Size::Fill, Size::Fit, room),
                    StickerPanel::new(theme),
                ),
                false,
            ),
            gifs: Opt::new(
                Bin(
                    Stack::new(Offset::Start, Offset::Start, Size::Fill, Size::Fit, room),
                    GifPanel::new(theme),
                ),
                false,
            ),
        }
    }

    pub fn show(&mut self, page: Option<Panel>) {
        if self.gifs.is_showing() && page != Some(Panel::Gifs) {
            self.gifs.inner().deactivate();
        }
        self.emoji.display(page == Some(Panel::Emoji));
        self.stickers.display(page == Some(Panel::Stickers));
        self.gifs.display(page == Some(Panel::Gifs));
        if page == Some(Panel::Gifs) {self.gifs.inner().retry();} else {self.close_search();}
    }

    pub fn searching(&self) -> bool {self.gifs.is_showing() && self.gifs.inner_ref().searching()}
    pub fn close_search(&mut self) {self.gifs.inner().close_search();}
}
