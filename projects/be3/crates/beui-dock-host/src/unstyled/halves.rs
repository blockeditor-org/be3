//! What a stacked dock lays out: the page of the tab shown, or of two panes of it together, one above
//! the other, or side by side where the dock is wider than high (`DockState::halves`). A document
//! carried from the switcher is put on a half, for which the page parts as the dock's panes do.

use beui_components_unstyled::{DragSource, use_overlay_presence};
use beui_view::drag::{Candidate, CarryScrolls, DragSpec, closest};
use beui_view::measure::window_rect;

use super::*;

/// How little of a half is left, of the least it takes, for it to go once the divider is let go.
const ENDS: f32 = 0.5;

/// What becomes of the stacked dock as what is held is let go.
#[derive(Clone, PartialEq)]
pub(super) struct LetGo {
    after: Rc<DockState>,
    /// The half, or `LeafId::STACK`, that is another one there.
    becomes: Option<(LeafId, LeafId)>,
}

impl State {
    /// The way the two halves lie along; tracked.
    pub(super) fn stacks_along(&self) -> Direction {
        let size = self.rect.get().size();
        match size.x > size.y {
            true => Direction::Horizontal,
            false => Direction::Vertical,
        }
    }

    /// What the stacked dock lays out in the state `after` a drop, or now, with the divider where it
    /// is dragged to; tracked.
    fn stack_shape(&self, after: &DockState) -> DockShape {
        self.dragged(after.stack_shape(self.stacks_along()))
    }

    /// Where the halves are, in the window's points, but for what the window covers of them.
    pub(super) fn halves_layout(&self) -> Option<DockLayout> {
        let area = self.stack_pane.try_get().and_then(window_rect)?;
        let area = (-self.stack_covers.get_untracked()).around(area);
        let shape = untrack(|| self.state.with(|state| self.stack_shape(state)));
        Some(shape.layout(area, self.thickness))
    }

    /// The half that would be left, once the divider is let go, of one dragged to an end; tracked.
    pub(super) fn half_left(&self) -> Option<LeafId> {
        let dragged = self.dragged_splits.with(|splits| {
            let mut splits = splits.iter();
            splits.find(|(split, _)| *split == SplitId::HALVES).copied()
        });
        let (_, SplitSize::Fraction(share)) = dragged? else {
            return None;
        };
        let halves = self.state.with(DockState::halves)?;
        let splitter = self.halves_layout()?.splitter(SplitId::HALVES)?;
        let available = splitter.available(self.thickness);
        let least = MIN_PANE_LENGTH.min(available / 2.0) * ENDS;
        // A splitter is dragged no nearer to an end than this.
        let least = least.max(available * MIN_FRACTION + 0.5);
        match available * share {
            first if first <= least => Some(halves.second),
            first if available - first <= least => Some(halves.first),
            _ => None,
        }
    }

    /// What comes of what is held now as it is let go: a document over a half, or the divider at the
    /// end where one half is `left`; tracked.
    fn comes_of(&self, left: Option<LeafId>) -> Option<LetGo> {
        if let Some((after, landed)) = self.place_landing() {
            // The page shown alone stands for the pane that would hold it.
            let alone = self.state.with(|state| state.halves().is_none());
            let halves = after.halves().filter(|_| alone);
            let stays = halves.and_then(|halves| halves.beside(landed));
            return Some(LetGo {
                after,
                becomes: stays.map(|stays| (LeafId::STACK, stays)),
            });
        }
        let left = left?;
        let mut after = self.state.get();
        after.show_half(left);
        Some(LetGo {
            after: Rc::new(after),
            becomes: Some((left, LeafId::STACK)),
        })
    }

    /// What the stacked dock comes to be laid out as, by the panes there are now; tracked.
    fn stack_after(&self, let_go: &LetGo) -> DockShape {
        let mut shape = let_go.after.stack_shape(self.stacks_along());
        if let Some((now, then)) = let_go.becomes {
            put_for(&mut shape, then, now);
        }
        shape
    }

    /// Reads the state as it is once what is held now is let go, and what `leaf`, a half or
    /// `LeafId::STACK`, is there; tracked.
    pub(super) fn once_let_go<T>(
        &self,
        let_go: Memo<Option<LetGo>>,
        leaf: LeafId,
        read: impl FnOnce(&DockState, LeafId) -> T,
    ) -> T {
        let_go.with(|let_go| match let_go {
            Some(LetGo { after, becomes }) => {
                let becomes = becomes.filter(|(now, _)| *now == leaf);
                read(after, becomes.map_or(leaf, |(_, then)| then))
            }
            None => self.state.with(|state| read(state, leaf)),
        })
    }

    /// The pane of the page that stays as the stack goes from `was` to `now`, one page shown alone
    /// and two together: as it was laid out, and as it is.
    pub(super) fn stays_through(
        &self,
        was: &DockShape,
        now: &DockShape,
    ) -> Option<(LeafId, LeafId)> {
        self.state.with_untracked(|state| {
            let alone = DockShape::Leaf(LeafId::STACK);
            if *was == alone {
                let halves = state.halves()?;
                return Some((LeafId::STACK, halves.beside(state.stacked_leaf())?));
            }
            let shown = state.documents_of(Entry::Tab(state.stacked_tab()?)).shown();
            let (leaf, _) = state.locate(shown)?;
            (*now == alone && was.leaves().contains(&leaf)).then_some((leaf, LeafId::STACK))
        })
    }

    /// The halves of the page that a document carried goes to: one an editor drags by the outer edge
    /// alone, as what lies further in may take it itself (`spec`).
    fn halves_spec(&self, dragged: DockDragged) -> DragSpec<fluid::DockPlace> {
        let state = self.state.get_untracked();
        let along = untrack(|| self.stacks_along());
        let area = self.stack_pane.try_get().and_then(window_rect);
        let area = area.unwrap_or(Rect::ZERO);
        let size = area.size();
        // They part where the divider is, or would be.
        let parted = self.halves_layout();
        let parted = parted.and_then(|halves| Some(halves.splitter(SplitId::HALVES)?.handle));
        let parted = parted.unwrap_or_else(|| (-self.stack_covers.get_untracked()).around(area));
        let middle = parted.center() - area.min;
        let halves = match along {
            Direction::Horizontal => [(Side::Left, "left"), (Side::Right, "right")],
            Direction::Vertical => [(Side::Above, "above"), (Side::Below, "below")],
        };
        closest(halves.into_iter().filter_map(|(side, label)| {
            let place = self.place(&state, dragged, DockDrop::Half { side })?;
            let mut zone = Rect::from_min_size(Pos2::ZERO, size);
            match side {
                _ if matches!(dragged, DockDragged::Lifted(_)) => {
                    let length = side.direction().main(size);
                    zone = fluid::band(zone, side, fluid::outer_edge(length));
                }
                Side::Left => zone.max.x = middle.x,
                Side::Right => zone.min.x = middle.x,
                Side::Above => zone.max.y = middle.y,
                Side::Below => zone.min.y = middle.y,
            }
            let candidate = Candidate::new(place, zone, self.stack_pane);
            Some(DragSpec::from(candidate.labelled(label).zoned(zone)))
        }))
    }

    /// The side of the half that comes first, or of the other; tracked.
    fn side_of(&self, first: bool) -> Side {
        match (self.stacks_along(), first) {
            (Direction::Horizontal, true) => Side::Left,
            (Direction::Horizontal, false) => Side::Right,
            (Direction::Vertical, true) => Side::Above,
            (Direction::Vertical, false) => Side::Below,
        }
    }

    /// Shows `entry`, a document of the tab shown, in the half with the focus, where two show and it
    /// can be put there, or goes to the other half if that shows it.
    pub(super) fn put_in_half(&self, entry: Entry) -> bool {
        let state = self.state.get_untracked();
        let Some(halves) = state.halves() else {
            return false;
        };
        let leaf = state.stacked_leaf();
        let here = state
            .stacked_tab()
            .map(|tab| state.documents_of(Entry::Tab(tab)));
        if !here.is_some_and(|here| here.documents.contains(&entry)) {
            return false;
        }
        for half in [halves.first, halves.second] {
            if state.active_entry(half) == Some(entry) {
                self.focus_half(half);
                if let Some(tab) = state.stacked_in(half) {
                    self.give_keyboard(tab);
                }
                return true;
            }
        }
        let side = untrack(|| self.side_of(halves.first == leaf));
        let drop = DockDrop::Half { side };
        let admits = state.admits(entry, drop);
        if admits {
            self.drop_carried(DockDragged::Entry(entry), drop);
        }
        admits
    }

    /// Puts `entry` beside what is shown, on the half the focus is not in, where it can be put.
    pub(super) fn put_beside(&self, entry: Entry) -> Option<Action> {
        let side = self.state.with(|state| {
            let halves = state.halves();
            let first = halves.is_some_and(|halves| halves.second == state.stacked_leaf());
            let side = self.side_of(first);
            (state.admits(entry, DockDrop::Half { side })).then_some(side)
        })?;
        let dock = *self;
        let put = move || dock.drop_carried(DockDragged::Entry(entry), DockDrop::Half { side });
        Some(Action::new("dock.put-beside", "Put beside", put).detached())
    }

    /// Goes to `leaf`, where it is one of two halves.
    pub(super) fn focus_half(&self, leaf: LeafId) {
        if self.state.with_untracked(DockState::stacked_leaf) != leaf {
            self.edit(|state| state.focus_half(leaf));
        }
    }

    /// Has the switcher, open as `switching` says, get out of the way of what is carried from it. It
    /// comes back where that is put down again.
    pub(super) fn leave_to_carry(&self, switching: Signal<bool>) {
        let (carried, edits) = (self.carried, self.edits);
        let lifted = StoredCell::new(None);
        create_effect_on_change(
            move || carried.get().is_some(),
            move |carries, _| match carries {
                true if switching.get_untracked() => {
                    lifted.set(Some(edits.get_untracked()));
                    switching.set(false);
                }
                true => {}
                false => {
                    if lifted.replace(None) == Some(edits.get_untracked()) {
                        switching.set(true);
                    }
                }
            },
        );
    }
}

/// What the test ids of the bar of `leaf`, a half or `LeafId::STACK`, start with.
pub(super) fn test_prefix(state: &DockState, leaf: LeafId) -> String {
    match state.halves() {
        Some(halves) if halves.first == leaf => "dock.halves.first",
        Some(halves) if halves.second == leaf => "dock.halves.second",
        _ => "dock",
    }
    .to_owned()
}

/// Has `now` be laid out where `shape` has `was`.
pub(super) fn put_for(shape: &mut DockShape, was: LeafId, now: LeafId) {
    match shape {
        DockShape::Leaf(leaf) if *leaf == was => *leaf = now,
        DockShape::Leaf(_) => {}
        DockShape::Split { first, second, .. } => {
            put_for(first, was, now);
            put_for(second, was, now);
        }
    }
}

/// What a stacked dock shows under its switcher.
#[component]
pub(super) fn DockHalvesView(dock: State, switching: Signal<bool>) -> NodeId {
    let state = dock.state;
    let shape = create_memo(move || Some(state.with(|state| dock.stack_shape(state))));
    let left = create_memo(move || dock.half_left());
    let let_go = create_memo(move || dock.comes_of(left.get()));
    let target = create_memo(move || {
        let_go.with(|let_go| let_go.as_ref().map(|let_go| dock.stack_after(let_go)))
    });
    let covers = dock.stack_covers;
    let (parting, arrangement) = fluid::parted_beneath(dock, shape, target, covers.read_only());
    let leaves = create_memo(move || {
        shape.with(|shape| shape.as_ref().map(DockShape::leaves).unwrap_or_default())
    });
    let splits = create_memo(move || {
        shape.with(|shape| shape.as_ref().map(DockShape::splits).unwrap_or_default())
    });
    let site = use_drop_site(
        Func::new(move |carry: DockCarry| {
            carry.dock == dock.id && !matches!(carry.dragged, DockDragged::Bar(_))
        }),
        Func::new(move |carry: DockCarry| dock.halves_spec(carry.dragged)),
        Callback::new(move |(carry, place): (DockCarry, fluid::DockPlace)| {
            dock.commit_drop(carry.dragged, place)
        }),
    );
    dock.follow_place(site.over);
    let pane = dock.stack_pane;
    let along = create_memo(move || dock.stacks_along());
    // Those of the docks around both pages are around both.
    let owners = create_memo(move || {
        dock.once_let_go(let_go, LeafId::STACK, |state, _| state.owners_of_both())
    });
    view! {
        <DockBarred dock holder={BarHolder::Tabs(owners)}>
            <Frame takes_insets={InsetSides::ALL} on_insets={covers}>
                <Canvas @node_ref=&pane arrangement>
                    <ForEach value={leaves}>|leaf: LeafId| {
                        let dock = dock;
                        provide_context(fluid::Springing::new(parting, leaf));
                        view! {
                            <CanvasItem arranged={leaf_key(leaf)}>
                                <DockHalf dock leaf let_go target switching />
                            </CanvasItem>
                        }
                    }</ForEach>
                    <ForEach value={splits}>|split: SplitId| {
                        let dock = dock;
                        view! {
                            <CanvasItem arranged={split_key(split)}>
                                <Dynamic value={along}>|_: Direction|
                                    <DockSplitterView dock tree={None} split />
                                </Dynamic>
                            </CanvasItem>
                        }
                    }</ForEach>
                    <fluid::DockOpenings dock shape target parting />
                </Canvas>
            </Frame>
        </DockBarred>
    }
}

/// What the window covers of `leaf` where the stacked dock is laid out as `shape`, if it is there.
fn covers_of(dock: State, shape: &DockShape, leaf: LeafId) -> Option<Sides> {
    let covers = dock.stack_covers.get();
    let is = |half: &DockShape| *half == DockShape::Leaf(leaf);
    let (direction, first) = match shape {
        shape if is(shape) => return Some(covers),
        DockShape::Split {
            direction, first, ..
        } if is(first) => (*direction, true),
        DockShape::Split {
            direction, second, ..
        } if is(second) => (*direction, false),
        _ => return None,
    };
    Some(match (direction, first) {
        (Direction::Vertical, true) => covers.bottom(0.0),
        (Direction::Vertical, false) => covers.top(0.0),
        (Direction::Horizontal, true) => covers.right(0.0),
        (Direction::Horizontal, false) => covers.left(0.0),
    })
}

#[component]
fn DockHalf(
    dock: State,
    leaf: LeafId,
    let_go: Memo<Option<LetGo>>,
    /// What the stacked dock is laid out as once what is held is let go.
    target: Memo<Option<DockShape>>,
    switching: Signal<bool>,
) -> NodeId {
    // One that goes keeps what it has.
    let covers = create_memo(move || {
        let after = target.with(|after| covers_of(dock, after.as_ref()?, leaf));
        let now = || {
            dock.state
                .with(|state| covers_of(dock, &dock.stack_shape(state), leaf))
        };
        after.or_else(now).unwrap_or(Sides::ZERO)
    });
    // Put where a document already is, what is carried shows over it.
    let taken = create_memo(move || {
        let (_, landed) = dock.place_landing()?;
        (landed == leaf).then_some(landed)
    });
    let press = beui_components_unstyled::Press::new()
        .on_press(move |_: PointerPress| dock.focus_half(leaf));
    view! {
        <Interactive
            touch_target=false
            presses={press.presses()}
            on_pointer={press.on_pointer()}
        >
            <Layers>
                <Frame padding={covers}>
                    <DockStackPageView dock leaf let_go switching />
                </Frame>
                <Dynamic value={taken} fallback=()>|leaf: LeafId|
                    <Frame inert=true>
                        <DockHalfOpened dock leaf />
                    </Frame>
                </Dynamic>
            </Layers>
        </Interactive>
    }
}

/// The half `leaf` of the state after a drop, to look at only: what is carried, under its bar.
#[component]
pub(super) fn DockHalfOpened(dock: State, leaf: LeafId) -> NodeId {
    let after = dock.previewed_last();
    let entry = dock.lands_in(leaf);
    let covers = create_memo(move || {
        let along = dock.stacks_along();
        let covers = after.with(|after| covers_of(dock, &after.as_ref()?.stack_shape(along), leaf));
        covers.unwrap_or(Sides::ZERO)
    });
    let shape = create_memo(|| DockPlateShape {
        floating: false,
        edges: InsetSides::ALL,
    });
    let content = view! {
        <Frame padding={covers}>
            <Dynamic value={entry}>|entry: Option<Entry>| {
                let dock = dock;
                view! {
                    <DockPageOpened dock leaf entry />
                }
            }</Dynamic>
        </Frame>
    };
    dock.preview
        .call(DockPreviewHandle::Opening { content, shape })
}

#[component]
fn DockPageOpened(dock: State, leaf: LeafId, entry: Option<Entry>) -> NodeId {
    let after = dock.previewed_last();
    let tab = entry.and_then(|entry| dock.state.with_untracked(|state| state.shown_tab(entry)));
    let bar = dock.stack.zip(tab).map(|(stack, tab)| {
        let marks = create_memo(move || after.with(|after| marks_of(after.as_deref()?, leaf, tab)));
        let back = after.with_untracked(|after| after.as_ref()?.back_in(leaf));
        let page = page_once(dock, tab, back, marks);
        stack.call(DockStackHandle {
            test_prefix: create_memo(|| "dock.drop".to_owned()),
            page,
            beneath: create_memo(|| None),
            beneath_page: Func::new(move |_| page),
            moving: create_memo(|| None),
            offered: create_memo(|| 1.0),
            back: Callback::empty(),
            swipe: Callback::empty(),
            open_switcher: Callback::empty(),
            switching: create_signal(false).read_only(),
        })
    });
    let size = create_signal(Vec2::ZERO);
    if let Some(bar) = bar {
        report_size(bar, size);
    }
    let under = create_memo(move || Sides::ZERO.top(size.get().y));
    view! {
        <Layers>
            <Frame raised=true inert=true>
                <List spacing=0.0>{bar}</List>
            </Frame>
            <Frame padding={under}>
                <fluid::DockPageAfter dock leaf entry />
            </Frame>
        </Layers>
    }
}

/// What a card of the switcher carries.
#[derive(Clone, Copy)]
pub struct DockCardCarry {
    dock: State,
    entry: Memo<Entry>,
}

impl DockCardCarry {
    pub(super) fn new(dock: State, entry: Memo<Entry>) -> Self {
        Self { dock, entry }
    }

    /// Whether it is carried.
    pub(crate) fn carried(&self) -> Memo<bool> {
        let (dock, entry) = (self.dock, self.entry);
        create_memo(move || dock.carries(DockDragged::Entry(entry.get())))
    }
}

/// A card of the switcher, `carry`'s document lifted by holding it, or by a mouse's drag. The
/// switcher closes meanwhile (`State::leave_to_carry`), and stays built until it is let go.
#[component]
pub(crate) fn DockCarriedCard(carry: DockCardCarry, children: NodeId) -> NodeId {
    let carried = carry.carried();
    let DockCardCarry { dock, entry } = carry;
    let preview = dock.preview;
    let drag = Func::new(move |_: PointerPress| {
        let entry = entry.get_untracked();
        let title = create_memo(move || dock.entry_title(entry));
        let icons = create_memo(move || dock.entry_icons(entry));
        Some(
            Carry::new(dock.carry(DockDragged::Entry(entry)))
                .scrolls(CarryScrolls::Lists)
                .preview(move || preview.call(DockPreviewHandle::Floating { title, icons })),
        )
    });
    let source = DragSource::new(drag).lifts_on_long_press(true).build();
    if let Some(presence) = use_overlay_presence() {
        presence.linger_while(carried, source.node());
    }
    view! {
        <Interactive
            @node_ref={&source.node()}
            presses={source.presses()}
            every_sample={source.every_sample()}
            on_pointer={source.on_pointer()}
            takes={source.takes_none()}
        >
            <beui_components_unstyled::CarryFace carried={source.clone()}>
                {children}
            </beui_components_unstyled::CarryFace>
        </Interactive>
    }
}
