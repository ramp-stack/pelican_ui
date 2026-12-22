use prism::drawable::{Component, Drawable, Instruction, LayoutTree, Rect, text::Align};
use prism::events::{
    DynEvent, ListenCallback, ListenFuture, MediaEvent, MouseButton, MouseEvent, MouseState, WindowEvent,
};
use ptsd::emitters::DeferredPress;
use ptsd::events::Press;
use ptsd::layout::{Stack, Offset, Padding, Size};
use ptsd::navigation::{AppPage, NavigationChanged};
use uuid::Uuid;

use std::{any::Any, fmt, rc::Rc, time::{Duration, Instant}};

use crate::Context;
use crate::theme::{Theme, Icons, Color};
use crate::components::{Icon, Rectangle};
use crate::components::playback::PlaybackBadge;
use crate::components::text::{Text, TextSize, TextStyle};

type CarouselBuilder = Rc<dyn Fn(&mut Context, usize) -> Box<dyn Drawable>>;

/// Builds only the selected child and leaves claimed gestures with its controls.
pub struct Carousel {
    current: Box<dyn Drawable>,
    count: usize,
    index: usize,
    build: CarouselBuilder,
    layout: LayoutTree,
    press: DeferredPress,
    gesture: Option<(Uuid, (f32, f32), (f32, f32))>,
    pointer: bool,
    swiping: bool,
    wheel: Option<(Instant, (f32, f32))>,
    wheel_finished: bool,
    pending_scroll: Option<MouseEvent>,
}
impl Carousel {
    pub fn new(
        ctx: &mut Context, count: usize, index: usize,
        build: impl Fn(&mut Context, usize) -> Box<dyn Drawable> + 'static,
    ) -> Carousel {
        Carousel {
            current: build(ctx, index), count, index, build: Rc::new(build),
            layout: LayoutTree::default(), press: DeferredPress::default(), gesture: None,
            pointer: false, swiping: false, wheel: None, wheel_finished: false, pending_scroll: None,
        }
    }

    pub fn select(&mut self, ctx: &mut Context, index: usize) {
        if index >= self.count || index == self.index {return;}
        self.current.event(ctx, &self.layout, Box::new(MediaEvent::Pause));
        self.current = (self.build)(ctx, index);
        self.index = index;
        self.layout = self.current.layout(self.layout.0);
    }

    pub fn cancel_gesture(&mut self, ctx: &mut Context) {
        if let Some(cancel) = self.press.cancel() {
            self.current.event(ctx, &self.layout, Box::new(cancel));
            ctx.emit(cancel);
        }
        self.gesture = None;
        self.pointer = false;
        self.swiping = false;
        self.wheel = None;
        self.wheel_finished = false;
        self.pending_scroll = None;
    }

    pub fn forward_mouse(&mut self, ctx: &mut Context, mouse: MouseEvent) {
        for event in self.press.mouse(ctx.window.is_mobile, mouse) {
            if let Some(Press::Pending {id, position: Some(position)}) = event.downcast_ref() {
                self.gesture = Some((*id, *position, *position));
            }
            if let Some(Press::Cancel(id)) = event.downcast_ref() {ctx.emit(Press::Cancel(*id));}
            self.current.event(ctx, &self.layout, event);
        }
    }

    pub fn scroll(&mut self, ctx: &mut Context, mouse: MouseEvent) {
        let MouseState::Scroll(dx, dy) = mouse.state else {return;};
        let Some(position) = mouse.position else {return;};
        let now = Instant::now();
        let beginning = (dx == 0.0 && dy == 0.0)
            || self.wheel.is_none_or(|(last, _)| now.duration_since(last) > Duration::from_millis(250));
        if beginning {
            self.cancel_gesture(ctx);
            self.wheel = Some((now, (0.0, 0.0)));
            let id = Uuid::new_v4();
            self.gesture = Some((id, position, position));
            for event in self.press.press(Press::ScrollPending {id, position: Some(position)}) {
                self.current.event(ctx, &self.layout, event);
            }
            // Child claims are delivered before the change callback processes this movement.
            self.pending_scroll = Some(mouse);
            return;
        }
        self.apply_scroll(ctx, mouse);
    }

    pub fn apply_scroll(&mut self, ctx: &mut Context, mouse: MouseEvent) {
        let MouseState::Scroll(dx, dy) = mouse.state else {return;};
        let Some((last, travel)) = self.wheel.as_mut() else {return;};
        *last = Instant::now();
        travel.0 += dx;
        travel.1 += dy;
        let travel = *travel;
        if self.wheel_finished {return;}
        if self.press.claimed() || self.gesture.is_none() {
            self.forward_mouse(ctx, mouse);
        } else if travel.1.abs() > 8.0 && travel.1.abs() >= travel.0.abs() {
            self.gesture = None;
            self.forward_mouse(ctx, MouseEvent {state: MouseState::Scroll(travel.0, travel.1), ..mouse});
        } else if travel.0.abs() >= 48.0 && travel.0.abs() > travel.1.abs() {
            self.wheel_finished = true;
            if let Some(cancel) = self.press.cancel() {
                self.current.event(ctx, &self.layout, Box::new(cancel));
                ctx.emit(cancel);
            }
            self.gesture = None;
            let index = if travel.0 > 0.0 {self.index.saturating_add(1)}
                else {self.index.saturating_sub(1)};
            self.select(ctx, index);
        }
    }
}
impl Clone for Carousel {
    fn clone(&self) -> Carousel {
        Carousel {
            current: self.current.clone(), count: self.count, index: self.index,
            build: self.build.clone(),
            layout: self.layout.clone(), press: DeferredPress::default(), gesture: None,
            pointer: false, swiping: false, wheel: None, wheel_finished: false, pending_scroll: None,
        }
    }
}
impl fmt::Debug for Carousel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Carousel")
            .field("count", &self.count).field("index", &self.index).finish()
    }
}
impl AppPage for Carousel {}
impl Drawable for Carousel {
    fn request_width(&mut self) -> (f32, f32) {self.current.request_width()}
    fn request_height(&mut self, width: f32) -> (f32, f32) {self.current.request_height(width)}
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {
        self.layout = self.current.layout(size);
        self.layout.clone()
    }
    fn viewport(&mut self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) {
        self.current.viewport(layout, offset, bound);
    }
    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        self.current.draw(layout, offset, bound)
    }
    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        self.layout = layout.clone();
        if let Some(press) = event.downcast_ref::<Press>() {
            match *press {
                Press::Pending {id, position: Some(position)}
                | Press::ScrollPending {id, position: Some(position)} => {
                    self.gesture = Some((id, position, position));
                    self.pointer = matches!(press, Press::Pending {..});
                    self.swiping = false;
                }
                Press::Pending {position: None, ..} | Press::ScrollPending {position: None, ..} => {
                    self.gesture = None;
                    self.pointer = false;
                    self.swiping = false;
                }
                Press::Claim(id)
                    if !self.swiping && self.gesture.is_some_and(|gesture| gesture.0 == id) => {
                    self.gesture = None;
                }
                Press::Cancel(id) if self.gesture.is_some_and(|gesture| gesture.0 == id) => {
                    self.gesture = None;
                    self.swiping = false;
                }
                _ => {}
            }
            for event in self.press.press(*press) {self.current.event(ctx, layout, event);}
            return;
        }
        if matches!(event.downcast_ref(), Some(WindowEvent::Focused(false) | WindowEvent::Resized(_)))
            || event.is::<NavigationChanged>()
            || matches!(event.downcast_ref(), Some(MediaEvent::Pause)) {
            self.cancel_gesture(ctx);
        }
        let Some(mouse) = event.downcast_ref::<MouseEvent>().cloned() else {
            self.current.event(ctx, layout, event);
            return;
        };
        if let Some(pending) = self.pending_scroll.take() {self.apply_scroll(ctx, pending);}
        match mouse.state {
            MouseState::Pressed(MouseButton::Left) => {
                self.cancel_gesture(ctx);
                self.pointer = mouse.position.is_some();
                self.forward_mouse(ctx, mouse);
            }
            MouseState::ZoomStarted | MouseState::Zoom(_) | MouseState::ZoomEnded => {
                self.cancel_gesture(ctx);
                self.current.event(ctx, layout, Box::new(mouse));
            }
            MouseState::Scroll(..) if !self.pointer => self.scroll(ctx, mouse),
            MouseState::ScrollMomentum(..) if self.wheel_finished => {},
            MouseState::Moved | MouseState::Scroll(..) if self.pointer => {
                if let Some((id, origin, last)) = self.gesture.as_mut() {
                    if let Some(position) = mouse.position {*last = position;}
                    let travel = (last.0 - origin.0, last.1 - origin.1);
                    let slop = if ctx.window.is_mobile {8.0} else {6.0};
                    let moved = travel.0.hypot(travel.1) > slop;
                    if !self.swiping && moved && travel.0.abs() > travel.1.abs() {
                        self.swiping = true;
                        let _ = self.press.press(Press::Claim(*id));
                        self.current.event(ctx, layout, Box::new(Press::Cancel(*id)));
                        ctx.emit(Press::Claim(*id));
                    } else if !self.swiping && moved {
                        self.gesture = None;
                    }
                }
                if !self.swiping {self.forward_mouse(ctx, mouse);}
            }
            MouseState::Released(MouseButton::Left) => {
                self.pointer = false;
                if self.swiping {
                    self.swiping = false;
                    let (_, origin, last) = self.gesture.take().unwrap();
                    let travel = mouse.position.unwrap_or(last).0 - origin.0;
                    let _ = self.press.mouse(ctx.window.is_mobile, mouse);
                    if travel.abs() >= 48.0 {
                        let index = if travel < 0.0 {self.index.saturating_add(1)}
                            else {self.index.saturating_sub(1)};
                        self.select(ctx, index);
                    }
                } else {
                    self.gesture = None;
                    self.forward_mouse(ctx, mouse);
                }
            }
            MouseState::ScrollStarted | MouseState::ScrollEnded => {
                if self.wheel.is_some() {self.cancel_gesture(ctx);}
                self.forward_mouse(ctx, mouse);
            }
            _ => self.forward_mouse(ctx, mouse),
        }
    }
    fn changed(&mut self) -> ListenFuture<'_> {
        if self.pending_scroll.is_some() {
            return Box::pin(async {
                Box::new(|target: &mut dyn Any, ctx: &mut Context| {
                    let target = target.downcast_mut::<Carousel>().unwrap();
                    if let Some(mouse) = target.pending_scroll.take() {target.apply_scroll(ctx, mouse);}
                }) as ListenCallback
            });
        }
        Box::pin(async move {
            let callback = self.current.as_mut().changed().await;
            Box::new(move |target: &mut dyn Any, ctx: &mut Context| {
                callback(target.downcast_mut::<Carousel>().unwrap().current.as_mut().as_any_mut(), ctx);
            }) as ListenCallback
        })
    }
}

/// Shared photo/video overlay used by public viewer components.
#[derive(Debug, Component, Clone)]
pub struct MediaBadge(Stack, Rectangle, Option<Icon>, Option<Text>);
impl MediaBadge {
    pub fn from_badge(theme: &Theme, badge: PlaybackBadge) -> Option<MediaBadge> {
        match badge {
            PlaybackBadge::Unplayable => {
                Some(MediaBadge::label(theme, "This media can't be played here"))
            }
            PlaybackBadge::Play => Some(MediaBadge::play(theme)),
            PlaybackBadge::Loading | PlaybackBadge::None => None,
        }
    }

    pub fn play(theme: &Theme) -> Self {
        MediaBadge(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(72.0), Size::Static(72.0),
                Padding::default(),
            ),
            Rectangle::new(Color::from_hex("000000", 67), 36.0, None),
            Some(Icon::new(theme, Icons::Play, Some(Color::white()), 40.0)),
            None,
        )
    }

    pub fn label(theme: &Theme, text: &str) -> Self {
        let around_text = |margin: f32| {
            Size::custom(move |children: Vec<(f32, f32)>| {
                let size = children.last().map(|c| c.1).unwrap_or_default() + 2.0 * margin;
                (size, size)
            })
        };
        MediaBadge(
            Stack::new(
                Offset::Center, Offset::Center, around_text(12.0), around_text(6.0),
                Padding::default(),
            ),
            Rectangle::new(Color::from_hex("000000", 67), 14.0, None),
            None,
            Some(
                Text::new(
                    theme, text, TextSize::Md, TextStyle::Label(Color::white()), Align::Left, None,
                )
                .fit(),
            ),
        )
    }
}
