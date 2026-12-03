//! Its host's notices as toasts, and the slow save's toast.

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

/// Tells whoever showed the notice `id` (its host, or the stack's instance for one numbered from
/// `STACK_NOTICES`) the person dismissed it, or did what it offered.
pub(super) fn dismiss(id: u64) {
    let dismissed = match id.checked_sub(STACK_NOTICES) {
        Some(id) => be_sdk_root::stack::reach().dismiss_notice(id),
        None => Box::pin(async move {
            host::dismiss_notice(id)
                .await
                .map_err(|error| format!("{error:?}"))
        }),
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
/// (`STACK_NOTICES`), below `SLOW_SAVE_TOAST`.
const OWN_TOASTS: u64 = 1 << 63;

/// The key of a toast's action that copies its report.
const COPY_REPORT: &str = "copy-report";

/// A toast of the root's own, with the report its Copy report copies.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OwnToast {
    toast: Toast,
    report: String,
}

/// A toast of the root's own saying the app `name` stopped for `why`, as be-host says one of
/// its own did: its first line, and Copy report, which copies all of it. Each is numbered
/// after those in `own`.
pub(super) fn stopped_toast(own: &[OwnToast], name: &str, why: &str) -> OwnToast {
    let first = why.lines().next().unwrap_or_default();
    let id = own
        .iter()
        .map(|own| own.toast.id + 1)
        .max()
        .unwrap_or(OWN_TOASTS);
    OwnToast {
        toast: Toast {
            id,
            message: format!("{name} stopped: {first}"),
            danger: true,
            actions: vec![ToastAction {
                key: COPY_REPORT.to_owned(),
                label: "Copy report".to_owned(),
            }],
            ..Toast::default()
        },
        report: why.to_owned(),
    }
}

/// Its host's notices as toasts at the top right of `area`, its whole surface, each gone at once from here
/// when dismissed, as its host lets go of it; and its `own`, which say an app it runs stopped,
/// gone when dismissed.
#[component]
pub(super) fn Notices(
    notices: Signal<Vec<Notice>>,
    own: Signal<Vec<OwnToast>>,
    saving: Signal<SavingState>,
    area: Signal<Rect>,
) -> NodeId {
    let slow = slow_save(saving);
    let shown = create_memo(move || {
        let mut shown: Vec<Toast> = notices.with(|notices| notices.iter().map(toast).collect());
        own.with(|own| shown.extend(own.iter().map(|own| own.toast.clone())));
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
    view! {
        <Toasts
            anchor={move || OverlayAnchor::Rect(area.get())}
            edge=Edge::TopEnd
            toasts={shown}
            on_dismiss={move |id: u64| {
                if id == SLOW_SAVE_TOAST {
                    slow.dismissed.set(true);
                    return;
                }
                if id >= OWN_TOASTS {
                    own.update(|own| own.retain(|own| own.toast.id != id));
                    return;
                }
                notices.update(|notices| notices.retain(|notice| notice.id != id));
                dismiss(id);
            }}
            on_action={move |(id, key): (u64, String)| {
                if id < OWN_TOASTS {
                    // Done with its own host, either ends the notice.
                    let Some(notice) = notices.with_untracked(|notices| {
                        notices.iter().find(|notice| notice.id == id).cloned()
                    }) else {
                        return;
                    };
                    match (key.as_str(), notice.report, notice.link) {
                        (COPY_REPORT, Some(report), _) => copy_report(report),
                        (OPEN_LINK, _, Some(link)) => open_page(link, false),
                        _ => return,
                    }
                    notices.update(|notices| notices.retain(|notice| notice.id != id));
                    dismiss(id);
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
    }
}

/// The slow save's toast: shown once changes have stayed unsaved for `SLOW_SAVE` by the host's
/// frame clock, a save finishing starting the wait afresh, until they are saved or the person
/// dismisses it.
#[derive(Clone, Copy)]
pub(super) struct SlowSave {
    shown: Memo<bool>,
    dismissed: Signal<bool>,
}

pub(super) fn slow_save(saving: Signal<SavingState>) -> SlowSave {
    let saved = create_memo(move || !saving.with(|saving| saving.unsaved));
    let saves = create_memo(move || saving.with(|saving| saving.saves));
    let slow = create_signal(false);
    let dismissed = create_signal(false);
    let waiting = create_timer(move || {
        slow.set(true);
        None
    });
    create_effect(move || {
        saves.get();
        match saved.get() {
            true => untrack(|| {
                waiting.stop();
                slow.set(false);
                dismissed.set(false);
            }),
            false => untrack(|| {
                if !slow.get() {
                    waiting.restart(SLOW_SAVE);
                }
            }),
        }
    });
    let shown = create_memo(move || slow.get() && !dismissed.get());
    SlowSave { shown, dismissed }
}
