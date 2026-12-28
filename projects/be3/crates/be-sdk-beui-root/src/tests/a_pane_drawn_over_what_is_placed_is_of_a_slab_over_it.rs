use super::*;
use beui::reactive::*;
use beui::styled::*;
use beui::{Direction, Effect, EffectPart, primitives};

/// A pane tells itself apart by its parameter.
fn pane(param: u8) -> Option<Effect> {
    Some(Effect {
        name: "ripples",
        part: EffectPart::Pane {
            params: [param].into(),
            reach: Sides::ZERO,
        },
    })
}

/// Two pages side by side on their plates, with a bar floating over the first.
#[test]
fn a_pane_drawn_over_what_is_placed_is_of_a_slab_over_it() {
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let mut surface = BeuiSurface::new(
        &root,
        4,
        (200, 100),
        1.0,
        || {},
        || {
            view! {
                <Root>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <ListItem grow=1.0>
                            <primitives::Frame effect={pane(1)}>
                                <primitives::Layers>
                                    <primitives::Frame @test_id={"first"} height=100.0 />
                                    <List spacing=Space::None>
                                        <primitives::Frame effect={pane(2)} height=20.0 />
                                    </List>
                                </primitives::Layers>
                            </primitives::Frame>
                        </ListItem>
                        <ListItem grow=1.0>
                            <primitives::Frame effect={pane(3)}>
                                <primitives::Frame @test_id={"second"} height=100.0 />
                            </primitives::Frame>
                        </ListItem>
                    </List>
                </Root>
            }
        },
    )
    .expect("the surface shows");
    surface.frame();
    assert_eq!(surface.slabs(|_| Vec::new()), []);
    surface.host_effect(Some("ripples"));
    surface.frame();
    let slabs = surface.slabs(|document| {
        let pages = ["first", "second"].iter();
        pages.filter_map(|page| document.find_test_id(page)).collect()
    });
    let params = |slab: EffectSlab| slab.panes.into_iter().map(|pane| pane.params[0]);
    let slabs: Vec<(usize, Vec<u8>)> = (slabs.into_iter())
        .map(|(under, slab)| (under, params(slab).collect()))
        .collect();
    assert_eq!(slabs, [(0, vec![1, 3]), (1, vec![2])]);
}
