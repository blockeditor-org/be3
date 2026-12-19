//! The pictures previews show in their placers (`shown-child.picture`): a kept thumbnail the stack's instance
//! offered as it answered for it (`stack.thumbnail`, `stack.keep-thumbnail`), or a copy of the
//! surface a live preview's editor presented, which the root asks the host to offer
//! (`host.offer-picture`). The host copies the pixels between instances; the root says which
//! pictures each placer holds, and withdraws one once no child of that placer names it
//! (`host.withdraw-picture`). A placer is told a picture's size once it was offered
//! (`preview-picture.offered`), so its status says it is an image only once it can import it.
//!
//! A live preview's picture is new with each frame its editor presents. While the new one is
//! being offered, its child goes on naming the one offered before, so its placer keeps drawing
//! that rather than waiting on every present; the old one is withdrawn once the new one is
//! answered, or the child falls back to waiting if it could not be offered.
//!
//! The pictures of every tree the root shows settle once per root frame (`settle_pictures`), so
//! one named by no child any more, as those of a session that ended, is withdrawn then. A host
//! that passes no pictures between instances (`host.passes-pictures`: the web's) is asked to
//! offer none.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use be_lib_stable_hash::{HashMap, HashSet};
use be_wasm_host_types::PictureSize;
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::PreviewPicture;

/// How far offering a picture to a placer got.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Offer {
    /// The host was asked to offer it, the `Pictures::asked`th time it was asked for one: its
    /// answer must say the same, since a picture withdrawn while asked for may be asked for
    /// again before the first answer comes.
    Asking(u64),
    /// It was offered, at this size.
    Offered(PictureSize),
    /// The host could not.
    Failed,
}

#[derive(Default)]
struct Pictures {
    /// Each picture a placer's app (by its instance) holds or was asked to, by the image's id.
    offered: HashMap<(u64, u64), Offer>,
    /// The picture each child was last told as offered, by its placer's instance and the child,
    /// which it names while the one after is being offered.
    shown: HashMap<(u64, u64), PreviewPicture>,
    /// The pictures the children told since the last `settle` name, which it keeps.
    named: HashSet<(u64, u64)>,
    /// The children told since the last `settle`, whose `shown` it keeps.
    children: HashSet<(u64, u64)>,
    /// The live previews' pictures named since the last `settle` that were not asked for yet:
    /// the instance presenting it, its surface, the placer's instance and the image.
    wanted: Vec<(u64, u32, u64, u64)>,
    /// How many offers it asked the host for (`Offer::Asking`).
    asked: u64,
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::new(Pictures::default());
    /// Whether the root's host passes pictures between instances (`set_passes_pictures`):
    /// until it says, taken to.
    static PASSES: Cell<bool> = const { Cell::new(true) };
}

/// Tells the root whether its host passes pictures between instances (`host.passes-pictures`):
/// where it does not, a live preview's picture is never offered, and the preview waits on its
/// thumbnail or label.
pub fn set_passes_pictures(passes: bool) {
    PASSES.set(passes);
}

/// Whether the root's host passes pictures between instances (`set_passes_pictures`).
pub(crate) fn passes_pictures() -> bool {
    PASSES.get()
}

/// The picture `picture` that the child `child` of `placer`'s app shows, presented in `instance`
/// (a live preview's editor), as its placer is told it: with its size once offered, else the
/// picture offered for the child before, while this one is being offered. One not asked for yet
/// is offered with the next `settle`.
pub(super) fn named(
    placer: u64,
    child: u64,
    instance: Option<u64>,
    picture: PreviewPicture,
) -> PreviewPicture {
    let key = (placer, picture.image);
    PICTURES.with_borrow_mut(|pictures| {
        pictures.named.insert(key);
        pictures.children.insert((placer, child));
        let offer = pictures.offered.get(&key).copied();
        match offer {
            Some(Offer::Offered(size)) => {
                let told = PreviewPicture {
                    offered: Some(size),
                    ..picture
                };
                pictures.shown.insert((placer, child), told);
                return told;
            }
            Some(Offer::Failed) => {
                pictures.shown.remove(&(placer, child));
                return PreviewPicture {
                    offered: None,
                    ..picture
                };
            }
            Some(Offer::Asking(_)) => {}
            None => {
                if let (Some(instance), Some(surface), true) =
                    (instance, picture.surface, PASSES.get())
                {
                    pictures
                        .wanted
                        .push((instance, surface, placer, picture.image));
                }
            }
        }
        // Being offered: the one offered before, if any, until this one is answered.
        match pictures.shown.get(&(placer, child)).copied() {
            Some(before) => {
                pictures.named.insert((placer, before.image));
                before
            }
            None => PreviewPicture {
                offered: None,
                ..picture
            },
        }
    })
}

/// A kept thumbnail the host offered to `placer`'s app as `image`, `width` by `height` pixels,
/// as it answered for it.
pub(super) fn kept(placer: u64, image: u64, width: u32, height: u32) {
    PICTURES.with_borrow_mut(|pictures| {
        let size = PictureSize { width, height };
        pictures
            .offered
            .insert((placer, image), Offer::Offered(size));
        // Named from now until the children are next told, which name it.
        pictures.named.insert((placer, image));
    });
}

/// What the host answered of the `asked`th offer, of `image` to `placer`'s app: its size, or
/// none.
fn answered(placer: u64, image: u64, asked: u64, offered: Option<PictureSize>) {
    PICTURES.with_borrow_mut(|pictures| {
        // Withdrawn meanwhile, and maybe asked for again: its answer is for nothing.
        if let Some(offer) = pictures.offered.get_mut(&(placer, image))
            && *offer == Offer::Asking(asked)
        {
            *offer = match offered {
                Some(size) => Offer::Offered(size),
                None => Offer::Failed,
            };
        }
    });
}

/// What `settle` does once every view's children were told: the pictures to ask the host to
/// offer, now asked for, and those no child names any more, now forgotten, to withdraw.
#[allow(clippy::type_complexity)]
fn settled() -> (Vec<(u64, u32, u64, u64, u64)>, Vec<(u64, u64)>) {
    PICTURES.with_borrow_mut(|pictures| {
        let named = std::mem::take(&mut pictures.named);
        let children = std::mem::take(&mut pictures.children);
        pictures.shown.retain(|child, _| children.contains(child));
        let gone: Vec<(u64, u64)> = pictures
            .offered
            .keys()
            .filter(|key| !named.contains(key))
            .copied()
            .collect();
        for key in &gone {
            pictures.offered.remove(key);
        }
        let wanted = std::mem::take(&mut pictures.wanted)
            .into_iter()
            .map(|(instance, surface, placer, image)| {
                pictures.asked += 1;
                let asked = pictures.asked;
                pictures
                    .offered
                    .insert((placer, image), Offer::Asking(asked));
                (instance, surface, placer, image, asked)
            })
            .collect();
        (wanted, gone)
    })
}

/// Once per root frame, after every tree it shows told its views' children: asks the host to
/// offer the live previews' pictures named and not asked for yet, waking the root (`wake`) as
/// each is answered, and withdraws those no child names any more.
pub fn settle_pictures(wake: &Rc<dyn Fn()>) {
    let (wanted, gone) = settled();
    for (placer, image) in gone {
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = host::withdraw_picture(placer, image).await;
        });
    }
    for (instance, surface, placer, image, asked) in wanted {
        let wake = Rc::clone(wake);
        be_wasm_ops::guest::spawn(async move {
            let offered = host::offer_picture(instance, surface, placer, image).await;
            answered(placer, image, asked, offered.ok().flatten());
            wake();
        });
    }
}

#[cfg(test)]
mod tests;
