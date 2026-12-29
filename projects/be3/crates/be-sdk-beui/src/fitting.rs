use be_sdk::toolkit::Toolkit;
use beui::reactive::*;

use crate::Fit;

/// What an editor keeps fitted (`EditorExt::keep_fitted`).
#[derive(Clone, Copy)]
pub struct Fitting {
    pub(crate) toolkit: Toolkit,
    pub(crate) fit: Memo<Option<Fit>>,
}

impl Fitting {
    pub fn fit(&self) {
        self.toolkit.fit_now(self.fit.get_untracked());
    }
}
