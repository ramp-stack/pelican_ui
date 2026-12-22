use prism::drawable::{Area, Component, Drawable, LayoutTree, Rect, Instruction, Layout};
use prism::events::{DynEvent, MouseEvent, MouseState, MouseButton, KeyboardEvent, KeyboardState, Key};
use prism::events::{OnChange, on_change, ListenCallback, ListenFuture, Timer};
use prism::Context;
use ptsd::layout::{Column, Row, Stack, Offset, Size, Padding, Wrap};
use ptsd::display::{Bin, Opt, Dismissible, DismissEdge};
use ptsd::interfaces::{ShowKeyboard, CustomKeyboardVisibilityChanged};
use ptsd::interactions;
use uuid::Uuid;
use prism::hardware::Data as ClipboardData;
use maverick_os::Data;
pub use ptsd::input::{ComposerDraft, MessageBarEvent, PreparedAttachment, PrepareFn, SendFn};

use std::any::Any;
use std::time::{Duration, Instant};
use std::collections::VecDeque;

use crate::theme::{self, Theme, Icons, Variant, ButtonColorScheme};
use crate::components::{
    TextInput, TextInputEvent, AttachButton, SubmitFn, ValidFn, AttachmentEvent, SendEvent,
    Gif, Gifs, MaskedImage, GifPlayer, Rectangle,
};
use crate::components::button::{GhostIconButton, IconButton, ButtonSize, ButtonStyle};
use crate::Task;
use crate::interface::system::{Panel, Panels};

type DraftAttachment = (
    Uuid, SendEvent, Option<PreparedAttachment>, Option<Task<Option<PreparedAttachment>>>,
);

#[derive(Debug, Clone)]
pub struct MessageBar(MessageBarContent);
impl MessageBar {
    pub fn new(
        theme: &Theme, placeholder: &str, bottom_padding: f32, prepare: Option<PrepareFn>,
        on_submit: impl SendFn, valid: impl ValidFn,
    ) -> Self {
        MessageBar(MessageBarContent::new(
            theme, placeholder, bottom_padding, prepare, on_submit, valid, true,
        ))
    }

    pub fn text_input(
        theme: &Theme, placeholder: &str, bottom_padding: f32,
        on_submit: impl SendFn, valid: impl ValidFn,
    ) -> Self {
        MessageBar(MessageBarContent::new(
            theme, placeholder, bottom_padding, None, on_submit, valid, false,
        ))
    }

    pub fn field(&mut self) -> &mut TextInput {&mut self.0.field}

    pub fn deactivate(&mut self, ctx: &mut Context) {
        self.0.initial = true;
        self.0.custom_keyboard_visible = false;
        self.0.show_panel(ctx, None);
        self.0.field.error(Ok(()));
        self.0.field.event(
            ctx, &LayoutTree::default(), Box::new(ptsd::events::TextInput::Focused(false)),
        );
        ctx.emit(ShowKeyboard::Hide);
    }
}
impl Drawable for MessageBar {
    fn request_width(&mut self) -> (f32, f32) {
        if self.0.attachments {self.0.toolbar.inner().request_width();}
        self.0.request_width()
    }
    fn request_height(&mut self, width: f32) -> (f32, f32) {
        if !self.0.attachments {
            self.0.field.inner.keyboard_dismiss_padding(self.0.bottom_padding);
            return self.0.request_height(width);
        }
        if self.0.active.is_some() && self.0.panels.inner_ref().is_dismissing() {
            let height = self.0.panels.request_height(width).0;
            self.0.toolbar.inner().layout.limit = Some(height);
        }
        self.0.toolbar.inner().request_height(width);
        let height = self.0.toolbar.inner_ref().layout.height;
        self.0.field.inner.keyboard_dismiss_padding(height + self.0.bottom_padding);
        self.0.request_height(width)
    }
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {Drawable::layout(&mut self.0, size)}
    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        self.0.draw(layout, offset, bound)
    }
    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        let preparing = self.0.preparing();
        for event in self.0.on_event(ctx, layout, event) {self.0.event(ctx, layout, event);}
        if self.0.preparing() != preparing {self.0.refresh_drafts(ctx);}
    }

    fn retain(&mut self, ctx: &mut Context, old: &dyn Drawable) {
        let Some(old) = old.downcast_ref::<MessageBar>() else {return;};
        if self.0.attachments != old.0.attachments {return;}
        self.0.field.1.retain_editing(&old.0.field.1);
        self.0.keyboard_handoff = old.0.keyboard_handoff;
        self.0.handoff_frame = old.0.handoff_frame.clone();
        self.0.resting_bottom = old.0.resting_bottom;
        self.0.active = old.0.active;
        self.0.custom_keyboard_visible = old.0.custom_keyboard_visible;
        self.0.initial = old.0.initial;
        self.0.drafts = old.0.drafts.clone();
        self.0.pasting = old.0.pasting.clone();
        self.0.toolbar.inner().attach = old.0.toolbar.inner_ref().attach.clone();
        self.0.panels = old.0.panels.clone();
        self.0.refresh_drafts(ctx);
        self.0.refresh_panels(ctx);
        self.0.refresh_toolbar(ctx);
    }

    fn changed(&mut self) -> ListenFuture<'_> {
        Box::pin(async move {
            let callback = Component::listen(&mut self.0).await;
            Box::new(move |target: &mut dyn Any, ctx: &mut Context| {
                callback(&mut target.downcast_mut::<Self>().unwrap().0, ctx);
            }) as ListenCallback
        })
    }
}

#[derive(Debug, Component, Clone)]
struct MessageBarContent {
    layout: Column,
    field: Bin<Stack, TextInput>,
    toolbar: Opt<Toolbar>,
    panels: Opt<Dismissible<Bin<ComposerLayout<Stack>, Panels>>>,
    #[skip] keyboard_handoff: Option<(Instant, f32)>,
    #[skip] handoff_frame: Timer,
    #[skip] resting_bottom: Option<(f32, f32)>,
    #[skip] active: Option<Panel>,
    #[skip] custom_keyboard_visible: bool,
    #[skip] bottom_padding: f32,
    #[skip] initial: bool,
    #[skip] theme: Theme,
    #[skip] prepare: Option<PrepareFn>,
    #[skip] on_submit: Box<dyn SendFn>,
    #[skip] valid: Box<dyn ValidFn>,
    #[skip] attachments: bool,
    #[skip] drafts: Vec<DraftAttachment>,
    #[skip] pasting: VecDeque<(Task<Option<SendEvent>>, Option<String>)>,
}
impl MessageBarContent {
    pub fn new(
        theme: &Theme, placeholder: &str, bottom_padding: f32, prepare: Option<PrepareFn>,
        on_submit: impl SendFn,
        valid: impl ValidFn, attachments: bool,
    ) -> Self {
        let mut valid = Box::new(valid) as Box<dyn ValidFn>;
        let valid = Box::new(move |ctx: &mut Context, value: &mut String| {
            (!attachments && value.trim().is_empty()) || valid.validate(ctx, value)
        }) as Box<dyn ValidFn>;
        // The composer handles Submit before it reaches the field, so text and
        // attachments are sent by one explicit action.
        let send = (
            Icons::Send,
            Box::new(|_: &mut Context, _: &mut String| {}) as Box<dyn SubmitFn>,
            valid.clone(),
        );
        let colors = theme::ButtonColorSet::new(theme.colors(), Variant::Ghost);
        let highlighted =
            ButtonColorScheme {background: colors.pressed.background,..colors.default};
        let pages = [
            (Icons::Emoji, MessageBarEvent::Panel(Panel::Emoji)),
            (Icons::Sticker, MessageBarEvent::Panel(Panel::Stickers)),
            (Icons::Gif, MessageBarEvent::Panel(Panel::Gifs)),
        ];
        let buttons = pages.into_iter()
            .map(|(icon, action)| {
                let looks = [colors.default, highlighted].map(|c| {
                    let action = action.clone();
                    let layout = Stack::new(
                        Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                        Padding(4.0, 6.0, 4.0, 8.0),
                    );
                    let face = Bin(
                        layout,
                        IconButton::new(
                            theme, icon, ButtonStyle::Ghost, ButtonSize::Medium, c.background,
                            c.outline, c.label,
                        ),
                    );
                    interactions::Button::new(
                        face, None::<IconButton>, None::<IconButton>, None::<IconButton>,
                        None::<IconButton>, move |ctx: &mut Context| ctx.emit(action.clone()), false,
                    )
                });
                let visible = action != MessageBarEvent::Panel(Panel::Emoji);
                Opt::new(
                    PageButton {
                        layout: Stack::default(),
                        button: looks[0].clone(),
                        action,
                        looks,
                        selected: false,
                    },
                    visible,
                )
            })
            .collect();
        let hide = GhostIconButton::new(
            theme,
            Icons::DownArrow,
            Stack::new(
                Offset::End, Offset::Center, Size::Fit, Size::Fit, Padding(4.0, 6.0, 0.0, 8.0),
            ),
            |ctx, _| ctx.emit(MessageBarEvent::Hide),
        );
        Self {
            layout: Column::new(0.0, Offset::Start, Size::Fill, Padding::default(), None),
            field: Bin(
                Stack::new(
                    Offset::Start, Offset::Start, Size::Fit, Size::Fit, Padding(0.0, 8.0, 0.0, 6.0),
                ),
                TextInput::new(
                    theme, uuid::Uuid::new_v4(), None, None, Some(placeholder), None, Some(send),
                ),
            ),
            toolbar: Opt::new(
                Toolbar {
                    layout: ComposerLayout::new(Row::new(
                        0.0, Offset::Center, Size::Fit, Padding::default(),
                    )),
                    buttons,
                    attach: AttachButton::new(
                        theme,
                        Stack::new(
                            Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                            Padding(4.0, 6.0, 4.0, 8.0),
                        ),
                    ),
                    capture: GhostIconButton::new(
                        theme,
                        Icons::Camera,
                        Stack::new(
                            Offset::Center, Offset::Center, Size::Fit, Size::Fit,
                            Padding(4.0, 6.0, 4.0, 8.0),
                        ),
                        |ctx, _| ctx.emit(MessageBarEvent::Capture),
                    ),
                    hide: Bin(
                        Stack::new(
                            Offset::End, Offset::Center, Size::custom(|_| (0.0, f32::MAX)),
                            Size::Fit, Padding::default(),
                        ),
                        Opt::new(hide, false),
                    ),
                },
                false,
            ),
            panels: Opt::new(
                Dismissible::new(
                    Bin(
                        ComposerLayout::new(Stack::new(
                            Offset::Start, Offset::Start, Size::Fill, Size::Fit,
                            Padding(0.0, 4.0, 0.0, 8.0),
                        )),
                        Panels::new(theme),
                    ),
                    DismissEdge::Bottom,
                ),
                false,
            ),
            keyboard_handoff: None,
            handoff_frame: Timer::default(),
            resting_bottom: None,
            active: None,
            custom_keyboard_visible: false,
            bottom_padding,
            initial: true,
            theme: theme.clone(),
            prepare,
            on_submit: Box::new(on_submit),
            valid,
            attachments,
            drafts: Vec::new(),
            pasting: VecDeque::new(),
        }
    }

    pub fn stage(&mut self, ctx: &mut Context, attachment: SendEvent) {
        if !self.attachments {return;}
        let keep_panel = matches!(
            (&attachment, self.active),
            (SendEvent::Gif(_), Some(Panel::Gifs)) | (SendEvent::Data(Data::Image(_)), Some(Panel::Stickers))
        );
        let task = self.prepare.map(|prepare| {
            let attachment = attachment.clone();
            Task::spawn(move || prepare(&attachment))
        });
        self.drafts.push((Uuid::new_v4(), attachment, None, task));
        self.field.error(Ok(()));
        self.refresh_drafts(ctx);
        if !keep_panel {
            if self.panels.inner_ref().child.searching() {ctx.emit(ShowKeyboard::Hide);}
            self.show_panel(ctx, None);
        }
    }

    pub fn refresh_drafts(&mut self, ctx: &mut Context) {
        let previews: Vec<Box<dyn Drawable>> = self.drafts.iter()
            .map(|(id, attachment, _, _)| {
                Box::new(DraftPreview::new(&self.theme, *id, attachment)) as Box<dyn Drawable>
            }).chain((0..self.pasting.len() + self.toolbar.inner_ref().attach.pending()).map(|_| {
                Box::new(Bin(
                    Stack::new(
                        Offset::Center, Offset::Center, Size::Static(96.0), Size::Static(96.0),
                        Padding::default(),
                    ),
                    Rectangle::new(self.theme.colors().get(ptsd::Background::Secondary), 8.0, None),
                )) as Box<dyn Drawable>
            }))
            .collect();
        let preview = (!previews.is_empty()).then(|| {
            Box::new(Bin(
                Stack::new(
                    Offset::Start, Offset::Start, Size::Fill,
                    Size::custom(|heights| {let height = heights[0].1.min(112.0); (height, height)}),
                    Padding(8.0, 8.0, 8.0, 0.0),
                ),
                ptsd::emitters::Scrollable::new(Bin(Wrap::start(8.0, 8.0), previews)),
            )) as Box<dyn Drawable>
        });
        self.field.set_preview(preview);
        self.refresh_submission(ctx);
    }

    pub fn preparing(&self) -> usize {
        self.pasting.len() + self.toolbar.inner_ref().attach.pending()
            + self.drafts.iter().filter(|(_, _, _, task)| task.is_some()).count()
    }

    fn refresh_submission(&mut self, ctx: &mut Context) {
        let ready = self.preparing() == 0;
        self.field.additional_value(ctx, !self.drafts.is_empty());
        self.field.submit_on_enter(self.drafts.is_empty() && ready);
        self.field.submit_enabled(ctx, ready);
    }

    pub fn paste(&mut self, ctx: &mut Context) {
        let data = ctx.hardware.get_clipboard();
        if !self.attachments {
            if let Some(ClipboardData::Text(text)) = data {
                self.field.insert(ctx, &text);
                self.field.error(Ok(()));
            }
            return;
        }
        let mut fallback = None;
        let prepare = match data {
            Some(ClipboardData::Text(text)) => {
                if let Some(url) = Gif::pasted_url(&text) {
                    let mut resolve = Gifs::get(ctx).resolve(url);
                    fallback = Some(text);
                    Task::spawn(move || {
                        futures::executor::block_on(resolve.next()).flatten().map(SendEvent::Gif)
                    })
                } else {self.field.insert(ctx, &text); self.field.error(Ok(())); return;}
            }
            Some(ClipboardData::Image(image)) => {
                self.stage(ctx, SendEvent::Data(Data::Image(image)));
                return;
            }
            Some(ClipboardData::Media(media)) => {
                self.stage(ctx, SendEvent::Data(Data::Media(media)));
                return;
            }
            Some(ClipboardData::File(path)) => Task::spawn(move || {
                maverick_os::Image::read(std::io::Cursor::new(std::fs::read(path).ok()?)).ok()
                    .map(|image| SendEvent::Data(Data::Image(image)))
            }),
            None => {self.error(ctx, "Copy media or text to paste here.".into()); return;}
        };
        self.field.error(Ok(()));
        self.pasting.push_back((prepare, fallback));
        self.refresh_drafts(ctx);
    }

    pub fn submit(&mut self, ctx: &mut Context) -> bool {
        if self.preparing() > 0 {return false;}
        let mut draft = ComposerDraft {
            text: self.field.value(),
            attachments: self.drafts.iter()
                .map(|(_, attachment, prepared, _)| (attachment.clone(), prepared.clone())).collect(),
        };
        if draft.attachments.is_empty() && draft.text.is_empty() {return false;}
        if !self.attachments && self.valid.validate(ctx, &mut draft.text) {return false;}
        if let Err(error) = (self.on_submit)(ctx, &mut draft) {
            self.error(ctx, error);
            self.field.refresh(ctx);
            return false;
        }
        self.field.error(Ok(()));
        if self.attachments {
            self.drafts.clear();
            self.field.set_value(ctx, "");
        } else {self.field.set_value(ctx, &draft.text);}
        self.refresh_drafts(ctx);
        true
    }

    pub fn error(&mut self, ctx: &mut Context, message: String) {
        if self.attachments {
            ctx.emit(MessageBarEvent::Error {id: self.field.id(), message});
        } else {self.field.error(Err(message));}
    }

    pub fn show_panel(&mut self, ctx: &Context, panel: Option<Panel>) {
        if !self.attachments {return;}
        self.keyboard_handoff = None;
        self.handoff_frame.cancel();
        self.panels.inner().reset();
        self.panels.inner().child.close_search();
        self.panels.inner().child.show(panel);
        self.active = panel;
        self.refresh_panels(ctx);
        self.refresh_toolbar(ctx);
    }

    pub fn handoff_to_keyboard(&mut self, ctx: &Context) {
        if ctx.window.is_mobile && !self.custom_keyboard_visible && self.active.is_some() {
            // Blend from the current tray edge to the moving keyboard edge.
            // Resize events never restart this animation or postpone its end.
            let top = ctx.window.size.1 - ctx.window.insets.2 - self.panels.inner_ref().size().1;
            self.keyboard_handoff = Some((Instant::now(), top));
            self.handoff_frame.reset(Duration::from_millis(16));
            self.active = None;
            self.panels.inner().reset();
            self.panels.inner().child.close_search();
        } else if self.keyboard_handoff.is_none() {self.show_panel(ctx, None);}
        self.refresh_panels(ctx);
        self.refresh_toolbar(ctx);
    }

    pub fn refresh_panels(&mut self, ctx: &Context) {
        if !self.attachments {self.panels.display(false); return;}
        let bottom = ctx.window.size.1 - ctx.window.insets.2;
        let width = ctx.window.size.0;
        match &mut self.resting_bottom {
            Some((previous_width, resting)) if *previous_width == width => {
                if !ctx.hardware.keyboard().visible() {
                    *resting = bottom;
                } else {*resting = resting.max(bottom);}
            }
            _ => self.resting_bottom = Some((width, bottom)),
        }
        let searching = self.panels.inner_ref().child.searching();
        let overlap = if ctx.window.is_mobile && !searching && !self.custom_keyboard_visible {
            (self.resting_bottom.unwrap().1 - bottom).max(0.0)
        } else {0.0};
        let layout = &mut self.panels.inner().child.0;
        layout.overlap = overlap;
        layout.fraction = 1.0;
        if let Some((started, top)) = self.keyboard_handoff {
            let progress = (started.elapsed().as_secs_f32() / 0.25).min(1.0);
            layout.overlap = (layout.height - (bottom - top).max(0.0)).max(0.0);
            layout.fraction = 1.0 - progress * progress * (3.0 - 2.0 * progress);
            if progress == 1.0 {self.keyboard_handoff = None; self.handoff_frame.cancel();}
        }
        let showing = self.active.is_some() || self.keyboard_handoff.is_some();
        if self.panels.is_showing() && !showing {self.panels.inner().child.show(None);}
        self.panels.display(showing);
    }

    pub fn refresh_toolbar(&mut self, ctx: &Context) {
        if !self.attachments {self.toolbar.display(false); return;}
        let keyboard_visible = self.custom_keyboard_visible || ctx.hardware.keyboard().visible();
        let pinned = !ctx.window.is_mobile || self.active.is_some()
            || self.keyboard_handoff.is_some()
            || self.custom_keyboard_visible;
        let bottom = ctx.window.size.1 - ctx.window.insets.2;
        let overlap = self.resting_bottom.map_or(0.0, |(_, resting)| (resting - bottom).max(0.0));
        // Collapse alongside the last part of the native keyboard's movement,
        // rather than starting a second dismissal after the keyboard is gone.
        self.toolbar.inner().layout.limit = if self.keyboard_handoff.is_some() {
            let panel = &self.panels.inner_ref().child.0;
            Some(overlap + (panel.height - panel.overlap).max(0.0) * panel.fraction)
        } else {(!pinned).then_some(overlap)};
        self.toolbar.display(pinned || overlap > 0.0);
        for button in &mut self.toolbar.inner().buttons {
            button.display(
                button.inner_ref().action != MessageBarEvent::Panel(Panel::Emoji)
                    || !ctx.window.is_mobile,
            );
            let button = button.inner();
            let selected = match &button.action {
                MessageBarEvent::Panel(panel) => self.active == Some(*panel),
                _ => false,
            };
            if button.selected != selected {
                button.button = button.looks[selected as usize].clone();
                button.selected = selected;
            }
        }
        self.toolbar.inner().hide.1
            .display(self.active.is_some() || self.keyboard_handoff.is_some() || keyboard_visible);
    }

    pub fn on_event(&mut self, ctx: &mut Context, sized: &LayoutTree, mut event: Box<dyn DynEvent>) -> Vec<Box<dyn DynEvent>> {
        self.refresh_panels(ctx);
        let searching = self.panels.is_showing() && self.panels.inner_ref().child.searching();
        if let Some(AttachmentEvent(attachment)) = event.downcast_ref() {
            self.stage(ctx, attachment.clone());
            return vec![];
        }
        if let Some(TextInputEvent::Submit {id}) = event.downcast_ref() && *id == self.field.id()
        {
            self.submit(ctx);
            return vec![];
        }
        if !searching && self.field.has_focus()
            && let Some(KeyboardEvent {
                key: Key::Character(key),
                state: KeyboardState::Pressed,
                modifiers,
            }) = event.downcast_ref()
            && (modifiers.control || modifiers.supermeta)
            && key.eq_ignore_ascii_case("v")
        {
            self.paste(ctx);
            return vec![];
        }
        if !self.attachments {
            if let Some(action) = event.downcast_ref::<MessageBarEvent>() {
                if *action == MessageBarEvent::Paste {self.paste(ctx);}
                return vec![];
            }
            if event.downcast_ref::<SendEvent>().is_some() {return vec![];}
            return vec![event];
        }
        let origin = (
            ctx.window.insets.1 + (ctx.window.area().size.0 - sized.0.0) / 2.0,
            ctx.window.size.1 - ctx.window.insets.2 - self.bottom_padding - sized.0.1,
        );
        let area = self.panels.is_showing()
            .then(|| {
                sized.1.get(2).map(|(offset, layout)| {
                    let size = self.panels.inner_ref().size();
                    Area {
                        offset: (offset.0 + origin.0, offset.1 + layout.0.1 - size.1 + origin.1),
                        size,
                    }
                })
            })
            .flatten();
        let handle = area.and_then(|_| sized.1.get(1)).map(|(offset, layout)| Area {
            offset: (offset.0 + origin.0, offset.1 + origin.1),
            size: layout.0,
        });
        if let Some(mouse) = event.downcast_mut::<MouseEvent>() {
            // Window coordinates separate native keyboard motion from the panel's own drag.
            let mut observed = mouse.clone();
            if let Some(position) = &mut observed.position {
                position.0 += origin.0;
                position.1 += origin.1;
            }
            self.panels.inner().observe(&mut observed, area, handle);
            if observed.position.is_none() {mouse.position = None;}
            mouse.state = observed.state;
        } else {self.panels.inner().observe(&mut *event, area, handle);}

        if let Some(MouseEvent {
            position: Some(p),
            state: MouseState::Pressed(MouseButton::Left),
        }) = event.downcast_ref::<MouseEvent>()
        {
            let on = |child: usize| {
                sized.1.get(child).is_some_and(|(at, size)| {
                    p.0 >= at.0 && p.0 < at.0 + size.0.0 && p.1 >= at.1 && p.1 < at.1 + size.0.1
                })
            };
            if on(0) {
                self.handoff_to_keyboard(ctx);
            } else if on(1) || on(2) && !searching {
                // Preserve the message's selection while using the toolbar or picker.
                let press = |(at, child): &((f32, f32), LayoutTree)| {
                    let local = (p.0 - at.0, p.1 - at.1);
                    let inside = local.0 >= 0.0 && local.1 >= 0.0 && local.0 < child.0.0
                        && local.1 < child.0.1;
                    Box::new(MouseEvent {
                        position: inside.then_some(local),
                        state: MouseState::Pressed(MouseButton::Left),
                    })
                };
                if let Some(toolbar) = sized.1.get(1) {
                    self.toolbar.event(ctx, &toolbar.1, press(toolbar));
                }
                if let Some(panels) = sized.1.get(2) {
                    self.panels.event(ctx, &panels.1, press(panels));
                }
                return vec![];
            }
        } else if let Some(action) = event.downcast_ref::<MessageBarEvent>() {
            match action {
                MessageBarEvent::Panel(panel) => {
                    self.show_panel(ctx, (self.active != Some(*panel)).then_some(*panel));
                    ctx.emit(ShowKeyboard::Hide);
                }
                MessageBarEvent::Hide => {
                    self.show_panel(ctx, None);
                    ctx.emit(ShowKeyboard::Hide);
                    ctx.emit(ptsd::events::TextInput::Focused(false));
                }
                MessageBarEvent::Capture => {}
                MessageBarEvent::Paste => self.paste(ctx),
                MessageBarEvent::Remove(id) => {
                    self.drafts.retain(|(draft, _, _, _)| draft != id);
                    self.refresh_drafts(ctx);
                }
                MessageBarEvent::Error {..} | MessageBarEvent::DismissError(_) => {}
            }
        } else if let Some(ShowKeyboard::Show {..}) = event.downcast_ref() {
            if !searching {self.handoff_to_keyboard(ctx);}
        } else if let Some(CustomKeyboardVisibilityChanged(visible)) = event.downcast_ref() {
            self.custom_keyboard_visible = *visible;
        } else if event.downcast_ref::<ptsd::navigation::NavigationEvent>().is_some() {
            self.show_panel(ctx, None);
        } else if self.active == Some(Panel::Emoji)
            && let Some(KeyboardEvent {
                key,
                state: KeyboardState::Pressed | KeyboardState::Repeated,
                ..
            }) = event.downcast_ref()
        {
            // The tray owns this destination even when a picker was opened before typing.
            match key {
                Key::Character(text) => self.field.insert(ctx, text),
                Key::Delete | Key::Backspace => self.field.delete_back(ctx),
                _ => return vec![event],
            }
            return vec![];
        }
        self.refresh_panels(ctx);
        self.refresh_toolbar(ctx);
        vec![event]
    }
}
#[on_change(async {
    let tasks = self.drafts.iter().filter_map(|(id, _, _, task)| {
        let (id, task) = (*id, task.as_ref()?.clone());
        Some(Box::pin(async move {(id, task.await.unwrap())}))
    }).collect::<Vec<_>>();
    if tasks.is_empty() {std::future::pending().await}
    else {futures::future::select_all(tasks).await.0}
})]
impl OnChange<(Uuid, Option<PreparedAttachment>)> for MessageBarContent {
    fn on_change(&mut self, ctx: &mut Context, (id, prepared): (Uuid, Option<PreparedAttachment>)) {
        let Some((_, _, value, task)) = self.drafts.iter_mut().find(|(draft, _, _, _)| *draft == id) else {
            return;
        };
        *value = prepared;
        *task = None;
        self.refresh_submission(ctx);
    }
}
#[on_change(async {
    match self.pasting.front_mut() {
        Some((task, _)) => task.next().await.flatten(),
        None => std::future::pending().await,
    }
})]
impl OnChange<Option<SendEvent>> for MessageBarContent {
    fn on_change(&mut self, ctx: &mut Context, attachment: Option<SendEvent>) {
        let fallback = self.pasting.pop_front().and_then(|(_, text)| text);
        if let Some(attachment) = attachment {
            self.stage(ctx, attachment);
        } else {
            if let Some(text) = fallback {
                self.field.insert(ctx, &text);
            } else {self.error(ctx, "This clipboard image could not be opened.".into());}
            self.refresh_drafts(ctx);
        }
    }
}
#[on_change(async {self.handoff_frame.next().await; true})]
impl OnChange<bool> for MessageBarContent {
    fn on_change(&mut self, ctx: &mut Context, _: bool) {
        self.refresh_panels(ctx);
        self.refresh_toolbar(ctx);
        if self.keyboard_handoff.is_some() {self.handoff_frame.reset(Duration::from_millis(16));}
    }
}
#[on_change(Drawable::changed(&mut self.toolbar))]
impl OnChange<ListenCallback> for MessageBarContent {
    fn on_change(&mut self, ctx: &mut Context, callback: ListenCallback) {
        let preparing = self.preparing();
        callback(&mut self.toolbar, ctx);
        if self.preparing() != preparing {self.refresh_drafts(ctx);}
    }
}
#[on_change(Drawable::changed(&mut self.panels))]
impl OnChange<ListenCallback> for MessageBarContent {
    fn on_change(&mut self, ctx: &mut Context, callback: ListenCallback) {
        callback(&mut self.panels, ctx);
        if self.panels.inner().advance() {self.show_panel(ctx, None); ctx.emit(ShowKeyboard::Hide);}
        self.refresh_toolbar(ctx);
    }
}
#[on_change(async {
    if !self.initial {std::future::pending::<()>().await;}
})]
impl OnChange<()> for MessageBarContent {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {
        self.initial = false;
        self.refresh_panels(ctx);
        self.refresh_toolbar(ctx);
    }
}

/// Keep child geometry stable while revealing or covering part of the composer.
#[derive(Debug, Clone)]
struct ComposerLayout<L> {
    inner: L,
    overlap: f32,
    fraction: f32,
    limit: Option<f32>,
    height: f32,
}
impl<L> ComposerLayout<L> {
    pub fn new(inner: L) -> Self {
        Self { inner, overlap: 0.0, fraction: 1.0, limit: None, height: 0.0 }
    }
}
impl<L: Layout + Clone> Layout for ComposerLayout<L> {
    fn request_width(&mut self, children: Vec<(f32, f32)>) -> (f32, f32) {
        self.inner.request_width(children)
    }
    fn assign_width(&mut self, width: f32) -> Vec<f32> {self.inner.assign_width(width)}
    fn request_height(&mut self, width: f32, children: Vec<(f32, f32)>) -> (f32, f32) {
        let height = self.inner.request_height(width, children);
        self.height = height.0;
        let visible = |height: f32| {
            ((height - self.overlap).max(0.0) * self.fraction).min(self.limit.unwrap_or(f32::MAX))
        };
        (visible(height.0), visible(height.1))
    }
    fn layout(&mut self, size: (f32, f32)) -> Vec<Area> {
        self.inner.layout((size.0, self.height.max(size.1)))
    }
}

#[derive(Debug, Component, Clone)]
struct DraftPreview(Stack, Box<dyn Drawable>, Bin<Stack, GhostIconButton>);
impl DraftPreview {
    pub fn new(theme: &Theme, id: Uuid, attachment: &SendEvent) -> Self {
        let face: Box<dyn Drawable> = match attachment {
            SendEvent::Gif(gif) => Box::new(GifPlayer::thumbnail(theme, gif, (96.0, 96.0))),
            SendEvent::Data(Data::Image(image)) => Box::new(MaskedImage(
                image.clone(), prism::drawable::shape::Variant::RoundedRectangle(8.0),
            )),
            SendEvent::Data(Data::Media(media)) => match media.video.cursor().video() {
                Some(frame) => Box::new(MaskedImage(
                    frame.image.clone(), prism::drawable::shape::Variant::RoundedRectangle(8.0),
                )),
                None => Box::new(crate::components::Icon::new(theme, Icons::Microphone, None, 48.0)),
            },
            SendEvent::Data(Data::Text(text)) => Box::new(crate::components::text::Text::new(
                theme, text, crate::components::text::TextSize::Sm,
                crate::components::text::TextStyle::Primary, prism::drawable::text::Align::Left, None,
            )),
            SendEvent::Data(Data::File(path)) => Box::new(crate::components::text::Text::new(
                theme, &path.display().to_string(), crate::components::text::TextSize::Sm,
                crate::components::text::TextStyle::Primary, prism::drawable::text::Align::Left, None,
            )),
        };
        Self(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(96.0), Size::Static(96.0),
                Padding::default(),
            ),
            face,
            Bin(
                Stack::new(Offset::End, Offset::Start, Size::Fill, Size::Fill, Padding::default()),
                GhostIconButton::new(
                    theme, Icons::Close, Stack::default(),
                    move |ctx, _| {ctx.emit(MessageBarEvent::Remove(id))},
                ),
            ),
        )
    }
}

#[derive(Debug, Component, Clone)]
struct Toolbar {
    layout: ComposerLayout<Row>,
    buttons: Vec<Opt<PageButton>>,
    attach: AttachButton,
    capture: GhostIconButton,
    hide: Bin<Stack, Opt<GhostIconButton>>,
}

#[derive(Debug, Component, Clone)]
struct PageButton {
    layout: Stack,
    button: interactions::Button,
    #[skip] action: MessageBarEvent,
    #[skip] looks: [interactions::Button; 2],
    #[skip] selected: bool,
}
