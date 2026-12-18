use prism::events::{
    ChangeHandler, DynEvent, ListenCallback, ListenFuture, OnEvent, on_event,
    OnChange, on_change, self as event,
};
use prism::drawable::text::{Align, Text as BasicText};
use prism::drawable::{Component, Drawable, Drawables, Layout};
use prism::Context;
use ptsd::layout::{Padding, Column, Offset, Size, Row, Stack};
use ptsd::display::{EitherOr, Opt, Bin};
use ptsd::interactions;
use ptsd::Validate;
use uuid::Uuid;
pub use ptsd::input::TextInputEvent;

use std::ops::{Deref, DerefMut};

use crate::theme::{Theme, Color, Icons};
use crate::components::text::{Text, TextSize, TextStyle, TextEditor};
use crate::components::Rectangle;
use crate::components::button::SecondaryIconButton;
use crate::interface::general::{InterfaceEvent, FormEvent};

type SubmitButton = (Icons, Box<dyn SubmitFn>, Box<dyn ValidFn>);

crate::closure_trait!(SubmitFn, FnMut(&mut Context, &mut String));

pub trait ValidFn: for<'a> Validate<&'a mut String, bool> {
    fn clone_box(&self) -> Box<dyn ValidFn>;
}

impl<V: for<'a> Validate<&'a mut String, bool> + Clone> ValidFn for V {
    fn clone_box(&self) -> Box<dyn ValidFn> {Box::new(self.clone())}
}

impl Clone for Box<dyn ValidFn> {
    fn clone(&self) -> Self {self.as_ref().clone_box()}
}

impl PartialEq for dyn ValidFn {
    fn eq(&self, _: &Self) -> bool {true}
}

impl std::fmt::Debug for dyn ValidFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {f.write_str("ValidFn")}
}

#[derive(Debug, Clone)]
pub struct TextInput {
    layout: Column,
    label: Option<Text>,
    pub inner: interactions::InputField,
    hint: EitherOr<Option<Text>, Text>,
    error: Option<String>,
}
impl TextInput {
    pub fn new(
        theme: &Theme, id: Uuid, value: Option<&str>, label: Option<&str>, placeholder: Option<&str>,
        mut help_text: Option<&str>, icon_button: Option<SubmitButton>,
    ) -> Self {
        let background = |bg: Color, o: Color| Rectangle::new(bg, 8.0, Some((1.0, o)));
        let colors = theme.colors();
        let input_field = interactions::InputField::new(
            background(Color::transparent(), colors.get(ptsd::Outline::Secondary)),
            background(Color::transparent(), colors.get(ptsd::Outline::Primary)),
            Some(background(
                colors.get(ptsd::Background::Secondary), colors.get(ptsd::Outline::Secondary),
            )),
            Some(background(Color::transparent(), colors.get(ptsd::Status::Danger))),
            _InputContent::new(theme, id, value, placeholder, icon_button),
            48.0,
        );

        if let Some(h) = help_text && h.is_empty() {help_text = None};
        let error = Text::new(theme, "", TextSize::Sm, TextStyle::Error, Align::Left, None);
        let help = help_text.map(|text| {
            Text::new(theme, text, TextSize::Sm, TextStyle::Secondary, Align::Left, None)
        });

        TextInput {
            layout: Column::new(16.0, Offset::Start, Size::Fill, Padding::default(), None),
            label: label.map(|l| {
                Text::new(theme, l, TextSize::H5, TextStyle::Heading, Align::Left, None).fit()
            }),
            inner: input_field,
            hint: EitherOr::new(help, error),
            error: None,
        }
    }

    pub fn default(theme: &Theme) -> Self {
        let id: Uuid = Uuid::new_v4();

        let background = |bg: Color, o: Color| Rectangle::new(bg, 8.0, Some((1.0, o)));
        let colors = theme.colors();
        let input_field = interactions::InputField::new(
            background(Color::transparent(), colors.get(ptsd::Outline::Secondary)),
            background(Color::transparent(), colors.get(ptsd::Outline::Primary)),
            Some(background(
                colors.get(ptsd::Background::Secondary), colors.get(ptsd::Outline::Secondary),
            )),
            Some(background(Color::transparent(), colors.get(ptsd::Status::Danger))),
            _InputContent::new(theme, id, None, None, None),
            48.0,
        );

        let error = Text::new(theme, "", TextSize::Sm, TextStyle::Error, Align::Left, None);

        TextInput {
            layout: Column::new(16.0, Offset::Start, Size::Fill, Padding::default(), None),
            label: Some(Text::new(
                theme, "First name", TextSize::H5, TextStyle::Heading, Align::Left, None,
            ).fit()),
            inner: input_field,
            hint: EitherOr::new(None, error),
            error: None,
        }
    }

    pub fn retain_editing(&mut self, old: &Self) {
        let content = _InputContent::from_field(&self.inner);
        let on_submit = content.on_submit.clone();
        let valid = content.is_valid.clone();
        let placeholder = content.editor.1.0.clone();
        self.inner = old.inner.clone();
        let content = _InputContent::from_field_mut(&mut self.inner);
        content.on_submit = on_submit;
        content.is_valid = valid;
        content.editor.1.0 = placeholder;
        self.error(old.error.clone().map_or(Ok(()), Err));
    }

    pub fn id(&self) -> Uuid {_InputContent::from_field(&self.inner).editor.1.1.id()}
    pub fn value(&self) -> String {
        _InputContent::from_field(&self.inner).editor.1.1.value().into_owned()
    }
    pub fn has_focus(&self) -> bool {_InputContent::from_field(&self.inner).is_focused}
    pub fn refresh(&self, ctx: &mut Context) {ctx.emit(TextInputEvent::Refresh {id: self.id()});}

    pub fn insert(&mut self, ctx: &mut Context, text: &str) {
        _InputContent::from_field_mut(&mut self.inner).editor.1.1.insert(ctx, text);
    }
    pub fn delete_back(&mut self, ctx: &mut Context) {
        _InputContent::from_field_mut(&mut self.inner).editor.1.1.delete_back(ctx);
    }
    pub fn set_value(&mut self, ctx: &mut Context, value: &str) {
        _InputContent::from_field_mut(&mut self.inner).editor.1.1.set_text(ctx, value);
    }

    /// Optional content inside the field's border, above the text editor.
    pub fn set_preview(&mut self, preview: Option<Box<dyn Drawable>>) {
        if let Some(body) = (*self.inner.2).as_any_mut().downcast_mut::<InputBody>() {
            body.1 = preview;
        } else if preview.is_some() {
            // Ordinary fields retain their original layout and hit-testing.
            // Only an attachment composer gets the extra preview container.
            let content =
                std::mem::replace(&mut self.inner.2, Box::new(Bin(Stack::default(), None::<Text>)));
            self.inner.2 = Box::new(InputBody(
                Column::new(0.0, Offset::Start, Size::Fill, Padding::default(), None), preview,
                *content.downcast::<_InputContent>().unwrap(),
            ));
        }
    }

    /// A composer may have sendable content even when its text is empty.
    pub fn additional_value(&mut self, ctx: &mut Context, present: bool) {
        _InputContent::from_field_mut(&mut self.inner).additional_value = present;
        _InputContent::from_field_mut(&mut self.inner).refresh(ctx);
    }

    pub fn submit_on_enter(&mut self, enabled: bool) {
        _InputContent::from_field_mut(&mut self.inner).submit_on_enter = enabled;
    }

    pub fn submit_enabled(&mut self, ctx: &mut Context, enabled: bool) {
        _InputContent::from_field_mut(&mut self.inner).submit_enabled = enabled;
        _InputContent::from_field_mut(&mut self.inner).refresh(ctx);
    }

    pub fn error(&mut self, error: Result<(), String>) {
        let error = error.err().filter(|error| !error.is_empty());
        if self.error == error {return;}
        self.inner.error(error.is_some());
        self.hint.display_left(error.is_none());
        if let Some(error) = &error {self.hint.right().spans[0].text.clone_from(error);}
        self.error = error;
    }
}
impl Component for TextInput {
    fn children_mut(&mut self) -> Vec<&mut dyn Drawable> {
        [self.label.drawables_mut(), self.inner.drawables_mut(), self.hint.drawables_mut()]
            .into_iter().flatten().collect()
    }
    fn children(&self) -> Vec<&dyn Drawable> {
        [self.label.drawables(), self.inner.drawables(), self.hint.drawables()]
            .into_iter().flatten().collect()
    }
    fn layout(&mut self) -> &mut dyn Layout {&mut self.layout}
    fn listen(&mut self) -> ListenFuture<'_, TextInput> {
        let listeners = self.children_mut().into_iter().enumerate().map(|(index, child)| {
            Box::pin(async move {
                let callback = child.changed().await;
                Box::new(move |target: &mut TextInput, ctx: &mut Context| {
                    callback(target.children_mut()[index].as_any_mut(), ctx);
                }) as ListenCallback<TextInput>
            }) as ListenFuture<'_, TextInput>
        }).collect();
        Box::pin(ChangeHandler::select(listeners))
    }
    fn retain(&mut self, _: &mut Context, old: &dyn Drawable) {
        if let Some(old) = old.downcast_ref::<TextInput>() && self.id() == old.id() {
            self.retain_editing(old);
        }
    }
}
impl Deref for TextInput {
    type Target = BasicText;
    fn deref(&self) -> &Self::Target {
        _InputContent::from_field(&self.inner).editor.1.1.deref()
    }
}
impl DerefMut for TextInput {
    fn deref_mut(&mut self) -> &mut Self::Target {
        _InputContent::from_field_mut(&mut self.inner).editor.1.1.deref_mut()
    }
}
#[on_event]
impl OnEvent<TextInputEvent> for TextInput {
    fn on(&mut self, ctx: &mut Context, event: TextInputEvent) -> Vec<Box<dyn DynEvent>> {
        match &event {
            TextInputEvent::Focus {id} if *id == self.id() => {
                self.inner.focus(ctx);
                vec![]
            }
            TextInputEvent::Blur {id} if *id == self.id() => {
                prism::events![ptsd::events::TextInput::Focused(false)]
            }
            _ => prism::events![event],
        }
    }
}

#[derive(Component, Clone)]
struct InputBody(Column, Option<Box<dyn Drawable>>, _InputContent);
impl std::fmt::Debug for InputBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {f.write_str("InputBody")}
}

#[derive(Component, Clone)]
struct _InputContent {
    layout: Row,
    editor: Bin<Stack, (Opt<Text>, TextEditor)>,
    button: Option<SecondaryIconButton>,
    #[skip] on_submit: Option<Box<dyn SubmitFn>>,
    #[skip] is_focused: bool,
    #[skip] is_valid: Option<Box<dyn ValidFn>>,
    #[skip] form: Option<Uuid>,
    #[skip] initial: bool,
    #[skip] additional_value: bool,
    #[skip] submit_on_enter: bool,
    #[skip] submit_enabled: bool,
}
impl std::fmt::Debug for _InputContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {write!(f, "_InputContent")}
}
impl _InputContent {
    pub fn from_field(field: &interactions::InputField) -> &Self {
        if let Some(content) = (*field.2).as_any().downcast_ref::<_InputContent>() {
            content
        } else {&(*field.2).as_any().downcast_ref::<InputBody>().unwrap().2}
    }
    pub fn from_field_mut(field: &mut interactions::InputField) -> &mut Self {
        if (*field.2).as_any().is::<_InputContent>() {
            (*field.2).as_any_mut().downcast_mut().unwrap()
        } else {&mut (*field.2).as_any_mut().downcast_mut::<InputBody>().unwrap().2}
    }

    pub fn new(theme: &Theme, id: Uuid, value: Option<&str>, placeholder: Option<&str>, button: Option<SubmitButton>) -> Self {
        let trailing = if button.is_some() { 0.0 } else { 8.0 };
        let (button, on_submit, is_valid) = button
            .map(|(icon, on_submit, is_valid)| {
                let layout = Stack::new(
                    Offset::Center, Offset::End, Size::Fit, Size::Fit, Padding(0.0, 8.0, 8.0, 8.0),
                );
                let button = SecondaryIconButton::medium(
                    theme, icon, layout,
                    move |ctx: &mut Context, _: &Theme| ctx.emit(TextInputEvent::Submit {id}),
                );
                (Some(button), Some(on_submit), Some(is_valid))
            })
            .unwrap_or((None, None, None));

        let editor = TextEditor::new(
            theme, id, value.unwrap_or_default(), TextSize::Md, TextStyle::Primary, Align::Left,
        );
        let empty = Text::new(
            theme, placeholder.unwrap_or("Enter text..."), TextSize::Md, TextStyle::Secondary,
            Align::Left, None,
        );
        _InputContent {
            layout: Row::new(0.0, Offset::End, Size::Fit, Padding(16.0, 0.0, trailing, 0.0)),
            // Empty fields must still receive native focus and selection updates.
            editor: Bin(
                Stack::new(
                    Offset::Start, Offset::Start, Size::Fit, Size::Fit,
                    Padding(0.0, 16.0, 16.0, 16.0),
                ),
                (Opt::new(empty, value.is_none_or(str::is_empty)), editor),
            ),
            button,
            on_submit,
            is_focused: false,
            is_valid,
            form: None,
            initial: true,
            additional_value: false,
            submit_on_enter: true,
            submit_enabled: true,
        }
    }

    pub fn refresh(&mut self, ctx: &mut Context) {
        self.initial = false;
        if let Some(is_valid) = &mut self.is_valid && let Some(button) = &mut self.button
        {
            let mut value = self.editor.1.1.value().into_owned();
            button.1.disable(
                !self.submit_enabled
                    || (!self.additional_value && is_valid.validate(ctx, &mut value)),
            );
        }
        let empty = self.editor.1.1.value().is_empty();
        self.editor.1.0.display(!self.is_focused && empty);
        self.editor.1.1.display_cursor(self.is_focused);
    }
}
#[on_event]
impl OnEvent<FormEvent> for _InputContent {
    fn on(&mut self, _ctx: &mut Context, event: FormEvent) -> Vec<Box<dyn DynEvent>> {
        if let FormEvent::Bind(form) = event {self.form = Some(form); return vec![];}
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<event::KeyboardEvent> for _InputContent {
    fn on(&mut self, ctx: &mut Context, event: event::KeyboardEvent) -> Vec<Box<dyn DynEvent>> {
        if !ctx.window.is_mobile && self.is_focused && self.on_submit.is_some()
            && self.submit_on_enter
            && matches!(
                event,
                event::KeyboardEvent {
                    key: event::Key::Enter,
                    state: event::KeyboardState::Pressed,
                    ..
                }
            )
        {
            let id = self.editor.1.1.id();
            ctx.emit(TextInputEvent::Submit { id });
            return vec![];
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<TextInputEvent> for _InputContent {
    fn on(&mut self, ctx: &mut Context, event: TextInputEvent) -> Vec<Box<dyn DynEvent>> {
        let id = self.editor.1.1.id();
        match &event {
            TextInputEvent::Set { id: target, value } if *target == id => {
                self.editor.1.1.set_text(ctx, value);
                return vec![];
            }
            TextInputEvent::Changed { id: source, .. } if *source == id => {
                self.refresh(ctx);
                if let Some(form) = self.form {ctx.emit(FormEvent::Refresh(form));}
            }
            TextInputEvent::Refresh { id: target } if *target == id => self.refresh(ctx),
            TextInputEvent::Submit { id: target } if *target == id => {
                if !self.submit_enabled {return vec![];}
                if let Some(on_submit) = &mut self.on_submit {
                    let mut value = self.editor.1.1.value().into_owned();
                    on_submit(ctx, &mut value);
                    self.editor.1.1.set_text(ctx, "");
                    return vec![];
                }
            }
            _ => {}
        }
        prism::events![event]
    }
}
#[on_event]
impl OnEvent<ptsd::events::TextInput> for _InputContent {
    fn on(&mut self, ctx: &mut Context, event: ptsd::events::TextInput) -> Vec<Box<dyn DynEvent>> {
        if let ptsd::events::TextInput::Focused(focused) = event && self.is_focused != focused {
            self.is_focused = focused;
            self.refresh(ctx);
            if ctx.window.is_mobile {ctx.emit(InterfaceEvent::FocusTextInput(focused));}
        }
        prism::events![event]
    }
}
#[on_change(async {
    match &mut self.is_valid {
        Some(valid) => if valid.change().await.is_none() {std::future::pending::<()>().await;},
        None => std::future::pending().await,
    }
})]
impl OnChange<()> for _InputContent {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {self.refresh(ctx);}
}
#[on_change(async {
    if !self.initial {std::future::pending::<()>().await;}
})]
impl OnChange<()> for _InputContent {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {self.refresh(ctx);}
}
