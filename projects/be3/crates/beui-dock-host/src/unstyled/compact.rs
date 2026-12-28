use super::*;
use beui_view::types::{FingerClaim, InsetSides};

const STAGE: u64 = 0;
const SPLITTER: u64 = 1;
const GATHERED: u64 = 2;

/// The edges of the window that the stage, beside the panes gathered from around it, lies along.
#[derive(Clone, Copy)]
pub(super) struct StageEdges(pub(super) InsetSides);

#[component]
pub(super) fn DockCompactView(dock: State, tree: Tree) -> NodeId {
    let state = dock.state;
    let area = create_signal(Vec2::ZERO);
    let portrait = create_memo(move || {
        let size = area.get();
        size.y > size.x
    });
    let stage = create_memo(move || state.with(|state| state.stage_of(tree)));
    let gathered = create_memo(move || state.with(|state| !state.gathered_tabs(tree).is_empty()));
    let folded = create_memo(move || gathered.get() && state.with(|state| state.is_folded(tree)));
    // A canvas offers what it places no insets: the stage has them back, at the edges it is at.
    let taken = create_signal(Sides::ZERO);
    let of_stage = create_memo(move || match portrait.get() {
        true => taken.get().bottom(0.0),
        false => taken.get().right(0.0),
    });
    let of_gathered = create_memo(move || match portrait.get() {
        true => taken.get().top(0.0),
        false => taken.get().left(0.0),
    });
    let built = view! {
        <List spacing=0.0>
            <Dynamic
                value={move || (portrait.get(), folded.get(), stage.get(), gathered.get())}
            >|(portrait, folded, stage, gathered): (bool, bool, Option<LeafId>, bool)| {
                let dock = dock;
                if gathered {
                    provide_context(StageEdges(match portrait {
                        true => InsetSides::ALL.bottom(false),
                        false => InsetSides::ALL.right(false),
                    }));
                }
                let stage = match stage {
                    Some(leaf) => view! {
                        <DockPanelView dock tree leaf hoisted=false />
                    },
                    None => view! {
                        <Frame />
                    },
                };
                let direction = match portrait {
                    true => Direction::Vertical,
                    false => Direction::Horizontal,
                };
                match (gathered, folded) {
                    (false, _) => view! {
                        <ListItem grow=1.0>
                            <List spacing=0.0>
                                <ListItem grow=1.0>{stage}</ListItem>
                            </List>
                        </ListItem>
                    },
                    (true, true) => {
                        let across = move || (!portrait).then(|| dock.icon_sidebar_width.get());
                        view! {
                            <ListItem grow=1.0>
                                <List direction spacing=0.0>
                                    <ListItem grow=1.0>{stage}</ListItem>
                                    <ListItem length=across>
                                        <DockGathered dock tree portrait folded=true />
                                    </ListItem>
                                </List>
                            </ListItem>
                        }
                    }
                    (true, false) => {
                        let wanted = create_memo(move || {
                            state.with(|state| state.compact_wanted(tree, portrait))
                        });
                        let thickness = dock.thickness;
                        let reach = dock.reach;
                        let arrangement = create_memo(move || {
                            let wanted = wanted.get();
                            Some(CanvasArrangement::new(move |size| {
                                compact_rects(portrait, wanted, size, thickness, reach)
                            }))
                        });
                        view! {
                            <ListItem grow=1.0>
                                <Frame takes_insets={InsetSides::ALL} on_insets={taken}>
                                    <Canvas arrangement>
                                        <CanvasItem arranged={STAGE}>
                                            <Frame padding={of_stage}>{stage}</Frame>
                                        </CanvasItem>
                                        <CanvasItem arranged={GATHERED}>
                                            <Frame padding={of_gathered}>
                                                <DockGathered dock tree portrait folded=false />
                                            </Frame>
                                        </CanvasItem>
                                        <CanvasItem arranged={SPLITTER}>
                                            <DockCompactSplitter
                                                dock
                                                tree
                                                direction
                                                wanted
                                                area={area.read_only()}
                                            />
                                        </CanvasItem>
                                    </Canvas>
                                </Frame>
                            </ListItem>
                        }
                    }
                }
            }</Dynamic>
        </List>
    };
    report_size(built, area);
    built
}

fn compact_rects(
    portrait: bool,
    wanted: Option<f32>,
    size: Vec2,
    thickness: f32,
    reach: f32,
) -> Vec<(u64, Rect)> {
    let (length, across) = match portrait {
        true => (size.y, size.x),
        false => (size.x, size.y),
    };
    let gathered = compact_length(wanted, (length - thickness).max(0.0));
    let stage = (length - thickness - gathered).max(0.0);
    let rect = |start: f32, length: f32| match portrait {
        true => Rect::from_min_size(pos2(0.0, start), vec2(across, length)),
        false => Rect::from_min_size(pos2(start, 0.0), vec2(length, across)),
    };
    vec![
        (STAGE, rect(0.0, stage)),
        (GATHERED, rect(stage + thickness, gathered)),
        (SPLITTER, rect(stage - reach, thickness + 2.0 * reach)),
    ]
}

#[component]
fn DockCompactSplitter(
    dock: State,
    tree: Tree,
    direction: Direction,
    wanted: Memo<Option<f32>>,
    area: ReadSignal<Vec2>,
) -> NodeId {
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let portrait = direction == Direction::Vertical;
    let thickness = dock.thickness;
    let available = move || (direction.main(area.get_untracked()) - thickness).max(0.0);
    let length = move || compact_length(wanted.get_untracked(), available());
    let resize = move |next: f32| {
        let next = compact_length(Some(next), available());
        dock.drag_edit(move |state| state.set_compact_size(tree, portrait, next));
    };
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Splitter);
        let available = (direction.main(area.get()) - thickness).max(0.0);
        node.set_numeric_value(f64::from(compact_length(wanted.get(), available)));
        node.set_min_numeric_value(0.0);
        node
    }));
    let face = dock.splitter.call(DockSplitterHandle {
        direction,
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
    });
    let held: Rc<Cell<Option<(f32, Pos2)>>> = Rc::new(Cell::new(None));
    let grabbed = held.clone();
    let press = beui_components_unstyled::Press::new().on_press(move |press: PointerPress| {
        grabbed.set(Some((length(), press.pos)));
    });
    let gesture = beui_components_unstyled::Drag::new()
        .on_drag(move |press: PointerPress| {
            let Some((start, from)) = held.get() else {
                return;
            };
            let moved = direction.main(press.pos - from);
            if moved == 0.0 {
                return;
            }
            resize(start - moved);
        })
        .press(press.on_pressed_change(active));
    let node = view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            @test_id="dock.compact.splitter"
            capture_presses=true
            focusable=true
            on_focus_change={focused}
            on_key={move |press: KeyPress| {
                if !press.pressed {
                    return false;
                }
                let step = match (direction, press.key) {
                    (Direction::Horizontal, Key::ArrowLeft) => SIDEBAR_STEP,
                    (Direction::Horizontal, Key::ArrowRight) => -SIDEBAR_STEP,
                    (Direction::Vertical, Key::ArrowUp) => SIDEBAR_STEP,
                    (Direction::Vertical, Key::ArrowDown) => -SIDEBAR_STEP,
                    _ => return false,
                };
                resize(length() + step);
                true
            }}
            cursor={match direction {
                Direction::Horizontal => CursorIcon::ResizeHorizontal,
                Direction::Vertical => CursorIcon::ResizeVertical,
            }}
            takes={FingerClaim::along(direction)}
            on_hover_change={hovered}
        >
            <Frame>{face}</Frame>
        </Interactive>
    };
    above_embeds(node, Some(AboveEmbeds::Reaches));
    node
}

#[component]
fn DockGathered(dock: State, tree: Tree, portrait: bool, folded: bool) -> NodeId {
    let state = dock.state;
    // Folded beside the stage it is a column of icons; its row of tabs is above its body.
    let vertical = folded && !portrait;
    let edges = InsetSides::ALL.top(false).left(portrait);
    let tabs = create_memo(move || state.with(|state| state.gathered_tabs(tree)));
    let shown = create_memo(move || state.with(|state| state.gathered_shown(tree)));
    let direction = match vertical {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    };
    let list = view! {
        <List direction spacing={dock.tab_spacing}>
            <ForEach value={tabs}>|tab: TabId| {
                let dock = dock;
                view! {
                    <DockGatheredTab dock tab shown vertical />
                }
            }</ForEach>
        </List>
    };
    let entries =
        create_memo(move || tabs.with(|tabs| tabs.iter().copied().map(Entry::Tab).collect()));
    let shown_entry = create_memo(move || shown.get().map(Entry::Tab));
    let menu = strip_menu(dock, entries, shown_entry, move |entry| {
        if let Entry::Tab(tab) = entry {
            pick_gathered(dock, tab);
        }
    });
    let strip = dock.strip.call(DockStripHandle {
        direction,
        tabs: list,
        last: create_memo(|| false),
        bare: create_memo(move || entries.with(Vec::is_empty)),
        menu,
        on_scroll: Callback::default(),
        // It gathers the tabs of several panes, so it has no one pane to be named by: it takes
        // its bar's name, so its ids never meet a pane strip's.
        test_prefix: String::from("dock.compact"),
    });
    let focused = create_memo(move || {
        let shown = shown.get();
        shown.is_some() && state.with(|state| state.focused_tab()) == shown
    });
    let bar = DockBarHandle {
        window: false,
        vertical,
        icons_only: create_memo(move || vertical),
        grip: None,
        tabs: Some(strip),
        title: create_memo(String::new),
        closable: create_memo(|| false),
        menu: create_memo(Vec::new),
        close: Callback::new(|()| {}),
        test_prefix: "dock.compact".to_owned(),
    };
    let body = match folded {
        true => view! {
            <Frame />
        },
        false => view! {
            <DockPlate
                dock
                see_through={create_memo(|| false)}
                shape={create_memo(move || DockPlateShape {
                    floating: false,
                    edges,
                })}
            >
                <DockShownBody dock shown />
            </DockPlate>
        },
    };
    let parts = ChromeParts {
        floating: false,
        window: false,
        focused,
        vertical,
        sidebar_width: dock.icon_sidebar_width,
        sidebar_splitter: None,
        bar: Some(bar),
        bar_shown: create_memo(|| true),
        leaf: None,
        body,
    };
    view! {
        <Frame @test_id="dock.compact">
            <DockChrome dock parts />
        </Frame>
    }
}

#[component]
fn DockGatheredTab(dock: State, tab: TabId, shown: Memo<Option<TabId>>, vertical: bool) -> NodeId {
    let state = dock.state;
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let selected = create_memo(move || shown.get() == Some(tab));
    let position = state.with_untracked(|state| state.find(tab));
    let leaf = position.map_or_else(|| state.with_untracked(vacant_leaf), |found| found.leaf);
    let face = dock.tab.call(DockTabHandle {
        entry: Entry::Tab(tab),
        leaf,
        floating: false,
        pinned: false,
        vertical,
        icons_only: create_memo(move || vertical),
        title: create_memo(move || dock.title(tab)),
        icons: create_memo(move || dock.icon(tab).into_iter().collect()),
        picture: create_memo(move || dock.picture.call(tab)),
        unread: create_memo(move || dock.unread.call(tab)),
        tabs: create_memo(move || vec![tab]),
        has_next: create_memo(|| false),
        selected,
        pane_focused: create_memo(move || state.with(|state| state.focused_bar() == Some(leaf))),
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
        takes: create_memo(|| false),
        dragged: create_memo(|| false),
        closable: create_memo(move || dock.closable.call(tab)),
        waiting: create_memo(move || dock.waiting(&[tab])),
        host: None,
        test_key: Some(dock.test_key(tab)),
        notice: create_memo(move || dock.notice(tab)),
        close: Callback::new(move |()| dock.close_tab(tab)),
        close_label: "Close tab",
    });
    let handle = NodeRef::new();
    let handles = dock.handles;
    handles.update(|handles| {
        handles.insert(tab, (handle, false));
    });
    on_cleanup(move || {
        if handles.is_alive() {
            handles.update(|handles| handles.retain(|_, (held, _)| *held != handle));
        }
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Tab);
        node.set_label(dock.title(tab));
        node.set_selected(selected.get());
        node
    }));
    let pick = Callback::new(move |()| pick_gathered(dock, tab));
    let press = beui_components_unstyled::Press::new().on_click(pick);
    let gesture = press.on_pressed_change(active);
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            @node_ref=&handle
            @test_id={format!("dock.tab.{}", dock.test_key(tab))}
            focusable=true
            on_focus_change={focused}
            on_hover_change={hovered}
            on_activate={pick}
            children={face}
        />
    }
}

fn pick_gathered(dock: State, tab: TabId) {
    dock.edit(|state| state.pick_gathered(tab));
    dock.release_dialog_focus();
}
