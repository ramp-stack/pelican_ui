use prism::drawable::{Component, text::Align};
use prism::events::{ChildEvent, DynEvent, Event, MediaEvent, OnChange, OnEvent, Timer, WindowEvent, on_change, on_event};
use prism::hardware::{Camera, VideoFrame};
use maverick_os::{Hardware, Image};
use ptsd::layout::{Column, Offset, Padding, Size, Stack};
use ptsd::navigation::NavigationChanged;
use uuid::Uuid;

use std::time::Duration;

use crate::{Context, Task};
use crate::components::MediaViewport;
use crate::components::button::GhostIconButton;
use crate::components::text::{Text, TextSize, TextStyle};
use crate::interface::general::FullScreenOverlay;
use crate::theme::Theme;

crate::closure_trait!(PhotoCaptured, FnMut(&mut Context, Image));

#[derive(Debug, Clone, Component)]
pub struct CameraView {
    layout: Stack,
    preview: MediaViewport,
    controls: FullScreenOverlay<CaptureControls>,
    #[skip] camera: Option<Camera>,
    #[skip] latest: Option<Image>,
    #[skip] capture: Option<Task<Image>>,
    #[skip] start: Timer,
    #[skip] token: Uuid,
    #[skip] theme: Theme,
    #[skip] on_capture: Box<dyn PhotoCaptured>,
    #[skip] failed: bool,
    #[skip] focused: bool,
    #[skip] finished: bool,
}
impl CameraView {
    pub fn new(theme: &Theme, hardware: Hardware, on_capture: Box<dyn PhotoCaptured>) -> Self {
        let token = Uuid::new_v4();
        CameraView {
            layout: Stack::new(Offset::Center, Offset::End, Size::Fill, Size::Fill, Padding::default()),
            preview: MediaViewport::camera(hardware, true),
            controls: FullScreenOverlay::new(theme, CaptureControls {
                layout: Column::new(12.0, Offset::Center, Size::Fill, Padding::new(16.0), None),
                notice: None,
                capture: GhostIconButton::capture(theme, true, Box::new(move |ctx: &mut Context, _: &Theme| {
                    ctx.emit(CapturePhoto(token));
                })),
            }),
            camera: None, latest: None, capture: None, start: Timer::new(Duration::ZERO),
            token, theme: theme.clone(), on_capture, failed: false, focused: true, finished: false,
        }
    }

    pub fn disable(&mut self, disabled: bool) {
        self.preview.disable(disabled);
        self.controls.content.capture.1.disable(disabled);
    }

    pub fn open(&mut self, ctx: &mut Context) {
        self.failed = false;
        self.latest = None;
        self.preview.reset();
        self.controls.content.notice = None;
        self.disable(true);
        match ctx.hardware.start_camera() {
            Ok(camera) => self.camera = Some(camera),
            Err(error) => self.error(&error),
        }
    }

    pub fn error(&mut self, message: &str) {
        self.camera = None;
        self.latest = None;
        self.failed = true;
        self.preview.disable(true);
        self.controls.content.notice = Some(Text::new(
            &self.theme, message, TextSize::Sm, TextStyle::Secondary, Align::Center, None,
        ));
        self.controls.content.capture.1.disable(!self.focused);
    }

    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.camera = None;
            self.latest = None;
            self.start.cancel();
            self.disable(true);
        } else if !self.finished && self.capture.is_none() && self.camera.is_none() {
            self.start.reset(Duration::ZERO);
        }
    }

    fn finish(&mut self, ctx: &mut Context, image: Image) {
        self.finished = true;
        (self.on_capture)(ctx, image);
    }
}
#[on_event]
impl OnEvent<CapturePhoto> for CameraView {
    fn on(&mut self, ctx: &mut Context, event: CapturePhoto) -> Vec<Box<dyn DynEvent>> {
        if event.0 != self.token {return prism::events![event];}
        if !self.focused || self.finished || self.capture.is_some() {return vec![];}
        if self.failed {self.open(ctx);}
        else if let Some(image) = self.latest.take() {
            let zoom = self.preview.zoom();
            self.camera = None;
            self.disable(true);
            if zoom > 1.0 {
                self.capture = Some(Task::spawn(move || {
                    let (source_width, source_height) = image.dimensions;
                    let width = ((source_width as f32 / zoom).round() as u32).max(1);
                    let height = ((source_height as f32 / zoom).round() as u32).max(1);
                    let left = ((source_width - width) / 2) as usize;
                    let mut pixels = Vec::with_capacity(width as usize * height as usize);
                    for row in image.chunks_exact(source_width as usize)
                        .skip(((source_height - height) / 2) as usize).take(height as usize) {
                        pixels.extend_from_slice(&row[left..left + width as usize]);
                    }
                    Image::new((width, height), pixels)
                }));
            } else {self.finish(ctx, image);}
        }
        vec![]
    }
}
#[on_change(self.start.next())]
impl OnChange<()> for CameraView {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {
        if self.focused && !self.finished && self.capture.is_none() {self.open(ctx);}
    }
}
#[on_change(async {
    match &mut self.camera {
        Some(camera) => camera.latest().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<Option<VideoFrame>> for CameraView {
    fn on_change(&mut self, _: &mut Context, frame: Option<VideoFrame>) {
        if !self.focused || self.finished || self.capture.is_some() {return;}
        match frame {
            Some(frame) if !frame.corrupted
                && frame.image.dimensions.0 > 0 && frame.image.dimensions.1 > 0 => {
                self.preview.preview(frame.image.clone());
                self.latest = Some(frame.image);
                self.disable(false);
            }
            Some(_) => {},
            None => self.error(&self.camera.as_ref().and_then(Camera::error)
                .unwrap_or_else(|| "The camera stopped. Please try again.".into())),
        }
    }
}
#[on_change(async {
    match &mut self.capture {
        Some(capture) => capture.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<Option<Image>> for CameraView {
    fn on_change(&mut self, ctx: &mut Context, photo: Option<Image>) {
        self.capture = None;
        if self.finished {return;}
        match photo {
            Some(photo) => self.finish(ctx, photo),
            None => self.error("This photo could not be captured. Please try again."),
        }
    }
}
#[on_event]
impl OnEvent<WindowEvent> for CameraView {
    fn on(&mut self, _: &mut Context, event: WindowEvent) -> Vec<Box<dyn DynEvent>> {
        if let WindowEvent::Focused(focused) = event {self.focus(focused);}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<MediaEvent> for CameraView {
    fn on(&mut self, _: &mut Context, event: MediaEvent) -> Vec<Box<dyn DynEvent>> {
        if matches!(event, MediaEvent::Pause) {
            self.capture = None;
            self.focus(false);
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<NavigationChanged> for CameraView {
    fn on(&mut self, _: &mut Context, event: NavigationChanged) -> Vec<Box<dyn DynEvent>> {
        self.focus(true);
        prism::events![event]
    }
}

#[derive(Debug, Clone, Component)]
struct CaptureControls {
    layout: Column,
    notice: Option<Text>,
    capture: GhostIconButton,
}

#[derive(Debug, Clone, Copy)]
struct CapturePhoto(Uuid);
impl Event for CapturePhoto {
    fn pass(&self, _: &mut Context, children: &mut [ChildEvent<'_, Self>]) {
        for child in children {*child.event = Some(*self);}
    }
}
