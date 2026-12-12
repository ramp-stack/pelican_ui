use include_dir::{include_dir, Dir};
use prism::drawable::Svg;
use media::Image;
use ptsd::{ColorResources, IconResources, FontResources, utils::Assets};
pub use ptsd::Color;
pub use ptsd::icons::Icons;

use std::collections::HashMap;
use std::fmt::{self, Display};


#[derive(Clone, Debug)]
pub struct BrandResources {
    pub wordmark: String,
    pub wordmark_width: f32,
    pub logo: Svg,
    pub app_icon: String,
    pub error: Svg,
    pub qr_code: Image,
    pub images: HashMap<String, Image>,
    pub svgs: HashMap<String, Svg>,
}
impl BrandResources {
    pub fn new(assets: &Assets, wordmark_width: f32) -> Self {
        let get = |name: &str| {
            assets.get_asset_svg(name).unwrap_or_else(|| panic!("Missing asset: {name}"))
        };
        let image_path = |name: &str| {
            assets.files().into_iter().find(|file| {
                file.path().with_extension("").ends_with(name)
                    && file.path().extension().is_some_and(|ext| matches!(ext.to_str(),
                        Some("png" | "jpg" | "jpeg" | "svg")))
            }).unwrap_or_else(|| panic!("Missing image asset: {name}"))
                .path().to_string_lossy().into_owned()
        };
        let mut images = HashMap::new();
        let mut svgs = HashMap::new();
        for file in assets.files() {
            let path = file.path().to_string_lossy();
            let Some((name, ext)) = path.rsplit_once('.') else { continue };
            match ext {
                "svg" => {
                    svgs.entry(name.to_string()).or_insert_with(|| assets.get_svg(&path).unwrap());
                }
                "png" | "jpg" | "jpeg" => {
                    images.entry(name.to_string())
                        .or_insert_with(|| assets.get_image(&path).unwrap());
                }
                _ => {}
            }
        }
        Self {
            logo: get("logo"),
            wordmark: image_path("wordmark"), wordmark_width,
            app_icon: image_path("app_icon"),
            error: get("error"),
            qr_code: assets.get_asset_image("qr_code").unwrap(),
            images,
            svgs,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ButtonColors {
    pub primary: ButtonColorSet,
    pub secondary: ButtonColorSet,
    pub ghost: ButtonColorSet,
}

#[derive(Copy, Clone, Debug)]
pub struct ButtonColorSet {
    pub default: ButtonColorScheme,
    pub disabled: ButtonColorScheme,
    pub hover: ButtonColorScheme,
    pub pressed: ButtonColorScheme,
}
impl ButtonColorSet {
    pub fn new(resources: &ColorResources, variant: Variant) -> Self {
        ButtonColorSet {
            default: ButtonColorScheme::new(resources, variant, State::Default),
            disabled: ButtonColorScheme::new(resources, variant, State::Disabled),
            hover: ButtonColorScheme::new(resources, variant, State::Hover),
            pressed: ButtonColorScheme::new(resources, variant, State::Pressed),
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ButtonColorScheme {
    pub background: Color,
    pub label: Color,
    pub outline: Color,
}
impl ButtonColorScheme {
    pub fn new(resources: &ColorResources, variant: Variant, state: State) -> Self {
        ButtonColorScheme {
            background: resources.get(Button(variant, state, Slot::Background)),
            label: resources.get(Button(variant, state, Slot::Label)),
            outline: resources.get(Button(variant, state, Slot::Outline)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {Primary, Secondary, Ghost,}
impl Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Variant::{}",
            match self {
                Variant::Primary => "Primary",
                Variant::Secondary => "Secondary",
                Variant::Ghost => "Ghost",
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Default,
    Hover,
    Pressed,
    Disabled,
}
impl Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "State::{}",
            match self {
                State::Default => "Default",
                State::Hover => "Hover",
                State::Pressed => "Pressed",
                State::Disabled => "Disabled",
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {Background, Label, Outline,}
impl Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Slot::{}",
            match self {
                Slot::Background => "Background",
                Slot::Label => "Label",
                Slot::Outline => "Outline",
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Button(pub Variant, pub State, pub Slot);
impl Display for Button {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Button({}, {}, {})", self.0, self.1, self.2)
    }
}
impl Button {
    pub fn map(resources: &mut ColorResources, is_dark: bool, brand: Color) {
        use Slot::*;
        use State::*;
        use Variant::*;

        resources.insert(Button(Primary, Default, Background), brand);
        resources.insert(Button(Primary, Default, Label), brand.contrasted());
        resources.insert(Button(Primary, Default, Outline), Color::transparent());
        resources.insert(Button(Primary, Hover, Background), brand.darken(0.75));
        resources.insert(Button(Primary, Hover, Label), brand.contrasted());
        resources.insert(Button(Primary, Hover, Outline), Color::transparent());
        resources.insert(Button(Primary, Pressed, Background), brand.darken(0.7));
        resources.insert(Button(Primary, Pressed, Label), brand.contrasted());
        resources.insert(Button(Primary, Pressed, Outline), Color::transparent());

        match is_dark {
            false => {
                resources
                    .insert(Button(Primary, Disabled, Background), Color::from_hex("#9e9e9e", 255));
                resources.insert(Button(Primary, Disabled, Label), Color::from_hex("#585250", 255));
                resources.insert(Button(Primary, Disabled, Outline), Color::transparent());
                resources.insert(Button(Secondary, Default, Background), Color::transparent());
                resources.insert(Button(Secondary, Default, Label), Color::black());
                resources
                    .insert(Button(Secondary, Default, Outline), Color::from_hex("#585250", 255));
                resources
                    .insert(Button(Secondary, Hover, Background), Color::from_hex("#DDDDDD", 255));
                resources.insert(Button(Secondary, Hover, Label), Color::black());
                resources.insert(Button(Secondary, Hover, Outline), Color::from_hex("#585250", 255));
                resources.insert(
                    Button(Secondary, Pressed, Background),
                    Color::from_hex("#DDDDDD", 255),
                );
                resources.insert(Button(Secondary, Pressed, Label), Color::black());
                resources.insert(Button(Secondary, Pressed, Outline), Color::black());
                resources.insert(
                    Button(Secondary, Disabled, Background),
                    Color::from_hex("#443f3f", 255),
                );
                resources.insert(Button(Secondary, Disabled, Label), Color::black());
                resources
                    .insert(Button(Secondary, Disabled, Outline), Color::from_hex("#585250", 255));
                resources.insert(Button(Ghost, Default, Background), Color::transparent());
                resources.insert(Button(Ghost, Default, Label), Color::black());
                resources.insert(Button(Ghost, Default, Outline), Color::transparent());
                resources.insert(Button(Ghost, Hover, Background), Color::from_hex("#DDDDDD", 255));
                resources.insert(Button(Ghost, Hover, Label), Color::black());
                resources.insert(Button(Ghost, Hover, Outline), Color::transparent());
                resources
                    .insert(Button(Ghost, Pressed, Background), Color::from_hex("#DDDDDD", 255));
                resources.insert(Button(Ghost, Pressed, Label), Color::from_hex("#585250", 255));
                resources.insert(Button(Ghost, Pressed, Outline), Color::transparent());
                resources.insert(Button(Ghost, Disabled, Background), Color::transparent());
                resources.insert(Button(Ghost, Disabled, Label), Color::from_hex("#9e9e9e", 255));
                resources.insert(Button(Ghost, Disabled, Outline), Color::transparent());
            }
            true => {
                resources
                    .insert(Button(Primary, Disabled, Background), Color::from_hex("#443f3f", 255));
                resources.insert(Button(Primary, Disabled, Label), Color::black());
                resources.insert(Button(Primary, Disabled, Outline), Color::transparent());
                resources.insert(Button(Secondary, Default, Background), Color::transparent());
                resources.insert(Button(Secondary, Default, Label), Color::white());
                resources
                    .insert(Button(Secondary, Default, Outline), Color::from_hex("#585250", 255));
                resources
                    .insert(Button(Secondary, Hover, Background), Color::from_hex("#262322", 255));
                resources.insert(Button(Secondary, Hover, Label), Color::white());
                resources.insert(Button(Secondary, Hover, Outline), Color::from_hex("#585250", 255));
                resources.insert(
                    Button(Secondary, Pressed, Background),
                    Color::from_hex("#262322", 255),
                );
                resources.insert(Button(Secondary, Pressed, Label), Color::white());
                resources.insert(Button(Secondary, Pressed, Outline), Color::white());
                resources.insert(Button(Secondary, Disabled, Background), Color::transparent());
                resources
                    .insert(Button(Secondary, Disabled, Label), Color::from_hex("#443f3f", 255));
                resources
                    .insert(Button(Secondary, Disabled, Outline), Color::from_hex("#443f3f", 255));
                resources.insert(Button(Ghost, Default, Background), Color::transparent());
                resources.insert(Button(Ghost, Default, Label), Color::white());
                resources.insert(Button(Ghost, Default, Outline), Color::transparent());
                resources.insert(Button(Ghost, Hover, Background), Color::from_hex("#262322", 255));
                resources.insert(Button(Ghost, Hover, Label), Color::white());
                resources.insert(Button(Ghost, Hover, Outline), Color::transparent());
                resources
                    .insert(Button(Ghost, Pressed, Background), Color::from_hex("#262322", 255));
                resources.insert(Button(Ghost, Pressed, Label), Color::white());
                resources.insert(Button(Ghost, Pressed, Outline), Color::transparent());
                resources.insert(Button(Ghost, Disabled, Background), Color::transparent());
                resources.insert(Button(Ghost, Disabled, Label), Color::from_hex("#585250", 255));
                resources.insert(Button(Ghost, Disabled, Outline), Color::transparent());
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Theme(ptsd::Theme, BrandResources);
impl Theme {
    pub fn branded(
        assets: &Vec<Dir<'static>>, color: Color, dark: Option<bool>,
        icons: Vec<(Icons, Svg)>, wordmark_width: f32,
    ) -> Self {
        let assets = Assets::new(
            assets.iter().cloned()
                .chain([include_dir!("resources/icons"), include_dir!("resources")]).collect(),
        );
        let (mut inner, is_dark) = match dark {
            Some(true) => (ptsd::Theme::dark(&assets, color), true),
            Some(false) => (ptsd::Theme::light(&assets, color), false),
            None => ptsd::Theme::from(&assets, color),
        };
        Icons::map(&mut inner.icons);
        for (key, icon) in icons {inner.icons.insert_svg(key, icon);}
        Button::map(&mut inner.colors, is_dark, color);
        Theme(inner, BrandResources::new(&assets, wordmark_width))
    }

    pub fn from(assets: &Vec<Dir<'static>>, color: Color) -> Self {
        let assets = Assets::new(
            assets.iter().cloned()
                .chain([include_dir!("resources/icons"), include_dir!("resources")])
                .collect(),
        );
        let (theme, is_dark) = ptsd::Theme::from(&assets, color);

        let assets: &Assets = &assets;
        let mut inner: ptsd::Theme = theme;
        Icons::map(&mut inner.icons);
        Button::map(&mut inner.colors, is_dark, color);
        Theme(inner, BrandResources::new(assets, 100.0))
    }

    pub fn dark(assets: &Vec<Dir<'static>>, color: Color) -> Self {
        let assets = Assets::new(
            assets.iter().cloned()
                .chain([include_dir!("resources/icons"), include_dir!("resources")])
                .collect(),
        );

        let assets: &Assets = &assets;
        let mut inner: ptsd::Theme = ptsd::Theme::dark(assets, color);

        Icons::map(&mut inner.icons);
        Button::map(&mut inner.colors, true, color);
        Theme(inner, BrandResources::new(assets, 100.0))
    }
    pub fn light(assets: &Vec<Dir<'static>>, color: Color) -> Self {
        let assets = Assets::new(
            assets.iter().cloned()
                .chain([include_dir!("resources/icons"), include_dir!("resources")])
                .collect(),
        );

        let assets: &Assets = &assets;
        let mut inner: ptsd::Theme = ptsd::Theme::light(assets, color);

        Icons::map(&mut inner.icons);
        Button::map(&mut inner.colors, false, color);
        Theme(inner, BrandResources::new(assets, 100.0))
    }

    pub fn colors(&self) -> &ColorResources {&self.0.colors}
    pub fn icons(&self) -> &IconResources {&self.0.icons}
    pub fn fonts(&self) -> &FontResources {&self.0.fonts}
    pub fn brand(&self) -> &BrandResources {&self.1}

    pub fn colors_mut(&mut self) -> &mut ColorResources {&mut self.0.colors}
    pub fn icons_mut(&mut self) -> &mut IconResources {&mut self.0.icons}
    pub fn fonts_mut(&mut self) -> &mut FontResources {&mut self.0.fonts}
    pub fn brand_mut(&mut self) -> &mut BrandResources {&mut self.1}
}
impl Default for Theme {
    fn default() -> Self {
        let assets: &Vec<Dir<'static>> = &vec![];
        let color: Color = Color::from_hex("#00a2ff", 255);
        let assets = Assets::new(
            assets.iter().cloned()
                .chain([include_dir!("resources/icons"), include_dir!("resources")])
                .collect(),
        );

        let assets: &Assets = &assets;
        let mut inner: ptsd::Theme = ptsd::Theme::dark(assets, color);

        Icons::map(&mut inner.icons);
        Button::map(&mut inner.colors, true, color);
        Theme(inner, BrandResources::new(assets, 100.0))
    }
}
