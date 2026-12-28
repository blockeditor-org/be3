//! Where the keyboard goes when a pane's chrome is pressed or a tab is picked: back to the node the
//! tab last had focused, else its first focusable (`Document::focus_into`, which waits a layout for a
//! panel still being built). When a pane stops showing a tab whose panel has the focus, the focus
//! is remembered and the tab shown in its place gets the keyboard. Focus in a view of the tab's
//! content that this document cannot see (a child editor's) counts too, told by
//! `DockTabControl::content_focused`.

use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Pos2;

use super::{DockState, Entry, LeafId, State, TabId};

/// Whether the page this is in, or one around that, is yet to be seen.
#[derive(Clone, Copy)]
struct Covered(Memo<bool>);

impl State {
    pub(super) fn chrome_pressed(&self, leaf: LeafId, pos: Option<Pos2>) {
        let shown = |state: &DockState, entry: Entry| state.shown_tab(entry);
        let (active, tab) = self.state.with_untracked(|state| {
            let entry = state.active_entry(leaf);
            let tab = entry.and_then(|entry| shown(state, entry));
            (state.active_index(leaf), tab)
        });
        let switching_to = pos.and_then(|pos| {
            self.tab_rects(leaf)
                .iter()
                .enumerate()
                .find(|(index, rect)| *index != active && rect.contains(pos))
                .map(|(index, _)| index)
        });
        let Some(index) = switching_to else {
            if let Some(tab) = tab {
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

    /// Hands the keyboard to the tab of a window that opens or is brought forward. A tab opened in
    /// the window already in front takes none, as in a dock with no windows: the keyboard may be
    /// in another of its panes. A dock that joins, in a window or not, shows a tab of its own where the
    /// one hosting it was, and takes the keyboard that one had or was given and has yet to take; one
    /// that goes again (its app stopped) leaves it to the tab hosting it. Whatever else takes a tab
    /// elsewhere (another window or group, or its group ending) keeps the tab, and so what it was given.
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
                    let given = [dock.awaiting, dock.withheld].into_iter();
                    for given in given.filter(|given| replaced.is_some() && given.get() == replaced)
                    {
                        given.set(Some(tab));
                    }
                    dock.forward.update(|(count, target)| {
                        *count += 1;
                        *target = Some(tab);
                    });
                }
            },
        );
    }

    /// A tab's content holds the keyboard only until something else takes it: this document, or
    /// an empty pane's view (`DockPaneControl::focus`, which clears it there). Without this, hiding
    /// that tab later would hand on a keyboard it no longer has.
    pub(super) fn forget_content_keyboard_when_taken(&self) {
        let keyboard = self.keyboard;
        let (held, awaiting) = (self.content_keyboard, self.awaiting);
        create_effect(move || {
            if keyboard.get() {
                held.set(None);
                awaiting.set(None);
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

    pub(super) fn give_keyboard(&self, tab: TabId) {
        let given = match self.dialog_focus.get_untracked() {
            Some(dialog) if self.dialog_root(dialog) == Some(tab) => {
                self.focus_into_dialog();
                dialog
            }
            _ => {
                self.focus_panel(tab);
                tab
            }
        };
        self.awaiting.set(Some(given));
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
        let holds = [self.content_keyboard.get(), self.awaiting.get()].contains(&Some(tab));
        self.is_withheld(tab) || (holds && !self.keyboard.get_untracked())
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

    /// Whether `tab` was given the keyboard while its page was covered, and nothing took it since.
    fn is_withheld(&self, tab: TabId) -> bool {
        self.withheld.get() == Some(tab) && focused_node().is_none()
    }

    /// Whether `tab` is in a page that is covered.
    fn is_covered(&self, tab: TabId) -> bool {
        let leaf = self
            .state
            .with_untracked(|state| state.find(tab).map(|at| at.leaf));
        let pages = self.covered.value();
        let pages = pages.borrow();
        let page = pages.get(&leaf).or_else(|| pages.get(&None));
        page.is_some_and(|page| page.get_untracked())
    }

    fn panel_node(&self, tab: TabId) -> Option<NodeId> {
        self.panels
            .with_untracked(|panels| panels.get(&tab).copied())
    }

    /// Takes the keyboard from the panels of the tabs `shown` of a page as that is `covered`
    /// (`State::provide_covered`), and of those `over` it. One of `shown` that had it, or was given it
    /// meanwhile, takes it once the page is seen (`State::withheld`).
    pub(super) fn keep_keyboard_from(
        &self,
        covered: Memo<bool>,
        shown: impl Fn() -> Vec<TabId> + 'static,
        over: impl Fn() -> Vec<TabId> + 'static,
    ) {
        let dock = *self;
        create_effect(move || {
            let covered = covered.get();
            untrack(|| {
                let shown = shown();
                if !covered {
                    let given = dock.withheld.get().filter(|tab| shown.contains(tab));
                    if let Some(tab) = given {
                        dock.withheld.set(None);
                        if focused_node().is_none() {
                            dock.focus_panel(tab);
                        }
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
                if given.or(over().iter().find(focused)).is_none() {
                    return;
                }
                set_focus(None);
                if let Some(given) = given {
                    dock.withheld.set(Some(*given));
                }
            });
        });
    }

    fn focus_panel(&self, tab: TabId) {
        let Some(panel) = self.panel_node(tab) else {
            return;
        };
        let held: Vec<TabId> = self
            .panels
            .with_untracked(|panels| panels.keys().copied().collect());
        for other in held.into_iter().filter(|other| *other != tab) {
            if self.remember_focus(other) {
                break;
            }
        }
        if self.is_covered(tab) {
            self.withheld.set(Some(tab));
            set_focus(None);
            return;
        }
        self.withheld.set(None);
        let remembered = self.remembered.value().borrow().get(&tab).copied();
        if panel.focus_is_within() {
            return;
        }
        let remembered = remembered.filter(|node| panel.focusables_within().contains(node));
        match remembered {
            Some(node) => set_focus(Some(node)),
            None => panel.focus_into(),
        }
    }
}
