//! The pictures previews show in their placers (`shown-child.picture`): a kept thumbnail the host
//! offered as it answered for it (`host.thumbnail`, `host.keep-thumbnail`), or a copy of the
//! surface a live preview's editor presented, which the root asks the host to offer
//! (`host.offer-picture`). The host copies the pixels between instances; the root says which
//! pictures each placer holds, and withdraws one once no child of that placer names it
//! (`host.withdraw-picture`). A placer is told a picture's size once it was offered
//! (`preview-picture.offered`), so its status says it is an image only once it can import it.

use std::{cell::RefCell, rc::Rc};

use be_lib_stable_hash::{HashMap, HashSet};
use be_wasm_root_api::host::guest as host;
use be_wasm_root_api::{PictureSize, PreviewPicture};

/// How far offering a picture to a placer got.
#[derive(Clone, Copy)]
enum Offer {
    /// The host was asked to offer it.
    Asking,
    /// It was offered, at this size.
    Offered(PictureSize),
    /// The host could not: shown as waiting until the root names another.
    Failed,
}

#[derive(Default)]
struct Pictures {
    /// Each picture a placer's app (by its instance) holds or was asked to, by the image's id.
    offered: HashMap<(u64, u64), Offer>,
    /// Those the children told in this settle name (`named`), which `settle` keeps.
    named: HashSet<(u64, u64)>,
    /// The live previews' pictures named in this settle that were not offered yet: the instance
    /// presenting it, its surface, the placer's instance and the image.
    wanted: Vec<(u64, u32, u64, u64)>,
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::new(Pictures::default());
}

/// The picture `picture` that a child of `placer`'s app names, shown in `instance` (a live
/// preview's editor), with its size once offered: one not offered yet is offered with the next
/// `settle`.
pub(super) fn named(placer: u64, instance: Option<u64>, picture: PreviewPicture) -> PreviewPicture {
    let key = (placer, picture.image);
    PICTURES.with_borrow_mut(|pictures| {
        pictures.named.insert(key);
        let offered = match pictures.offered.get(&key) {
            Some(Offer::Offered(size)) => Some(*size),
            Some(Offer::Asking | Offer::Failed) => None,
            None => {
                if let (Some(instance), Some(surface)) = (instance, picture.surface) {
                    pictures
                        .wanted
                        .push((instance, surface, placer, picture.image));
                }
                None
            }
        };
        PreviewPicture { offered, ..picture }
    })
}

/// A kept thumbnail the host offered to `placer`'s app as `image`, `width` by `height` pixels,
/// as it answered for it.
pub(super) fn kept(placer: u64, image: u64, width: u32, height: u32) {
    let size = PictureSize { width, height };
    PICTURES.with_borrow_mut(|pictures| {
        pictures.offered.insert((placer, image), Offer::Offered(size));
        // Named from now until the children are next told, which name it.
        pictures.named.insert((placer, image));
    });
}

/// After every view's children were told: asks the host to offer the live previews' pictures
/// named and not offered yet, waking the root (`wake`) as each is, and withdraws those no child
/// names any more.
pub(super) fn settle(wake: &Rc<dyn Fn()>) {
    let (wanted, gone) = PICTURES.with_borrow_mut(|pictures| {
        let named = std::mem::take(&mut pictures.named);
        let gone: Vec<(u64, u64)> = pictures
            .offered
            .keys()
            .filter(|key| !named.contains(key))
            .copied()
            .collect();
        for key in &gone {
            pictures.offered.remove(key);
        }
        let wanted = std::mem::take(&mut pictures.wanted);
        for (_, _, placer, image) in &wanted {
            pictures.offered.insert((*placer, *image), Offer::Asking);
        }
        (wanted, gone)
    });
    for (placer, image) in gone {
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = host::withdraw_picture(placer, image).await;
        });
    }
    for (instance, surface, placer, image) in wanted {
        let wake = Rc::clone(wake);
        be_wasm_ops::guest::spawn(async move {
            let offered = host::offer_picture(instance, surface, placer, image).await;
            PICTURES.with_borrow_mut(|pictures| {
                // Withdrawn meanwhile: its answer is for nothing.
                if let Some(offer) = pictures.offered.get_mut(&(placer, image)) {
                    *offer = match offered {
                        Ok(Some(size)) => Offer::Offered(size),
                        Ok(None) | Err(_) => Offer::Failed,
                    };
                }
            });
            wake();
        });
    }
}
