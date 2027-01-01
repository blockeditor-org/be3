//! Where the keyboard goes when a pane's chrome is pressed or a tab is picked: back to the node the
//! tab last had focused, else its first focusable (`Document::focus_into`, which waits a layout for a
//! panel still being built). When a pane stops showing a tab whose panel has the focus, the focus
//! is remembered and the tab shown in its place gets the keyboard. Focus in a view of the tab's
//! content that this document cannot see (a child editor's) counts too, told by
//! `DockTabControl::content_focused`.

use beui_dock_state::Tree;
use beui_view::actions_host::watch_focused;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Pos2;

use super::{DockState, Entry, LeafId, State, TabId};

/// Whether the page this is in, or one around that, is yet to be seen.
#[derive(Clone, Copy)]
struct Covered(Memo<bool>);

/// The tab the dock last gave the keyboard (`State::give_keyboard`), until something takes it: content
/// that opens still takes it only once it shows, and a page that is covered once it is seen.
#[derive(Clone, Copy)]
pub(super) struct Awaiting {
    pub(super) tab: TabId,
    covered: bool,
    /// What had the focus as it was given: whatever else has it since took it.
    beside: Option<NodeId>,
    /// It was asked for from elsewhere (`DockRequest::GiveKeyboard`), where the keyboard stays until
    /// then, rather than handed on by the tab it is shown in the place of.
    pub(super) asked: bool,
}

impl State {
    pub(super) fn chrome_pressed(&self, leaf: LeafId, pos: Option<Pos2>) {
        let shown = |state: &DockState, entry: Entry| state.shown_tab(entry);
        let (active, entry, tab) = self.state.with_untracked(|state| {
            let entry = state.active_entry(leaf);
            let tab = entry.and_then(|entry| shown(state, entry));
            (state.active_index(leaf), entry, tab)
        });
        let switching_to = pos.and_then(|pos| {
            self.tab_rects(leaf)
                .iter()
                .enumerate()
                .find(|(index, rect)| *index != active && rect.contains(pos))
                .map(|(index, _)| index)
        });
        let Some(index) = switching_to else {
            // A press where its name is edited goes to that.
            if let Some(tab) = tab.filter(|_| self.naming.get_untracked() != entry) {
                self.give_keyboard(tab);
            }
            return;
        };
        // A tab pressed to switch to: a tab's own body hands the keyboard on as it switches
        // (`DockShownBody`), but a joined editor's group shows a body built anew, which hands on
        // nothing, so the group's shown tab is given it here.
        let joined = self.state.with_untracked(|state| {
            let entry = state.entries(leaf).get(index).copied()?;
            entry.group()?;
            shown(state, entry)
        });
        if let Some(tab) = joined {
            self.give_keyboard(tab);
        }
    }

    /// Hands the keyboard to the tab of a window that opens or is brought forward: one opened in the
    /// window already in front takes none, as the keyboard may be in another of its panes. A dock that
    /// joins takes what the tab hosting it had or was given, and leaves it to that tab as it goes; any
    /// other move keeps the tab, and so what it was given.
    pub(super) fn bring_forward_when_shown(&self) {
        let dock = *self;
        let shown = create_memo(move || {
            dock.state.with(|state| {
                let tab = state.focused_tab();
                let surface = tab.and_then(|tab| state.find(tab)).map(|at| at.surface);
                let joined = state.joined_groups().into_iter();
                let hosts: Vec<TabId> = joined
                    .filter(|(group, _)| {
                        tab.is_some_and(|tab| state.group_tabs(*group).contains(&tab))
                    })
                    .map(|(_, host)| host)
                    .collect();
                (state.shows(), surface, tab, hosts)
            })
        });
        create_effect_on_change(
            move || shown.get(),
            move |(shows, surface, tab, hosts), (shows_before, surface_before, before, had)| {
                let Some(tab) = *tab else {
                    return;
                };
                let forward = (shows != shows_before || surface != surface_before)
                    && dock.state.with(|state| state.in_window(tab));
                let replaced = before
                    .filter(|before| hosts.contains(before) || had.contains(&tab))
                    .filter(|before| dock.content_has_keyboard(*before));
                if forward || replaced.is_some() {
                    dock.content_keyboard.set(Some(tab));
                    dock.await_again(|given| match replaced == Some(given.tab) {
                        true => Some(Awaiting { tab, ..given }),
                        false => Some(given),
                    });
                    dock.forward.update(|(count, target)| {
                        *count += 1;
                        *target = Some(tab);
                    });
                }
            },
        );
    }

    pub(super) fn await_again(&self, change: impl FnOnce(Awaiting) -> Option<Awaiting>) {
        self.awaiting.set(self.awaiting.get().and_then(change));
    }

    fn awaits(&self, tab: TabId) -> bool {
        self.awaiting.get().is_some_and(|given| given.tab == tab)
    }

    /// A tab's content holds the keyboard only until something else takes it: this document, or
    /// an empty pane's view (`DockPaneControl::focus`, which clears it there). Without this, hiding
    /// that tab later would hand on a keyboard it no longer has. What one was given ends so too, a
    /// covered one's only as something is focused.
    pub(super) fn forget_content_keyboard_when_taken(&self) {
        let dock = *self;
        create_effect(move || {
            if dock.keyboard.get() {
                dock.content_keyboard.set(None);
                dock.await_again(|given| Some(given).filter(|given| given.covered));
            }
        });
        let focused = watch_focused();
        create_effect(move || {
            if let Some(focused) = focused.get() {
                dock.await_again(|given| Some(given).filter(|_| given.beside == Some(focused)));
            }
        });
    }

    /// Whether the keyboard is in a tab `entry` holds or stands for, remembering where for the
    /// tab that has it (`remember_focus`).
    pub(super) fn entry_holds_keyboard(&self, state: &DockState, entry: Entry) -> bool {
        let mut tabs = state.entry_tabs(entry);
        tabs.extend(state.standing_tabs(entry));
        tabs.into_iter().any(|tab| self.remember_focus(tab))
    }

    /// Whether the focus is on `entry`'s tab in its bar: a tab moved by the keyboard, whose
    /// row a move into another bar or pane builds again there, which loses the focus.
    pub(super) fn focus_on_tab(&self, entry: Entry) -> bool {
        let Some((leaf, _)) = self.state.with_untracked(|state| state.locate(entry)) else {
            return false;
        };
        let bar = self
            .bars
            .value()
            .borrow()
            .get(&leaf)
            .and_then(|bar| bar.tabs.try_get());
        bar.is_some_and(|bar| bar.focus_is_within())
    }

    /// Before a move that builds the focused tab's row again elsewhere: the tab, if the focus
    /// is on it in its bar (`focus_on_tab`), from the keyboard or from a pointer's press on it.
    pub(super) fn focus_moving_with(&self, entry: Entry) -> Option<TabId> {
        match entry {
            Entry::Tab(tab) if self.focus_on_tab(entry) => Some(tab),
            _ => None,
        }
    }

    /// Inside the move's edit, on the state it leaves: if `moving` is active in its pane there,
    /// that pane gives its panel the keyboard as it shows it, as pressing its tab would. It
    /// lasts only until the next edit (`State::edit` clears it), so a tab shown later, by
    /// Ctrl+Tab or an app, never takes the keyboard for an old move.
    pub(super) fn keyboard_follows_move(&self, state: &DockState, moving: Option<TabId>) {
        let shown = moving.filter(|tab| {
            state
                .find(*tab)
                .is_some_and(|at| state.active_tab(at.leaf) == Some(*tab))
        });
        self.keyboard_after_move.set(shown);
    }

    /// A page laid over the one with the keyboard takes it, and the one beneath as that goes. Between
    /// the first two their tab is built again, as it holds several pages or one, so it can't tell
    /// that the page it shows follows another.
    pub(super) fn keyboard_between_pages(&self, before: &DockState, after: &DockState) {
        let (Some(from), Some(to)) = (before.focused_tab(), after.focused_tab()) else {
            return;
        };
        let over = |state: &DockState, page, beneath| state.pages_beneath(page).contains(&beneath);
        if (over(after, to, from) || over(before, from, to))
            && untrack(|| self.remember_focus(from))
        {
            self.keyboard_after_move.set(Some(to));
        }
    }

    /// Whether `tab`'s page, shown anew, takes the keyboard its move left it, which it then has.
    pub(super) fn takes_after_move(&self, tab: Option<TabId>) -> bool {
        let carrying = self.carried.get_untracked().is_some();
        let takes = tab.is_some() && !carrying && self.keyboard_after_move.get() == tab;
        if takes {
            self.keyboard_after_move.set(None);
        }
        takes
    }

    /// A page carried with the keyboard in it loses that on its way, as each place shows it anew. Put
    /// back where it was, it takes it again.
    pub(super) fn return_keyboard_after_carry(&self) {
        let dock = *self;
        create_effect_on_change(
            move || dock.carried.get().is_some(),
            move |carrying, _| {
                if let Some(carried) = dock.carried_entry().filter(|_| *carrying) {
                    let mut shows = dock.entry_shows(carried).into_iter();
                    let had = shows.find(|tab| dock.remember_focus(*tab));
                    dock.keyboard_after_move.set(had);
                }
            },
        );
    }

    pub(super) fn give_keyboard(&self, tab: TabId) {
        let given = match self.dialog_focus.get_untracked() {
            Some(dialog) if self.dialog_root(dialog) == Some(tab) => {
                self.focus_into_dialog();
                self.await_beside(dialog, false);
                dialog
            }
            _ => {
                self.focus_panel(tab);
                tab
            }
        };
        self.given.update(|(count, target)| {
            *count += 1;
            *target = Some(given);
        });
    }

    /// Whether the keyboard is in `tab`'s panel, remembering where. That is the focus inside the
    /// panel, or a view of the tab's content that took it last (`DockTabControl::content_focused`),
    /// or is still to take it (`awaiting`), with nothing taking it since
    /// (`forget_content_keyboard_when_taken`).
    pub(super) fn remember_focus(&self, tab: TabId) -> bool {
        let Some(panel) = self.panel_node(tab) else {
            return false;
        };
        // As its window keeps it: a window of the document given the keyboard (a dialog its
        // editor placed) leaves the focus this panel held remembered there.
        let focused = kept_focus_within(panel);
        let Some(focused) = focused else {
            return self.content_has_keyboard(tab);
        };
        self.remembered.value().borrow_mut().insert(tab, focused);
        true
    }

    /// Whether a view of `tab`'s content that this document's focus does not see has the keyboard,
    /// or was given it and takes it once it shows.
    fn content_has_keyboard(&self, tab: TabId) -> bool {
        let given = self.awaiting.get().filter(|given| given.tab == tab);
        let holds = given.is_some() || self.content_keyboard.get() == Some(tab);
        given.is_some_and(|given| given.covered) || (holds && !self.keyboard.get_untracked())
    }

    /// Tells what is built from here on that its page, of the pane `leaf` or of the stack, is
    /// `covered`, and answers whether it is, or one around it.
    pub(super) fn provide_covered(&self, leaf: Option<LeafId>, covered: Memo<bool>) -> Memo<bool> {
        let around = use_context::<Covered>();
        let page = create_memo(move || {
            covered.get() || around.is_some_and(|Covered(around)| around.get())
        });
        provide_context(Covered(page));
        let pages = self.covered;
        pages.value().borrow_mut().insert(leaf, page);
        on_cleanup(move || {
            pages.try_with(|pages| {
                let mut pages = pages.borrow_mut();
                if pages.get(&leaf) == Some(&page) {
                    pages.remove(&leaf);
                }
            });
        });
        page
    }

    /// Whether `tab` is in a page that is covered: its pane's, that of one its group is in, or the
    /// stack's, which no floating window is in.
    fn is_covered(&self, tab: TabId) -> bool {
        let pages = self.covered.value();
        let pages = pages.borrow();
        self.state.with_untracked(|state| {
            let around = |leaf: &LeafId| match state.tree_of(*leaf)? {
                Tree::Group(group) => state.holder(group).map(|(leaf, _)| leaf),
                _ => None,
            };
            let own = state.find(tab).map(|at| at.leaf);
            let leaves = std::iter::successors(own, around).map(Some);
            let stack = (!state.in_window(tab)).then_some(None);
            let mut pages = leaves.chain(stack).filter_map(|page| pages.get(&page));
            pages.any(|page| page.get_untracked())
        })
    }

    fn panel_node(&self, tab: TabId) -> Option<NodeId> {
        self.panels
            .with_untracked(|panels| panels.get(&tab).copied())
    }

    /// Takes the keyboard from the panels of the tabs `shown` of a page as that is `covered`
    /// (`State::provide_covered`), and of those `over` it. One of `shown` that had it, or was given it
    /// by then or meanwhile, takes it once the page is seen (`Awaiting`).
    pub(super) fn keep_keyboard_from(
        &self,
        covered: Memo<bool>,
        shown: impl Fn() -> Vec<TabId> + 'static,
        over: impl Fn() -> Vec<TabId> + 'static,
    ) {
        let dock = *self;
        let was = StoredCell::new(false);
        create_effect(move || {
            let covered = covered.get();
            let uncovered = was.replace(covered) && !covered;
            untrack(|| {
                let shown = shown();
                if !covered {
                    let given = shown.into_iter().find(|tab| dock.awaits(*tab));
                    if let Some(tab) = given.filter(|_| uncovered) {
                        dock.focus_panel(tab);
                    }
                    return;
                }
                let focused = |tab: &&TabId| {
                    let panel = dock.panel_node(**tab);
                    panel.is_some_and(|panel| {
                        panel.focus_is_within() || panel.focus_pending_within()
                    })
                };
                let given = shown.iter().find(focused);
                let given = given.or_else(|| shown.iter().find(|tab| dock.awaits(**tab)));
                if given.or(over().iter().find(focused)).is_none() {
                    return;
                }
                set_focus(None);
                if let Some(given) = given {
                    dock.await_beside(*given, true);
                }
            });
        });
    }

    /// Has `tab`, whose page is `covered` or not, take the keyboard once it can, unless something else
    /// does from now on.
    fn await_beside(&self, tab: TabId, covered: bool) {
        let beside = focused_node();
        self.awaiting.set(Some(Awaiting {
            tab,
            covered,
            beside,
            asked: false,
        }));
    }

    fn focus_panel(&self, tab: TabId) {
        let held: Vec<TabId> = self
            .panels
            .with_untracked(|panels| panels.keys().copied().collect());
        for other in held.into_iter().filter(|other| *other != tab) {
            if self.remember_focus(other) {
                break;
            }
        }
        let covered = self.is_covered(tab);
        if covered {
            set_focus(None);
        }
        self.await_beside(tab, covered);
        let Some(panel) = self.panel_node(tab).filter(|_| !covered) else {
            return;
        };
        let remembered = self.remembered.value().borrow().get(&tab).copied();
        if panel.focus_is_within() {
            self.awaiting.set(None);
            return;
        }
        let remembered = remembered.filter(|node| panel.focusables_within().contains(node));
        match remembered {
            Some(node) => set_focus(Some(node)),
            None => panel.focus_into(),
        }
    }
}
