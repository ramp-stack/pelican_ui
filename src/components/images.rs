use prism::drawable::{Area, Component, Drawable, Layout, LayoutTree, Rect, Instruction, Item};
use prism::drawable::shape::Variant;
use prism::drawable::Svg;
use media::Image;
use ptsd::layout::{Stack, Offset, Size, Padding};

use crate::theme::{Theme, Color, Icons};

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
