use super::*;
use crate::dock::{DockPane, DockSpec, DockSplit, DockTab, Docking, SIDE_PANEL_WIDTH, SplitSize};
use crate::dock_host::unstyled::DockApi;
use crate::styled::{Frame as PanelFrame, Scroll, Space};

/// The short form: a stage, a side pane, titles, and nothing else.
fn short(dock: NodeRef) -> Document {
    build_node(move || {
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <Docking>
                    <DockSplit>
                        <DockPane stage=true>
                            <DockTab>
                                <Frame @test_id="stage" />
                            </DockTab>
                        </DockPane>
                        <DockPane>
                            <DockTab title="Panel">
                                <Text>"Panel content"</Text>
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </Docking>
            </dock_host::styled::DockHost>
        }
    })
}

/// The long form spelling out what the short one leaves to the dock: the ids it derives, the side
/// panel's width, the locks, the bare stage and its focus, and the panel.
fn long(dock: NodeRef) -> Document {
    build_node(move || {
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <Docking focus="stage/">
                    <DockSplit id="0" size={SplitSize::Second(SIDE_PANEL_WIDTH)}>
                        <DockPane id="stage" locked=true bare=true>
                            <DockTab id="stage/">
                                <Frame @test_id="stage" />
                            </DockTab>
                        </DockPane>
                            <DockPane id="0.1" locked=true>
                                <DockTab id="0.1/Panel" title="Panel">
                                    <Scroll>
                                        <PanelFrame padding=Space::Lg>
                                            <Text>"Panel content"</Text>
                                        </PanelFrame>
                                    </Scroll>
                                </DockTab>
                            </DockPane>
                    </DockSplit>
                </Docking>
            </dock_host::styled::DockHost>
        }
    })
}

struct Built {
    harness: Harness,
    dock: NodeRef,
}

impl Built {
    fn new(build: fn(NodeRef) -> Document) -> Self {
        let dock = NodeRef::new();
        let mut harness = Harness::sized(build(dock), WIDE_VIEWPORT);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        Self { harness, dock }
    }

    fn spec(&self) -> DockSpec {
        self.harness
            .document()
            .api::<DockApi>(self.dock.get())
            .state()
            .spec()
    }
}

#[test]
fn a_dock_of_a_stage_a_side_pane_and_titles_builds_what_its_long_form_does() {
    let _root = crate::reactive::RootScope::new();
    let mut short = Built::new(short);
    let mut long = Built::new(long);

    assert_eq!(
        short.spec(),
        long.spec(),
        "the short form's dock is the long form's"
    );
    assert_eq!(
        short.harness.painting(),
        long.harness.painting(),
        "and paints the same, its panel's body the standard panel"
    );
}
