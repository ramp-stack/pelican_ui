use maverick_os::Image;
use prism::air::{Contract, Id, Instance, Metadata, Name};
use prism::drawable::{Component, shape::Variant};
use prism::Context;
use ptsd::layout::{Stack, Offset, Size, Padding};
use serde::{Deserialize, Serialize};

use crate::components::images::MaskedImage;

#[derive(Debug, Clone, Hash, Serialize, Deserialize)]
pub enum StickerPackAction {Add(Vec<u8>), Remove(Vec<u8>)}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct StickerPack {
    pub owner: Name,
    pub stickers: Vec<Vec<u8>>,
}

impl Contract for StickerPack {
    type Init = Name;
    type Message = StickerPackAction;
    type Result = ();

    fn id() -> Id {Id::hash("StickerPack")}

    fn init(owner: Name, _metadata: Metadata) -> StickerPack {StickerPack {owner, stickers: Vec::new()}}

    fn apply(&mut self, message: StickerPackAction, metadata: Metadata) {
        if metadata.signer != self.owner {return;}
        match message {
            StickerPackAction::Add(sticker) => {
                self.stickers.retain(|current| *current != sticker);
                self.stickers.insert(0, sticker);
            }
            StickerPackAction::Remove(sticker) => self.stickers.retain(|current| *current != sticker),
        }
    }
}

impl StickerPack {
    pub fn mine(ctx: &mut Context) -> Instance<StickerPack> {
        let me = ctx.air.me();
        ctx.air.instances::<StickerPack>().list().into_values()
            .find(|pack| pack.pending().owner == me)
            .unwrap_or_else(|| ctx.air.instances::<StickerPack>().create(me))
    }
}

#[derive(Debug, Clone, Component)]
pub struct StickerView(Stack, MaskedImage);
impl StickerView {
    pub fn is_sticker(image: &Image) -> bool {
        image.dimensions.0 == image.dimensions.1 && image.dimensions.0 <= 320
    }

    pub fn message(image: &Image) -> StickerView {
        StickerView(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(120.0), Size::Static(120.0),
                Padding::default(),
            ),
            MaskedImage(image.clone(), Variant::RoundedRectangle(16.0)),
        )
    }
}
