use super::*;
use beui::reactive::*;
use beui::styled::*;

use be_lib_layers::{LayerList, WindowLayers};
use be_sdk_root::Embedding;

const LAYER: LayerId = LayerId(4);

/// A dialog with a field that takes the keyboard, on the root's surface 4.
fn dialog(root: &BeuiRoot) -> BeuiSurface {
    BeuiSurface::new(
        root,
        OwnSurface::new(4, (200, 100)),
        1.0,
        || {},
        || {
            view! {
                <Root clear_color=ColorRole::Background>
                    <TextInput label="Server address" focused=true />
                </Root>
            }
        },
    )
    .expect("the dialog shows")
}

#[test]
fn a_dialog_made_in_place_of_another_has_its_field_edit_with_the_keyboard() {
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let mut embedding = Embedding::new(LayerId(0));
    let mut edits = |dialog: &mut BeuiSurface| {
        let told = embedding.own_surfaces(vec![(dialog.id(), dialog.serial())]);
        dialog.input(&told);
        let mut layer = dialog.layer(LAYER, Pos2::ZERO);
        layer.input.captures = true;
        layer.input.focuses = true;
        let drawn = embedding.drew(LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers: vec![layer.clone()],
            }],
        });
        dialog.input(&drawn.own);
        dialog.frame().expect("the dialog draws");
        dialog.ime(&layer).is_some()
    };
    let mut first = dialog(&root);
    assert!(edits(&mut first));
    assert!(edits(&mut first), "nothing changed");
    drop(first);

    // Within one step, so on the layer the keyboard stays on.
    let mut second = dialog(&root);
    assert!(edits(&mut second));
}
