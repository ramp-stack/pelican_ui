use prism::drawable::{Area, Component, Drawable, Layout, LayoutTree, Rect, Instruction, Item};
use prism::drawable::shape::Variant;
use prism::drawable::Svg;
use prism::events::{
    ChildEvent, DynEvent, ListenCallback, ListenFuture, MouseButton, MouseEvent, MouseState, WindowEvent,
};
use prism::hardware::Player;
use maverick_os::{Hardware, Image};
use ptsd::events::Press;
use ptsd::layout::{Stack, Offset, Size, Padding};
use uuid::Uuid;

use std::any::Any;

use crate::Context;
use crate::theme::{BrandResources, Theme, Color, Icons};

#[derive(Component, Clone, Debug)]
pub enum Icon {
    Raw { layout: Stack, image: Svg },
    Tinted { layout: Stack, image: prism::drawable::Icon },
}
impl Icon {
    pub fn new(theme: &Theme, name: Icons, color: Option<Color>, size: f32) -> Self {
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(size), Size::Static(size),
            Padding::default(),
        );
        let image = theme.icons().get(name);
        match color {
            Some(color) => {
                Icon::Tinted { layout, image: prism::drawable::Icon(image, color.into()) }
            }
            None => Icon::Raw { layout, image },
        }
    }
}

#[derive(Component, Clone, Debug)]
pub struct AspectRatioImage<D: Drawable + Clone = Image>(Stack, D);
impl AspectRatioImage<Box<dyn Drawable>> {
    pub fn asset(resources: &BrandResources, path: &str, width: f32) -> Self {
        let (name, extension) = path.rsplit_once('.').unwrap();
        let (image, dimensions): (Box<dyn Drawable>, _) = if extension == "svg" {
            let image = resources.svgs.get(name).unwrap().clone();
            let dimensions = image.dimensions();
            (Box::new(image), dimensions)
        } else {
            let image = resources.images.get(name).unwrap().clone();
            let dimensions = (image.dimensions.0 as f32, image.dimensions.1 as f32);
            (Box::new(image), dimensions)
        };
        AspectRatioImage(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(width),
                Size::Static(width * dimensions.1 / dimensions.0), Padding::default(),
            ),
            image,
        )
    }
}
impl AspectRatioImage<Image> {
    pub fn new(image: Image, width: f32) -> Self {
        let dimensions = image.dimensions;
        let height = width * dimensions.1 as f32 / dimensions.0 as f32;
        AspectRatioImage(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(width), Size::Static(height),
                Padding::default(),
            ),
            image,
        )
    }
}
impl AspectRatioImage<Svg> {
    pub fn svg(image: Svg, width: f32) -> Self {
        let dimensions = image.dimensions();
        let height = width * dimensions.1 / dimensions.0;
        AspectRatioImage(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(width), Size::Static(height),
                Padding::default(),
            ),
            image,
        )
    }
}

#[derive(Debug, Clone)]
pub struct MaskedImage<D: Drawable + Clone = Image>(pub D, pub Variant);
impl<D: Drawable + Clone> Drawable for MaskedImage<D> {
    fn request_width(&mut self) -> (f32, f32) {self.0.request_width()}
    fn request_height(&mut self, width: f32) -> (f32, f32) {self.0.request_height(width)}
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {self.0.layout(size)}
    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        let mut instructions = self.0.draw(layout, offset, bound);
        for instruction in &mut instructions {
            match &mut instruction.item {
                Item::Image(shape, ..) | Item::Svg(shape, ..) => shape.variant = self.1,
                _ => {}
            }
        }
        instructions
    }
}

/// A fitted photo or video viewport with bounded zoom and drag; camera previews stay centered.
pub struct MediaViewport {
    media: Option<Box<dyn Drawable>>,
    dimensions: (u32, u32),
    camera: Option<Hardware>,
    device_zoom: bool,
    enabled: bool,
    scale: f32,
    offset: (f32, f32),
    drag: Option<(f32, f32)>,
    press: Option<Uuid>,
    // Keep the starting media-space anchor and unclamped scale until the pinch ends.
    pinch: Option<((f32, f32), f64)>,
}
impl std::fmt::Debug for MediaViewport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaViewport").field("dimensions", &self.dimensions)
            .field("scale", &self.scale).field("device_zoom", &self.device_zoom).finish_non_exhaustive()
    }
}
impl Clone for MediaViewport {
    fn clone(&self) -> Self {
        MediaViewport {
            media: self.media.clone(), dimensions: self.dimensions,
            camera: self.camera.clone(), device_zoom: self.device_zoom, enabled: self.enabled,
            scale: self.scale, offset: self.offset, drag: None, press: None, pinch: None,
        }
    }
}
impl MediaViewport {
    pub fn new(photo: &Image) -> MediaViewport {
        MediaViewport {
            media: Some(Box::new(photo.clone())), dimensions: photo.dimensions,
            camera: None, device_zoom: false, enabled: true, scale: 1.0,
            offset: (0.0, 0.0), drag: None, press: None, pinch: None,
        }
    }

    pub fn camera(hardware: Hardware, disabled: bool) -> Self {
        MediaViewport {
            media: None, dimensions: (1, 1), camera: Some(hardware), device_zoom: false,
            enabled: !disabled, scale: 1.0,
            offset: (0.0, 0.0), drag: None, press: None, pinch: None,
        }
    }

    pub fn player(player: Player, dimensions: (u32, u32)) -> Self {
        MediaViewport {
            media: Some(Box::new(player)), dimensions, camera: None, device_zoom: false,
            enabled: true, scale: 1.0,
            offset: (0.0, 0.0), drag: None, press: None, pinch: None,
        }
    }

    pub fn set_player(&mut self, player: Player, dimensions: (u32, u32)) {
        self.media = Some(Box::new(player));
        self.dimensions = dimensions;
    }

    /// Only the zoom still needed on the delivered frame, for both display and capture.
    pub fn zoom(&self) -> f32 {if self.device_zoom {1.0} else {self.scale}}
    pub fn preview(&mut self, image: Image) {
        self.dimensions = image.dimensions;
        self.media = Some(Box::new(image));
    }
    pub fn disable(&mut self, disabled: bool) {
        self.enabled = !disabled;
        if disabled {self.drag = None; self.press = None; self.pinch = None;}
    }
    pub fn reset(&mut self) {
        self.media = None;
        self.scale = 1.0;
        self.device_zoom = false;
        self.offset = (0.0, 0.0);
        self.drag = None;
        self.press = None;
        self.pinch = None;
        self.enabled = false;
    }

    pub fn fitted(&self, available: (f32, f32)) -> Area {
        let mut fit = AspectFit::new(self.dimensions);
        fit.request_width(vec![(0.0, f32::MAX)]);
        fit.layout(available)[0]
    }

    pub fn pan(&mut self, delta: (f32, f32), available: (f32, f32)) {
        if self.camera.is_some() {return;}
        let fitted = self.fitted(available);
        let limit = (
            ((fitted.size.0 * self.scale - available.0) / 2.0).max(0.0),
            ((fitted.size.1 * self.scale - available.1) / 2.0).max(0.0),
        );
        self.offset = (
            (self.offset.0 + delta.0).clamp(-limit.0, limit.0),
            (self.offset.1 + delta.1).clamp(-limit.1, limit.1),
        );
    }

    pub fn zoom_at(&mut self, factor: f32, position: (f32, f32), available: (f32, f32)) {
        if !factor.is_finite() || factor <= 0.0 {return;}
        let position = (position.0 - available.0 / 2.0, position.1 - available.1 / 2.0);
        let (anchor, scale) = if let Some((anchor, scale)) = &mut self.pinch {
            *scale *= f64::from(factor);
            (*anchor, *scale)
        } else {
            (((position.0 - self.offset.0) / self.scale,
              (position.1 - self.offset.1) / self.scale), f64::from(self.scale) * f64::from(factor))
        };
        let scale = scale.clamp(1.0, 8.0) as f32;
        if let Some(camera) = &self.camera {
            if let Some(zoom) = camera.set_camera_zoom(scale) {
                self.scale = zoom;
                self.device_zoom = true;
            } else if !self.device_zoom {
                self.scale = scale;
            }
            return;
        }
        self.scale = scale;
        self.offset = (position.0 - anchor.0 * scale, position.1 - anchor.1 * scale);
        self.pan((0.0, 0.0), available);
    }
}
impl Drawable for MediaViewport {
    fn request_width(&mut self) -> (f32, f32) {(0.0, f32::MAX)}
    fn request_height(&mut self, _: f32) -> (f32, f32) {(0.0, f32::MAX)}
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {
        self.pan((0.0, 0.0), size);
        LayoutTree(size, vec![])
    }
    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        let Some(media) = &self.media else {return vec![];};
        let fitted = self.fitted(layout.0);
        let clip = if self.camera.is_some() {fitted} else {Area {offset: (0.0, 0.0), size: layout.0}};
        let left = bound.0.max(offset.0 + clip.offset.0);
        let top = bound.1.max(offset.1 + clip.offset.1);
        let bound = (
            left, top,
            (bound.0 + bound.2).min(offset.0 + clip.offset.0 + clip.size.0) - left,
            (bound.1 + bound.3).min(offset.1 + clip.offset.1 + clip.size.1) - top,
        );
        if bound.2 <= 0.0 || bound.3 <= 0.0 {return vec![];}
        let size = (fitted.size.0 * self.zoom(), fitted.size.1 * self.zoom());
        let origin = (
            offset.0 + (layout.0.0 - size.0) / 2.0 + self.offset.0,
            offset.1 + (layout.0.1 - size.1) / 2.0 + self.offset.1,
        );
        media.draw(&LayoutTree(size, vec![]), origin, bound)
    }
    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        if let Some(WindowEvent::Focused(false) | WindowEvent::Resized(_)) = event.downcast_ref() {
            self.drag = None;
            self.press = None;
            self.pinch = None;
        }
        if !self.enabled || self.media.is_none() {return;}
        if let Some(press) = event.downcast_ref::<Press>() {
            match *press {
                Press::Pending {id, position: Some(position)} if self.camera.is_none() && self.scale > 1.0 => {
                    self.drag = Some(position);
                    self.press = Some(id);
                    ctx.emit(Press::Claim(id));
                }
                Press::ScrollPending {id, position: Some(_)} if self.camera.is_none() && self.scale > 1.0 => {
                    self.drag = None;
                    self.press = Some(id);
                    ctx.emit(Press::Claim(id));
                }
                Press::Cancel(id) if self.press == Some(id) => {
                    self.drag = None;
                    self.press = None;
                }
                _ => {},
            }
        }
        let Some(mouse) = event.downcast_ref::<MouseEvent>() else {
            self.media.as_mut().unwrap().event(ctx, layout, event);
            return;
        };
        match (mouse.state, mouse.position) {
            (MouseState::ZoomStarted, position) => {
                self.pinch = position.map(|position| (
                    ((position.0 - layout.0.0 / 2.0 - self.offset.0) / self.scale,
                     (position.1 - layout.0.1 / 2.0 - self.offset.1) / self.scale),
                    f64::from(self.scale),
                ));
                self.drag = None;
                self.press = None;
            }
            (MouseState::Zoom(factor), position)
                if self.pinch.is_some() && factor.is_finite() && factor > 0.0 => {
                if let Some(position) = position {self.zoom_at(factor, position, layout.0);}
                else if let Some((_, scale)) = &mut self.pinch {*scale *= f64::from(factor);}
            }
            (MouseState::ZoomEnded, _) => self.pinch = None,
            (MouseState::Pressed(MouseButton::Left), position) if self.camera.is_none() && self.scale > 1.0 => {
                self.drag = position;
            }
            (MouseState::Scroll(dx, dy), Some(_)) if self.press.is_some() && self.drag.is_none() => {
                self.pan((-dx, -dy), layout.0);
            }
            (MouseState::Moved | MouseState::Scroll(..), Some(position)) => {
                if let Some(previous) = self.drag {
                    self.pan((position.0 - previous.0, position.1 - previous.1), layout.0);
                    self.drag = Some(position);
                }
            }
            (MouseState::Released(MouseButton::Left), _) => {
                self.drag = None;
                self.press = None;
            }
            _ => {
                let fitted = self.fitted(layout.0);
                let mut output = None;
                event.pass_dyn(ctx, &mut [ChildEvent {area: &fitted, event: &mut output}]);
                if let Some(event) = output {
                    self.media.as_mut().unwrap().event(ctx, &LayoutTree(fitted.size, vec![]), event);
                }
            }
        }
    }

    fn changed(&mut self) -> ListenFuture<'_> {
        Box::pin(async move {
            let callback = match &mut self.media {
                Some(media) => media.as_mut().changed().await,
                None => std::future::pending().await,
            };
            Box::new(move |target: &mut dyn Any, ctx: &mut Context| {
                let target = target.downcast_mut::<MediaViewport>().unwrap();
                callback(target.media.as_mut().unwrap().as_mut().as_any_mut(), ctx);
            }) as ListenCallback
        })
    }
}

/// Center media inside the available viewport without stretching or cropping.
#[derive(Debug, Clone)]
pub struct AspectFit((u32, u32), usize);
impl AspectFit {
    pub fn new(size: (u32, u32)) -> Self {Self(size, 0)}
}
impl Layout for AspectFit {
    fn request_width(&mut self, children: Vec<(f32, f32)>) -> (f32, f32) {
        self.1 = children.len();
        (0.0, f32::MAX)
    }

    fn assign_width(&mut self, width: f32) -> Vec<f32> {vec![width; self.1]}
    fn request_height(&mut self, _width: f32, _children: Vec<(f32, f32)>) -> (f32, f32) {
        (0.0, f32::MAX)
    }

    fn layout(&mut self, available: (f32, f32)) -> Vec<Area> {
        let intrinsic = (self.0.0.max(1) as f32, self.0.1.max(1) as f32);
        let scale = (available.0 / intrinsic.0).min(available.1 / intrinsic.1).max(0.0);
        let size = (intrinsic.0 * scale, intrinsic.1 * scale);
        let offset = ((available.0 - size.0) / 2.0, (available.1 - size.1) / 2.0);
        vec![Area { offset, size }; self.1]
    }
}
