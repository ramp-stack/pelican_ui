use ptsd::display::Opt;
use prism::drawable::Component;
use prism::drawable::shape::Variant;
use prism::events::{DynEvent, ListenCallback, OnChange, OnEvent, on_change, on_event};
use prism::hardware::Picked;
use maverick_os::{Data, Image, ImageFormat, Pixel};
use image::{ImageBuffer, Rgba, imageops};
use prism::air::Instance;
use prism::Context;
use ptsd::layout::{Stack, Size, Offset, Padding};
use ptsd::emitters::Press;
use uuid::Uuid;

use std::ops::ControlFlow;

use crate::theme::{Theme, Color, Icons};
use crate::Task;
use crate::components::{
    Rectangle, Icon, MaskedImage, SendEvent, AttachmentEvent, StickerPack,
    StickerPackAction,
};
use super::{GrowingGrid, PanelCell, CellFace, CellAction, TouchEnd};
use super::{GridView, PanelGrid};

#[derive(Component, Clone)]
pub struct StickerPanel {
    layout: Stack,
    grid: GrowingGrid,
    #[skip] owner: Uuid,
    #[skip] pack: Option<Instance<StickerPack>>,
    #[skip] stickers: Vec<Image>,
    #[skip] picking: Option<Picked<Image>>,
    #[skip] making: Option<Task<Vec<u8>>>,
    #[skip] side: Option<f32>,
    #[skip] theme: Theme,
}
impl StickerPanel {
    pub fn new(theme: &Theme) -> StickerPanel {
        let owner = Uuid::new_v4();
        StickerPanel {
            layout: Stack::default(),
            grid: GrowingGrid::new(PanelGrid::tray_height(374.0), 4, owner),
            owner,
            pack: None,
            stickers: Vec::new(),
            picking: None,
            making: None,
            side: None,
            theme: theme.clone(),
        }
    }
}
impl StickerPanel {
    pub fn refresh(&mut self) {
        self.stickers = self.pack.as_ref().unwrap().pending().stickers.iter()
            .map(|bytes| Image::read(bytes.as_slice()).unwrap()).collect();
        self.grid.empty();
    }
}
#[on_change(self.grid.next())]
impl OnChange<ControlFlow<GridView, ListenCallback>> for StickerPanel {
    fn on_change(&mut self, ctx: &mut Context, update: ControlFlow<GridView, ListenCallback>) {
        match update {
            ControlFlow::Break(view) => {
                if self.pack.is_none() {self.pack = Some(StickerPack::mine(ctx)); self.refresh();}
                let side = PanelGrid::cell_side(view.width, 4);
                let mut count = self.grid.built();
                if self.side.is_none_or(|previous| (previous - side).abs() >= 0.5) {
                    self.side = Some(side);
                    self.grid.set_cells(side);
                    self.grid.set_height(Size::Static(PanelGrid::tray_height(view.width)));
                    self.grid.empty();
                }
                if view.near_end {count += 16;}

                let end = count.min(self.stickers.len() + 1);
                if self.grid.built() < end {
                    let cells = (self.grid.built()..end)
                        .map(|i| {
                            let (face, action) = match i {
                                0 => (
                                    CellFace::NewSticker {
                                        layout: Stack::new(
                                            Offset::Center, Offset::Center, Size::Static(side),
                                            Size::Static(side), Padding::default(),
                                        ),
                                        background: Rectangle::new(
                                            Color::from_hex("ffffff", 40), 12.0, None,
                                        ),
                                        icon: Icon::new(
                                            &self.theme, Icons::Add, Some(Color::white()), 36.0,
                                        ),
                                        outline: Opt::new(
                                            Rectangle::new(
                                                Color::transparent(), 12.0,
                                                Some((1.0, Color::white())),
                                            ),
                                            false,
                                        ),
                                    },
                                    CellAction::NewSticker,
                                ),
                                n => (
                                    CellFace::Sticker {
                                        layout: Stack::new(
                                            Offset::Center, Offset::Center, Size::Static(side),
                                            Size::Static(side), Padding::default(),
                                        ),
                                        image: MaskedImage(
                                            self.stickers[n - 1].clone(),
                                            Variant::RoundedRectangle(12.0),
                                        ),
                                        outline: Opt::new(
                                            Rectangle::new(
                                                Color::transparent(), 12.0,
                                                Some((1.0, Color::white())),
                                            ),
                                            false,
                                        ),
                                    },
                                    CellAction::Sticker(self.stickers[n - 1].clone()),
                                ),
                            };
                            PanelCell(
                                Stack::new(
                                    Offset::Center, Offset::Center, Size::Static(side),
                                    Size::Static(side), Padding::default(),
                                ),
                                Opt::new(
                                    Rectangle::new(Color::from_hex("ffffff", 40), 12.0, None),
                                    false,
                                ),
                                Some(face),
                                Some(action),
                                Press::default(),
                                self.owner,
                            )
                        })
                        .collect();
                    self.grid.append(cells);
                }
            }
            ControlFlow::Continue(callback) => callback(&mut self.grid, ctx),
        }
    }
}
#[on_change(async {
    match &mut self.pack {
        Some(source) => source.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<prism::air::Update<()>> for StickerPanel {
    fn on_change(&mut self, _ctx: &mut Context, _: prism::air::Update<()>) {self.refresh();}
}
#[on_change(async {
    match &mut self.picking {
        Some(source) => source.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<prism::hardware::PickResult<Image>> for StickerPanel {
    fn on_change(&mut self, _ctx: &mut Context, result: prism::hardware::PickResult<Image>) {
        self.picking = None;
        if let Ok(photo) = result {
            self.making = Some(Task::spawn(move || {
                let (width, height) = photo.dimensions;
                let image = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, photo.as_ref()).unwrap();
                let side = width.min(height);
                let image = imageops::resize(
                    &*imageops::crop_imm(&image, (width - side) / 2, (height - side) / 2, side, side),
                    side.min(320), side.min(320), imageops::FilterType::Triangle,
                );
                let mut bytes = Vec::new();
                Image::new(image.dimensions(), image.pixels().map(|pixel| Pixel {
                    red: pixel[0], green: pixel[1], blue: pixel[2], alpha: pixel[3],
                }).collect()).write(&mut bytes, ImageFormat::Png).unwrap();
                bytes
            }));
        }
    }
}
#[on_change(async {
    let Some(task) = &mut self.making else {return std::future::pending().await};
    match task.next().await {Some(result) => result, None => std::future::pending().await}
})]
impl OnChange<Vec<u8>> for StickerPanel {
    fn on_change(&mut self, ctx: &mut Context, sticker: Vec<u8>) {
        self.making = None;
        self.pack.get_or_insert_with(|| StickerPack::mine(ctx)).send(StickerPackAction::Add(sticker));
        self.refresh();
    }
}
#[on_event]
impl OnEvent<TouchEnd> for StickerPanel {
    fn on(&mut self, ctx: &mut Context, event: TouchEnd) -> Vec<Box<dyn DynEvent>> {
        let TouchEnd::Tap(owner, action) = &event;
        if *owner == self.owner {
            match action {
                CellAction::Sticker(sticker) => {
                    ctx.hardware.trigger_haptic();
                    ctx.emit(AttachmentEvent(SendEvent::Data(Data::Image(sticker.clone()))));
                }
                CellAction::NewSticker => self.picking = Some(ctx.hardware.pick()),
                _ => {}
            }
        }
        prism::events![event]
    }
}
impl std::fmt::Debug for StickerPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StickerPanel").field("grid", &self.grid).finish_non_exhaustive()
    }
}
