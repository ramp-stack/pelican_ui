use prism::drawable::{Component, shape::Variant};
use prism::events::{Timer, OnChange, on_change};
use maverick_os::{Media, Frame, Image, Video, VideoFrame};
use futures::channel::oneshot;
use prism::hardware::{Player, PlaybackMode};
use prism::Context;
use ptsd::layout::{Stack, Offset, Size, Padding};
use ptsd::Watch;
pub use ptsd::media::Gif;

use std::collections::{BTreeMap, VecDeque};
use std::io::{Cursor, Read};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::Task;
use crate::theme::{Theme, Color};
use crate::components::{Rectangle, images::MaskedImage};
use crate::components::playback::PlaybackState;

#[derive(Debug, Clone)]
pub struct GifBatch {
    pub gifs: Vec<Gif>,
    pub more: bool,
    pub next_offset: usize,
    pub failures: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GifError {NoApiKey, Unavailable,}

#[derive(Clone)]
pub struct Gifs(Arc<Mutex<GifCache>>);
impl Gifs {
    pub fn new(key: Option<String>) -> Gifs {
        Gifs(Arc::new(Mutex::new(GifCache {
            key, client: ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build(),
            entries: BTreeMap::new(), recent: VecDeque::new(), bytes: 0,
            downloading: 0, waiting: Vec::new(),
        })))
    }

    pub fn get(ctx: &Context) -> Gifs {ctx.resource_or_default()}

    pub fn failed(&self, url: &str) {
        let mut cache = self.0.lock().unwrap();
        if let Some(CacheEntry::Ready(bytes)) = cache.entries.remove(url) {cache.bytes -= bytes.len();}
        cache.recent.retain(|entry| entry != url);
        cache.entries.insert(url.to_owned(), CacheEntry::Failed(Instant::now()));
    }

    pub fn set_api_key(&self, key: &str) {self.0.lock().unwrap().key = Some(key.to_owned());}

    /// Validate a pasted link using the same bounded download cache as GIF playback.
    pub fn resolve(&self, url: String) -> Task<Option<Gif>> {
        let gifs = self.clone();
        Task::spawn(move || {
            let bytes =
                futures::executor::block_on(GifLoad { url: url.clone(), gifs }.next()).ok()?;
            let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Gif).ok()?;
            let (width, height) = (image.width(), image.height());
            if width == 0 || height == 0 {return None;}
            Some(Gif { id: url.clone(), preview: url.clone(), url, width, height })
        })
    }

    /// Original media bytes, sharing the bounded download cache used by playback.
    pub async fn bytes(&self, gif: &Gif) -> Result<Arc<[u8]>, String> {
        GifLoad {url: gif.url.clone(), gifs: self.clone()}.next().await
            .map_err(|_| "This GIF could not be downloaded. Please try again.".to_string())
    }

    pub fn search(&self, query: Option<String>, offset: usize) -> Task<Result<GifBatch, GifError>> {
        let (key, client) = {
            let cache = self.0.lock().unwrap();
            (cache.key.clone(), cache.client.clone())
        };
        Task::spawn(move || {
            let key = key.filter(|key| !key.is_empty()).ok_or(GifError::NoApiKey)?;
            let endpoint = if query.is_some() { "search" } else { "trending" };
            let mut request = client
                .get(&format!("https://api.giphy.com/v1/gifs/{endpoint}"))
                .query("api_key", &key)
                .query("limit", "24")
                .query("offset", &offset.to_string())
                .query("rating", "g");
            if let Some(query) = &query {request = request.query("q", query);}
            let body: serde_json::Value = request.call().ok()
                .and_then(|response| response.into_json().ok())
                .ok_or(GifError::Unavailable)?;
            let data =
                body.get("data").and_then(|value| value.as_array()).ok_or(GifError::Unavailable)?;
            let total = body.get("pagination").and_then(|value| value.get("total_count"))
                .and_then(|value| value.as_u64());
            let mut batch = GifBatch {
                gifs: Vec::new(), failures: Vec::new(), next_offset: offset + data.len(),
                more: !data.is_empty() && total.is_none_or(|n| ((offset + data.len()) as u64) < n),
            };
            for (index, value) in data.iter().enumerate() {
                let parse = || {
                    let text =
                        |v: &serde_json::Value, key: &str| v.get(key)?.as_str().map(str::to_owned);
                    let number =
                        |v: &serde_json::Value, key: &str| v.get(key)?.as_str()?.parse().ok();
                    let images = value.get("images")?;
                    let full = images.get("fixed_width")?;
                    let small = images.get("fixed_width_small").unwrap_or(full);
                    Some(Gif {
                        id: text(value, "id")?,
                        url: text(full, "url")?,
                        width: number(full, "width")?,
                        height: number(full, "height")?,
                        preview: text(small, "url")?,
                    })
                };
                match parse() {
                    Some(gif) => batch.gifs.push(gif),
                    None => {
                        batch.failures.push(format!("GIF {} has invalid metadata", offset + index))
                    }
                }
            }
            Ok(batch)
        })
    }
}
impl Default for Gifs {
    fn default() -> Gifs {
        Gifs(Arc::new(Mutex::new(GifCache {
            key: option_env!("GIPHY_API_KEY").filter(|key| !key.trim().is_empty()).map(str::to_owned),
            client: ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build(),
            entries: BTreeMap::new(), recent: VecDeque::new(), bytes: 0,
            downloading: 0, waiting: Vec::new(),
        })))
    }
}
impl std::fmt::Debug for Gifs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {f.write_str("Gifs")}
}

#[derive(Debug, Clone)]
pub struct GifLoad {
    url: String,
    gifs: Gifs,
}
impl GifLoad {
    pub fn new(gifs: Gifs, url: String) -> GifLoad {GifLoad {url, gifs}}

    pub async fn next(&mut self) -> Result<Arc<[u8]>, Instant> {
        let mut result = None;
        while result.is_none() {
            let waiting = {
                let mut gifs = self.gifs.0.lock().unwrap();
                match gifs.entries.get(&self.url) {
                    Some(CacheEntry::Ready(bytes)) => {
                        let bytes = bytes.clone();
                        gifs.recent.retain(|url| url != &self.url);
                        gifs.recent.push_back(self.url.clone());
                        result = Some(Ok(bytes));
                    }
                    Some(CacheEntry::Failed(at)) if at.elapsed() < Duration::from_secs(30) => {
                        result = Some(Err(*at + Duration::from_secs(30)));
                    }
                    _ => {}
                }
                if result.is_some() {None} else {
                    if gifs.downloading < 4
                        && !matches!(gifs.entries.get(&self.url), Some(CacheEntry::Loading))
                    {
                        gifs.downloading += 1;
                        gifs.entries.insert(self.url.clone(), CacheEntry::Loading);
                        let url = self.url.clone();
                        let owner = self.gifs.clone();
                        let client = gifs.client.clone();
                        std::thread::spawn(move || {
                            let bytes = client.get(&url).call().ok().and_then(|response| {
                                let mut bytes = Vec::new();
                                response.into_reader().take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes)
                                    .ok()?;
                                (!bytes.is_empty() && bytes.len() <= 8 * 1024 * 1024).then_some(bytes)
                            });
                            let mut gifs = owner.0.lock().unwrap();
                            gifs.downloading -= 1;
                            match bytes {
                                Some(bytes) => {
                                    gifs.bytes += bytes.len();
                                    gifs.entries.insert(url.clone(), CacheEntry::Ready(bytes.into()));
                                    gifs.recent.push_back(url.clone());
                                }
                                None => {
                                    gifs.entries.insert(url.clone(), CacheEntry::Failed(Instant::now()));
                                }
                            }
                            if gifs.entries.len() > 512 {
                                let failed: Vec<_> = gifs.entries.iter()
                                    .filter_map(|(key, entry)| {
                                        (key != &url && matches!(entry, CacheEntry::Failed(_)))
                                            .then_some(key.clone())
                                    })
                                    .take(gifs.entries.len() - 512)
                                    .collect();
                                for url in failed {gifs.entries.remove(&url);}
                            }
                            while (gifs.bytes > 96 * 1024 * 1024 || gifs.entries.len() > 512)
                                && gifs.recent.len() > 1
                            {
                                let old = gifs.recent.pop_front().unwrap();
                                if let Some(CacheEntry::Ready(bytes)) = gifs.entries.remove(&old) {
                                    gifs.bytes -= bytes.len();
                                }
                            }
                            let waiting = std::mem::take(&mut gifs.waiting);
                            drop(gifs);
                            for sender in waiting {let _ = sender.send(());}
                        });
                    }
                    let (sender, receiver) = oneshot::channel();
                    gifs.waiting.retain(|sender| !sender.is_canceled());
                    gifs.waiting.push(sender);
                    Some(receiver)
                }
            };
            if let Some(waiting) = waiting {waiting.await.unwrap();}
        }
        result.unwrap()
    }
}

#[derive(Debug, Clone, Component)]
pub struct GifPlayer {
    layout: Stack,
    image: Option<MaskedImage>,
    placeholder: Option<Rectangle>,
    #[skip] url: String,
    #[skip] loading: Option<GifLoad>,
    #[skip] decoding: Option<Task<Result<Video, String>>>,
    #[skip] retry: Timer,
    #[skip] radius: f32,
    #[skip] color: Color,
    #[skip] player: Option<Player>,
    #[skip] active: bool,
}
impl GifPlayer {
    pub fn message(theme: &Theme, gif: &Gif) -> GifPlayer {
        let (w, h) = (gif.width.max(1) as f32, gif.height.max(1) as f32);
        let scale = (200.0 / w).min(280.0 / h);
        let color = theme.colors().get(ptsd::Background::Secondary);

        let url: &str = &gif.url;
        let size: (f32, f32) = ((w * scale).round(), (h * scale).round());
        let radius: f32 = 16.0;
        GifPlayer {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::Static(size.0), Size::Static(size.1),
                Padding::default(),
            ),
            image: None,
            placeholder: Some(Rectangle::new(color, radius, None)),
            url: url.to_string(),
            loading: None,
            decoding: None,
            retry: Timer::new(Duration::ZERO),
            radius,
            color,
            player: None,
            active: true,
        }
    }

    pub fn thumbnail(_theme: &Theme, gif: &Gif, size: (f32, f32)) -> GifPlayer {
        let url = if size.0 > 125.0 { &gif.url } else { &gif.preview };

        let radius: f32 = 8.0;
        let color: Color = Color::from_hex("ffffff", 5);
        GifPlayer {
            layout: Stack::new(
                Offset::Center, Offset::Center, Size::Static(size.0), Size::Static(size.1),
                Padding::default(),
            ),
            image: None,
            placeholder: Some(Rectangle::new(color, radius, None)),
            url: url.to_string(),
            loading: None,
            decoding: None,
            retry: Timer::new(Duration::ZERO),
            radius,
            color,
            player: None,
            active: true,
        }
    }

    pub fn set_active(&mut self, active: bool) {
        if active == self.active {return;}
        self.active = active;
        self.loading = None;
        self.decoding = None;
        if active {self.retry.reset(Duration::ZERO);} else {self.retry.cancel();}
        if !active {
            self.image = None;
            self.placeholder = Some(Rectangle::new(self.color, self.radius, None));
            self.player = None;
        }
    }

    pub fn show_frame(&mut self, image: Image) {
        self.image = Some(MaskedImage(image, Variant::RoundedRectangle(self.radius)));
        self.placeholder = None;
    }
}
#[on_change(async {
    match &mut self.loading {
        Some(source) => source.next().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<Result<Arc<[u8]>, Instant>> for GifPlayer {
    fn on_change(&mut self, _ctx: &mut Context, result: Result<Arc<[u8]>, Instant>) {
        self.loading = None;
        let bytes = match result {
            Ok(bytes) => bytes,
            Err(at) => {self.retry.reset(at.saturating_duration_since(Instant::now())); return;}
        };
        self.decoding = Some(Task::spawn(move || Media::read(Cursor::new(bytes)).and_then(|media| {
            media.video.dimensions().ok_or("Media has no video track")?;
            media.video.frames(Duration::ZERO..Duration::from_millis(100));
            Ok(media.video)
        })));
    }
}
#[on_change(async {
    match &self.decoding {
        Some(source) => source.clone().await.unwrap(),
        None => std::future::pending().await,
    }
})]
impl OnChange<Result<Video, String>> for GifPlayer {
    fn on_change(&mut self, ctx: &mut Context, result: Result<Video, String>) {
        self.decoding = None;
        let player = result.and_then(|video| {
            let mut player = video.player();
            player.set_volume(0.0);
            player.set_mode(PlaybackMode::Loop);
            ctx.hardware.player(player)
        });
        match player {
            Ok(player) => {
                let frame = player.frame();
                if let Some(frame) = &frame.video {self.show_frame(frame.image.clone());}
                player.start();
                self.player = Some(player);
            }
            Err(_) => {
                Gifs::get(ctx).failed(&self.url);
                self.retry.reset(Duration::from_secs(30));
            }
        }
    }
}
#[on_change(self.retry.next())]
impl OnChange<()> for GifPlayer {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {
        self.loading = Some(GifLoad::new(Gifs::get(ctx), self.url.clone()));
    }
}
#[on_change(async {
    match &mut self.player {
        Some(source) => source.next_frame().await,
        None => std::future::pending().await,
    }
})]
impl OnChange<Frame> for GifPlayer {
    fn on_change(&mut self, _ctx: &mut Context, frame: Frame) {
        if let Some(frame) = frame.video {self.show_frame(frame.image.clone());}
    }
}

/// Displays complete frames within the supplied playback boundary.
#[derive(Debug, Clone, Component)]
pub struct CheckedMediaPlayer {
    layout: Stack,
    background: Rectangle,
    placeholder: Option<CheckedFrame>,
    image: Option<CheckedFrame>,
    #[skip] watch: (Watch<PlaybackState>, Timer),
    #[skip] source: Option<Arc<maverick_os::Video>>,
    #[skip] player: Option<Player>,
    #[skip] shown: Option<Arc<VideoFrame>>,
    #[skip] shown_end: Duration,
    #[skip] radius: f32,
    #[skip] blurred: Option<Image>,
    #[skip] looping: bool,
}

impl CheckedMediaPlayer {
    pub fn new(
        theme: &Theme, watch: Watch<PlaybackState>, size: (f32, f32),
        radius: f32, placeholder: Option<Image>,
    ) -> CheckedMediaPlayer {
        CheckedMediaPlayer {
            layout: Stack::new(Offset::Center, Offset::Center, Size::Static(size.0), Size::Static(size.1), Padding::default()),
            background: Rectangle::new(theme.colors().get(ptsd::Background::Secondary), radius, None),
            placeholder: placeholder.clone().map(|image| CheckedFrame::new(image, radius)),
            image: None, watch: (watch, Timer::new(Duration::ZERO)), source: None, player: None,
            shown: None, shown_end: Duration::ZERO, radius, blurred: placeholder, looping: false,
        }
    }

    pub fn update(&mut self, ctx: &mut Context) {
        let state = self.watch.0.value();
        let same_source = match (&self.source, &state.source) {
            (Some(source), Some(next)) => Arc::ptr_eq(source, next),
            (None, None) => true,
            _ => false,
        };
        if !same_source || state.hidden {
            if let Some(player) = self.player.take() {player.stop();}
            self.watch.1.cancel();
            self.image = None;
            self.shown = None;
            self.shown_end = Duration::ZERO;
            self.looping = false;
            self.source = state.source.clone();
            self.placeholder = self.blurred.clone().map(|image| CheckedFrame::new(image, self.radius));
        }
        if state.hidden {return;}
        if self.shown_end > state.available {
            if let Some(player) = &self.player {player.stop(); player.seek(Duration::ZERO);}
            self.image = None;
            self.shown = None;
            self.shown_end = Duration::ZERO;
            self.placeholder = self.blurred.clone().map(|image| CheckedFrame::new(image, self.radius));
        }
        if state.stopped {
            if let Some(player) = &self.player {player.stop();}
            self.watch.1.cancel();
            return;
        }
        let Some(source) = state.source else {self.watch.1.cancel(); return;};
        if state.available.is_zero() {
            if let Some(player) = &self.player {player.stop();}
            self.watch.1.cancel();
            return;
        }
        if self.player.is_none() {
            // Using only the video track prevents audio in GIFs/stickers even
            // when their source is an MP4 container with an audio track.
            let mut native = source.player();
            native.set_volume(0.0);
            let Ok(player) = ctx.hardware.player(native) else {
                self.watch.1.cancel();
                return;
            };
            self.player = Some(player);
        }
        let player = self.player.as_ref().unwrap();
        if player.error().is_some() {player.stop(); self.watch.1.cancel(); return;}
        if state.looping != self.looping {
            player.set_mode(if state.looping {PlaybackMode::Loop} else {PlaybackMode::Default});
            self.looping = state.looping;
        }
        let frame = player.frame();
        if let Some(video) = frame.video {
            let end = video.timestamp.checked_add(video.duration);
            let valid = !video.corrupted && !video.duration.is_zero() && end.is_some();
            let available = valid && end.is_some_and(|end| end <= state.available);
            if !available {
                player.stop();
                player.seek(self.shown_end);
                if valid && self.shown_end < state.available {
                    self.watch.1.reset(Duration::from_nanos(1_000_000_000 / 60));
                } else {self.watch.1.cancel();}
                return;
            }
            self.shown_end = end.unwrap();
            if self.shown.as_ref().is_none_or(|shown| !Arc::ptr_eq(shown, &video)) {
                self.image = Some(CheckedFrame::new(video.image.clone(), self.radius));
                self.placeholder = None;
                self.shown = Some(video);
            }
        }
        if state.looping || frame.position < state.available {
            if !player.is_playing() {player.start();}
            self.watch.1.reset(Duration::from_nanos(1_000_000_000 / 60));
        } else {
            player.stop();
            player.seek(self.shown_end);
            if self.shown_end < state.available {
                self.watch.1.reset(Duration::from_nanos(1_000_000_000 / 60));
            } else {self.watch.1.cancel();}
        }
    }
}

#[on_change(async {
    let (watch, refresh) = &mut self.watch;
    let state = watch.changed();
    let refresh = refresh.next();
    futures::pin_mut!(state, refresh);
    let _ = futures::future::select(state, refresh).await;
})]
impl OnChange<()> for CheckedMediaPlayer {
    fn on_change(&mut self, ctx: &mut Context, _: ()) {self.update(ctx);}
}

#[derive(Debug, Clone, Component)]
struct CheckedFrame(crate::components::AspectFit, MaskedImage);
impl CheckedFrame {
    pub fn new(image: Image, radius: f32) -> CheckedFrame {
        CheckedFrame(crate::components::AspectFit::new(image.dimensions), MaskedImage(image, Variant::RoundedRectangle(radius)))
    }
}

enum CacheEntry {Loading, Ready(Arc<[u8]>), Failed(Instant),}

struct GifCache {
    key: Option<String>,
    client: ureq::Agent,
    downloading: usize,
    entries: BTreeMap<String, CacheEntry>,
    recent: VecDeque<String>,
    bytes: usize,
    waiting: Vec<oneshot::Sender<()>>,
}
