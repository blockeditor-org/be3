use std::sync::Mutex;

use be_wasm_host_types::Notice;

use super::*;
use crate::{TOAST_LAYER, TOAST_SURFACE};

/// The character the notice ends in, which no font the tests' host gives its root draws.
const MISSING: char = '\u{1F331}';

/// When the toast has slid in and rests, in nanoseconds.
const SETTLED: u64 = 1_000_000_000;

/// The characters the host was asked faces for (`host.fallbacks`), each call's in order.
static ASKED: Mutex<Vec<Vec<char>>> = Mutex::new(Vec::new());

/// A host whose system fonts hold Noto Emoji, which draws the missing character.
fn fallbacks(characters: &[char]) -> Option<Vec<u8>> {
    ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(characters.to_vec());
    Some(be_wasm_ops::encode(&be_sdk_api::Fonts {
        replace: false,
        faces: vec![be_sdk_api::FontFace {
            role: be_sdk_api::FontRole::Fallback,
            index: 0,
            data: beui_fonts::NOTO_EMOJI_REGULAR.to_vec(),
        }],
    }))
}

/// A glyph as it is painted: its rect and its texture.
type Glyph = ([f32; 4], beui_paint_format::TextureKey);

/// Has `root` show a notice ending in `MISSING`, and answers the glyphs it paints once the toast
/// rests.
fn shown_in(mut root: Root) -> Vec<Glyph> {
    let mut time = 1;
    step(&mut root, time);
    root.show_notices(vec![Notice {
        id: 1,
        message: format!("Planted {MISSING}"),
        failure: true,
        report: None,
        link: None,
    }]);
    let _ = until(
        &mut root,
        &mut time,
        Vec::new(),
        "the notice shows",
        |done| layer_of(done, TOAST_LAYER).is_some(),
    );
    time = SETTLED;
    glyphs(&painting_of(&mut root, &mut time, TOAST_SURFACE))
}

#[test]
fn a_roots_document_draws_a_character_its_fonts_lack_in_a_face_its_host_answers() {
    // A host with no face for it, as on the web: the character is drawn as the text face's
    // stand-in for a character it lacks.
    let missing = shown_in(embedding());
    let found = shown_in(embedding().with_fallbacks(fallbacks));
    assert_eq!(
        *ASKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![vec![MISSING]],
        "the root asks its host once for the one character its fonts lack"
    );
    assert_eq!(found.len(), missing.len(), "the same line is painted");
    assert_ne!(
        found, missing,
        "the character its fonts lacked is drawn in the host's face, not as the stand-in"
    );
}

/// The glyphs `painting` shows, each its rect and texture.
fn glyphs(painting: &beui_paint_format::Painting) -> Vec<Glyph> {
    fn all(primitives: &[beui_paint_format::Primitive], into: &mut Vec<Glyph>) {
        for primitive in primitives {
            match &primitive.content {
                beui_paint_format::Content::Glyph(glyph) => into.push((glyph.rect, glyph.texture)),
                beui_paint_format::Content::Group(group) => all(&group.primitives, into),
                _ => {}
            }
        }
    }
    let mut glyphs = Vec::new();
    all(&painting.frame.primitives, &mut glyphs);
    glyphs
}
