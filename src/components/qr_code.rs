use prism::events::{on_change, OnChange};
use prism::drawable::{Drawable, Svg};
use prism::drawable::shape::Variant;
use prism::drawable::Component;
use ptsd::layout::{Padding, Size, Offset, Stack};
use ptsd::display::Bin;
use prism::Context;
use media::{Image, Pixel};
use qrcode::{QrCode, EcLevel};

use crate::theme::{Theme, Color};
use crate::components::{Rectangle, AspectRatioImage, MaskedImage};
use crate::Task;

#[derive(Debug, Component, Clone)]
pub struct QRCode(
    Stack,
    Rectangle,
    Bin<Stack, Box<dyn Drawable>>,
    Option<AspectRatioImage<Box<dyn Drawable>>>,
    #[skip] Option<Task<Option<Image>>>,
    #[skip] Svg,
);
#[on_change(async {
    match self.4.clone() {
        Some(task) => task.await.flatten(),
        None => std::future::pending().await,
    }
})]
impl OnChange<Option<Image>> for QRCode {
    fn on_change(&mut self, _ctx: &mut Context, image: Option<Image>) {
        self.4 = None;
        match image {
            Some(image) => {
                self.2.1 = Box::new(MaskedImage(image, Variant::RoundedRectangle(8.0)));
            }
            None => {
                self.2.1 = Box::new(MaskedImage(self.5.clone(), Variant::RoundedRectangle(8.0)));
                self.3 = None;
            }
        }
    }
}
impl QRCode {
    pub fn new(theme: &Theme, data: &str) -> QRCode {
        let data = data.to_string();
        let app_icon = theme.brand().app_icon.clone();
        let dummy_qr_code = theme.brand().qr_code.clone();
        let qr_size = 300.0;
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(qr_size - 16.0),
            Size::Static(qr_size - 16.0), Padding::default(),
        );
        QRCode(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(qr_size), Size::Static(qr_size),
                Padding::default(),
            ),
            Rectangle::new(Color::white(), 8.0, None),
            Bin(layout, Box::new(MaskedImage(dummy_qr_code, Variant::RoundedRectangle(8.0)))),
            Some(AspectRatioImage::asset(theme.brand(), &app_icon, 64.0)),
            Some(Task::spawn(move || QRCode::generate(&data))),
            theme.brand().error.clone(),
        )
    }

    pub fn default(theme: &Theme) -> QRCode {
        let app_icon = theme.brand().app_icon.clone();
        let dummy_qr_code = theme.brand().qr_code.clone();
        let qr_size = 300.0;
        let layout = Stack::new(
            Offset::Center, Offset::Center, Size::Static(qr_size - 16.0),
            Size::Static(qr_size - 16.0), Padding::default(),
        );
        QRCode(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(qr_size), Size::Static(qr_size),
                Padding::default(),
            ),
            Rectangle::new(Color::white(), 8.0, None),
            Bin(layout, Box::new(MaskedImage(dummy_qr_code, Variant::RoundedRectangle(8.0)))),
            Some(AspectRatioImage::asset(theme.brand(), &app_icon, 64.0)),
            Some(Task::spawn(|| QRCode::generate("https://ramp.com/design_systems/pelican_ui"))),
            theme.brand().error.clone(),
        )
    }

    pub fn generate(data: &str) -> Option<Image> {
        let scale: usize = 60;
        let fg = [0u8, 0, 0];

        let code = QrCode::with_error_correction_level(data, EcLevel::H).ok()?;

        let module_count = code.width();
        let img_size = module_count * scale;
        // Reserve whole cells for the 64px app icon and its 4px margin in the 284px image.
        let logo_size = (module_count * 72).div_ceil(284);
        let logo_start = (module_count - logo_size) / 2;
        let logo_end = module_count - logo_start;

        let mut buf = vec![255u8; img_size * img_size * 3];

        let r = (scale / 2) as i32;
        let cx = r;
        let cy = r;
        let rr = r * r;

        let mut dot_rows = Vec::with_capacity(scale);

        for y in 0..scale as i32 {
            let mut row = Vec::new();
            for x in 0..scale as i32 {
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= rr {row.push((x as usize * 3, fg));}
            }
            dot_rows.push(row);
        }

        for y in 0..module_count {
            let py = y * scale;
            for x in 0..module_count {
                if (logo_start..logo_end).contains(&x) && (logo_start..logo_end).contains(&y) {
                    continue;
                }
                if code[(x, y)] != qrcode::Color::Dark {continue;}
                let px = x * scale;
                if code.is_functional(x, y) {
                    for dy in 0..scale {
                        let start = ((py + dy) * img_size + px) * 3;
                        for pixel in buf[start..start + scale * 3].as_chunks_mut::<3>().0 {
                            *pixel = fg;
                        }
                    }
                } else {QRCode::blit_dot(&mut buf, img_size, px, py, &dot_rows);}
            }
        }

        let pixels = buf.as_chunks::<3>().0.iter()
            .map(|pixel| Pixel { red: pixel[0], green: pixel[1], blue: pixel[2], alpha: 255 })
            .collect();
        Some(Image::new((img_size as u32, img_size as u32), pixels))
    }

    pub fn blit_dot(buf: &mut [u8], img_size: usize, px: usize, py: usize, dot_rows: &[Vec<(usize, [u8; 3])>]) {
        for (dy, row) in dot_rows.iter().enumerate() {
            let base = ((py + dy) * img_size + px) * 3;
            for &(dx3, rgb) in row {
                let i = base + dx3;
                buf[i] = rgb[0];
                buf[i + 1] = rgb[1];
                buf[i + 2] = rgb[2];
            }
        }
    }
}
