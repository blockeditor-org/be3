use super::*;
use beui::dock::{
    DockBar, DockBodies, DockDeclaration, DockHostEvent, DockHostLink, DockHosted, DockMode,
    DockPane, DockRequest, DockState, DockTab, Docking, TabId,
};
use beui::dock_host::styled::DockHost;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static BUILT: Cell<usize> = const { Cell::new(0) };
}

/// A host the dock lends its bars to, which holds them while `holds` says so and places each
/// through the bodies the dock gave it.
struct Lender {
    holds: OwnedSignal<Option<DockHosted>>,
    declared: RefCell<Option<DockDeclaration>>,
    bodies: RefCell<Option<DockBodies>>,
}

impl DockHostLink for Lender {
    fn declare(&self, declaration: DockDeclaration) {
        *self.declared.borrow_mut() = Some(declaration);
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        let holds = self.holds.read_only();
        create_memo(move || holds.get())
    }

    fn request(&self, _: DockRequest) {}

    fn listen(&self, _: Callback<DockHostEvent>) {}

    fn place(&self, bodies: DockBodies) {
        *self.bodies.borrow_mut() = Some(bodies);
    }

    fn withdraw(&self) {}
}

#[component]
fn Tools() -> NodeId {
    BUILT.with(|built| built.set(built.get() + 1));
    view! {
        <Frame @test_id={"tools"} />
    }
}

/// A dock that lends its tab's tool bar to a host (`DockHost`'s `bars`, as an app's editor
/// lends its bars to its root) shows the bar itself until the host holds it, then the host
/// shows it, and the dock again once the host lets it go: one panel, built once, which the
/// bar's content measures throughout, wherever it shows.
#[test]
fn a_bar_its_dock_lends_a_host_is_built_once_wherever_it_shows() {
    let lender = Rc::new(Lender {
        holds: OwnedSignal::new(None),
        declared: RefCell::default(),
        bodies: RefCell::default(),
    });
    let link: Rc<dyn DockHostLink> = lender.clone();
    let document = build(move || {
        view! {
            <Root>
                <DockHost bars={Some(link.clone())}>
                    <Docking>
                        <DockPane id="main">
                            <DockTab id=1u64 title="Page">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockBar id=9u64 parent=1u64>
                            <Tools />
                        </DockBar>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    for _ in 0..3 {
        test.frame(Vec::new());
    }
    assert_eq!(BUILT.with(Cell::get), 1, "the dock builds its bar");
    assert!(
        test.document().find_test_id("tools").is_some(),
        "and shows it"
    );

    let bar = lender
        .declared
        .borrow()
        .as_ref()
        .and_then(|declared| declared.bars.first().map(|bar| bar.tab))
        .expect("the dock lends its bar");
    lender.holds.set(Some(DockHosted {
        state: DockState::new(Vec::<TabId>::new()),
        tabs: Vec::new(),
        focused: None,
        shown: None,
        visible: Vec::new(),
        fullscreen: None,
        mode: DockMode::Tiled,
        covers: Vec::new(),
        areas: Vec::new(),
        windows: Vec::new(),
        pointed: None,
        called: None,
        carried: None,
        unturned: Vec::new(),
    }));
    test.frame(Vec::new());
    let bodies = lender
        .bodies
        .borrow()
        .clone()
        .expect("the dock places its bars");
    let placed = beui::native::with_reactive_scope(&mut test.document_mut(), || {
        let placed = Scope::detached();
        placed.run(|| bodies.body.call(bar));
        placed
    });
    test.frame(Vec::new());
    assert_eq!(
        BUILT.with(Cell::get),
        1,
        "the host shows the panel the dock built, not one of its own"
    );

    placed.dispose();
    lender.holds.set(None);
    for _ in 0..2 {
        test.frame(Vec::new());
    }
    assert_eq!(BUILT.with(Cell::get), 1, "nor does the dock build it again");
    assert!(
        test.document().find_test_id("tools").is_some(),
        "which shows it again"
    );
}
