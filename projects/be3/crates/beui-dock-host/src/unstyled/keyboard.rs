//! Where the keyboard goes when a pane's chrome is pressed or a tab is picked: back to the node the
//! tab last had focused, else its first focusable (`Document::focus_into`, which waits a layout for a
//! panel still being built). When a pane stops showing a tab whose panel has the focus, the focus
//! is remembered and the tab shown in its place gets the keyboard. Focus in a view of the tab's
//! content that this document cannot see (a child editor's) counts too, told by
//! `DockTabControl::content_focused`.

use beui_dock_state::joined_key;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Pos2;

use super::{DockState, Entry, LeafId, State, TabId};

/// Whether the page this is in, or one around that, is yet to be seen.
#[derive(Clone, Copy)]
struct Covered(Memo<bool>);

/// Tells what is built from here on that its page is `covered`, and answers whether it is, or one
/// around it.
pub(super) fn provide_covered(covered: Memo<bool>) -> Memo<bool> {
    let around = use_context::<Covered>();
    let covered =
        create_memo(move || covered.get() || around.is_some_and(|Covered(around)| around.get()));
    provide_context(Covered(covered));
    covered
}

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
    /// in another of its panes. A dock that joins there shows a tab of its own where the one
    /// hosting it was, and takes the keyboard that one had or was given and has yet to take.
    pub(super) fn bring_forward_when_shown(&self) {
        let dock = *self;
        let shown = create_memo(move || {
            dock.state.with(|state| {
                let tab = state.focused_tab();
                let surface = tab.and_then(|tab| state.find(tab)).map(|at| at.surface);
                (state.shows(), surface, tab)
            })
        });
        create_effect_on_change(
            move || shown.get(),
            move |&(shows, surface, tab), &(shows_before, surface_before, before)| {
                let Some(tab) = tab.filter(|tab| dock.state.with(|state| state.in_window(*tab)))
                else {
                    return;
                };
                let forward = shows != shows_before || surface != surface_before;
                let inherited = || {
                    before.is_some_and(|host| {
                        dock.content_has_keyboard(host)
                            && dock.state.with(|state| {
                                state
                                    .find_group(&joined_key(host))
                                    .is_some_and(|group| state.group_tabs(group).contains(&tab))
                            })
                    })
                };
                if forward || inherited() {
                    dock.content_keyboard.set(Some(tab));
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
        [self.content_keyboard.get(), self.awaiting.get()].contains(&Some(tab))
            && !self.keyboard.get_untracked()
    }

    fn panel_node(&self, tab: TabId) -> Option<NodeId> {
        self.panels
            .with_untracked(|panels| panels.get(&tab).copied())
    }

    /// Keeps the keyboard from the panels of the tabs `shown` of a page while that is `covered`
    /// (`provide_covered`), and of those `over` it: one of `shown` given it takes it once the page is
    /// seen, unless something else has by then.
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
                    let given = dock.awaiting.get().filter(|tab| shown.contains(tab));
                    if let Some(tab) = given.filter(|_| focused_node().is_none()) {
                        dock.focus_panel(tab);
                    }
                    return;
                }
                let focused = |tab: &&TabId| {
                    let panel = dock.panel_node(**tab);
                    panel.is_some_and(|panel| panel.focus_is_within())
                };
                let given = shown.iter().find(focused);
                if given.or(over().iter().find(focused)).is_none() {
                    return;
                }
                set_focus(None);
                if let Some(given) = given {
                    dock.awaiting.set(Some(*given));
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
