use be_lib_stable_hash::{HashMap, HashSet};
use std::cell::RefCell;

use be_sdk_api::{EditorInstanceId, PreviewImage, ScreenId};

use super::backend::Picture;

struct Exported {
    image: PreviewImage,
    picture: Picture,
    screen: ScreenId,
}

#[derive(Default)]
struct Previews {
    next: u64,
    latest: HashMap<(String, EditorInstanceId), Exported>,
    offered: HashMap<String, HashSet<u64>>,
    withdrawn: HashMap<String, Vec<u64>>,
}

impl Drop for Exported {
    fn drop(&mut self) {
        super::backend::release(&self.picture);
    }
}

impl Previews {
    fn retire(&mut self, image: u64) {
        for (app, offered) in &mut self.offered {
            if offered.remove(&image) {
                self.withdrawn.entry(app.clone()).or_default().push(image);
            }
        }
    }
}

thread_local! {
    static PREVIEWS: RefCell<Previews> = RefCell::new(Previews::default());
}

pub(super) struct Painted {
    pub(super) instance: EditorInstanceId,
    pub(super) screen: ScreenId,
    pub(super) picture: Picture,
    pub(super) size: [u32; 2],
}

pub(super) fn exported(app: &str, painted: Vec<Painted>) {
    if painted.is_empty() {
        return;
    }
    PREVIEWS.with_borrow_mut(|previews| {
        for Painted {
            instance,
            screen,
            picture,
            size: [width, height],
        } in painted
        {
            previews.next += 1;
            let image = PreviewImage {
                image: previews.next,
                width,
                height,
            };
            let exported = Exported {
                image,
                picture,
                screen,
            };
            if let Some(old) = previews.latest.insert((app.to_owned(), instance), exported) {
                previews.retire(old.image.image);
            }
        }
    });
}

pub(super) fn keep(app: &str, shown: impl Fn(EditorInstanceId, ScreenId) -> bool) {
    PREVIEWS.with_borrow_mut(|previews| {
        let mut gone = Vec::new();
        previews.latest.retain(|(held, instance), exported| {
            let kept = held != app || shown(*instance, exported.screen);
            if !kept {
                gone.push(exported.image.image);
            }
            kept
        });
        for image in gone {
            previews.retire(image);
        }
    });
}

pub(super) fn offer(app: &str, image: u64) -> Option<Picture> {
    PREVIEWS.with_borrow_mut(|previews| {
        let picture = previews
            .latest
            .values()
            .find(|exported| exported.image.image == image)?
            .picture
            .clone();
        previews
            .offered
            .entry(app.to_owned())
            .or_default()
            .insert(image)
            .then_some(picture)
    })
}

pub(super) fn take_withdrawn(app: &str) -> Vec<u64> {
    PREVIEWS.with_borrow_mut(|previews| previews.withdrawn.remove(app).unwrap_or_default())
}

pub(super) fn forget(app: &str) {
    PREVIEWS.with_borrow_mut(|previews| {
        previews.offered.remove(app);
        previews.withdrawn.remove(app);
        let gone: Vec<u64> = previews
            .latest
            .iter()
            .filter(|((held, _), _)| held == app)
            .map(|(_, exported)| exported.image.image)
            .collect();
        previews.latest.retain(|(held, _), _| held != app);
        for image in gone {
            previews.retire(image);
        }
    });
}

