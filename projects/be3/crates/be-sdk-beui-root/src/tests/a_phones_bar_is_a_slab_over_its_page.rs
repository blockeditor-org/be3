use super::*;
use be_lib_glass_look::NAME;
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
use beui::dock_host::styled::DockHost;
use beui::reactive::*;
use beui::styled::*;

/// What the bar shows through it is the page, so its slab lies over that.
#[test]
fn a_phones_bar_is_a_slab_over_its_page() {
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let mut surface = BeuiSurface::new(
        &root,
        4,
        (390, 844),
        1.0,
        || {},
        || {
            let layout = DockingLayout::<u64>::new();
            view! {
                <Root>
                    <DockHost>
                        <Docking layout focus=1u64>
                            <DockPane id="page">
                                <DockTab id=1u64 title="Page">
                                    <Frame @test_id="page" fill_insets=true>
                                        <Frame height=Size::Popover />
                                    </Frame>
                                </DockTab>
                            </DockPane>
                        </Docking>
                    </DockHost>
                </Root>
            }
        },
    )
    .expect("the surface shows");
    surface.host_effect(Some(NAME));
    for _ in 0..3 {
        surface.frame();
    }
    let [bar, page] = ["dock.stack", "page"].map(|id| {
        surface.read(|document| {
            let node = document.find_test_id(id).expect("it shows");
            document.node_rect(node).expect("it is laid out")
        })
    });
    assert!(
        page.contains_rect(bar),
        "the page {page:?} runs on under {bar:?}"
    );
    let slabs = surface.slabs(|document| document.find_test_id("page").into_iter().collect());
    let [(under, over)] = &slabs[..] else {
        panic!("one slab for the bar: {slabs:?}");
    };
    let rects: Vec<Rect> = over.panes.iter().map(|pane| pane.rect).collect();
    assert_eq!((*under, rects), (1, vec![bar]));
}
