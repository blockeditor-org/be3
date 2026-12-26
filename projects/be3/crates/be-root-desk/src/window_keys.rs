//! The window manager's keys, which act on the dock's floating windows: with none they do
//! nothing.

use beui::dock_host::styled::{DockHostLayout, DockTabKeys, DockWindowActions};
use beui::reactive::*;
use beui::styled::*;
use beui::{Key, KeyAt};

#[derive(Clone, Copy)]
struct WindowKeys {
    close: Chord,
    snap_left: Chord,
    snap_right: Chord,
    maximize: Chord,
    down: Chord,
    show_desktop: Chord,
    next_display: Chord,
    previous_display: Chord,
    next_of_app: Chord,
    fullscreen: Chord,
    /// The dock's Next and Previous tab and document over programs.
    tabs: DockTabKeys,
}

impl WindowKeys {
    fn of(super_kept: bool) -> Self {
        match super_kept {
            false => Self {
                close: Chord::key(Key::F4).alt(),
                snap_left: Chord::logo(Key::ArrowLeft),
                snap_right: Chord::logo(Key::ArrowRight),
                maximize: Chord::logo(Key::ArrowUp),
                down: Chord::logo(Key::ArrowDown),
                show_desktop: Chord::logo(Key::D),
                next_display: Chord::logo(Key::ArrowRight).shift(),
                previous_display: Chord::logo(Key::ArrowLeft).shift(),
                next_of_app: Chord::logo(Key::Backtick),
                fullscreen: Chord::logo(Key::F),
                tabs: DockTabKeys::SUPER,
            },
            true => Self {
                close: Chord::ctrl(Key::F4),
                snap_left: Chord::ctrl(Key::ArrowLeft).alt(),
                snap_right: Chord::ctrl(Key::ArrowRight).alt(),
                maximize: Chord::ctrl(Key::ArrowUp).alt(),
                down: Chord::ctrl(Key::ArrowDown).alt(),
                show_desktop: Chord::ctrl(Key::D).alt(),
                next_display: Chord::ctrl(Key::ArrowRight).alt().shift(),
                previous_display: Chord::ctrl(Key::ArrowLeft).alt().shift(),
                next_of_app: Chord::ctrl(Key::Backtick).alt(),
                fullscreen: Chord::ctrl(Key::F).alt(),
                // Windows takes Super+Tab and Ctrl+Alt+Tab itself.
                tabs: DockTabKeys {
                    next: Chord::ctrl(Key::PageDown).alt(),
                    previous: Chord::ctrl(Key::PageUp).alt(),
                    next_document: Chord::ctrl(Key::PageDown).alt().shift(),
                    previous_document: Chord::ctrl(Key::PageUp).alt().shift(),
                },
            },
        }
    }
}

/// The dock's Next and Previous tab and document: off Ctrl+Tab where the windows of programs show, which
/// keep it.
pub(super) fn tab_keys(programs: bool, keeps_super: bool) -> DockTabKeys {
    match programs {
        true => WindowKeys::of(keeps_super).tabs,
        false => DockTabKeys::CTRL,
    }
}

/// Binds the keys of `layout`'s windows, which do nothing while the session is `locked`.
#[component]
pub(super) fn WindowShortcuts(
    layout: DockHostLayout,
    keeps_super: Memo<bool>,
    locked: Memo<bool>,
) -> NodeId {
    view! {
        <Dynamic value={keeps_super}>|keeps_super: bool| {
            bind(layout.window_actions(locked), WindowKeys::of(keeps_super));
            view! {
                <Frame />
            }
        }</Dynamic>
    }
}

fn bind(actions: DockWindowActions, keys: WindowKeys) {
    let DockWindowActions {
        close,
        hide,
        snap_left,
        snap_right,
        maximize,
        restore,
        fullscreen,
        show_desktop,
        next_area,
        previous_area,
        next_of_group,
        switch_next,
        switch_previous,
        switch_cancel,
    } = actions;
    let switch = Chord::key(Key::Tab).alt();
    let escape = Chord::key(Key::Escape).alt();
    for (action, chords) in [
        (close, vec![keys.close]),
        (snap_left, vec![keys.snap_left]),
        (snap_right, vec![keys.snap_right]),
        (maximize, vec![keys.maximize]),
        (restore, vec![keys.down]),
        (hide, vec![keys.down]),
        (show_desktop, vec![keys.show_desktop]),
        (next_area, vec![keys.next_display]),
        (previous_area, vec![keys.previous_display]),
        (next_of_group, vec![keys.next_of_app]),
        (fullscreen, vec![keys.fullscreen]),
        (switch_next, vec![switch]),
        (switch_previous, vec![switch.shift()]),
        (switch_cancel, vec![escape, escape.shift()]),
    ] {
        let mut action = action;
        for chord in chords {
            action = action.shortcut(chord);
        }
        action.at(KeyAt::Window).capture().register();
    }
}
