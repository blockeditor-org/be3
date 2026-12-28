use super::*;
use be_lib_glass_look::NAME;
use beui::Direction;
use beui::reactive::*;
use beui::styled::*;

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
                            <Pane material=Material::Plate>
                                <Layers>
                                    <Frame @test_id={"first"} height=Size::Xl3 />
                                    <List spacing=Space::None>
                                        <Pane material=Material::Chrome height=Size::Sm />
                                    </List>
                                </Layers>
                            </Pane>
                        </ListItem>
                        <ListItem grow=1.0>
                            <Pane material=Material::Plate>
                                <Frame @test_id={"second"} height=Size::Xl3 />
                            </Pane>
                        </ListItem>
                    </List>
                </Root>
            }
        },
    )
    .expect("the surface shows");
    surface.frame();
    assert_eq!(surface.slabs(|_| Vec::new()), []);
    surface.host_effect(Some(NAME));
    surface.frame();
    let slabs = surface.slabs(|document| {
        let pages = ["first", "second"].iter();
        pages
            .filter_map(|page| document.find_test_id(page))
            .collect()
    });
    let heights = |slab: EffectSlab| slab.panes.into_iter().map(|pane| pane.rect.height());
    let slabs: Vec<(usize, Vec<f32>)> = (slabs.into_iter())
        .map(|(under, slab)| (under, heights(slab).collect()))
        .collect();
    assert_eq!(slabs, [(0, vec![100.0, 100.0]), (1, vec![20.0])]);
}
