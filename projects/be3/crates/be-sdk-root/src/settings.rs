//! The settings for the device itself (projects/be3/guides/blocks/workspaces.md, "Settings for the
//! device itself"), as the stack's instance the root reaches resolves them
//! (`Stack::device_settings`): the root has its host set the displays and the input devices up and
//! draw at the scale chosen, and does the rest itself, the person's preferences and when the session's displays turn off
//! and it locks. It has the host keep those on the device (`host.keep`), so they hold before it
//! reaches a stack or anyone signs in.

use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    pin::pin,
    task::{Poll, Waker},
};

use be_lib_ui_types::HostDevice;
use be_lib_ui_types::effect::HostEffects;
use be_lib_ui_types::{CanvasTouch, GlassUse, PreferenceLayer, Preferences, ThemeKind};
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::SessionSettings;

use crate::changes::changed;
use crate::stack::{Heard, follow, reached, told};

thread_local! {
    static SESSION: RefCell<Session> = RefCell::default();
}

/// What the root does itself of the settings.
#[derive(Default)]
struct Session {
    /// What it goes by, as the host keeps it: without `displays`, which the host keeps itself.
    settings: SessionSettings,
    /// The device, as the host last said it (`preferences`).
    device: HostDevice,
    /// Whether the theme it draws in is a light one (`light`).
    light: bool,
    /// Whether a finger landed where one draws and did nothing, since canvas touch last was on.
    ignored: bool,
    /// Whether a pen has been in reach since the root started.
    pen: bool,
    /// The tasks waiting for `settings` to change (`when_idle`).
    waiting: Vec<Waker>,
}

/// Follows the settings for the root's life: `changed` is called as the person's preferences
/// change (`preferences`), and `refused` with why a change made on the device was not saved.
/// Called once, at start.
pub fn relay(changed: impl Fn() + 'static, refused: impl Fn(String) + 'static) {
    be_wasm_ops::guest::spawn(async move {
        // None kept, or none that can be read, is the defaults, which it goes by from its start.
        if let Some(kept) = host::kept()
            .await
            .ok()
            .and_then(|kept| be_wasm_ops::decode(&kept))
        {
            go_by(kept);
            changed();
        }
        let (mut displays, mut input) = (None, None);
        follow(
            |stack, seen| Some(stack.device_settings(seen)),
            |settings| settings.generation,
            move |heard| {
                let Heard::Said(settings) = heard else {
                    return;
                };
                if let Some(mut session) = settings.display {
                    let setup = Some(std::mem::take(&mut session.displays));
                    if setup != displays {
                        displays.clone_from(&setup);
                        be_wasm_ops::guest::spawn(async move {
                            // A platform that sets up none says so, which changes nothing here.
                            let _ = host::configure_displays(setup.unwrap_or_default()).await;
                        });
                    }
                    if SESSION.with_borrow(|held| held.settings != session) {
                        keep(&session);
                        go_by(session);
                        changed();
                    }
                }
                if settings.input.is_some() && settings.input != input {
                    input.clone_from(&settings.input);
                    be_wasm_ops::guest::spawn(async move {
                        let _ = host::configure_input(settings.input.unwrap_or_default()).await;
                    });
                }
            },
        )
        .detach();
    });
    be_wasm_ops::guest::spawn(async move {
        while let Ok(changes) = host::display_changes().await {
            for change in changes {
                if let Err(why) = reached(|stack| stack.change_displays(change)).await {
                    refused(why);
                }
            }
        }
    });
    be_wasm_ops::guest::spawn(when_idle(
        |settings| settings.displays_off_after,
        async || host::displays_off().await.is_ok(),
    ));
    be_wasm_ops::guest::spawn(when_idle(
        |settings| settings.lock_after,
        async || host::lock_session().await.is_ok(),
    ));
}

/// The person's preferences as the root draws in: those they chose over the platform's, under
/// what the host's inspector sets, as `device` says in each frame request. The stack is told the
/// device as it changes, for the Settings app to show.
pub fn preferences(device: HostDevice) -> Preferences {
    let before = SESSION.with_borrow_mut(|held| std::mem::replace(&mut held.device, device));
    if before != device {
        let telling = told(be_wasm_host_types::Lifecycle::Device(device));
        be_wasm_ops::guest::spawn(async move {
            let _ = telling.await;
        });
    }
    let preferences = device
        .developer
        .over(chosen())
        .over(device.system)
        .resolve();
    if preferences.canvas_touch.reaches() {
        SESSION.with_borrow_mut(|held| held.ignored = false);
    }
    let light = is_light(preferences.theme);
    if SESSION.with_borrow_mut(|held| std::mem::replace(&mut held.light, light)) != light {
        // Pictures kept of blocks are of one or the other.
        changed();
    }
    preferences
}

/// A finger landed where one draws and did nothing, as canvas touch is off.
pub(crate) fn ignore_touch() {
    SESSION.with_borrow_mut(|held| held.ignored = true);
}

/// A pen is in reach, hovering or down.
pub(crate) fn saw_pen() {
    SESSION.with_borrow_mut(|held| held.pen = true);
}

/// Whether to say that touch is ignored: a finger did nothing where one draws, and canvas touch has
/// not been on since. Never once a pen has been in reach, as a hand resting beside it lands too.
pub fn touch_ignored() -> bool {
    SESSION.with_borrow(|held| held.ignored && !held.pen)
}

/// Whether `theme` is a light one, as a picture with no background must know to be read on it.
pub(crate) fn is_light(theme: ThemeKind) -> bool {
    matches!(theme, ThemeKind::Light | ThemeKind::EPaper)
}

/// Whether the theme the root draws in, as its last frame did, is a light one.
pub(crate) fn light() -> bool {
    SESSION.with_borrow(|held| held.light)
}

/// The effect window frames, bars and menus are drawn as, where the theme has it: glass, if the host
/// draws it, and the person's setting has it here.
pub fn effect() -> Option<&'static str> {
    let glass = SESSION.with_borrow(|held| match (held.settings.glass, held.device.effects) {
        (GlassUse::Off, _) | (_, HostEffects::None) => false,
        (GlassUse::Automatic, effects) => effects == HostEffects::Drawn,
        (GlassUse::On, _) => true,
    });
    glass.then_some(be_lib_glass_look::NAME)
}

/// The host draws effects under its windows as `effects` says.
#[cfg(test)]
pub(crate) fn hosts(effects: HostEffects) {
    SESSION.with_borrow_mut(|held| held.device.effects = effects);
}

/// The preferences the person chose.
fn chosen() -> PreferenceLayer {
    SESSION.with_borrow(|held| held.settings.preferences)
}

/// Moves the theme the person chose on, from the system's to light, dark and back: it holds at
/// once, and the stack writes it where the Settings app would. Fails with why it was not saved,
/// going by the theme before it again.
pub async fn cycle_theme() -> Result<(), String> {
    let before = chosen().theme;
    let theme = match before {
        None => Some(ThemeKind::Light),
        Some(ThemeKind::Light) => Some(ThemeKind::Dark),
        Some(_) => None,
    };
    let go_by_theme = |theme| go_by_preferences(|preferences| preferences.theme = theme);
    go_by_theme(theme);
    let saved = reached(|stack| stack.set_theme(theme)).await;
    match saved {
        Ok(()) => SESSION.with_borrow(|held| keep(&held.settings)),
        // Unless another was chosen meanwhile.
        Err(_) if chosen().theme == theme => go_by_theme(before),
        Err(_) => {}
    }
    saved
}

/// Has fingers draw on canvases on this device, as `cycle_theme` chooses a theme.
pub async fn turn_touch_on() -> Result<(), String> {
    let before = chosen().canvas_touch;
    let on = Some(CanvasTouch::On);
    let go_by_touch = |touch| go_by_preferences(|preferences| preferences.canvas_touch = touch);
    go_by_touch(on);
    let saved = reached(|stack| stack.set_canvas_touch(CanvasTouch::On)).await;
    match saved {
        Ok(()) => SESSION.with_borrow(|held| keep(&held.settings)),
        Err(_) if chosen().canvas_touch == on => go_by_touch(before),
        Err(_) => {}
    }
    saved
}

fn go_by_preferences(change: impl FnOnce(&mut PreferenceLayer)) {
    let mut settings = SESSION.with_borrow(|held| held.settings.clone());
    change(&mut settings.preferences);
    go_by(settings);
}

fn go_by(settings: SessionSettings) {
    let drawn = |settings: &SessionSettings| (settings.scale, settings.keyboard_height);
    let now = drawn(&settings);
    if SESSION.with_borrow(|held| drawn(&held.settings)) != now {
        let share = |percent: u32| percent as f32 / 100.0;
        be_wasm_ops::guest::spawn(async move {
            let _ = host::scale_windows(share(now.0), share(now.1)).await;
        });
    }
    let waiting = SESSION.with_borrow_mut(|held| {
        held.settings = settings;
        std::mem::take(&mut held.waiting)
    });
    for waker in waiting {
        waker.wake();
    }
}

/// Goes by the settings in `kept`, as the root its host runs had it keep them (`keep`): for a root
/// beside that one, which reaches no stack, to draw in the person's `preferences`.
pub fn go_by_kept(kept: &[u8]) {
    let settings = be_wasm_ops::decode(kept).unwrap_or_default();
    SESSION.with_borrow_mut(|held| held.settings = settings);
}

/// Has the host keep `settings` for the root's next start.
fn keep(settings: &SessionSettings) {
    let kept = be_wasm_ops::encode(settings);
    be_wasm_ops::guest::spawn(async move {
        let _ = host::keep(kept).await;
    });
}

/// Does `act` each time nobody has used the session for as long as `after` says of the settings,
/// counted from its last use whenever they changed or the root started, and once a use: for the
/// root's life, or until the host is gone, which `act` answers by false.
async fn when_idle(after: fn(&SessionSettings) -> Option<u64>, act: impl AsyncFn() -> bool) {
    let set = || SESSION.with_borrow(|held| after(&held.settings));
    // The last use it acted on.
    let mut past = None;
    loop {
        let waits = set();
        let mut idle = pin!(async move {
            match waits {
                Some(after) => host::idle(after, past).await.ok(),
                None => std::future::pending().await,
            }
        });
        let idled = poll_fn(|context| {
            if set() != waits {
                return Poll::Ready(None);
            }
            SESSION.with_borrow_mut(|held| {
                let waker = context.waker();
                if !held.waiting.iter().any(|waiting| waiting.will_wake(waker)) {
                    held.waiting.push(waker.clone());
                }
            });
            idle.as_mut().poll(context).map(Some)
        })
        .await;
        match idled {
            Some(Some(used)) => {
                past = Some(used);
                if !act().await {
                    return;
                }
            }
            Some(None) => return,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
