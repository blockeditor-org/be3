use super::*;
use be_lib_glass_look::{GlassLook, NAME};
use be_lib_ui_types::Modifiers;
use be_lib_ui_types::input::{BackEdge, BackGesture, Input};
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
use beui::dock_host::styled::DockHost;
use beui::reactive::*;
use beui::styled::*;

/// In one slab the glass of the page, which goes on past the edge that shows, would be one with the
/// bar's pieces near it.
#[test]
fn a_phones_bar_is_no_slab_with_the_edge_of_the_page_it_is_over() {
    let _scope = RootScope::new();
    let open = create_signal(false);
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let mut surface = BeuiSurface::new(
        &root,
        4,
        (390, 844),
        1.0,
        || {},
        move || {
            let layout = DockingLayout::<u64>::new();
            view! {
                <Root>
                    <DockHost>
                        <Docking layout focus=1u64>
                            <DockPane id="pages">
                                <DockTab id=1u64 title="Beneath">
                                    <Frame />
                                </DockTab>
                                <Show value={open}>
                                    <DockTab id=2u64 title="Page" on_close={|| {}}>
                                        <Frame />
                                    </DockTab>
                                </Show>
                            </DockPane>
                        </Docking>
                    </DockHost>
                </Root>
            }
        },
    )
    .expect("the surface shows");
    surface.host_effect(Some(NAME));
    surface.frame();
    open.set(true);
    for second in 1..=5 {
        root.set_clock(Duration::from_secs(second), Duration::ZERO, 0);
        surface.frame();
    }
    let mut held = |gesture| {
        surface.input(&[Delivery {
            target: LayerId(4),
            surface: Surface::Root(4),
            input: Input::Back(gesture),
            time: Some(5_000_000_000),
            modifiers: Modifiers::NONE,
            over: None,
        }]);
        surface.frame();
        surface.slabs(|_| Vec::new())
    };
    held(BackGesture::Started {
        edge: BackEdge::Left,
    });
    for progress in [0.01, 0.05, 0.1, 0.3, 0.9] {
        let slabs = held(BackGesture::Progressed(progress));
        let edges: Vec<Vec<bool>> = slabs
            .iter()
            .map(|(_, slab)| {
                let looks = slab.panes.iter().map(|pane| GlassLook::of(&pane.params));
                looks
                    .map(|look| look.expect("it is glass").only.is_some())
                    .collect()
            })
            .collect();
        let [page, bar] = &edges[..] else {
            panic!("the page and the bar over it, at {progress}: {slabs:?}");
        };
        assert_eq!(page, &[true], "at {progress}");
        assert!(!bar.contains(&true), "at {progress}: {slabs:?}");
    }
}
