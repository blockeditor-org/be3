use super::*;
use be_sdk_api::{
    DockAlign, DockBar, DockBarEdge, DockBarPlacement, DockEdge, DockHold, DockRequest,
};
use beui::styled::OverlaysWithin;
use beui_host::native::with_reactive_scope;
use std::cell::Cell;
use std::rc::Rc;

/// A child whose one bar says it is open, or not.
struct Barred(Cell<bool>);

impl HostsChildren for Barred {
    fn declared(&self, _child: ChildId) -> Option<Rc<api::DockDeclaration>> {
        Some(Rc::new(api::DockDeclaration {
            closed: Vec::new(),
            focus: None,
            groups: Vec::new(),
            tabs: Vec::new(),
            dialogs: Vec::new(),
            bars: vec![DockBar {
                tab: DockTabPath::own(5),
                key: "tools".to_owned(),
                kind: "tools".to_owned(),
                owner: None,
                placement: DockBarPlacement::Beside(DockBarEdge {
                    edge: DockEdge::Bottom,
                    align: DockAlign::Center,
                }),
                size: beui::vec2(160.0, 32.0),
                vertical: false,
                open: self.0.get(),
                pane: None,
                display: None,
            }],
        }))
    }

    fn trees(&self, _child: ChildId) -> Vec<ChildTree> {
        Vec::new()
    }

    fn take_edited(&self, _child: ChildId) -> bool {
        false
    }

    fn change(
        &self,
        _tree: u64,
        _put: Vec<DockTreeNode>,
        _gone: Vec<DockNodeId>,
    ) -> Result<(), DockRefusal> {
        Ok(())
    }

    fn take_requests(&self, _child: ChildId) -> Vec<DockRequest> {
        Vec::new()
    }

    fn host(&self, _child: ChildId, _hold: DockHold) {}

    fn tell(&self, _child: ChildId, _event: api::DockTabEvent) {}
}

#[component]
fn Room(docks: Rc<dyn HostsChildren>, heard: Trigger) -> NodeId {
    let shown = (ChildId(1), DockTabPath::own(5));
    let body = RenderFn::new(move |()| {
        view! {
            <beui::styled::Frame />
        }
    })
    .call(());
    view! {
        <DockBarRoom docks heard shown body />
    }
}

#[test]
fn what_a_child_opened_from_its_bar_counts_as_open_over_it() {
    let _root = RootScope::new();
    let docks = Rc::new(Barred(Cell::new(false)));
    let heard = create_trigger();
    let within = OverlaysWithin::new();
    let held: Rc<dyn HostsChildren> = docks.clone();
    let mut document = beui_host::native::build(move || {
        provide_context(within);
        view! {
            <beui::styled::Root>
                <Room docks={held} heard />
            </beui::styled::Root>
        }
    });
    assert!(!within.any());
    let mut says_open = |open: bool| {
        docks.0.set(open);
        with_reactive_scope(&mut document, || heard.notify());
        within.any()
    };
    assert!(
        says_open(true),
        "the child's panel holds the bar's band out"
    );
    assert!(!says_open(false));
}
