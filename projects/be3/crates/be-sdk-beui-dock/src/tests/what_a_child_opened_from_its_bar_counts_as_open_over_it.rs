use super::*;
use be_sdk_api::{DockAlign, DockBar, DockBarEdge, DockBarPlacement, DockEdge};
use beui::styled::OverlaysWithin;
use beui_host::native::with_reactive_scope;

/// Says of the child whose one bar this is that it is open, or not.
fn say_open(docks: &RefCell<ChildDocks>, open: bool) {
    let declaration = api::DockDeclaration {
        closed: Vec::new(),
        lifted: Vec::new(),
        focus: None,
        groups: Vec::new(),
        tabs: Vec::new(),
        dialogs: Vec::new(),
        bars: vec![DockBar {
            tab: DockTabPath::own(5),
            key: "tools".to_owned(),
            owner: None,
            placement: DockBarPlacement::Beside(DockBarEdge {
                edge: DockEdge::Bottom,
                align: DockAlign::Center,
            }),
            hidden: false,
            size: beui::vec2(160.0, 32.0),
            vertical: false,
            open,
            display: None,
            like: None,
        }],
    };
    let child = api::DockDeclaredChild {
        child: ChildId(1),
        declaration: Some(declaration),
    };
    docks.borrow_mut().hear(api::DockUpdate::Child(child));
}

#[component]
fn Room(docks: Rc<RefCell<ChildDocks>>, heard: Trigger) -> NodeId {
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
    let docks = Rc::<RefCell<ChildDocks>>::default();
    say_open(&docks, false);
    let heard = create_trigger();
    let within = OverlaysWithin::new();
    let held = Rc::clone(&docks);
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
        say_open(&docks, open);
        with_reactive_scope(&mut document, || heard.notify());
        within.any()
    };
    assert!(
        says_open(true),
        "the child's panel holds the bar's band out"
    );
    assert!(!says_open(false));
}
