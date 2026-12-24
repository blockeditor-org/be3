use super::*;
use be_sdk_root::{Embedding, set_describing};
use beui::reactive::*;
use beui::styled::*;

/// The root takes what its surface's frames said of its tree once in a while: each is heard in
/// turn, so a node one frame lists and the next does not leaves nothing behind.
#[test]
fn what_came_and_went_between_two_takings_of_its_tree_is_in_no_tree() {
    let _scope = RootScope::new();
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let shown = create_signal(false);
    let mut surface = BeuiSurface::new(
        &root,
        4,
        (100, 100),
        1.0,
        || {},
        move || {
            view! {
                <Root clear_color=ColorRole::Background>
                    <List spacing=Space::None>
                        <Show value=shown>
                            <Text>"Here for a frame"</Text>
                        </Show>
                    </List>
                </Root>
            }
        },
    )
    .expect("the surface shows");
    set_describing(true);
    surface.set_describing(true);
    let mut embedding = Embedding::new(be_lib_layers::LayerId(1));
    surface.frame();
    embedding.own_described(surface.take_descriptions());
    for show in [true, false] {
        surface.enter(|| shown.set(show));
        surface.frame();
    }
    let taken = surface.take_descriptions();
    assert_eq!(taken[0].updates.len(), 2, "one for each frame");
    embedding.own_described(taken);
    set_describing(false);
}
