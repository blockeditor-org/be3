use be_lib_stable_hash::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::cell::RefCell;
use std::path::PathBuf;

use be_sdk_api::{FontFace, FontRole, Fonts};

/// The fonts be-host bundles, which it tells every app once it runs, and hands its root
/// (`be3:root`'s `host.fonts`).
pub fn bundled() -> Fonts {
    let sources = beui_font_skrifa::FontSources::bundled();
    let faces = [
        (FontRole::Text, &sources.proportional),
        (FontRole::Monospace, &sources.monospace),
        (FontRole::Fallback, &sources.fallback),
        (FontRole::Icons, &sources.icons),
    ]
    .into_iter()
    .flat_map(|(role, fonts)| {
        fonts.iter().map(move |font| FontFace {
            role,
            index: font.index,
            data: font.bytes.to_vec(),
        })
    })
    .collect();
    Fonts {
        replace: true,
        faces,
    }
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

/// What a root's `host.fallbacks` answers (`be3:root`): the system's faces for `missing`, as
/// `Fonts` encoded, or none. The root asks for each app on its own, which keeps what it asked.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn root_fallbacks(missing: &[char]) -> Option<Vec<u8>> {
    faces(missing, &mut Vec::new()).map(|fonts| be_sdk_api::ops::encode(&fonts))
}

/// A face from the system's fonts for each of `missing` none of `sent` draws, each added to
/// `sent` as it is read.
fn faces(missing: &[char], sent: &mut Vec<(PathBuf, u32)>) -> Option<Fonts> {
    let mut faces = Vec::new();
    for character in missing {
        let candidates = candidates(*character);
        if candidates.iter().any(|candidate| sent.contains(candidate)) {
            continue;
        }
        let Some((path, index)) = candidates.into_iter().next() else {
            continue;
        };
        let Some(data) = read(&path) else {
            continue;
        };
        sent.push((path, index));
        faces.push(FontFace {
            role: FontRole::Fallback,
            index,
            data,
        });
    }
    (!faces.is_empty()).then_some(Fonts {
        replace: false,
        faces,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn candidates(character: char) -> Vec<(PathBuf, u32)> {
    thread_local! {
        static SYSTEM: RefCell<Option<beui_font_skrifa::system::SystemFonts>> = const { RefCell::new(None) };
    }
    SYSTEM.with(|system| {
        system
            .borrow_mut()
            .get_or_insert_with(beui_font_skrifa::system::SystemFonts::new)
            .candidates(character)
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn read(path: &std::path::Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

/// The web has no system fonts to fall back on.
#[cfg(target_arch = "wasm32")]
fn candidates(_character: char) -> Vec<(PathBuf, u32)> {
    Vec::new()
}

/// The web's page reads no files (decisions/the_web_page_never_waits.md), and has no candidates to.
#[cfg(target_arch = "wasm32")]
fn read(_path: &std::path::Path) -> Option<Vec<u8>> {
    None
}
