use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use be_lib_geometry::Vec2;

use crate::Color32;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

const THUMBHASH_SIDE: u32 = 100;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ImageId(u64);

impl ImageId {
    /// One that nothing else has.
    pub fn fresh() -> Self {
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    Fill,
    ScaleDown,
}

struct ImageData {
    id: ImageId,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

#[derive(Clone)]
pub struct Image(Arc<ImageData>);

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Thumbhash {
    pub hash: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Thumbhash {
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width as f32, self.height as f32)
    }

    /// The colour the image is over all, known without decoding it.
    pub fn average(&self) -> Option<Color32> {
        let (red, green, blue, alpha) = thumbhash::thumb_hash_to_average_rgba(&self.hash).ok()?;
        let [red, green, blue, alpha] =
            [red, green, blue, alpha].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        Some(Color32::from_rgba_unmultiplied(red, green, blue, alpha))
    }

    pub fn decode(&self) -> Option<Image> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let (width, height, pixels) = thumbhash::thumb_hash_to_rgba(&self.hash).ok()?;
        (width > 0 && height > 0).then(|| Image::from_rgba(width as u32, height as u32, pixels))
    }
}

impl Image {
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        assert_eq!(
            pixels.len(),
            width as usize * height as usize * 4,
            "an rgba image carries four bytes per pixel"
        );
        Self(Arc::new(ImageData {
            id: ImageId::fresh(),
            width,
            height,
            pixels,
        }))
    }

    pub fn thumbhash(&self) -> Thumbhash {
        let (width, height) = (self.0.width, self.0.height);
        if width == 0 || height == 0 {
            return Thumbhash {
                hash: Vec::new(),
                width,
                height,
            };
        }
        let scale = (THUMBHASH_SIDE as f32 / width.max(height) as f32).min(1.0);
        let to_width = ((width as f32 * scale).round() as u32).clamp(1, THUMBHASH_SIDE);
        let to_height = ((height as f32 * scale).round() as u32).clamp(1, THUMBHASH_SIDE);
        let pixels = shrink(&self.0.pixels, width, height, to_width, to_height);
        Thumbhash {
            hash: thumbhash::rgba_to_thumb_hash(to_width as usize, to_height as usize, &pixels),
            width,
            height,
        }
    }

    pub fn id(&self) -> ImageId {
        self.0.id
    }

    pub fn width(&self) -> u32 {
        self.0.width
    }

    pub fn height(&self) -> u32 {
        self.0.height
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.0.width as f32, self.0.height as f32)
    }

    pub fn pixels(&self) -> &[u8] {
        &self.0.pixels
    }
}

fn shrink(pixels: &[u8], width: u32, height: u32, to_width: u32, to_height: u32) -> Vec<u8> {
    if (width, height) == (to_width, to_height) {
        return pixels.to_vec();
    }
    let mut sums = vec![[0u64; 5]; to_width as usize * to_height as usize];
    for y in 0..height {
        let row = (u64::from(y) * u64::from(to_height) / u64::from(height)) as usize;
        for x in 0..width {
            let column = (u64::from(x) * u64::from(to_width) / u64::from(width)) as usize;
            let at = (y as usize * width as usize + x as usize) * 4;
            let alpha = u64::from(pixels[at + 3]);
            let sum = &mut sums[row * to_width as usize + column];
            for channel in 0..3 {
                sum[channel] += u64::from(pixels[at + channel]) * alpha;
            }
            sum[3] += alpha;
            sum[4] += 1;
        }
    }
    sums.iter()
        .flat_map(|[red, green, blue, alpha, count]| {
            let colour = |channel: u64| match *alpha {
                0 => 0,
                alpha => (channel / alpha) as u8,
            };
            let coverage = match *count {
                0 => 0,
                count => (alpha / count) as u8,
            };
            [colour(*red), colour(*green), colour(*blue), coverage]
        })
        .collect()
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Eq for Image {}

impl std::fmt::Debug for Image {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Image")
            .field("id", &self.0.id.0)
            .field("width", &self.0.width)
            .field("height", &self.0.height)
            .finish()
    }
}

impl ImageFit {
    pub fn place(self, into: be_lib_geometry::Rect, source: Vec2) -> be_lib_geometry::Rect {
        if source.x <= 0.0 || source.y <= 0.0 || !into.is_positive() {
            return into;
        }
        let scale = match self {
            Self::Fill => return into,
            Self::Contain => (into.width() / source.x).min(into.height() / source.y),
            Self::Cover => (into.width() / source.x).max(into.height() / source.y),
            Self::ScaleDown => (into.width() / source.x)
                .min(into.height() / source.y)
                .min(1.0),
        };
        let size = Vec2::new(source.x * scale, source.y * scale);
        be_lib_geometry::Rect::from_min_size(
            be_lib_geometry::Pos2::new(
                into.left() + (into.width() - size.x) / 2.0,
                into.top() + (into.height() - size.y) / 2.0,
            ),
            size,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CursorImage {
    pub image: Image,
    pub size: Vec2,
    pub hotspot: Vec2,
}

/// The cursor as the window system draws it: beui's image becomes the contract's here alone.
impl From<&CursorImage> for be_lib_window_system::window::CursorPixels {
    fn from(image: &CursorImage) -> Self {
        Self {
            width: image.image.width(),
            height: image.image.height(),
            hotspot: image.hotspot_pixels(),
            rgba: image.image.pixels().into(),
        }
    }
}

impl CursorImage {
    pub fn hotspot_pixels(&self) -> (u32, u32) {
        let pixel = |at: f32, points: f32, pixels: u32| {
            let at = (at * pixels as f32 / points.max(1.0)).round().max(0.0) as u32;
            at.min(pixels.saturating_sub(1))
        };
        (
            pixel(self.hotspot.x, self.size.x, self.image.width()),
            pixel(self.hotspot.y, self.size.y, self.image.height()),
        )
    }
}
