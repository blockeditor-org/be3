use super::*;
use crate::dock::{DockLiftedTab, DockPane, DockSplit, DockTab, DockingLayout, SplitSize};
use beui::input::BackGesture;
use crate::drag::{DragPoint, Driver};
use crate::native::with_reactive_scope;
use beui::unstyled::drag_board;

const HOME: u64 = 1;
const PLACES: u64 = 2;
const DOCUMENT: u64 = 3;
const FOLDER: u64 = 4;
const WIDE: Vec2 = Vec2::new(1100.0, 600.0);
const MEDIUM: Vec2 = Vec2::new(820.0, 600.0);
const NARROW: Vec2 = Vec2::new(400.0, 600.0);
const BUTTON: &str = "dock.main.beside";

struct Beside {
    harness: Harness,
    layout: DockingLayout<u64>,
    host: dock_host::styled::DockHostLayout,
    lifted: Signal<Vec<u64>>,
    folders: Signal<Vec<u64>>,
    built: Signal<Vec<u64>>,
    _root: crate::reactive::RootScope,
}

fn first_page_or_panel(id: u64, built: Signal<Vec<u64>>) -> NodeId {
    built.update(|built| built.push(id));
    view! {
        <List spacing=0.0 @test_id={format!("page.{id}")}>
            <TextInput @test_id={format!("field.{id}")} value={create_signal(String::new())} label="Field" />
            <ListItem grow=1.0>
                <Scroll>
                    <Frame height=2000.0 @test_id={format!("rows.{id}")} />
                </Scroll>
            </ListItem>
        </List>
    }
}

fn beside(size: Vec2) -> Beside {
    let root = crate::reactive::RootScope::new();
    let folders = create_signal(Vec::<u64>::new());
    let built = create_signal(Vec::<u64>::new());
    let lifted = create_signal(Vec::<u64>::new());
    let host = dock_host::styled::DockHostLayout::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost layout=host>
                <dock::Docking layout>
                    <ForEach value={lifted}>|id: u64|
                        <DockLiftedTab id lifted={id} title="Lifted" on_open={move || folders.set(vec![id])} />
                    </ForEach>
                    <DockSplit id="split" size={SplitSize::First(260.0)}>
                        <DockPane id="home" locked=true first_page_of={dock::DockId::of(&PLACES)}>
                            <DockTab id=HOME title="Files">{first_page_or_panel(HOME, built)}</DockTab>
                        </DockPane>
                        <DockPane id="main" locked=true>
                            <DockTab id=PLACES title="My files">{first_page_or_panel(PLACES, built)}</DockTab>
                            <DockTab id=DOCUMENT title="Text">{first_page_or_panel(DOCUMENT, built)}</DockTab>
                            <ForEach value={folders}>|id: u64|
                                <DockTab
                                    id
                                    title="Plans"
                                    opens_in={Some(dock::DockOpensIn::Over(dock::DockId::of(&PLACES)))}
                                    on_close={move || folders.update(|open| open.retain(|other| *other != id))}
                                >
                                    {first_page_or_panel(id, built)}
                                </DockTab>
                            </ForEach>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, size);
    harness.settle();
    Beside {
        harness,
        layout,
        host,
        lifted,
        folders,
        built,
        _root: root,
    }
}

impl Beside {
    fn sized(&mut self, size: Vec2) {
        self.harness.resize(size);
        self.harness.settle();
    }

    fn shows(&mut self, tab: u64) {
        self.layout.show(&tab);
        self.harness.settle();
    }

    fn press(&mut self, id: &str) {
        let at = self.harness.center(self.harness.find(id));
        self.harness.click(at);
        self.harness.settle();
    }

    /// The pages drawn, from the left, and how far that is.
    fn pages(&self) -> Vec<(u64, f32)> {
        let document = self.harness.document();
        let place = |id: u64| {
            let node = document.find_test_id(&format!("page.{id}"))?;
            Some((id, document.node_rect(node)?.left().round()))
        };
        (HOME..=FOLDER).filter_map(place).collect()
    }

    fn rows(&self, id: u64) -> f32 {
        let rows = self.harness.find(&format!("rows.{id}"));
        self.harness.rect(rows).top()
    }

    fn typed(&self) -> bool {
        let nodes = self.harness.accessible();
        nodes.iter().any(|node| node.value() == Some("typed"))
    }

    fn has_focus(&self, id: u64) -> bool {
        let document = self.harness.document();
        let page = document.find_test_id(&format!("page.{id}"));
        page.is_some_and(|page| document.focus_ancestry().contains(&page))
    }

    fn has_button(&self) -> bool {
        self.harness.document().find_test_id(BUTTON).is_some()
    }

    fn goes_into_a_folder(&mut self) {
        self.folders.set(vec![FOLDER]);
        self.harness.settle();
    }

    fn ids(&self) -> Vec<u64> {
        self.pages().into_iter().map(|(id, _)| id).collect()
    }
}

/// Beside them on a wide dock, over them when asked on a narrower one, and one at a time on a phone, the
/// pages stay those they were, where they were scrolled to and with what was typed.
#[test]
fn a_first_page_stands_beside_the_panes_or_over_them_or_beneath_its_tab_by_the_docks_width() {
    let mut dock = beside(WIDE);
    dock.shows(DOCUMENT);
    dock.press("field.1");
    dock.harness.type_text("typed");
    dock.shows(HOME);
    dock.goes_into_a_folder();
    assert_eq!(dock.ids(), [HOME, FOLDER]);
    assert_eq!(dock.pages()[0].1, 0.0);
    assert!(!dock.has_button(), "it stands beside the panes");

    let (home, folder) = (dock.harness.find("rows.1"), dock.harness.find("rows.4"));
    let tops = [dock.rows(HOME), dock.rows(FOLDER)];
    for rows in [home, folder] {
        let at = dock.harness.rect(rows).left_top() + vec2(40.0, 40.0);
        dock.harness.scroll_at(at, vec2(0.0, -120.0), Modifiers::NONE);
        dock.harness.settle();
    }
    let scrolled = [dock.rows(HOME), dock.rows(FOLDER)];
    assert!(scrolled[0] < tops[0] && scrolled[1] < tops[1]);
    let built = dock.built.get_untracked();

    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [FOLDER]);
    assert!(dock.has_button());
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [FOLDER]);
    dock.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    dock.harness.settle();
    assert_eq!(dock.ids(), [HOME], "a folder opened from it goes back there");
    assert_eq!(dock.folders.get_untracked(), Vec::<u64>::new());

    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [PLACES], "its tab has the page of its own again");
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [HOME], "which is the first page here");
    dock.sized(WIDE);
    assert_eq!(dock.ids(), [HOME, PLACES]);
    assert_eq!(dock.rows(HOME), scrolled[0]);
    assert!(dock.typed());
    let mut were = built;
    were.extend(dock.built.get_untracked().iter().filter(|id| **id == PLACES));
    were.sort();
    were.dedup();
    let mut now = dock.built.get_untracked();
    now.sort();
    assert_eq!(now, were, "each page is built once");
}

#[test]
fn a_page_laid_over_the_panes_closes_as_something_opens_or_it_is_left() {
    let mut dock = beside(MEDIUM);
    dock.shows(DOCUMENT);
    dock.press("field.3");
    assert_eq!(dock.ids(), [DOCUMENT]);

    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    assert_eq!(dock.pages(), [(HOME, 0.0), (DOCUMENT, dock.pages()[1].1)]);
    assert!(dock.has_focus(HOME));
    dock.harness.key(Key::Escape, Modifiers::NONE);
    dock.harness.settle();
    assert_eq!(dock.ids(), [DOCUMENT]);
    assert!(dock.has_focus(DOCUMENT), "it gives the keyboard back");

    dock.press(BUTTON);
    dock.harness.click(pos2(700.0, 400.0));
    dock.harness.settle();
    assert_eq!(dock.ids(), [DOCUMENT]);

    dock.press(BUTTON);
    dock.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    dock.harness.settle();
    assert_eq!(dock.ids(), [DOCUMENT]);

    dock.press(BUTTON);
    dock.goes_into_a_folder();
    assert_eq!(dock.ids(), [FOLDER]);
    dock.sized(NARROW);
    dock.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    dock.harness.settle();
    assert_eq!(dock.ids(), [HOME], "it was opened from there");
}

/// Its width is the split's, which nothing but dragging that changes.
#[test]
fn a_page_beside_the_panes_with_the_keyboard_gives_it_to_the_page_as_the_dock_narrows() {
    let mut dock = beside(WIDE);
    dock.shows(DOCUMENT);
    let edge = dock.pages()[1].1;
    dock.harness.drag_and_rest(pos2(edge, 300.0), pos2(edge + 60.0, 300.0));
    dock.harness.settle();
    let wider = dock.pages()[1].1;
    assert!((wider - edge - 60.0).abs() < 2.0, "{edge} to {wider}");
    dock.press("field.1");
    assert!(dock.has_focus(HOME));
    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [DOCUMENT]);
    assert!(dock.has_focus(DOCUMENT));
    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    let over = dock.harness.rect(dock.harness.find("dock.over"));
    assert!((over.width() - wider).abs() < 6.0, "{over:?} beside {wider}");
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [HOME]);
    dock.sized(WIDE);
    assert_eq!(dock.pages()[1].1, wider);
}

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
                            <DockTab id=HOME title="One"><Frame /></DockTab>
                        </DockPane>
                        <DockPane id="two" first_page_of={first()}>
                            <DockTab id=DOCUMENT title="Two"><Frame /></DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    Harness::sized(document, WIDE).settle();
}

#[test]
fn what_is_carried_out_of_a_page_laid_over_the_panes_drops_on_the_page_beneath() {
    let mut dock = beside(MEDIUM);
    dock.shows(DOCUMENT);
    dock.lifted.set(vec![FOLDER]);
    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    let order = |node: NodeId| {
        crate::native::with_document(|document| {
            (document.paint_order(node), document.window_of(node))
        })
    };
    let point = |at: Pos2| {
        DragPoint::at(at, Modifiers::NONE)
            .in_window(crate::WindowId::MAIN)
            .by(crate::PointerId::Arriving)
    };
    let host = dock.host;
    let from = pos2(100.0, 200.0);
    let carry = with_reactive_scope(dock.harness.document_mut(), || {
        let carry = host.carry_lifted(FOLDER).expect("it was lifted");
        drag_board().lift(carry, point(from)).expect("lifted")
    });
    for (to, up) in [
        (pos2(200.0, 260.0), true),
        (pos2(400.0, 300.0), false),
        (pos2(MEDIUM.x - 6.0, 300.0), false),
        (pos2(100.0, 200.0), false),
        (pos2(MEDIUM.x - 6.0, 300.0), false),
    ] {
        with_reactive_scope(dock.harness.document_mut(), || {
            drag_board().track(point(to), &order)
        });
        dock.harness.settle();
        assert_eq!(dock.ids().contains(&HOME), up, "at {to:?}");
    }
    with_reactive_scope(dock.harness.document_mut(), || {
        let frame = drag_board().frame(carry).expect("it is carried still");
        assert!(frame.chosen.is_some(), "the page's edge takes it");
        drag_board().release(crate::PointerId::Arriving, false, &order);
    });
    dock.harness.settle();
    assert_eq!(dock.folders.get_untracked(), [FOLDER], "it opens there");
}

#[test]
fn a_dock_with_no_first_page_keeps_its_panes_beside_each_other_as_it_narrows() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()}>
                    <DockSplit id="split" size={SplitSize::First(260.0)}>
                        <DockPane id="one">
                            <DockTab id=HOME title="One"><Frame @test_id={"page.1"} /></DockTab>
                        </DockPane>
                        <DockPane id="main">
                            <DockTab id=DOCUMENT title="Two"><Frame @test_id={"page.2"} /></DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE);
    for size in [WIDE, MEDIUM] {
        harness.resize(size);
        harness.settle();
        let left = harness.rect(harness.find("page.1"));
        let right = harness.rect(harness.find("page.2"));
        assert!(left.right() <= right.left(), "{left:?} beside {right:?}");
        assert!(harness.document().find_test_id(BUTTON).is_none());
    }
}
