use prism::drawable::{Component, shape::Variant};
use ptsd::layout::{Stack, Offset, Size, Padding};
pub use ptsd::media::{Sticker, StickerPack, StickerPackAction};

use crate::components::images::MaskedImage;

#[derive(Debug, Clone, Component)]
pub struct StickerView(Stack, MaskedImage);
impl StickerView {
    pub fn message(sticker: &Sticker) -> Self {
        StickerView(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(120.0), Size::Static(120.0),
                Padding::default(),
            ),
            MaskedImage(sticker.image(), Variant::RoundedRectangle(16.0)),
        )
    }
}
