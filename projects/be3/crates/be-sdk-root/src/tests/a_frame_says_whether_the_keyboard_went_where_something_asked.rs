use super::*;

const EDITOR: LayerId = LayerId(1);
const OTHER: LayerId = LayerId(2);
const DIALOG: LayerId = LayerId(3);

/// Whether the keyboard moved as `layers` were drawn, bottom first, the dialog capturing presses.
fn moved(embedding: &mut Embedding, layers: &[LayerId]) -> bool {
    let layers = layers
        .iter()
        .map(|id| Layer {
            id: *id,
            surface: Surface::Root(id.0 as u32),
            input: LayerInput {
                captures: *id == DIALOG,
                ..LayerInput::default()
            },
            ..shown_at((0.0, 0.0), 1.0)
        })
        .collect();
    let drawn = embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    });
    drawn.moved
}

/// A dialog that opens takes the keyboard and gives it back as it goes, which nobody asked for; a
/// layer the keyboard was moved to beneath it, or one that asks for it as it opens, has it because
/// something asked, which the root tells whoever placed it.
#[test]
fn a_frame_says_whether_the_keyboard_went_where_something_asked() {
    let mut embedding = Embedding::new(LayerId(0));
    assert!(!moved(&mut embedding, &[EDITOR, OTHER]));
    let _ = embedding.focus(None, Some(EDITOR));
    assert!(!moved(&mut embedding, &[EDITOR, OTHER, DIALOG]));
    assert!(!moved(&mut embedding, &[EDITOR, OTHER]), "given back");

    assert!(!moved(&mut embedding, &[EDITOR, OTHER, DIALOG]));
    let _ = embedding.focus(None, Some(OTHER));
    assert!(!moved(&mut embedding, &[EDITOR, OTHER, DIALOG]));
    assert!(moved(&mut embedding, &[EDITOR, OTHER]), "moved beneath it");
    let focused = embedding.focused(None).map(|layer| layer.id);
    assert_eq!(focused, Some(OTHER));
    assert!(!moved(&mut embedding, &[EDITOR, OTHER]), "once");

    let _ = embedding.key_windows(vec![EDITOR]);
    assert!(moved(&mut embedding, &[EDITOR, OTHER]), "it asked for it");

    assert!(!moved(&mut embedding, &[EDITOR, OTHER, DIALOG]));
    let _ = embedding.key_windows(Vec::new());
    assert!(
        !moved(&mut embedding, &[EDITOR, OTHER]),
        "given back to what had it before, once the dialog went"
    );
}
