//! The pictures previews show in their placers (`shown-child.picture`): a kept thumbnail the stack's instance
//! offered as it answered for it (`stack.thumbnail`, `stack.keep-thumbnail`), or a copy of the
//! surface a live preview's editor presented, which the root asks the host to offer
//! (`host.offer-picture`). The host copies the pixels between instances; the root says which
//! pictures each placer holds, and withdraws one once no child of that placer names it
//! (`host.withdraw-picture`). A placer is told a picture's size once it was offered
//! (`preview-picture.offered`), so its status says it is an image only once it can import it.
//!
//! A live preview's picture is new with each frame its editor presents. One is offered at a time
//! for each child: meanwhile the child goes on naming the one offered before, so its placer keeps
//! drawing that, however often its editor presents. Once it is answered it shows, the one before
//! is withdrawn, and the latest presented since, if any, is offered next. A child whose latest
//! could not be offered falls back to waiting.
//!
//! The pictures of every tree the root shows settle once per root frame (`settle_pictures`), so
//! one named by no child any more, as those of a session that ended, is withdrawn then.

use std::{cell::RefCell, rc::Rc};

use be_lib_stable_hash::{HashMap, HashSet};
use be_wasm_host_types::PictureSize;
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::PreviewPicture;

use crate::changes::changed;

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

/// A copy of what `surface` of `instance` shows, to offer to `placer`'s app as `image`: the
/// `asked`th offer (`Offer::Asking`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wanted {
    instance: u64,
    surface: u32,
    placer: u64,
    image: u64,
    asked: u64,
}

#[derive(Default)]
struct Pictures {
    /// Each picture a placer's app (by its instance) holds or was asked to, by the image's id.
    offered: HashMap<(u64, u64), Offer>,
    /// The picture each child was last told as offered, by its placer's instance and the child,
    /// which it names while the one after is being offered.
    shown: HashMap<(u64, u64), PreviewPicture>,
    /// The picture being offered for each child, by the same.
    offering: HashMap<(u64, u64), PreviewPicture>,
    /// The pictures the children told since the last `settle` name, which it keeps.
    named: HashSet<(u64, u64)>,
    /// The children told since the last `settle`, whose `shown` and `offering` it keeps.
    children: HashSet<(u64, u64)>,
    /// The offers the next `settle` asks the host for.
    wanted: Vec<Wanted>,
    /// How many offers it asked the host for (`Offer::Asking`).
    asked: u64,
    /// Whether the children were told since the last `settle`, which name the pictures it keeps
    /// only then.
    told: bool,
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::new(Pictures::default());
}

/// The children were told, and named every picture they show, or went.
pub(super) fn told() {
    PICTURES.with_borrow_mut(|pictures| pictures.told = true);
}

/// The picture `picture` that the child `child` of `placer`'s app shows, presented in `instance`
/// (a live preview's editor), as its placer is told it: with its size once offered, else the
/// picture offered for the child before. One not asked for yet is offered with the next `settle`,
/// unless another is still being offered for the child.
pub(super) fn named(
    placer: u64,
    child: u64,
    instance: Option<u64>,
    picture: PreviewPicture,
) -> PreviewPicture {
    PICTURES.with_borrow_mut(|pictures| {
        let child = (placer, child);
        pictures.children.insert(child);
        if let Some(offering) = pictures.offering.get(&child).copied() {
            match pictures.offered.get(&(placer, offering.image)) {
                Some(Offer::Asking(_)) => {
                    pictures.named.insert((placer, offering.image));
                }
                Some(Offer::Offered(size)) => {
                    let offered = Some(*size);
                    let told = PreviewPicture {
                        offered,
                        ..offering
                    };
                    pictures.shown.insert(child, told);
                    pictures.offering.remove(&child);
                }
                Some(Offer::Failed) | None => {
                    pictures.offering.remove(&child);
                }
            }
        }
        let key = (placer, picture.image);
        match pictures.offered.get(&key).copied() {
            Some(Offer::Offered(size)) => {
                let offered = Some(size);
                pictures
                    .shown
                    .insert(child, PreviewPicture { offered, ..picture });
            }
            Some(Offer::Failed) => {
                pictures.named.insert(key);
                pictures.shown.remove(&child);
            }
            Some(Offer::Asking(_)) => {
                pictures.named.insert(key);
            }
            None => {
                if let (Some(instance), Some(surface)) = (instance, picture.surface)
                    && !pictures.offering.contains_key(&child)
                {
                    pictures.asked += 1;
                    let asked = pictures.asked;
                    pictures.offered.insert(key, Offer::Asking(asked));
                    pictures.offering.insert(child, picture);
                    pictures.named.insert(key);
                    pictures.wanted.push(Wanted {
                        instance,
                        surface,
                        placer,
                        image: picture.image,
                        asked,
                    });
                }
            }
        }
        match pictures.shown.get(&child).copied() {
            Some(shown) => {
                pictures.named.insert((placer, shown.image));
                shown
            }
            None => PreviewPicture {
                offered: None,
                ..picture
            },
        }
    })
}

/// The image the child `child` of `placer`'s app was last told it shows, offered already.
pub(super) fn shown(placer: u64, child: u64) -> Option<u64> {
    PICTURES.with_borrow(|pictures| {
        let shown = pictures.shown.get(&(placer, child))?;
        pictures
            .offered
            .contains_key(&(placer, shown.image))
            .then_some(shown.image)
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
    changed();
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
    changed();
}

/// What `settle` does once every view's children were told: the pictures to ask the host to
/// offer, and those no child names any more, now forgotten, to withdraw.
fn settled() -> (Vec<Wanted>, Vec<(u64, u64)>) {
    PICTURES.with_borrow_mut(|pictures| {
        if !std::mem::take(&mut pictures.told) {
            return (Vec::new(), Vec::new());
        }
        let named = std::mem::take(&mut pictures.named);
        let children = std::mem::take(&mut pictures.children);
        pictures.shown.retain(|child, _| children.contains(child));
        pictures
            .offering
            .retain(|child, _| children.contains(child));
        let gone: Vec<(u64, u64)> = pictures
            .offered
            .keys()
            .filter(|key| !named.contains(key))
            .copied()
            .collect();
        for key in &gone {
            pictures.offered.remove(key);
        }
        (std::mem::take(&mut pictures.wanted), gone)
    })
}

/// Once per root frame, after every tree it shows told its views' children, if any did: asks the host to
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
    for Wanted {
        instance,
        surface,
        placer,
        image,
        asked,
    } in wanted
    {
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
