use prism::drawable::{
    Drawable, Component, LayoutTree, Rect, Instruction, Item, Color as CanvasColor,
    Text as PrismText,
};
use prism::drawable::text::{Align, Span, Text as BasicText};
use prism::drawable::shape::{Shape as CanvasShape, Variant as ShapeType};
use prism::events::{
    Key, KeyboardEvent, KeyboardState, DynEvent, MouseEvent, MouseState, MouseButton,
    ChangeHandler, ListenCallback, ListenFuture, Timer, WindowEvent,
};
use prism::Context;
use ptsd::display::{Bin, Opt};
use ptsd::layout::{Stack, Size, Offset, Padding};
use ptsd::{theme, FontStyle};
pub use ptsd::TextSize;
use unicode_segmentation::UnicodeSegmentation;
use uuid::Uuid;

use std::any::Any;
use std::borrow::Cow;
use std::ops::{Deref, DerefMut, Range};
use std::time::Duration;

use crate::components::{Rectangle, TextInputEvent};
use crate::theme::{Theme, Color};

#[derive(Clone, Copy, Debug)]
pub enum TextStyle {
    Heading,
    Primary,
    Secondary,
    Error,
    Keyboard,
    Label(Color),
}
impl TextStyle {
    pub fn get(&self, theme: &Theme) -> (Color, prism::drawable::text::Font) {
        let heading = theme.fonts().get_font(FontStyle::Heading).unwrap();
        let text = theme.fonts().get_font(FontStyle::Text).unwrap();
        let label = theme.fonts().get_font(FontStyle::Label).unwrap();
        let keyboard = theme.fonts().get_font(FontStyle::Text).unwrap();
        let colors = theme.colors();
        match self {
            TextStyle::Heading => (colors.get(theme::Text::Heading), heading.clone()),
            TextStyle::Primary => (colors.get(theme::Text::Primary), text.clone()),
            TextStyle::Secondary => (colors.get(theme::Text::Secondary), text.clone()),
            TextStyle::Error => (colors.get(theme::Status::Danger), text.clone()),
            TextStyle::Keyboard => (colors.get(theme::Text::Heading), keyboard.clone()),
            TextStyle::Label(color) => (*color, label.clone()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Text {
    inner: PrismText,
    links: bool,
}
impl Text {
    pub fn playback_time(theme: &Theme, seconds: u64) -> Self {
        let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        let text = match h {0 => format!("{m}:{s:02}"), _ => format!("{h}:{m:02}:{s:02}"),};
        {
            let text: &str = &text;

            let (color, font) = TextStyle::Secondary.get(theme);
            let size = theme.fonts().get_size(TextSize::Sm);
            let mut inner = PrismText::new(text, font, size, color.into(), Align::Left);
            inner.spans[0].line_height = Some(size * 1.25);
            inner.max_lines = None;
            Text { inner, links: false }
        }
        .fit()
    }
    pub fn new(theme: &Theme, text: &str, text_size: TextSize, style: TextStyle, align: Align, max_lines: Option<u32>) -> Self {
        let (color, font) = style.get(theme);
        let size = theme.fonts().get_size(text_size);
        let mut inner = PrismText::new(text, font, size, color.into(), align);
        inner.spans[0].line_height = Some(size * 1.25);
        inner.max_lines = max_lines;
        Text { inner, links: false }
    }

    pub fn default(theme: &Theme, text: &str) -> Self {
        let (color, font) = TextStyle::Heading.get(theme);
        let size = theme.fonts().get_size(TextSize::H4);
        let mut inner = PrismText::new(text, font, size, color.into(), Align::Center);
        inner.spans[0].line_height = Some(size * 1.25);
        inner.max_lines = None;
        Text { inner, links: false }
    }

    pub fn fit(mut self) -> Self {self.inner = self.inner.fit(); self}

    /// Underline web links and let the surrounding scroller arbitrate taps.
    pub fn linked(
        theme: &Theme, text: &str, text_size: TextSize, style: TextStyle,
        align: Align, max_lines: Option<u32>, fitted: bool,
    ) -> Self {
        let (color, font) = style.get(theme);
        let size = theme.fonts().get_size(text_size);
        let mut inner = PrismText::new(text, font, size, color.into(), align);
        inner.spans[0].line_height = Some(size * 1.25);
        inner.max_lines = max_lines;
        Text {inner: if fitted {inner.fit()} else {inner}, links: true}
    }

    pub fn link_regions(text: &BasicText) -> Vec<(String, Rect)> {
        let value: String = text.spans.iter().map(|span| span.text.as_str()).collect();
        let mut finder = linkify::LinkFinder::new();
        finder.kinds(&[linkify::LinkKind::Url]).url_must_have_scheme(false);
        let links: Vec<_> = finder.links(&value).filter_map(|link| {
            let url = link.as_str();
            let lower = url.to_ascii_lowercase();
            let url = if lower.starts_with("https://") || lower.starts_with("http://") {
                url.to_string()
            } else if url.contains("://") {return None}
            else {
                // Do not reinterpret a domain inside a non-web URI as a website.
                if let Some(prefix) = value[..link.start()].strip_suffix(':') {
                    let scheme = prefix.rsplit(|c: char| !c.is_ascii_alphanumeric()
                        && !matches!(c, '+' | '-' | '.')).next().unwrap_or("");
                    if scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {return None;}
                }
                format!("https://{url}")
            };
            Some((link.start()..link.end(), url))
        }).collect();
        if links.is_empty() {return Vec::new();}

        let mut regions: Vec<(String, Rect)> = Vec::new();
        let mut geometry = text.clone();
        let mut byte = 0;
        for character in text.characters() {
            // Wrapped leading whitespace and explicit newlines have no glyph.
            while !value[byte..].starts_with(&character.0) {
                let Some(skipped) = value[byte..].chars().next().filter(|c| c.is_whitespace()) else {break};
                byte += skipped.len_utf8();
            }
            if !value[byte..].starts_with(&character.0) {break;}
            let start = byte;
            byte += character.0.len();
            let Some((_, url)) = links.iter().find(|(range, _)| range.contains(&start)) else {continue};
            geometry.cursor = Some(start);
            let Some((x, y, _, height)) = geometry.cursor_rect() else {continue};
            geometry.cursor = Some(byte);
            let (next_x, next_y) = geometry.cursor_position();
            let width = if next_y == y {(next_x - x).max(character.5)} else {character.5};
            if let Some((previous, rect)) = regions.last_mut()
                && previous == url && rect.1 == y && rect.3 == height
                && (rect.0 + rect.2 - x).abs() < 0.5 {
                rect.2 = x + width - rect.0;
            } else {regions.push((url.clone(), (x, y, width, height)));}
        }
        regions
    }

    pub fn link_at(text: &BasicText, position: (f32, f32)) -> Option<String> {
        Text::link_regions(text).into_iter().find_map(|(url, (x, y, width, height))| {
            (position.0 >= x && position.0 < x + width
                && position.1 >= y && position.1 < y + height).then_some(url)
        })
    }

    pub fn open_link(url: &str) {let _ = webbrowser::open(url);}
}
impl Drawable for Text {
    fn request_width(&mut self) -> (f32, f32) {
        let (min, max) = self.inner.request_width();
        // Fitted text needs a full logical pixel for its fractional final advance.
        // Padding arithmetic and word measurement otherwise round it below the
        // width needed to keep the final glyph or word on the same line.
        (min, max.ceil())
    }

    fn request_height(&mut self, width: f32) -> (f32, f32) {self.inner.request_height(width)}

    fn draw(&self, layout: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        let mut instructions = self.inner.draw(layout, offset, bound);
        if self.links && let Some(span) = self.inner.spans.first() {
            instructions.extend(Text::link_regions(&self.inner).into_iter().map(|(_, (x, y, width, height))| {
                Instruction {
                    offset: (offset.0 + x, offset.1 + y + height - 1.5), bound,
                    item: Item::Shape(CanvasShape {
                        stroke: 0.0, width, height: 1.0, angle: 0.0,
                        color: span.color, variant: ShapeType::Rectangle,
                    }),
                }
            }));
        }
        instructions
    }

    fn event(&mut self, ctx: &mut Context, layout: &LayoutTree, event: Box<dyn DynEvent>) {
        if self.links && let Some(MouseEvent {
            position: Some(position), state: MouseState::Pressed(MouseButton::Left),
        }) = event.downcast_ref::<MouseEvent>()
            && let Some(url) = Text::link_at(&self.inner, *position) {
                Text::open_link(&url);
                return;
            }
        self.inner.event(ctx, layout, event);
    }
}
impl Deref for Text {
    type Target = BasicText;
    fn deref(&self) -> &Self::Target {&self.inner}
}
impl DerefMut for Text {
    fn deref_mut(&mut self) -> &mut Self::Target {&mut self.inner}
}

#[derive(Clone, Debug)]
pub struct TextEditor {
    content: Bin<Stack, (Text, TextCursor, Magnifier)>,
    scrub: Scrub,
    default_span: Span,
    dirty: Timer,
    blink: Timer,
    caret_visible: bool,
    caret_state: (bool, Option<usize>, Option<usize>),
    window_focused: bool,
    scroll: f32,
    viewport: (f32, f32),
    content_height: f32,
    visible_caret: Option<(bool, Option<usize>, Option<usize>)>,
    scroll_press: Option<(Uuid, (f32, f32))>,
    scroll_travel: f32,
    scroll_dragging: bool,
}
impl TextEditor {
    pub fn new(theme: &Theme, id: Uuid, text: &str, size: TextSize, style: TextStyle, align: Align) -> Self {
        let mut built = Text::new(theme, "", size, style, align, None);
        built.inner.id = id;
        let default_span = built.inner.spans[0].clone();
        built.inner.spans[0].text = text.to_string();
        built.inner.cursor = Some(text.len());
        let magnifier = Magnifier::new(theme, style, (*built.inner).clone());
        Self {
            content: Bin(Stack::start(), (built, TextCursor::new(theme, style, size), magnifier)),
            scrub: Scrub::default(),
            default_span,
            dirty: Timer::default(),
            blink: Timer::default(),
            caret_visible: true,
            caret_state: (false, None, None),
            window_focused: true,
            scroll: 0.0,
            viewport: (0.0, 0.0),
            content_height: 0.0,
            visible_caret: None,
            scroll_press: None,
            scroll_travel: 0.0,
            scroll_dragging: false,
        }
    }

    pub fn default(theme: &Theme) -> Self {
        let id: Uuid = Uuid::new_v4();
        let text: &str = "";
        let size: TextSize = TextSize::Md;
        let style: TextStyle = TextStyle::Primary;

        let mut built = Text::new(theme, "", size, style, Align::Left, None);
        built.inner.id = id;
        let default_span = built.inner.spans[0].clone();
        built.inner.spans[0].text = text.to_string();
        built.inner.cursor = Some(text.len());
        let magnifier = Magnifier::new(theme, style, (*built.inner).clone());
        Self {
            content: Bin(Stack::start(), (built, TextCursor::new(theme, style, size), magnifier)),
            scrub: Scrub::default(),
            default_span,
            dirty: Timer::default(),
            blink: Timer::default(),
            caret_visible: true,
            caret_state: (false, None, None),
            window_focused: true,
            scroll: 0.0,
            viewport: (0.0, 0.0),
            content_height: 0.0,
            visible_caret: None,
            scroll_press: None,
            scroll_travel: 0.0,
            scroll_dragging: false,
        }
    }

    pub fn display_cursor(&mut self, display: bool) {
        let inner = &mut self.content.1.0.inner;
        inner.focused = display;
        if !display {
            inner.anchor = None;
            self.scrub = Scrub::default();
            self.scroll_press = None;
        }
        self.sync();
    }

    pub fn id(&self) -> Uuid {self.content.1.0.inner.id}
    pub fn value(&self) -> Cow<'_, str> {
        match self.content.1.0.inner.spans.as_slice() {
            [] => Cow::Borrowed(""),
            [span] => Cow::Borrowed(&span.text),
            spans => Cow::Owned(spans.iter().map(|span| span.text.as_str()).collect()),
        }
    }

    pub fn insert(&mut self, ctx: &mut Context, text: &str) {
        if text.is_empty() {return;}
        let anchor = self.content.1.0.inner.anchor.take();
        let value = self.value();
        let cursor = TextEditor::clamp_to_boundary(&value, self.cursor.unwrap_or(value.len()));
        let anchor = TextEditor::clamp_to_boundary(&value, anchor.unwrap_or(cursor));
        let index = cursor.min(anchor);
        self.delete_range(index..cursor.max(anchor));
        let inner = &mut self.content.1.0.inner;
        if inner.spans.is_empty() {inner.spans.push(self.default_span.clone());}
        let mut offset = index;
        for span in &mut inner.spans {
            if offset <= span.text.len() {span.text.insert_str(offset, text); break;}
            offset -= span.text.len();
        }
        inner.cursor = Some(index + text.len());
        self.notify_change(ctx);
    }

    pub fn delete_back(&mut self, ctx: &mut Context) {
        let anchor = self.content.1.0.inner.anchor.take();
        let value = self.value();
        let cursor = TextEditor::clamp_to_boundary(&value, self.cursor.unwrap_or(value.len()));
        let anchor = TextEditor::clamp_to_boundary(&value, anchor.unwrap_or(cursor));
        let range = if anchor != cursor {
            anchor.min(cursor)..anchor.max(cursor)
        } else {
            let Some((start, _)) = value[..cursor].grapheme_indices(true).next_back() else {return;};
            start..cursor
        };
        self.delete_range(range);
        self.notify_change(ctx);
    }

    pub fn set_text(&mut self, ctx: &mut Context, text: &str) {
        self.content.1.0.inner.anchor = None;
        if self.value() == text {self.sync(); return;}
        let inner = &mut self.content.1.0.inner;
        if inner.spans.is_empty() {inner.spans.push(self.default_span.clone());}
        inner.spans.truncate(1);
        inner.spans[0].text = text.to_string();
        inner.cursor = Some(text.len());
        self.notify_change(ctx);
    }

    pub fn pointer_pressed(&mut self, pos: (f32, f32)) {
        if self.is_native() {return;}
        self.place_cursor(pos);
        self.scrub = Scrub {
            pressed: true,
            timer: Timer::new(Duration::from_millis(300)),
            pointer: pos,
            ..Scrub::default()
        };
        self.sync();
    }

    pub fn pointer_moved(&mut self, pos: Option<(f32, f32)>, delta: Option<(f32, f32)>, is_mobile: bool) {
        if self.is_native() || !self.scrub.pressed {return;}

        let step = match (delta, pos) {
            (Some(d), _) => d,
            (None, Some(p)) => (p.0 - self.scrub.pointer.0, p.1 - self.scrub.pointer.1),
            (None, None) => {self.scrub = Scrub::default(); self.sync(); return;}
        };
        self.scrub.pointer = (self.scrub.pointer.0 + step.0, self.scrub.pointer.1 + step.1);
        self.scrub.moved = (self.scrub.moved.0 + step.0, self.scrub.moved.1 + step.1);

        let distance = self.scrub.moved.0.hypot(self.scrub.moved.1);

        if !self.scrub.active {
            if is_mobile {if distance > 10.0 {self.scrub = Scrub::default();} return;}
            if distance < 3.0 {return;}
            self.scrub.active = true;
            self.scrub.timer.cancel();
        }

        let pointer = self.scrub.pointer;
        self.place_cursor(pointer);
        self.sync();
    }

    pub fn pointer_released(&mut self) {self.scrub = Scrub::default(); self.sync();}

    pub fn notify_change(&mut self, ctx: &mut Context) {
        self.visible_caret = None;
        self.dirty.cancel();
        self.blink.cancel();
        self.sync();
        ctx.emit(TextInputEvent::Changed { id: self.id(), value: self.value().into_owned() });
    }

    pub fn delete_range(&mut self, range: Range<usize>) {
        let inner = &mut self.content.1.0.inner;
        let mut offset = 0;
        for span in &mut inner.spans {
            let end = offset + span.text.len();
            let from = range.start.max(offset);
            let to = range.end.min(end);
            if from < to {span.text.replace_range(from - offset..to - offset, "");}
            offset = end;
        }
        inner.cursor = Some(range.start);
    }

    pub fn clamp_to_boundary(text: &str, index: usize) -> usize {
        let mut index = index.min(text.len());
        while !text.is_char_boundary(index) {index -= 1;}
        index
    }

    pub fn place_cursor(&mut self, pos: (f32, f32)) {
        if self.is_native() {return;}
        self.content.1.0.inner.cursor_click(pos.0, pos.1 + self.scroll);
    }

    pub fn sync(&mut self) {
        if let Some(cursor) = self.content.1.0.inner.cursor {
            self.content.1.0.inner.cursor =
                Some(TextEditor::clamp_to_boundary(&self.value(), cursor));
        }
        if let Some(anchor) = self.content.1.0.inner.anchor {
            self.content.1.0.inner.anchor =
                Some(TextEditor::clamp_to_boundary(&self.value(), anchor));
        }

        let (text, caret, magnifier) = &mut self.content.1;
        let inner = &*text.inner;
        // AppKit draws selection but its insertion point is transparent. Mobile
        // overlays draw their own caret, so only macOS needs the custom one.
        let custom_cursor = cfg!(target_os = "macos");
        let enabled = custom_cursor && self.window_focused && inner.focused
            && inner.cursor.is_some()
            && inner.anchor.is_none_or(|anchor| inner.cursor == Some(anchor));
        let state = (enabled, inner.cursor, inner.anchor);
        if enabled {
            if state != self.caret_state || !self.blink.is_active() {
                self.caret_visible = true;
                self.blink.reset(Duration::from_millis(500));
            }
        } else {self.blink.cancel(); self.caret_visible = false;}
        self.caret_state = state;
        caret.1.display(enabled && self.caret_visible);
        // Native overlays still own the selection magnifier.
        magnifier.active = false;
        magnifier.text = inner.clone();
    }
}
impl Drawable for TextEditor {
    fn request_width(&mut self) -> (f32, f32) {self.content.request_width()}
    fn request_height(&mut self, width: f32) -> (f32, f32) {
        self.sync();
        let height = self.content.request_height(width);
        self.content_height = height.0;
        let line_height = self.default_span.line_height.unwrap_or(self.default_span.font_size * 1.25);
        // Grow to the text's natural height when space permits; a smaller
        // allocated viewport uses the editor's internal scrolling instead.
        (height.0.min(line_height), height.1)
    }
    fn layout(&mut self, size: (f32, f32)) -> LayoutTree {
        if self.is_native() {
            self.scroll = 0.0;
            self.scroll_press = None;
            self.scrub = Scrub::default();
        }
        let state = (self.focused, self.cursor, self.anchor);
        if !self.is_native() && self.focused && self.scroll_press.is_none()
            && (self.visible_caret != Some(state) || self.viewport != size)
            && let Some((_, y, _, height)) = self.content.1.0.inner.cursor_rect()
        {
            if y < self.scroll {self.scroll = y;}
            else if y + height > self.scroll + size.1 {self.scroll = y + height - size.1;}
        }
        self.visible_caret = Some(state);
        self.viewport = size;
        self.scroll = self.scroll.clamp(0.0, (self.content_height - size.1).max(0.0));
        let mut layout = Drawable::layout(&mut self.content, (size.0, self.content_height.max(size.1)));
        let (x, y) = self.content.1.0.inner.cursor_position();
        layout.1[1].0 = (layout.1[0].0.0 + x, layout.1[0].0.1 + y + 2.0);
        layout.0 = size;
        for (offset, _) in &mut layout.1 {offset.1 -= self.scroll;}
        layout
    }
    fn draw(&self, sized: &LayoutTree, offset: (f32, f32), bound: Rect) -> Vec<Instruction> {
        let mut instructions = self.content.draw(sized, offset, bound);
        let left = bound.0.max(offset.0);
        let top = bound.1.max(offset.1);
        let visible = (
            left, top, (bound.0 + bound.2).min(offset.0 + sized.0.0) - left,
            (bound.1 + bound.3).min(offset.1 + sized.0.1) - top,
        );
        for instruction in &mut instructions {
            if let Item::Text(text) = &mut instruction.item && text.id == self.id() {
                text.viewport = Some((
                    offset.0 - instruction.offset.0, offset.1 - instruction.offset.1,
                    sized.0.0, sized.0.1,
                ));
                instruction.bound = visible;
            }
        }
        instructions
    }

    fn event(&mut self, ctx: &mut Context, sized: &LayoutTree, event: Box<dyn DynEvent>) {
        if let Some(scroll) = event.downcast_ref::<InputScroll>() {
            // A touch drag stays with the editor that received its initial press.
            // Wheel events follow the current pointer instead.
            let owns_scroll = if ctx.window.is_mobile {self.scroll_press.is_some()}
                else {scroll.mouse.position.is_some()};
            if !self.is_native() && !scroll.handled.get() && owns_scroll
                && self.content_height > self.viewport.1
                && let MouseState::Scroll(_, mut delta) = scroll.mouse.state
                && delta.is_finite()
            {
                let next = (self.scroll + delta)
                    .clamp(0.0, (self.content_height - self.viewport.1).max(0.0));
                // Wheel scrolling can continue into the page at a field's edge.
                // A mobile drag stays with its field until the finger lifts.
                if !ctx.window.is_mobile && next == self.scroll {return;}
                scroll.handled.set(true);
                if ctx.window.is_mobile && !self.scroll_dragging {
                    self.scroll_travel += delta;
                    self.scroll_dragging = self.scroll_travel.abs() > 8.0;
                    delta = if self.scroll_dragging {
                        self.scroll_travel.signum() * (self.scroll_travel.abs() - 8.0)
                    } else {0.0};
                }
                self.scroll = (self.scroll + delta)
                    .clamp(0.0, (self.content_height - self.viewport.1).max(0.0));
            }
            return;
        }
        if let Some(ptsd::events::Press::Pending {id, position}) = event.downcast_ref() {
            self.scroll_press = None;
            self.scroll_travel = 0.0;
            self.scroll_dragging = false;
            if !self.is_native() && ctx.window.is_mobile && self.content_height > self.viewport.1
                && let Some(position) = position
            {
                self.scroll_press = Some((*id, *position));
                ctx.emit(ptsd::events::Press::Claim(*id));
                return;
            }
        }
        if let Some(ptsd::events::Press::Cancel(id)) = event.downcast_ref()
            && self.scroll_press.is_some_and(|(press, _)| press == *id)
        {self.scroll_press = None;}
        if let Some(WindowEvent::Focused(focused)) = event.downcast_ref::<WindowEvent>() {
            self.window_focused = *focused;
            if !focused {self.scrub = Scrub::default(); self.scroll_press = None;}
            self.sync();
        } else if let Some(mouse) = event.downcast_ref::<MouseEvent>() {
            match mouse.state {
                MouseState::Pressed(MouseButton::Left) => {
                    if let Some(position) = mouse.position {self.pointer_pressed(position);}
                }
                MouseState::Moved => self.pointer_moved(mouse.position, None, ctx.window.is_mobile),
                MouseState::Scroll(x, y) if ctx.window.is_mobile => {
                    self.pointer_moved(mouse.position, Some((-x, -y)), ctx.window.is_mobile);
                }
                MouseState::Released(MouseButton::Left) => {
                    if let Some((_, position)) = self.scroll_press.take()
                        && !self.scroll_dragging && mouse.position.is_some()
                        && self.anchor.is_none_or(|anchor| self.cursor == Some(anchor))
                    {
                        self.pointer_pressed(position);
                        ctx.emit(TextInputEvent::Focus {id: self.id()});
                    }
                    self.pointer_released();
                }
                _ => {}
            }
        } else if let Some(KeyboardEvent {
            state: KeyboardState::Pressed | KeyboardState::Repeated,
            key,
            modifiers,
        }) = event.downcast_ref()
        {
            // Composers consume attachment paste upstream; ordinary text fields
            // still insert standalone links forwarded by the native editor.
            if modifiers.control || modifiers.supermeta {
                if matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("v"))
                    && let Some(prism::hardware::Data::Text(text)) = ctx.hardware.get_clipboard()
                {
                    self.insert(ctx, &text);
                }
                return;
            }
            match key {
                Key::Character(c) => self.insert(ctx, c),
                Key::Enter => self.insert(ctx, "\n"),
                Key::Space => self.insert(ctx, " "),
                Key::Delete | Key::Backspace => self.delete_back(ctx),
                _ => {}
            }
        }

        if event.is::<MouseEvent>() || event.is::<KeyboardEvent>() || event.is::<WindowEvent>() {
            self.content.event(ctx, sized, event);
            return;
        }

        let value = self.value().into_owned();
        let cursor = self.cursor;
        let anchor = self.anchor;
        let focused = self.focused;
        self.content.event(ctx, sized, event);
        if !focused && self.focused {ctx.emit(TextInputEvent::Focus {id: self.id()});}
        else if focused && !self.focused {ctx.emit(TextInputEvent::Blur {id: self.id()});}
        if self.value() != value {
            self.notify_change(ctx);
        } else if self.cursor != cursor || self.anchor != anchor || self.focused != focused {
            self.sync();
        }
    }

    fn changed(&mut self) -> ListenFuture<'_> {
        let (content, dirty, scrub, blink) =
            (&mut self.content, &mut self.dirty, &mut self.scrub, &mut self.blink);
        Box::pin(ChangeHandler::select(vec![
            Box::pin(async move {
                let callback = Component::listen(content).await;
                Box::new(move |target: &mut dyn Any, ctx: &mut Context| {
                    callback(&mut target.downcast_mut::<Self>().unwrap().content, ctx);
                }) as ListenCallback
            }),
            Box::pin(async move {
                dirty.next().await;
                Box::new(|target: &mut dyn Any, ctx: &mut Context| {
                    target.downcast_mut::<Self>().unwrap().notify_change(ctx);
                }) as ListenCallback
            }),
            Box::pin(async move {
                scrub.timer.next().await;
                Box::new(|target: &mut dyn Any, _: &mut Context| {
                    let target = target.downcast_mut::<Self>().unwrap();
                    target.scrub.active = true;
                    target.place_cursor(target.scrub.pointer);
                    target.sync();
                }) as ListenCallback
            }),
            Box::pin(async move {
                blink.next().await;
                Box::new(|target: &mut dyn Any, _: &mut Context| {
                    let target = target.downcast_mut::<Self>().unwrap();
                    target.caret_visible = !target.caret_visible;
                    target.blink.reset(Duration::from_millis(500));
                    target.sync();
                }) as ListenCallback
            }),
        ]))
    }
}
impl Deref for TextEditor {
    type Target = BasicText;
    fn deref(&self) -> &Self::Target {&self.content.1.0.inner}
}
impl DerefMut for TextEditor {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.dirty.reset(Duration::ZERO);
        &mut self.content.1.0.inner
    }
}

/// Offer wheel/drag scrolling to an overflowing editor before the page scroller.
/// The fallback preserves ordinary page scrolling when no editor accepts it.
#[derive(Debug, Clone)]
pub(crate) struct InputScroll {
    mouse: MouseEvent,
    handled: std::rc::Rc<std::cell::Cell<bool>>,
    fallback: bool,
}

impl InputScroll {
    pub(crate) fn route(mouse: MouseEvent) -> Vec<Box<dyn DynEvent>> {
        let probe = InputScroll {
            mouse, handled: std::rc::Rc::new(std::cell::Cell::new(false)), fallback: false,
        };
        let fallback = InputScroll {fallback: true, ..probe.clone()};
        prism::events![probe, fallback]
    }
}

impl DynEvent for InputScroll {
    fn pass_dyn(&self, ctx: &mut Context, children: &mut [prism::events::ChildEvent<'_, Box<dyn DynEvent>>]) {
        if self.fallback {
            if !self.handled.get() {self.mouse.pass_dyn(ctx, children);}
            return;
        }
        let mut events: Vec<Option<MouseEvent>> = children.iter().map(|_| None).collect();
        let mut slots: Vec<_> = children.iter().zip(&mut events)
            .map(|(child, event)| prism::events::ChildEvent {area: child.area, event}).collect();
        prism::events::Event::pass(&self.mouse, ctx, &mut slots);
        for (child, mouse) in children.iter_mut().zip(events) {
            *child.event = mouse.map(|mouse| Box::new(InputScroll {
                mouse, handled: self.handled.clone(), fallback: false,
            }) as Box<dyn DynEvent>);
        }
    }
}

#[derive(Component, Debug, Clone)]
pub struct TextCursor(Stack, Opt<Rectangle>);
impl TextCursor {
    pub fn new(theme: &Theme, style: TextStyle, size: TextSize) -> Self {
        let (color, _) = style.get(theme);
        let size = theme.fonts().get_size(size);
        TextCursor(
            Stack::new(
                Offset::Start, Offset::End, Size::Static(2.0), Size::Static(size),
                Padding::default(),
            ),
            Opt::new(Rectangle::new(color, 0.0, None), true),
        )
    }

    pub fn x_offset(&mut self) -> &mut Offset {&mut self.0.0}
    pub fn y_offset(&mut self) -> &mut Offset {&mut self.0.1}
}

#[derive(Debug, Clone)]
pub struct Magnifier {
    text: BasicText,
    active: bool,
    background: CanvasColor,
    outline: CanvasColor,
    cursor: CanvasColor,
}
impl Magnifier {
    pub fn new(theme: &Theme, style: TextStyle, text: BasicText) -> Self {
        let colors = theme.colors();
        Magnifier {
            text,
            active: false,
            background: colors.get(ptsd::Background::Secondary).into(),
            outline: colors.get(ptsd::Outline::Secondary).into(),
            cursor: style.get(theme).0.into(),
        }
    }
}
impl Drawable for Magnifier {
    fn request_width(&mut self) -> (f32, f32) {(0.0, f32::MAX)}
    fn request_height(&mut self, width: f32) -> (f32, f32) {
        self.text.width = Some(width);
        let height = self.text.size().1;
        (height, height)
    }

    fn draw(&self, _sized: &LayoutTree, offset: (f32, f32), _bound: Rect) -> Vec<Instruction> {
        if !self.active || self.text.cursor.is_none() {return vec![];}
        let Some(span) = self.text.spans.first() else { return vec![] };

        let line_h = span.line_height.unwrap_or(span.font_size * 1.25);
        let (cx, cy) = self.text.cursor_position();
        let (w, h) = (120.0, line_h * 1.5 + 2.0 * 8.0);

        let lens = ((offset.0 + cx - w / 2.0).max(4.0), offset.1 + cy - h - 16.0);
        let center = (lens.0 + w / 2.0, lens.1 + h / 2.0);
        let cursor_x = (offset.0 + cx).clamp(lens.0 + 8.0, lens.0 + w - 8.0);
        let focus_y = cy + line_h / 2.0;

        let mut zoomed = self.text.clone();
        zoomed.cursor = None;
        zoomed.anchor = None;
        zoomed.focused = false;
        zoomed.scale(1.5);

        let rect = |x: f32, y: f32, w: f32, h: f32, stroke: f32, radius: f32, color: CanvasColor| {
                Instruction {
                    offset: (x, y),
                    bound: (x, y, w, h),
                    item: Item::Shape(CanvasShape {
                        stroke,
                        width: w,
                        height: h,
                        angle: 0.0,
                        color,
                        variant: ShapeType::RoundedRectangle(radius),
                    }),
                }
            };

        let band = (lens.0, center.1 - line_h * 1.5 / 2.0, w, line_h * 1.5);

        vec![
            rect(lens.0, lens.1, w, h, 0.0, 8.0, self.background),
            Instruction {
                offset: (cursor_x - cx * 1.5, center.1 - focus_y * 1.5),
                bound: band,
                item: Item::Text(zoomed),
            },
            rect(
                cursor_x - 1.0,
                center.1 - line_h * 1.5 / 2.0,
                2.0,
                line_h * 1.5,
                0.0,
                0.0,
                self.cursor,
            ),
            rect(lens.0, lens.1, w, h, 1.0, 8.0, self.outline),
        ]
    }
}

#[derive(Debug, Clone, Default)]
struct Scrub {
    pressed: bool,
    timer: Timer,
    pointer: (f32, f32),
    moved: (f32, f32),
    active: bool,
}
