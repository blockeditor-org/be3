//! The pane that stands beside the others of its tree (`DockState::first_page_pane`): the tree draws
//! it as any other pane, without a bar, where it has the width, and else leaves it out, and lays it
//! over the page once it is shown, for as long as it has the dock's focus.

use beui_components_unstyled::Overlay;
use beui_view::drag::Candidate;

use super::*;

/// The button a row of tabs starts with where the pane that stands beside them has no room to.
#[derive(Clone, Copy)]
pub struct DockBesideHandle {
    /// The name of the page there, where the button is.
    pub beside: Memo<Option<String>>,
    pub open: Callback<()>,
}

/// The trees with no room for a pane beside the others.
pub(crate) type Cramped = HashMap<Tree, Since>;

/// How a tree came to have no room: what `DockState::shows` was, as the pane lies over the page only
/// once it is shown after that, and the size of the view of the tree that found so.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Since {
    shows: u64,
    by: Signal<Vec2>,
}

/// Whether `pane`, which its tree has no room for since `since`, is laid over the page.
fn lies_over(state: &DockState, pane: LeafId, since: Since) -> bool {
    state.focused_leaf() == Some(pane) && state.shows() != since.shows
}

/// The panes left out of `state`'s trees for want of room, those of `cramped`, but the one laid over
/// the page.
pub(super) fn left_out(state: &DockState, cramped: &Cramped) -> Vec<LeafId> {
    let panes = cramped.iter().filter_map(|(tree, since)| {
        let pane = state.first_page_pane(*tree)?;
        (!lies_over(state, pane, *since)).then_some(pane)
    });
    panes.collect()
}

/// The page that has the focus for the pane left out for want of room, which has it in `state`.
pub(super) fn focused_instead(state: &DockState, cramped: &Cramped) -> Option<TabId> {
    let leaf = state.focused_leaf()?;
    let away = left_out(state, cramped).contains(&leaf);
    state.shown_beside(leaf).filter(|_| away)
}

/// The tabs `state` shows as `mode` with the trees `cramped`.
pub(super) fn shown_tabs(state: &DockState, mode: DockMode, cramped: &Cramped) -> Vec<TabId> {
    let left_out = left_out(state, cramped);
    let mut shown = state.shown_tabs(mode);
    shown.retain(|tab| {
        let pane = state.find(*tab).map(|at| at.leaf);
        !pane.is_some_and(|pane| left_out.contains(&pane))
    });
    shown
}

impl State {
    /// The pane of `tree` that it has no room for beside the others.
    pub(super) fn pane_over(&self, state: &DockState, tree: Tree) -> Option<LeafId> {
        let cramped = self.cramped.with(|cramped| cramped.contains_key(&tree));
        state.first_page_pane(tree).filter(|_| cramped)
    }

    /// `DockState::focused_tab`, or where that is left out for want of room the page beside it.
    pub(super) fn focused_tab(&self, state: &DockState) -> Option<TabId> {
        let instead = (self.cramped).with(|cramped| focused_instead(state, cramped));
        instead.or_else(|| state.focused_tab())
    }

    /// The pane of `focused_tab`, or the one with the focus that is empty.
    pub(super) fn focused_leaf(&self, state: &DockState) -> Option<LeafId> {
        let instead = (self.cramped).with(|cramped| focused_instead(state, cramped));
        match instead {
            Some(tab) => Some(state.find(tab)?.leaf),
            None => state.focused_leaf(),
        }
    }

    /// Follows whether `tree`, drawn as wide as `size`, has room for a pane beside the others, and has
    /// the keyboard go from that to the page as it has no more. The state, which is kept, hears
    /// nothing of it: the pane stands as before once there is room again.
    fn follow_room(&self, tree: Tree, size: Signal<Vec2>) {
        let dock = *self;
        let cramped = create_memo(move || {
            let width = size.get().x;
            dock.mode.get() == DockMode::Tiled && width > 0.0 && width < dock.beside_from
        });
        create_effect(move || {
            let cramped = cramped.get();
            if cramped {
                let next = untrack(|| dock.typed_in_beside(tree));
                let shows = dock.state.with_untracked(DockState::shows);
                let since = Since { shows, by: size };
                dock.cramped.update(|trees| trees.insert(tree, since));
                if let Some(next) = next {
                    untrack(|| dock.give_keyboard(next));
                }
            } else {
                dock.has_room(tree, size);
            }
        });
        on_cleanup(move || {
            if dock.cramped.is_alive() {
                dock.has_room(tree, size);
            }
        });
    }

    /// The view of `tree` whose size is `by` no longer says that it has no room. A newer view of it
    /// may.
    fn has_room(&self, tree: Tree, by: Signal<Vec2>) {
        let said = |trees: &Cramped| trees.get(&tree).is_some_and(|since| since.by == by);
        if self.cramped.with_untracked(said) {
            self.cramped.update(|trees| trees.remove(&tree));
        }
    }

    /// The page the pane beside the others of `tree` stands with, while that has the keyboard.
    fn typed_in_beside(&self, tree: Tree) -> Option<TabId> {
        self.state.with_untracked(|state| {
            let pane = state.first_page_pane(tree)?;
            let first = state.active_entry(pane)?;
            let next = state.shown_beside(pane)?;
            self.entry_holds_keyboard(state, first).then_some(next)
        })
    }

    /// Closes the pane laid over the others of `tree`: the page there takes the focus and the
    /// keyboard.
    fn leave_pane_over(&self, tree: Tree) {
        let next = self.state.with_untracked(|state| {
            let pane = state.first_page_pane(tree)?;
            state.shown_beside(pane)
        });
        if let Some(next) = next {
            self.edit(|state| state.show(next));
            self.give_keyboard(next);
        }
    }

    /// Of the row of tabs of `leaf`, the first of its tree.
    pub(super) fn beside_handle(&self, leaf: LeafId) -> DockBesideHandle {
        let dock = *self;
        let pane = create_memo(move || {
            dock.state.with(|state| {
                let tree = state.tree_of(leaf)?;
                let pane = dock.pane_over(state, tree)?;
                let first = tree_shape(state, tree)?.without(pane)?.leaves();
                (first.first() == Some(&leaf)).then_some(pane)
            })
        });
        let first = move || {
            let pane = pane.get()?;
            dock.state.with(|state| state.active_tab(pane))
        };
        DockBesideHandle {
            beside: create_memo(move || first().map(|tab| dock.title(tab))),
            open: Callback::new(move |()| {
                if let Some(tab) = untrack(first) {
                    dock.edit(|state| state.show(tab));
                    dock.give_keyboard(tab);
                }
            }),
        }
    }
}

/// The pane of `tree` that stands beside its others where there is room, which this follows: laid
/// over them where there is none, from where `within` starts, while it has the focus and until
/// something is carried out of it (`CarriedOut`).
#[component]
pub(super) fn DockPaneOver(dock: State, tree: Tree, within: NodeRef) -> NodeId {
    let state = dock.state;
    let size = create_signal(Vec2::ZERO);
    create_effect(move || {
        if let Some(within) = within.try_get() {
            report_size(within, size);
        }
    });
    dock.follow_room(tree, size);
    let pane = create_memo(move || state.with(|state| dock.pane_over(state, tree)));
    let open = create_memo(move || {
        let since = dock.cramped.with(|trees| trees.get(&tree).copied());
        let laid = pane.get().zip(since);
        laid.is_some_and(|(pane, since)| state.with(|state| lies_over(state, pane, since)))
    });
    let tab = create_memo(move || {
        let pane = pane.get()?;
        state.with(|state| state.active_tab(pane))
    });
    let area = create_memo(move || {
        // Placed once it has a size.
        size.track();
        within
            .try_get()
            .and_then(follow_window_rect)
            .unwrap_or(Rect::ZERO)
    });
    let width = create_memo(move || {
        let whole = state.with(|state| tree_shape(state, tree));
        // As wide as it stands there, which leaves some of the page to press.
        let mut room = area.get();
        room.max.x += MIN_BESIDE_LENGTH - MIN_PANE_LENGTH;
        let layout = whole.map(|shape| dock.dragged(shape).layout(room, 0.0));
        let rect = layout.zip(pane.get());
        let rect = rect.and_then(|(layout, pane)| layout.leaf_rect(pane));
        rect.map_or(0.0, |rect| rect.width())
    });
    let height = create_memo(move || area.get().height());
    view! {
        <Overlay
            anchor={create_memo(move || OverlayAnchor::Point(area.get().min))}
            placement=Placement::At
            open
            on_dismiss={move |_| dock.leave_pane_over(tree)}
        >
            {dock.over.call(view! {
                <Frame @test_id="dock.over" width height>
                    <Layers>
                        <DockPanel dock tab />
                        <Show value={open}>
                            <CarriedOut dock tree within area width />
                        </Show>
                    </Layers>
                </Frame>
            })}
        </Overlay>
    }
}

/// Closes the pane laid over `tree` as something is carried past it, so that it can be dropped on
/// the page beneath.
#[component]
fn CarriedOut(
    dock: State,
    tree: Tree,
    within: NodeRef,
    area: Memo<Rect>,
    width: Memo<f32>,
) -> NodeId {
    let past = use_drop_site(
        Func::new(move |carry: DockCarry| carry.dock == dock.id),
        Func::new(move |_: DockCarry| {
            let rest = Rect::from_min_size(Pos2::ZERO, area.get_untracked().size());
            let mut past = rest;
            past.min.x += width.get_untracked();
            Candidate::new((), rest, within).zoned(past).into()
        }),
        Callback::new(|_| {}),
    );
    create_effect(move || {
        if past.over.with(Option::is_some) {
            untrack(|| dock.leave_pane_over(tree));
        }
    });
    view! {
        <Frame />
    }
}
