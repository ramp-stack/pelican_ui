use ptsd::Watch;
use prism::drawable::shape::Variant;
use ptsd::layout::{Stack, Offset, Size, Padding, Row};
use prism::Context;
use prism::drawable::{Component, Drawable};
use ptsd::interactions;
pub use ptsd::avatar::{AvatarContent, AvatarEvent, AvatarIconStyle};

use crate::Callback;
use crate::theme::{Theme, Color, Icons};
use crate::components::{Icon, Circle, MaskedImage};

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum AvatarSize {Xxl, Xl, Lg, Md, Sm, Xs,}
impl AvatarSize {
    pub fn get(&self) -> f32 {
        match self {
            AvatarSize::Xxl => 128.0,
            AvatarSize::Xl => 96.0,
            AvatarSize::Lg => 64.0,
            AvatarSize::Md => 48.0,
            AvatarSize::Sm => 32.0,
            AvatarSize::Xs => 24.0,
        }
    }
}

#[derive(Component, Clone, Debug)]
pub struct Avatar {
    _layout: Stack,
    face: Box<dyn Drawable>,
    #[skip] _size: AvatarSize,
    #[skip] _on_click: Option<Box<dyn Callback>>,
    #[skip] content: AvatarContent,
    #[skip] value: Watch<AvatarContent>,
    #[skip] pub flair: Option<(Icons, AvatarIconStyle)>,
    #[skip] theme: Theme,
}
impl Avatar {
    pub fn new(
        theme: &Theme, content: impl Into<Watch<AvatarContent>>, flair: Option<(Icons, AvatarIconStyle)>,
        size: AvatarSize, on_click: Option<Box<dyn Callback>>,
    ) -> Self {
        let mut value = content.into();
        let content = value.value();
        let face = AvatarFace::new(theme, content.clone(), flair, size);
        let face: Box<dyn Drawable> = match on_click.clone() {
            Some(mut on_click) => {
                let theme = theme.clone();
                Box::new(interactions::Button::new(
                    face, None::<AvatarFace>, None::<AvatarFace>, None::<AvatarFace>,
                    None::<AvatarFace>, move |ctx: &mut Context| on_click(ctx, &theme), false,
                ))
            }
            None => Box::new(face),
        };
        Avatar {
            _layout: Stack::default(),
            face,
            _size: size,
            _on_click: on_click,
            content,
            value,
            flair,
            theme: theme.clone(),
        }
    }

    pub fn default(theme: &Theme) -> Self {
        let content = AvatarContent::default();
        let face = Box::new(AvatarFace::new(theme, content.clone(), None, AvatarSize::Lg));
        Self {
            _layout: Stack::default(),
            face,
            _size: AvatarSize::Lg,
            _on_click: None,
            value: content.clone().into(),
            content,
            flair: None,
            theme: theme.clone(),
        }
    }

    pub fn content(&self) -> &AvatarContent {&self.content}

    pub fn set_content(&mut self, content: AvatarContent) {
        self.value.set(content.clone());
        self.update_content(content);
    }

    pub fn update_content(&mut self, content: AvatarContent) {
        if self.content != content {
            let face = AvatarFace::new(&self.theme, content.clone(), self.flair, self._size);
            self.face = match self._on_click.clone() {
                Some(mut on_click) => {
                    let theme = self.theme.clone();
                    Box::new(interactions::Button::new(
                        face, None::<AvatarFace>, None::<AvatarFace>, None::<AvatarFace>,
                        None::<AvatarFace>, move |ctx: &mut Context| on_click(ctx, &theme), false,
                    ))
                }
                None => Box::new(face),
            };
            
            self.content = content;
        }
    }
}
#[prism::events::on_change(self.value.changed())]
impl prism::events::OnChange<AvatarContent> for Avatar {
    fn on_change(&mut self, _: &mut Context, content: AvatarContent) {self.update_content(content);}
}

#[derive(Clone, Component)]
pub struct AvatarInput {
    layout: Stack,
    avatar: Avatar,
    #[skip] id: uuid::Uuid,
    #[skip] picked: Option<prism::hardware::Picked<prism::hardware::Image>>,
    #[skip] form: Option<uuid::Uuid>,
}
impl std::fmt::Debug for AvatarInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AvatarInput").field("avatar", &self.avatar).finish()
    }
}
impl AvatarInput {
    pub fn new(
        theme: &Theme, id: uuid::Uuid, content: AvatarContent,
        flair: Option<(Icons, AvatarIconStyle)>, action: Option<Box<dyn Callback>>,
    ) -> AvatarInput {
        AvatarInput {
            layout: Stack::default(), avatar: Avatar::new(theme, content, flair, AvatarSize::Xxl, action),
            id, picked: None, form: None,
        }
    }

    pub fn content(&self) -> &AvatarContent {self.avatar.content()}

    pub fn set_content(&mut self, ctx: &mut Context, content: AvatarContent) {
        self.picked = None;
        self.avatar.set_content(content);
        if let Some(form) = self.form {ctx.emit(ptsd::content::FormEvent::Refresh(form));}
    }
}
#[prism::events::on_event]
impl prism::events::OnEvent<AvatarEvent> for AvatarInput {
    fn on(&mut self, ctx: &mut Context, event: AvatarEvent) -> Vec<Box<dyn prism::events::DynEvent>> {
        match event {
            AvatarEvent::Upload(id) if id == self.id => self.picked = Some(ctx.hardware.pick()),
            AvatarEvent::Set(id, content) if id == self.id => self.set_content(ctx, content),
            _ => return prism::events![event],
        }
        vec![]
    }
}
#[prism::events::on_event]
impl prism::events::OnEvent<ptsd::content::FormEvent> for AvatarInput {
    fn on(&mut self, _: &mut Context, event: ptsd::content::FormEvent) -> Vec<Box<dyn prism::events::DynEvent>> {
        if let ptsd::content::FormEvent::Bind(id) = event {self.form = Some(id);}
        prism::events![event]
    }
}
#[prism::events::on_change(async {
    match &mut self.picked {
        Some(picked) => picked.next().await,
        None => std::future::pending().await,
    }
})]
impl prism::events::OnChange<prism::hardware::PickResult<prism::hardware::Image>> for AvatarInput {
    fn on_change(&mut self, ctx: &mut Context, result: prism::hardware::PickResult<prism::hardware::Image>) {
        self.picked = None;
        if let Ok(image) = result {self.set_content(ctx, AvatarContent::image(image));}
    }
}

#[derive(Debug, Component, Clone)]
pub struct AvatarGroup(Row, Vec<Avatar>);
impl AvatarGroup {
    pub fn new(theme: &Theme, contents: Vec<AvatarContent>) -> Self {
        let contents = if contents.is_empty() { vec![AvatarContent::default()] } else { contents };
        AvatarGroup(
            Row::center(-8.0),
            contents.into_iter()
                .map(|content| Avatar::new(theme, content, None, AvatarSize::Sm, None))
                .collect(),
        )
    }
}

#[derive(Clone, Component, Debug)]
struct AvatarFace(Stack, PrimaryAvatar, Option<Flair>);
impl AvatarFace {
    pub fn new(theme: &Theme, content: AvatarContent, flair: Option<(Icons, AvatarIconStyle)>, size: AvatarSize) -> Self {
        AvatarFace(
            Stack::new(Offset::End, Offset::End, Size::Fit, Size::Fit, Padding::default()),
            PrimaryAvatar::new(theme, content, size),
            flair.map(|(name, style)| Flair::new(theme, name, style, size)),
        )
    }
}

#[derive(Clone, Component, Debug)]
struct PrimaryAvatar(Stack, Box<dyn Drawable>);
impl PrimaryAvatar {
    pub fn new(theme: &Theme, content: AvatarContent, size: AvatarSize) -> Self {
        let content: Box<dyn Drawable> = match content {
            AvatarContent::Image(image) => Box::new(MaskedImage(image, Variant::Ellipse)),
            AvatarContent::Icon(icon, style) => {
                Box::new(AvatarIcon::new(theme, icon, style, size.get()))
            }
        };
        PrimaryAvatar(
            Stack::new(
                Offset::Center, Offset::Center, Size::Static(size.get()), Size::Static(size.get()),
                Padding::default(),
            ),
            content,
        )
    }
}

#[derive(Clone, Debug, Component)]
struct AvatarIcon(Stack, Circle, Icon);
impl AvatarIcon {
    pub fn new(theme: &Theme, name: Icons, style: AvatarIconStyle, size: f32) -> Self {
        let colors = theme.colors();
        let (background, icon_color) = match style {
            AvatarIconStyle::Primary => {
                (colors.get(ptsd::Outline::Primary), colors.get(ptsd::Background::Secondary))
            }
            AvatarIconStyle::Secondary => {
                (colors.get(ptsd::Background::Secondary), colors.get(ptsd::Text::Secondary))
            }
            AvatarIconStyle::Brand => (colors.get(ptsd::Brand), Color::white()),
            AvatarIconStyle::Success => (colors.get(ptsd::Status::Success), Color::white()),
            AvatarIconStyle::Warning => (colors.get(ptsd::Status::Warning), Color::white()),
            AvatarIconStyle::Danger => (colors.get(ptsd::Status::Danger), Color::white()),
        };
        AvatarIcon(
            Stack::center(), Circle::new(size - 2.0, background, false),
            Icon::new(theme, name, Some(icon_color), size * 0.75),
        )
    }
}

#[derive(Debug, Component, Clone)]
struct Flair(Stack, AvatarIcon, Circle);
impl Flair {
    pub fn new(theme: &Theme, name: Icons, style: AvatarIconStyle, size: AvatarSize) -> Self {
        Flair(
            Stack::center(), AvatarIcon::new(theme, name, style, size.get() / 3.0),
            Circle::new(size.get() / 3.0, theme.colors().get(ptsd::Background::Primary), true),
        )
    }
}
