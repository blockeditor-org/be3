//! Its host's notices and the stack's instance's as toasts, the slow save's toast, the one that
//! says this device's clock is ahead, the one that says the server runs another build, and what the
//! embedded editors have it say.

use be_sdk_api::EditorInstanceId;
use be_sdk_api::shell_types::{EditorNotice, SurfaceEvent};
use be_sdk_root::tell_editor;

use super::*;

/// A notice of its host's as a toast: one that says something failed is an alert, which stays
/// until it is answered; it offers to copy its report and to open its link.
pub(super) fn toast(notice: &Notice) -> Toast {
    let report = notice.report.iter().map(|_| ToastAction {
        key: COPY_REPORT.to_owned(),
        label: "Copy report".to_owned(),
    });
    let link = notice.link.iter().map(|_| ToastAction {
        key: OPEN_LINK.to_owned(),
        label: "Open".to_owned(),
    });
    Toast {
        id: notice.id,
        message: notice.message.clone(),
        danger: notice.failure,
        actions: report.chain(link).collect(),
        ..Toast::default()
    }
}

/// The notices as their host and the stack's instance last showed them, which the toasts are
/// made of again whenever either changes.
#[derive(Clone)]
pub(super) struct Cached {
    pub(super) host: Rc<RefCell<Vec<Notice>>>,
    pub(super) stack: Rc<RefCell<Vec<Notice>>>,
}

/// Tells whoever showed the notice `id` (its host, or the stack's instance for one numbered from
/// `STACK_NOTICES`) the person dismissed it, or did what it offered, and lets go of it in
/// `cached`, so a change of the other's notices before its own answer does not show it again.
pub(super) fn dismiss(id: u64, cached: &Cached) {
    let dismissed = match id.checked_sub(STACK_NOTICES) {
        Some(id) => {
            cached.stack.borrow_mut().retain(|notice| notice.id != id);
            be_sdk_root::stack::reached(|stack| stack.dismiss_notice(id))
        }
        None => {
            cached.host.borrow_mut().retain(|notice| notice.id != id);
            Box::pin(async move {
                host::dismiss_notice(id)
                    .await
                    .map_err(|error| format!("{error:?}"))
            })
        }
    };
    be_wasm_ops::guest::spawn(async move {
        // One that cannot hear it has stopped, which the root hears otherwise.
        let _ = dismissed.await;
    });
}

/// The toasts of the stack's instance's notices are numbered from here, past any its host numbers
/// its own with, below `OWN_TOASTS`: both count from be-host-base's counter in their own
/// process, so the same id can name one of each.
pub(super) const STACK_NOTICES: u64 = 1 << 62;

/// Copies `report` with its host's clipboard.
fn copy_report(report: String) {
    let item = be_lib_ui_types::ClipItem::text(report);
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = host::copy(vec![be_wasm_ops::encode(&item)]).await;
    });
}

/// The key of a toast's action that opens its notice's link.
const OPEN_LINK: &str = "open-link";

/// The ids of the root's own toasts start here, past the host's notices and the stack's
/// (`STACK_NOTICES`), below `TOUCH_IGNORED_TOAST`, `OTHER_BUILD_TOAST`, `CLOCK_AHEAD_TOAST` and `SLOW_SAVE_TOAST`.
const OWN_TOASTS: u64 = 1 << 63;

/// The key of a toast's action that copies its report.
const COPY_REPORT: &str = "copy-report";

/// The key of a toast's action that updates the app (`run_update`).
const UPDATE: &str = "update";

/// The key of the action that has fingers draw on canvases (`Notices`' `turn_touch_on`).
const TOUCH_ON: &str = "touch-on";

/// What a server of another build is said with, if it is.
#[derive(Clone, PartialEq)]
pub(super) struct Updating {
    /// The update that has this device sync again.
    by: Option<Update>,
}

impl Updating {
    /// None where the page that says why nothing opens says it (`trouble`).
    pub(super) fn of(view: &RootView) -> Option<Self> {
        let by = view.update();
        view.trouble().is_none().then_some(Self { by })
    }
}

/// The key of the action that does what an editor's notice offers.
const OFFER: &str = "offer";

/// A toast of the root's own, or one an embedded editor has it show.
pub(super) struct OwnToast {
    toast: Toast,
    /// What its Copy report copies.
    report: String,
    /// The app and the editor of it that had the root say it.
    said_by: Option<(u64, EditorInstanceId)>,
    /// That editor's number for what it offers.
    offer: Option<u64>,
}

/// Shows what `editor` of the app `instance` has the root say, in place of one of that editor's
/// that says the same.
pub(super) fn show_editor_notice(
    own: &mut Vec<OwnToast>,
    instance: u64,
    editor: EditorInstanceId,
    notice: EditorNotice,
) {
    let said_by = Some((instance, editor));
    let same = own
        .iter()
        .position(|own| own.said_by == said_by && own.toast.message == notice.message);
    let offer = notice.offer.as_ref();
    let toast = OwnToast {
        toast: Toast {
            id: same.map_or_else(|| next_toast(own), |at| own[at].toast.id),
            message: notice.message,
            danger: notice.failure,
            actions: offer
                .map(|offer| ToastAction {
                    key: OFFER.to_owned(),
                    label: offer.label.clone(),
                })
                .into_iter()
                .collect(),
            ..Toast::default()
        },
        report: String::new(),
        said_by,
        offer: offer.map(|offer| offer.id),
    };
    match same {
        Some(at) => own[at] = toast,
        None => own.push(toast),
    }
}

/// The id of the next toast of the root's own, after those in `own`.
fn next_toast(own: &[OwnToast]) -> u64 {
    own.iter()
        .map(|own| own.toast.id + 1)
        .max()
        .unwrap_or(OWN_TOASTS)
}

/// A toast of the root's own saying `message`, which goes by itself.
fn said_toast(own: &[OwnToast], message: &str) -> OwnToast {
    OwnToast {
        toast: Toast {
            id: next_toast(own),
            message: message.to_owned(),
            ..Toast::default()
        },
        report: String::new(),
        said_by: None,
        offer: None,
    }
}

/// The surface the root's toasts show on, and those of its own on it: none before its first frame.
pub(super) type ToastSurface = Rc<RefCell<Option<BeuiSurface>>>;
pub(super) type OwnToasts = Rc<Cell<Option<Signal<Vec<OwnToast>>>>>;

/// Shows the toast of the root's own `make` makes after those it is handed, once its toasts show.
pub(super) fn show_own_toast(
    toasts: &ToastSurface,
    own: &OwnToasts,
    make: impl FnOnce(&[OwnToast]) -> OwnToast,
) {
    if let (Some(surface), Some(own)) = (&mut *toasts.borrow_mut(), own.get()) {
        surface.enter(|| {
            own.update(|own| {
                let toast = make(own);
                own.push(toast);
            });
        });
    }
}

/// Copies how its host's last frames went (`host.performance-report`), and says in a toast that
/// it did, for which `wake` has the root draw.
pub(super) fn copy_performance_report(
    toasts: ToastSurface,
    own: OwnToasts,
    wake: impl FnOnce() + 'static,
) {
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot answer has stopped, which the root hears from its frames.
        let Ok(report) = host::performance_report().await else {
            return;
        };
        copy_report(report);
        show_own_toast(&toasts, &own, |own| {
            said_toast(own, "Performance report copied")
        });
        wake();
    });
}

/// A toast of the root's own saying `what` failed for `why`: its first line after `what`, and
/// Copy report, which copies all of it. Each is numbered after those in `own`.
pub(super) fn failure_toast(own: &[OwnToast], what: &str, why: &str) -> OwnToast {
    let copies = ToastAction {
        key: COPY_REPORT.to_owned(),
        label: "Copy report".to_owned(),
    };
    let first = why.lines().next().unwrap_or_default();
    OwnToast {
        toast: Toast {
            id: next_toast(own),
            message: format!("{what}: {first}"),
            danger: true,
            actions: vec![copies],
            ..Toast::default()
        },
        report: why.to_owned(),
        said_by: None,
        offer: None,
    }
}

/// How far down a window `height` high, `covered` of it at its foot, the toasts lie, which take the
/// room of `stack` along the window: above each of the controls `kept` at the foot that they would
/// cover. What would leave them less than half of the window is no control at its foot.
pub(super) fn foot(height: f32, covered: f32, stack: Rect, kept: &[Rect]) -> f32 {
    let needed = stack.height() + TOAST_MARGIN.px();
    let mut foot = height - covered;
    let beside = |rect: &&Rect| rect.left() < stack.right() && rect.right() > stack.left();
    let mut kept: Vec<&Rect> = (kept.iter().filter(beside))
        .filter(|rect| rect.top() > height / 2.0)
        .collect();
    kept.sort_by(|one, other| other.bottom().total_cmp(&one.bottom()));
    for rect in kept {
        if rect.bottom() > foot - needed {
            foot = foot.min(rect.top());
        }
    }
    foot
}

/// The notices of its host and of the stack's instance (`notices`, made of `cached`) as toasts
/// by the middle of its surface's foot, each gone at once from here when dismissed,
/// as whoever showed it lets go of it; and its `own`, which say something of its own or of an
/// embedded editor's, gone when dismissed. `clock_ahead` is what says this device's clock is ahead, while it is,
/// until it is dismissed. While the server runs another build one says so, with the `update` that
/// mends it, until it is dismissed. `touch_ignored` is whether to say that touch is, until it is
/// dismissed, with `turn_touch_on` its button.
#[component]
pub(super) fn Notices(
    notices: Signal<Vec<Notice>>,
    cached: Cached,
    own: Signal<Vec<OwnToast>>,
    saving: Signal<SavingState>,
    clock_ahead: Signal<Option<String>>,
    update: Signal<Option<Updating>>,
    touch_ignored: Signal<bool>,
    turn_touch_on: Callback<()>,
) -> NodeId {
    let other_build =
        create_memo(move || saving.with(|saving| matches!(saving.sync, SyncState::OtherBuild(_))));
    let other_build_dismissed = create_signal(false);
    // The next time comes only once it was connected: what else is said meanwhile (a write that
    // failed) does not say that they match.
    create_effect(move || {
        if saving.with(|saving| matches!(saving.sync, SyncState::Saved | SyncState::Syncing)) {
            other_build_dismissed.set(false);
        }
    });
    let slow = slow_save(saving);
    let clock_dismissed = create_signal(false);
    create_effect(move || {
        if clock_ahead.with(Option::is_none) {
            clock_dismissed.set(false);
        }
    });
    let touch_dismissed = create_signal(false);
    create_effect(move || {
        if !touch_ignored.get() {
            touch_dismissed.set(false);
        }
    });
    let shown = create_memo(move || {
        let mut shown: Vec<Toast> = notices.with(|notices| notices.iter().map(toast).collect());
        own.with(|own| shown.extend(own.iter().map(|own| own.toast.clone())));
        if touch_ignored.get() && !touch_dismissed.get() {
            shown.push(Toast {
                id: TOUCH_IGNORED_TOAST,
                message: "Touch is ignored on this device".to_owned(),
                sticky: true,
                actions: vec![ToastAction {
                    key: TOUCH_ON.to_owned(),
                    label: "Turn touch on".to_owned(),
                }],
                ..Toast::default()
            });
        }
        if !clock_dismissed.get()
            && let Some(message) = clock_ahead.get()
        {
            shown.insert(
                0,
                Toast {
                    id: CLOCK_AHEAD_TOAST,
                    message,
                    danger: true,
                    sticky: true,
                    ..Toast::default()
                },
            );
        }
        if other_build.get()
            && !other_build_dismissed.get()
            && let Some(Updating { by }) = update.get()
        {
            let action = |update: &Update| ToastAction {
                key: UPDATE.to_owned(),
                label: update_label(update).to_owned(),
            };
            shown.insert(
                0,
                Toast {
                    id: OTHER_BUILD_TOAST,
                    title: by
                        .as_ref()
                        .map(|_| UPDATE_TO_SYNC.to_owned())
                        .unwrap_or_default(),
                    message: format!("{OTHER_BUILD} Your changes aren't sent until they match."),
                    sticky: true,
                    actions: by.iter().map(action).collect(),
                    ..Toast::default()
                },
            );
        }
        if slow.shown.get() {
            shown.insert(
                0,
                Toast {
                    id: SLOW_SAVE_TOAST,
                    title: SLOW_SAVE_TITLE.to_owned(),
                    message:
                        "This is taking longer than usual. Keep be-host open until it finishes."
                            .to_owned(),
                    sticky: true,
                    ..Toast::default()
                },
            );
        }
        shown
    });
    let dismissing = cached.clone();
    let area = NodeRef::new();
    view! {
        <Layers>
            <Frame @node_ref=&area />
            <Toasts
                anchor=area
                toasts={shown}
                on_dismiss={move |id: u64| {
                    if id == SLOW_SAVE_TOAST {
                        slow.dismissed.set(true);
                        return;
                    }
                    if id == OTHER_BUILD_TOAST {
                        other_build_dismissed.set(true);
                        return;
                    }
                    if id == CLOCK_AHEAD_TOAST {
                        clock_dismissed.set(true);
                        return;
                    }
                    if id == TOUCH_IGNORED_TOAST {
                        touch_dismissed.set(true);
                        return;
                    }
                    if id >= OWN_TOASTS {
                        own.update(|own| own.retain(|own| own.toast.id != id));
                        return;
                    }
                    notices.update(|notices| notices.retain(|notice| notice.id != id));
                    dismiss(id, &dismissing);
                }}
                on_action={move |(id, key): (u64, String)| {
                    if key == TOUCH_ON {
                        turn_touch_on.call(());
                        return;
                    }
                    if key == UPDATE {
                        if let Some(update) = update.get_untracked().and_then(|update| update.by) {
                            run_update(update);
                        }
                        return;
                    }
                    if id < OWN_TOASTS {
                        // Done with its own host, either ends the notice.
                        let Some(notice) = notices.with_untracked(|notices| {
                            notices.iter().find(|notice| notice.id == id).cloned()
                        }) else {
                            return;
                        };
                        match (key.as_str(), notice.report, notice.link) {
                            (COPY_REPORT, Some(report), _) => copy_report(report),
                            (OPEN_LINK, _, Some(link)) => open_page(link),
                            _ => return,
                        }
                        notices.update(|notices| notices.retain(|notice| notice.id != id));
                        dismiss(id, &cached);
                        return;
                    }
                    if key == OFFER {
                        let mut taken = None;
                        own.update(|own| {
                            let at = own.iter().position(|own| own.toast.id == id);
                            taken = at.map(|at| own.remove(at));
                        });
                        if let Some(OwnToast {
                            said_by: Some((app, editor)),
                            offer: Some(offer),
                            ..
                        }) = taken
                        {
                            tell_editor(app, editor, SurfaceEvent::NoticeTaken(offer));
                        }
                        return;
                    }
                    let report = own.with_untracked(|own| {
                        own.iter()
                            .find(|own| own.toast.id == id)
                            .map(|own| own.report.clone())
                    });
                    if let (COPY_REPORT, Some(report)) = (key.as_str(), report) {
                        copy_report(report);
                    }
                }}
            />
        </Layers>
    }
}

/// The slow save's toast: shown while saving is slow (`SavingState::slow`), until the person
/// dismisses it.
#[derive(Clone, Copy)]
pub(super) struct SlowSave {
    shown: Memo<bool>,
    dismissed: Signal<bool>,
}

pub(super) fn slow_save(saving: Signal<SavingState>) -> SlowSave {
    let slow = create_memo(move || saving.with(|saving| saving.slow));
    let dismissed = create_signal(false);
    create_effect(move || {
        if !slow.get() {
            dismissed.set(false);
        }
    });
    let shown = create_memo(move || slow.get() && !dismissed.get());
    SlowSave { shown, dismissed }
}
