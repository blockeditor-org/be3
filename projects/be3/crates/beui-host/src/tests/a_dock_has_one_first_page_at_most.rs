use super::*;

#[test]
#[should_panic(expected = "are both the first page of a tab")]
fn a_dock_has_one_first_page_at_most() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let first = || dock::DockId::of(&PLACES);
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()}>
                    <DockSplit id="split">
                        <DockPane id="one" first_page_of={first()}>
                            <DockTab id=HOME title="One">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="two" first_page_of={first()}>
                            <DockTab id=DOCUMENT title="Two">
                                <Frame />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    Harness::sized(document, WIDE).settle();
}
