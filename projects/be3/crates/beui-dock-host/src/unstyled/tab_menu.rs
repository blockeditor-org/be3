//! What a tab's menu offers, over the tab or where its content asks for it
//! (`DockTabControl::open_menu`), as a tab with no view of its own, a dialog's or one of a stacked
//! dock, may too.

use beui_components_unstyled::menu_popup::Menu;

use super::*;

impl State {
    /// What the menu asked for of `tab` is of: itself, or the group its own dock joined as. None
    /// once its window is hidden.
    fn menu_entry(&self, tab: TabId) -> Option<Entry> {
        let root = self.dialog_root(tab).unwrap_or(tab);
        let hidden = self.state.with(|state| {
            floating_surface(state, root).is_some_and(|window| state.is_hidden(window))
        });
        if hidden {
            return None;
        }
        let held = self.state.with(|state| match state.contains(tab) {
            true => Some(Entry::Tab(tab)),
            false => state.find_group(&joined_key(tab)).map(Entry::Group),
        });
        held.or_else(|| self.is_dialog(tab).then_some(Entry::Tab(tab)))
    }

    fn has_next(&self, entry: Entry) -> bool {
        self.state.with(|state| {
            let located = state.locate(entry);
            located.is_some_and(|(leaf, at)| at + 1 < state.entries(leaf).len())
        })
    }
}

#[component]
pub(super) fn TabItems(dock: State, entry: Entry, has_next: Memo<bool>) -> Children<MenuItem> {
    let state = dock.state;
    let tab = match entry {
        Entry::Tab(tab) => Some(tab),
        Entry::Group(_) => None,
    };
    let dialog = tab.filter(|tab| untrack(|| dock.is_dialog(*tab)));
    let on_close = dialog.map(|dialog| {
        let parts = untrack(|| dock.dialog.call(dialog));
        parts.and_then(|parts| parts.on_close)
    });
    let closable = {
        let on_close = on_close.clone();
        create_memo(move || match &on_close {
            Some(on_close) => on_close.is_some(),
            None => dock.entry_closable(entry),
        })
    };
    let close = move || match &on_close {
        Some(Some(on_close)) => on_close.call(()),
        Some(None) => {}
        None => dock.close_entry(entry),
    };
    let docked = dialog.is_none();
    let leaf = state.with_untracked(|state| Some(state.locate(entry)?.0));
    let inside = leaf
        .is_some_and(|leaf| state.with_untracked(|state| state.document_group_of(leaf).is_some()));
    let floats = leaf.is_some_and(|leaf| dock.floats(leaf));
    // The tab whose floating window it hides.
    let hides = move || {
        let tab = untrack(|| {
            let stands = dock.standing_tab(entry);
            stands.or_else(|| dock.entry_tabs(entry).first().copied())
        });
        tab.filter(|tab| dock.hides(*tab))
    };
    let may_hide = (floats || !docked) && hides().is_some();
    let anchored = create_memo(move || {
        state.with(|state| !state.admits(entry, DockDrop::Window { pos: Pos2::ZERO }))
    });
    let alone = create_memo(move || !has_next.get());
    let with_next = move |change: fn(&mut DockState, LeafId, usize)| {
        dock.edit(|state| {
            if let Some((leaf, index)) = state.locate(entry) {
                change(state, leaf, index);
            }
        });
    };
    // Whether the tab holds documents to separate, and not one with its side pane.
    let ungroups = match entry {
        Entry::Group(group) => {
            let several = state.with_untracked(|state| state.documents(entry).len() > 1);
            several.then_some(group)
        }
        Entry::Tab(_) => None,
    };
    let split_label = match inside {
        true => "Split with next document",
        false => "Split with next tab",
    };
    let close_label = match leaf.filter(|_| docked) {
        Some(leaf) => dock.close_label(leaf),
        None => "Close",
    };
    let fullscreen = create_memo(move || {
        let tab = tab.filter(|tab| docked && dock.offers_fullscreen(*tab))?;
        Some(dock.fullscreen_tab() == Some(tab))
    });
    let offered = create_memo(move || fullscreen.with(Option::is_some));
    let fullscreen_label = create_memo(move || match fullscreen.get() {
        Some(true) => "Leave full screen".to_owned(),
        Some(false) | None => "Full screen".to_owned(),
    });
    view! {
        {(docked && !floats).then(|| view! {
            <MenuItem
                label="Pop out into a window"
                disabled={anchored}
                @test_id="dock.tab.pop-out"
                on_click={move || dock.float_entry(entry)}
            />
        })}
        {may_hide.then(|| view! {
            <MenuItem
                label="Hide window"
                @test_id="dock.tab.hide"
                on_click={move || {
                    if let Some(tab) = hides() {
                        DockTabDriver::hide_window(&dock, tab);
                    }
                }}
            />
        })}
        {(docked && !inside).then(|| view! {
            <MenuItem
                label="Add next tab to this tab"
                disabled={alone}
                on_click={move || with_next(DockState::group_with_next)}
            />
        })}
        {docked.then(|| view! {
            <MenuItem
                label={split_label}
                disabled={alone}
                on_click={move || with_next(DockState::split_with_next)}
            />
        })}
        <MenuItem
            label={close_label}
            disabled={move || !closable.get()}
            @test_id="dock.tab.close"
            on_click={close}
        />
        {ungroups.map(|group| view! {
            <MenuItem
                label="Separate documents"
                on_click={move || dock.edit(|state| state.ungroup(group))}
            />
        })}
        <Show value={offered}>
            <MenuItem
                label={fullscreen_label}
                @test_id="dock.tab.fullscreen"
                on_click={move || {
                    if let Some(tab) = tab {
                        dock.toggle_fullscreen(tab);
                    }
                }}
            />
        </Show>
    }
}

/// The menu last asked for, over all the dock shows.
#[component]
pub(super) fn AskedTabMenu(dock: State) -> NodeId {
    let shown = create_memo(move || {
        let (asked, tab, at) = dock.asked_menu.get()?;
        Some((asked, dock.menu_entry(tab)?, at))
    });
    // One whose tab went or was hidden is over, though the tab may come back.
    create_effect(move || {
        if shown.with(Option::is_none) && dock.asked_menu.get_untracked().is_some() {
            dock.asked_menu.set(None);
        }
    });
    let key = create_memo(move || shown.get().map(|(asked, entry, _)| (asked, entry)));
    view! {
        <List spacing=0.0>
            <ForEach
                value={move || key.get().into_iter().collect::<Vec<_>>()}
            >|(_, entry): (u64, Entry)|
                <AskedMenu dock entry at={shown.get_untracked().map(|(.., at)| at)} />
            </ForEach>
        </List>
    }
}

#[component]
fn AskedMenu(dock: State, entry: Entry, at: Option<Pos2>) -> NodeId {
    let has_next = create_memo(move || dock.has_next(entry));
    let anchor = OverlayAnchor::Point(at.unwrap_or(Pos2::ZERO));
    let built = create_signal(false);
    create_effect_on_change(
        move || built.get(),
        move |built, _| {
            if !built {
                dock.asked_menu.set(None);
            }
        },
    );
    view! {
        <Menu
            items={view! {
                <TabItems dock entry has_next />
            }}
            built
            open={create_signal(true)}
        >
            <List spacing=0.0>
                <MenuPopup anchor placement=Placement::MENU face={dock.menu} />
            </List>
        </Menu>
    }
}
