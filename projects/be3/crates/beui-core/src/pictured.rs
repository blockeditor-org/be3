use std::any::Any;
use std::rc::Rc;

use beui_types::{Image, ImageId};

use crate::painting::TextureKey;

/// What an image shape shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Pictured {
    Image(Image),
    Texture(TextureImage),
}

impl Pictured {
    pub fn id(&self) -> ImageId {
        match self {
            Self::Image(image) => image.id(),
            Self::Texture(texture) => texture.id(),
        }
    }
}

/// A texture shown as an image is, among the shapes around it: turned, clipped and faded with them,
/// and drawn with them in one scene. It holds premultiplied texels in sRGB's encoding, and never
/// others: a picture that changed is another one. Whatever shows it keeps the texture.
#[derive(Clone)]
pub struct TextureImage(Rc<Held>);

struct Held {
    id: ImageId,
    size: [u32; 2],
    key: TextureKey,
    texture: Option<Rc<dyn Any>>,
}

impl TextureImage {
    /// `texture` is what the renderer that draws it takes (beui-renderer-wgpu: a `wgpu::Texture`;
    /// a debug build of it panics at any other), `size` its pixels across and down. A painting
    /// names it by `key`.
    pub fn new<T: Any>(texture: Rc<T>, size: [u32; 2], key: TextureKey) -> Self {
        Self::of(Some(texture), size, key)
    }

    /// One whose texture isn't at hand: a painting names it, and a renderer draws nothing for it.
    pub fn named(size: [u32; 2], key: TextureKey) -> Self {
        Self::of(None, size, key)
    }

    fn of(texture: Option<Rc<dyn Any>>, size: [u32; 2], key: TextureKey) -> Self {
        Self(Rc::new(Held {
            id: ImageId::fresh(),
            size,
            key,
            texture,
        }))
    }

    pub fn id(&self) -> ImageId {
        self.0.id
    }

    pub fn size(&self) -> [u32; 2] {
        self.0.size
    }

    pub fn key(&self) -> TextureKey {
        self.0.key
    }

    pub fn texture(&self) -> Option<&dyn Any> {
        self.0.texture.as_deref()
    }
}

impl PartialEq for TextureImage {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl std::fmt::Debug for TextureImage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (formatter.debug_struct("TextureImage"))
            .field("id", &self.id())
            .field("key", &self.key())
            .finish()
    }
}
