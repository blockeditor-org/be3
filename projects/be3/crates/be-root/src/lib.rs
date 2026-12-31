//! The root be-host runs (projects/be3/decisions/the_real_root_is_its_own_crate_not_the_testing_root.md),
//! built on be-sdk-root and drawn with beui through be-sdk-beui-root, filling the window
//! `frame-request` tells it of. It shows what `be3:root` carries of the host:
//! - its notices as toasts (`TOAST_LAYER`), with the slow save's toast while changes stay unsaved
//!   (`stack.saving`);
//! - the session's lock screen while locked (`LOCK_LAYER`, `host.lock`), over everything in
//!   every window;
//! - what the block stack waits for before an organization's blocks open, on its onboarding
//!   (`ONBOARDING_LAYER`, `host.core`'s `waits-for`): the accounts, the organizations, the
//!   sessions, the recovery phrase, unlocking, and a failure;
//! - the host's questions in its dialog's place, a dialog over beui's scrim (`DIALOG_LAYER`):
//!   keeping display settings (`host.displays`), discarding unsaved changes, signing in again,
//!   leaving a block, pairing a device;
//! - its menu at the window's top right (`MENU_LAYER`) while nothing waits, the organization's
//!   menu;
//! - the block stack's dialogs, which its menu opens: unsent edits, invitations, members,
//!   agents, contacts and share links, with the secrets they make answered once
//!   (`stack.make-secret`) and held only while they show;
//! - the host's panels its session's editor places (`HostPanel`), which its menu asks for as
//!   be-host's does: its statistics and memory graph, watched only while one shows, its menu's
//!   rows (or a sheet on a phone), and the apps it runs, each to kill or crash.
//!
//! - the dock the session's editor declares, the outermost, whose windows, tabs and bars it lays
//!   out and draws over the session's view (`DOCK_LAYER`);
//! - the session's view (core-view's `showing`): its block's editor, which its host opens and
//!   serves, filling the window under everything else, with a notice over it
//!   (`SESSION_NOTICE_LAYER`) while its app loads or after it stopped; one that stopped once it
//!   ran asks for the session picker. Its children are be-sdk-root's (`children`). A desktop's
//!   view of each further display shows in a window the root opens there
//!   (`frame-request.displays`).
//!
//! Only the guest (`guest`, wasm32 alone) needs more than what is below, which the tests that run
//! it read natively.

use be_lib_layers::LayerId;

/// The backdrop under everything, a layer of no surface.
pub const ROOT_LAYER: LayerId = LayerId(0);

/// The layer showing `TOAST_SURFACE`, over everything else, while a toast shows.
pub const TOAST_LAYER: LayerId = LayerId(3);

/// A surface of the root's own that beui draws its host's notices on, as toasts at its top
/// right: clear but for them. It and every other surface of the root's but the statistics
/// panel's and the other displays' lock screens fill the host's window (`frame-request`'s
/// `window`), at its pixels per point, and follow it as it resizes.
pub const TOAST_SURFACE: u32 = 4;

/// The layer showing `DIALOG_SURFACE` while the dialog is open, over everything but the lock
/// screen and the toasts, taking every press and the focus.
pub const DIALOG_LAYER: LayerId = LayerId(5);

/// A surface of the root's own that beui draws its dialog on: a card at its width (or a sheet in a narrow window) over beui's scrim, which dismisses it when pressed.
pub const DIALOG_SURFACE: u32 = 6;

/// The layer showing `PALETTE_SURFACE` while the command palette is open: over everything but
/// the lock screen, taking every press and the keyboard.
pub const PALETTE_LAYER: LayerId = LayerId(6);

/// A surface of the root's own the size of the window that beui draws the command palette on,
/// over every app, as be-host draws its own.
pub const PALETTE_SURFACE: u32 = 7;

/// The title of the question of keeping display settings that just changed, which the root
/// asks in its dialog's place while its host asks it (`host.displays`).
pub const KEEP_DISPLAY_TITLE: &str = "Keep these display settings?";

/// The performance panel's title.
pub const STATISTICS_TITLE: &str = "Performance";

/// The layer showing `LOCK_SURFACE` while the session is locked: over everything, toasts too,
/// which it hides, taking every press and the focus.
pub const LOCK_LAYER: LayerId = LayerId(7);

/// A surface of the root's own the size of the window that beui draws its lock screen on.
pub const LOCK_SURFACE: u32 = 8;

/// The surface of the lock screen in `window`, by the root's id for it: the host's own is none,
/// whose is `LOCK_SURFACE`.
pub fn lock_surface(window: Option<u64>) -> u32 {
    window.map_or(LOCK_SURFACE, |window| (1 << 31) + window as u32)
}

/// The layer showing `lock_surface(window)`: `LOCK_LAYER` in the host's own window.
pub fn lock_layer(window: Option<u64>) -> LayerId {
    window.map_or(LOCK_LAYER, |window| LayerId((1 << 33) + window))
}

/// The slow save's toast's id among the toasts, which no notice of the host's has.
pub const SLOW_SAVE_TOAST: u64 = u64::MAX;

/// The id among the toasts of the one that says this device's clock is ahead, which no notice of
/// the host's has.
pub const CLOCK_AHEAD_TOAST: u64 = u64::MAX - 1;

/// The id among the toasts of the one that says the server runs another build, which no notice of
/// the host's has.
pub const OTHER_BUILD_TOAST: u64 = u64::MAX - 2;

/// The id among the toasts of the one that says touch is ignored, which no notice of the host's has.
pub const TOUCH_IGNORED_TOAST: u64 = u64::MAX - 3;

/// The slow save's toast's title.
pub const SLOW_SAVE_TITLE: &str = "Saving changes…";

/// The title of the list of unsent edits.
pub const UNSENT_TITLE: &str = "Unsent edits";

/// The title of the question the list asks before discarding a block's unsent edits.
pub const DISCARD_UNSENT_TITLE: &str = "Discard edits?";

/// The layer showing `ONBOARDING_SURFACE` while the block stack waits for the person before it
/// opens an organization's blocks (`core-view`'s `waits-for`): over the app and the statistics
/// panel, under the dialog, the lock screen and the toasts, taking every press and, once drawn,
/// the focus.
pub const ONBOARDING_LAYER: LayerId = LayerId(8);

/// A surface of the root's own the size of the window that beui draws what the block stack waits
/// for on: the accounts (be-root-accounts-ui's `AccountsScreen`), the organizations or the
/// sessions.
pub const ONBOARDING_SURFACE: u32 = 9;

/// The title of the organizations while the block stack waits for one to be chosen.
pub const ORGANIZATIONS_TITLE: &str = "Organizations";

/// The title of the dialog that adds an account, before it knows where.
pub const ADD_ACCOUNT_TITLE: &str = "Add account";

/// The title of the dialog while the person signs in in their browser.
pub const SIGN_IN_TITLE: &str = "Sign in with your browser";

/// The title of the question the host asks before signing in again to an account whose sign-in
/// ended (`core-view`'s `reauthenticating`).
pub const REAUTH_TITLE: &str = "Session expired";
/// The title of the question of the token a server's gateway wants (`reauthenticating.gateway`).
pub const GATEWAY_TITLE: &str = "Gateway token needed";

/// The title of the question the host asks before discarding unsaved changes (`core-view`'s
/// `discarding`).
pub const DISCARD_TITLE: &str = "Discard unsaved changes?";

/// The title of the organization's invitations.
pub const INVITATIONS_TITLE: &str = "Invitations";

/// The title of the organization's members.
pub const MEMBERS_TITLE: &str = "Members";

/// The title of the question the members ask before removing one.
pub const REMOVE_MEMBER_TITLE: &str = "Remove member?";

/// The title of the organization's agents.
pub const AGENTS_TITLE: &str = "Agents";

/// The title of the person's contacts.
pub const CONTACTS_TITLE: &str = "Contacts";

/// The title of the question the contacts ask before removing one.
pub const REMOVE_CONTACT_TITLE: &str = "Remove contact?";

/// The title of the dialog opening a share link.
pub const SHARE_LINK_TITLE: &str = "Open a share link";

/// The title of the recovery phrase while the person writes it down.
pub const RECOVERY_TITLE: &str = "Save your recovery phrase";

/// The title of what the block stack's failure leaves the person to do.
pub const FAILURE_TITLE: &str = "Something went wrong";

/// The title of the question another device's pairing request asks (`core-view`'s `pairing`).
pub const PAIRING_TITLE: &str = "Add a device";

/// The layer showing `MENU_SURFACE`, the root's menu, at the window's top right while no
/// onboarding shows: over its statistics panel and under its dialog, hit only where its button
/// and its open menu are.
pub const MENU_LAYER: LayerId = LayerId(9);

/// A surface of the root's own the size of the window that beui draws its menu on: its button
/// at the top right, and the menu it opens below it.
pub const MENU_SURFACE: u32 = 10;

/// The square at the window's top right corner its menu's button lies in, in points: the layer
/// is hit there, and where the menu it opens shows.
pub const MENU_BUTTON: f32 = 48.0;

/// The layer showing `SESSION_NOTICE_SURFACE` over the session's editor while it loads, or once
/// it stopped or could not start.
pub const SESSION_NOTICE_LAYER: LayerId = LayerId(10);

/// The layer showing `DOCK_SURFACE` over the session's views while its editor declares a dock.
pub const DOCK_LAYER: LayerId = LayerId(12);

/// A surface of the root's own over every display the session shows on that beui draws the root's
/// dock on, whose tabs, windows and bars show the session's editor's views through it.
pub const DOCK_SURFACE: u32 = 13;

/// The surface `DOCK_SURFACE` is drawn on in `window`, by the root's id for it, none for the
/// host's own.
pub fn dock_surface(window: Option<u64>) -> u32 {
    window.map_or(14, |window| (1 << 30) + window as u32)
}

/// A surface of the root's own the size of the window that beui draws the session's notice on:
/// its app loading, or why it stopped.
pub const SESSION_NOTICE_SURFACE: u32 = 11;

/// The layer showing `CARRIED_SURFACE` while an app's editor drags something out of itself: over
/// everything but the lock screen and the toasts, taking no input.
pub const CARRIED_LAYER: LayerId = LayerId(11);

/// A surface of the root's own that beui draws what is dragged from one app to another on, which
/// its layer moves with the pointer.
pub const CARRIED_SURFACE: u32 = 12;

/// The first of the surfaces of the root's own that draw the host panels its apps place
/// (`HostPanel`), one for each place, numbered on from it.
pub const PANEL_SURFACES: u32 = 64;

/// The layers showing the host panels' surfaces: each its surface's number past this.
pub const FIRST_PANEL_LAYER: u64 = 1 << 32;

/// What the session's notice says while its editor's app starts.
pub const LOADING_APP: &str = "Loading the app";

/// What the session's notice says when its host names no app for its block.
pub const NOT_OPENED_TITLE: &str = "This block could not be opened";

/// What the session's notice is titled while this device's clock reads too far past the
/// server's for the organization's blocks to open.
pub const CLOCK_AHEAD_TITLE: &str = "Your files could not open";

const DEV_WORKSPACE: &str = "--dev-workspace";

/// The server of the dev workspace `arguments` ask for, if they do (`--dev-workspace`): none is a
/// local account. In a page, at `origin`, it is always the page's own: anyone can write a link to
/// a page, and must not choose with it which server a person signs in to, so an argument that is
/// anything but the flag alone is not for the root. Natively one it does not know is an error.
pub fn dev_workspace_server(
    arguments: &[String],
    origin: Option<&str>,
) -> Result<Option<Option<String>>, String> {
    if let Some(origin) = origin {
        let asked = arguments.iter().any(|argument| argument == DEV_WORKSPACE);
        return Ok(asked.then(|| Some(origin.to_owned())));
    }
    let mut server = None;
    for argument in arguments {
        server = match argument.split_once('=') {
            None if argument == DEV_WORKSPACE => Some(None),
            Some((DEV_WORKSPACE, "")) => {
                return Err(format!("{DEV_WORKSPACE}= names no server's address"));
            }
            Some((DEV_WORKSPACE, url)) => Some(Some(url.to_owned())),
            _ => return Err(format!("unknown argument {argument}")),
        };
    }
    Ok(server)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(any(test, target_arch = "wasm32"))]
pub mod arrival;
#[cfg(target_arch = "wasm32")]
mod guest;
