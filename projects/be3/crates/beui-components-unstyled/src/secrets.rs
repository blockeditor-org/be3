//! Text that opens or signs in to something: what is copied of it is marked so (`Clip::secret`).

use be_lib_window_system::clip::Clip;
use beui_view::reactive::{provide_context, use_context};

#[derive(Clone, Copy)]
struct Secret;

/// What is copied of the texts and fields below is a secret, which no clipboard history keeps.
pub fn provide_secret_text() {
    provide_context(Secret);
}

/// How a text copies, whoever asks: marked as a secret where it is one, asked as the text is built.
#[derive(Clone, Copy, Default)]
pub(crate) struct Copies {
    secret: bool,
}

impl Copies {
    pub(crate) fn here() -> Self {
        Self {
            secret: use_context::<Secret>().is_some(),
        }
    }

    pub(crate) fn copy(self, clip: Clip) {
        crate::text_menu::copied();
        beui_view::reactive::copy(match self.secret {
            true => clip.secret(),
            false => clip,
        });
    }
}
