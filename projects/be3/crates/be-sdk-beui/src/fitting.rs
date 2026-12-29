use be_sdk::surface::Surface;
use beui::reactive::*;

use crate::Fit;

/// What an editor keeps fitted (`EditorExt::keep_fitted`).
#[derive(Clone, Copy)]
pub struct Fitting {
    pub(crate) surface: Surface,
    pub(crate) fit: Memo<Option<Fit>>,
}

impl Fitting {
    pub fn fit(&self) {
        self.surface.fit_now(self.fit.get_untracked());
    }
}
