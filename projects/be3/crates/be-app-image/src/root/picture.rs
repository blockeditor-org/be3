use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{Image, Thumbhash};
use be_sdk_beui::{BlockQuery, ContentProjection, Editor};
use be_type_image::{ImageContent, ImageHeader, ImageOp};

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Shown {
    pub(crate) image: Option<Image>,
    pub(crate) error: Option<String>,
}

fn digest(data: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

/// What the image shows, decoded from the block's payload, and the size it wants told to the
/// shell, which its placer fits it to.
pub(crate) fn watch(editor: Editor, block: ContentProjection<ImageContent>) -> Memo<Shown> {
    let shown = create_signal(Shown::default());
    let header = block.project(|image| image.header().clone());
    let payload = block.payload();
    let decoded: RefCell<Option<(u64, Shown)>> = RefCell::new(None);
    let editable = editor.editable();
    create_effect(move || {
        let header = header.get();
        if let Some(failure) = &header.failure {
            shown.set(Shown {
                image: None,
                error: Some(failure.clone()),
            });
            return;
        }
        let data = match payload.get() {
            Ok(data) => data,
            Err(Pending::Loading) => return,
            Err(Pending::Failed(error)) => {
                shown.set(Shown {
                    image: None,
                    error: Some(error),
                });
                return;
            }
        };
        let fingerprint = digest(&data);
        let mut decoded = decoded.borrow_mut();
        if let Some((held, cached)) = decoded.as_ref()
            && *held == fingerprint
        {
            shown.set(cached.clone());
            return;
        }
        let result = crate::decode::decode(&data);
        let (found, decoded_shown) = match result {
            Ok(found) => {
                let image = Image::from_rgba(found.width, found.height, found.pixels);
                let recorded = ImageHeader {
                    media_type: found.media_type,
                    width: found.width,
                    height: found.height,
                    failure: None,
                    thumbhash: Some(image.thumbhash().hash),
                    ..header.clone()
                };
                let shown = Shown {
                    image: Some(image),
                    error: None,
                };
                (recorded, shown)
            }
            Err(error) => (
                ImageHeader {
                    failure: Some(error.clone()),
                    thumbhash: None,
                    ..header.clone()
                },
                Shown {
                    image: None,
                    error: Some(error),
                },
            ),
        };
        *decoded = Some((fingerprint, decoded_shown.clone()));
        drop(decoded);
        shown.set(decoded_shown);
        if editable.get_untracked() && found != header {
            block.operate(ImageOp::SetHeader(found));
        }
    });
    // The size the image wants, whichever view shows it: a canvas card shows its preview and
    // takes its first size from this (`Editor::set_intrinsic_size`).
    create_effect(move || {
        let size = shown.with(|shown| shown.image.as_ref().map(Image::size));
        editor.set_intrinsic_size(size);
    });
    create_memo(move || shown.get())
}

pub(crate) fn thumbhash(editor: Editor) -> Memo<Option<Thumbhash>> {
    let info = editor.watch_blocks(BlockQuery::Block(editor.block_id()));
    create_memo(move || {
        info.get()
            .ok()?
            .into_iter()
            .next()
            .and_then(|info| info.thumbhash())
            .map(|thumbhash| Thumbhash {
                hash: thumbhash.hash,
                width: thumbhash.width,
                height: thumbhash.height,
            })
    })
}
