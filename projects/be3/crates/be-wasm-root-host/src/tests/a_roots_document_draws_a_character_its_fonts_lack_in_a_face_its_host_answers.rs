use std::sync::Mutex;

use be_sdk_root_testing::{LATER, LATER_MISSING, TEXT_SURFACE};

use super::*;

/// The characters the host was asked faces for (`host.fallbacks`), each call's in order.
static ASKED: Mutex<Vec<Vec<char>>> = Mutex::new(Vec::new());

/// A host whose system fonts hold Noto Emoji, which draws the test root's missing character.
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

fn frame(root: &mut Root, time: u64) {
    root.frame(
        FrameRequest {
            time,
            wall_clock: 0,
            utc_offset: 0,
            preferences: Default::default(),
            windows: vec![be_wasm_root_api::ShownWindow {
                window: None,
                size: window(),
            }],
            reports: Vec::new(),
            describe: false,
            held: None,
            presents_late: false,
            clock_stopped: false,
            host_popups: Vec::new(),
            displays: Vec::new(),
        },
        Instant::now() + PATIENT,
    )
    .expect("the root draws");
}

#[test]
fn a_roots_document_draws_a_character_its_fonts_lack_in_a_face_its_host_answers() {
    let later = u64::try_from(LATER.as_nanos()).expect("in range") + 1;
    // A host with no face for it, as on the web: the character is drawn as the text face's
    // stand-in for a character it lacks.
    let mut without = embedding();
    frame(&mut without, 1);
    frame(&mut without, later);
    frame(&mut without, later);
    let missing = last_glyph(&text_painting(&mut without, later));

    let mut root = embedding_unpaced()
        .with_fallbacks(fallbacks)
        .paced(rounds());
    frame(&mut root, 1);
    frame(&mut root, later);
    assert_eq!(
        *ASKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![vec![LATER_MISSING]],
        "the root asks its host once for the one character its fonts lack"
    );
    let drawn = root
        .own_surface(TEXT_SURFACE)
        .expect("the root drew its own surface")
        .generation;

    // The face the host answered wakes the document, which draws again at the same time.
    frame(&mut root, later);
    let redrawn = root
        .own_surface(TEXT_SURFACE)
        .expect("the root drew its own surface")
        .generation;
    assert_ne!(
        redrawn, drawn,
        "the face the host answered draws the strip again"
    );
    let found = last_glyph(&text_painting(&mut root, later));
    assert_ne!(
        found, missing,
        "the character its fonts lacked is drawn in the host's face, not as the stand-in"
    );
}

/// The last glyph of the line `painting` shows, the one furthest right: its rect and texture.
fn last_glyph(painting: &beui_paint_format::Painting) -> ([f32; 4], beui_paint_format::TextureKey) {
    fn all(
        primitives: &[beui_paint_format::Primitive],
        into: &mut Vec<([f32; 4], beui_paint_format::TextureKey)>,
    ) {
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
        .into_iter()
        .max_by(|(a, _), (b, _)| a[2].total_cmp(&b[2]))
        .expect("the line paints glyphs")
}
