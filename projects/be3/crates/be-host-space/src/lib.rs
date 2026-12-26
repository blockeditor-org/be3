//! The root that shows another's windows (be-space, under `BEUI_LAYERS=space`;
//! projects/be3/guides/beui/space.md), on a thread of its own (`be_host_root::aside`), and the
//! pictures it is shown of the windows of that other root, the compositor.
//!
//! A picture is one texture, which the host draws again in place: both threads submit to the
//! device's one queue, which runs one submit after another, and the host draws a picture and its
//! mipmaps in one, as Space does its frame. So Space's frame samples each picture as one of the
//! compositor's frames left it, and none is ever handed back to be drawn into. One the host
//! withdraws (`Space::offer`) it is given back to empty and free (`Space::take_withdrawn`) once
//! Space drew without it: Space hears at once of the pictures that take its place.
#![cfg(not(target_arch = "wasm32"))]

use std::{cell::RefCell, collections::BTreeMap, ops::Deref};

use be_host_root::aside::{Aside, Serves, Start};
use be_lib_ui_types::window::WindowRequest;
use be_wasm_root_api::Picture;
use be_wasm_root_host::{Asked, Root};

/// Serves it the compositor's windows (`be3:root/compositor`).
pub struct Compositor;

impl Serves for Compositor {
    type Asked = Asked;

    fn serve(root: Root) -> Root {
        root.showing_compositor()
    }

    fn take_asked(root: &mut Root) -> Vec<Asked> {
        root.take_asked_of_compositor()
    }
}

pub struct Space {
    root: Aside<Compositor>,
    images: RefCell<Images>,
}

#[derive(Default)]
struct Images {
    /// The compositor's windows, as Space was last shown them.
    shown: Vec<Picture>,
    /// What was offered and withdrawn since, which Space hears with the pictures.
    offers: Vec<(u64, Option<wgpu::Texture>)>,
    offered: BTreeMap<u64, wgpu::Texture>,
    /// The images withdrawn, each with how much Space has heard once it hears so
    /// (`Taken::heard`), if it was told.
    withdrawn: Vec<(Option<u64>, wgpu::Texture)>,
}

impl Deref for Space {
    type Target = Aside<Compositor>;

    fn deref(&self) -> &Self::Target {
        &self.root
    }
}

impl Space {
    pub fn start(start: Start) -> Result<Self, String> {
        Ok(Self {
            root: Aside::start(start)?,
            images: RefCell::default(),
        })
    }

    /// Offers Space the image `image`, or withdraws it, as it is next shown the windows (`show`).
    pub fn offer(&self, image: u64, texture: Option<wgpu::Texture>) {
        let images = &mut *self.images.borrow_mut();
        let old = match &texture {
            Some(texture) => images.offered.insert(image, texture.clone()),
            None => images.offered.remove(&image),
        };
        images.withdrawn.extend(old.map(|old| (None, old)));
        images.offers.push((image, texture));
    }

    /// Every image Space may draw: those offered, and those withdrawn the host was not given back.
    pub fn images(&self) -> Vec<wgpu::Texture> {
        let images = self.images.borrow();
        let withdrawn = images.withdrawn.iter().map(|(_, image)| image);
        images.offered.values().chain(withdrawn).cloned().collect()
    }

    /// The images withdrawn that Space drew without since, having heard this much
    /// (`Taken::heard`), for the host to empty: Space may have kept one.
    pub fn take_withdrawn(&self, heard: u64) -> Vec<wgpu::Texture> {
        let withdrawn = &mut self.images.borrow_mut().withdrawn;
        withdrawn
            .extract_if(.., |(told, _)| told.is_some_and(|told| told <= heard))
            .map(|(_, image)| image)
            .collect()
    }

    /// Shows Space the compositor's windows as they are now, and what the compositor asked of
    /// them, if anything.
    pub fn show(&self, pictures: Vec<Picture>, requests: Vec<WindowRequest>) {
        let images = &mut *self.images.borrow_mut();
        // The compositor's every frame shows them, most of which change none.
        if requests.is_empty() && images.offers.is_empty() && images.shown == pictures {
            return;
        }
        images.shown.clone_from(&pictures);
        let offers = std::mem::take(&mut images.offers);
        let told = self.root.before(move |root| {
            offer(root, offers);
            let requests = (!requests.is_empty()).then(|| WindowRequest::encode_all(&requests));
            root.show_pictures(pictures, requests);
            Ok(())
        });
        for (heard, _) in &mut images.withdrawn {
            heard.get_or_insert(told);
        }
    }

    /// Takes every image away, which the host emptied (`images`), and lets no frame begun before
    /// now be shown.
    pub fn conceal(&self) {
        let Images {
            mut offers,
            offered,
            ..
        } = self.images.take();
        offers.extend(offered.into_keys().map(|image| (image, None)));
        self.root.hide(move |root| {
            offer(root, offers);
            root.show_pictures(Vec::new(), None);
            root.forget_own_surfaces();
            Ok(())
        });
    }
}

fn offer(root: &Root, offers: Vec<(u64, Option<wgpu::Texture>)>) {
    for (image, texture) in offers {
        root.offer_image(image, texture);
    }
}

#[cfg(test)]
mod tests;
