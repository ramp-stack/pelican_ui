use prism::drawable::{Component, text::Align};
use ptsd::layout::{Stack, Offset, Padding, Size};

use crate::theme::{Theme, Icons, Color};
use crate::components::{Icon, Rectangle};
use crate::components::playback::PlaybackBadge;
use crate::components::text::{Text, TextSize, TextStyle};

/// Shared photo/video overlay used by public viewer components.
#[derive(Debug, Component, Clone)]
pub struct MediaBadge(Stack, Rectangle, Option<Icon>, Option<Text>);
impl MediaBadge {
    pub fn from_badge(theme: &Theme, badge: PlaybackBadge) -> Option<MediaBadge> {
        match badge {
            PlaybackBadge::Loading => Some(MediaBadge::label(theme, "Loading\u{2026}")),
            PlaybackBadge::Unplayable => {
                Some(MediaBadge::label(theme, "This media can't be played here"))
            }
            PlaybackBadge::Play => Some(MediaBadge::play(theme)),
            PlaybackBadge::None => None,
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
