use be_lib_stable_hash::HashSet;
use std::path::PathBuf;

use be_sdk_api::Fonts;

/// The fonts the host bundles, which it tells every app once it runs.
pub(super) fn bundled() -> Fonts {
    beui_font_skrifa::FontSources::bundled().to_fonts()
}

pub(super) struct Fallbacks {
    sent: Vec<(PathBuf, u32)>,
    asked: HashSet<char>,
}

impl Fallbacks {
    pub(super) fn new() -> Self {
        Self {
            sent: Vec::new(),
            asked: HashSet::default(),
        }
    }

    pub(super) fn answer(&mut self, missing: &[char]) -> Option<Fonts> {
        let missing: Vec<char> = missing
            .iter()
            .copied()
            .filter(|character| self.asked.insert(*character))
            .collect();
        faces(&missing, &mut self.sent)
    }
}

/// A face from the system's fonts for each of `missing` none of `sent` draws, each added to
/// `sent` as it is read (`beui_font_skrifa::system::fallback_fonts`).
#[cfg(not(target_arch = "wasm32"))]
fn faces(missing: &[char], sent: &mut Vec<(PathBuf, u32)>) -> Option<Fonts> {
    beui_font_skrifa::system::fallback_fonts(missing, sent)
}

/// The web has no system fonts to fall back on.
#[cfg(target_arch = "wasm32")]
fn faces(_missing: &[char], _sent: &mut Vec<(PathBuf, u32)>) -> Option<Fonts> {
    None
}
