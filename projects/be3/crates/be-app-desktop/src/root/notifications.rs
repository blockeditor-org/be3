mod center;
mod history;
mod markup;
mod toasts;

use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{LiveExt, utc_offset};
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use be_sdk_beui::beui::Image;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    Editor, NotificationCloseReason, NotificationInbox, NotificationReport, NotificationRequest,
};

use center::{Center, DEFAULT_ACTION, Incoming, Notification};

pub(crate) use history::{LIST_HEIGHT, NotificationList};
pub(crate) use toasts::DesktopToasts;

pub(crate) const TOAST_IDS: u64 = 1 << 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub(crate) id: u32,
    pub(crate) source: String,
    pub(crate) heading: String,
    pub(crate) body: String,
    pub(crate) image: Option<Image>,
    pub(crate) critical: bool,
    pub(crate) activates: bool,
}

impl Hash for Listed {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
        self.source.hash(state);
        self.heading.hash(state);
        self.body.hash(state);
        self.image.as_ref().map(Image::id).hash(state);
        self.critical.hash(state);
        self.activates.hash(state);
    }
}

impl Listed {
    fn of(kept: &Notification) -> Self {
        Self {
            id: kept.id,
            source: source(kept),
            heading: kept.heading().to_owned(),
            body: kept.incoming.body.clone(),
            image: kept.incoming.image.clone(),
            critical: kept.critical(),
            activates: kept.has_default_action(),
        }
    }
}

fn source(kept: &Notification) -> String {
    let at = history::received_at(kept.received);
    match kept.names_app() {
        true => format!("{} · {at}", kept.incoming.app_name),
        false => at,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct DesktopNotifications {
    shared: Stored<Shared>,
    listed: ReadSignal<Vec<Listed>>,
    unread: ReadSignal<usize>,
    toasts: ReadSignal<Vec<Toast>>,
    pub(crate) offered: Memo<bool>,
    locked: Memo<Option<bool>>,
    browsing: Signal<bool>,
}

struct Shared {
    editor: Editor,
    center: RefCell<Center>,
    started: Instant,
    handled: Cell<u64>,
    arrived: RefCell<NotificationInbox>,
    reported: RefCell<Vec<u32>>,
    /// What the center holds, as the readers show it; `tick` writes them.
    listed: Signal<Vec<Listed>>,
    unread: Signal<usize>,
    toasts: Signal<Vec<Toast>>,
    browsing: Signal<bool>,
    expiry: RefCell<Option<Timer>>,
}

impl DesktopNotifications {
    pub(crate) fn new(editor: Editor) -> Self {
        let listed = create_signal(Vec::new());
        let unread = create_signal(0);
        let toasts = create_signal(Vec::new());
        let browsing = create_signal(false);
        let shared = store(Shared {
            editor,
            center: RefCell::new(Center::default()),
            started: now(),
            handled: Cell::new(0),
            arrived: RefCell::new(NotificationInbox::default()),
            reported: RefCell::new(Vec::new()),
            listed,
            unread,
            toasts,
            browsing,
            expiry: RefCell::new(None),
        });
        let expiry = create_timer(move || shared.try_value().and_then(|shared| shared.tick()));
        shared.with(|shared| shared.expiry.replace(Some(expiry)));
        let desktop = Desktop::of(editor);
        let inbox = create_memo(move || desktop.notifications().get().unwrap_or_default());
        create_effect(move || {
            let inbox = inbox.get();
            // The times it lists (`received_at`) are told again in another time zone.
            utc_offset();
            if let Some(shared) = shared.try_value() {
                untrack(|| shared.arrive(inbox));
            }
        });
        create_effect(move || {
            if browsing.get()
                && let Some(shared) = shared.try_value()
            {
                untrack(|| shared.settle());
            }
        });
        Self {
            shared,
            listed: listed.read_only(),
            unread: unread.read_only(),
            toasts: toasts.read_only(),
            offered: create_memo(move || desktop.notifications().get().is_some()),
            locked: desktop.screen_locked().signal(),
            browsing,
        }
    }

    pub(crate) fn listed(&self) -> ReadSignal<Vec<Listed>> {
        self.listed
    }

    pub(crate) fn unread(&self) -> ReadSignal<usize> {
        self.unread
    }

    pub(crate) fn toasts(&self) -> Memo<Vec<Toast>> {
        let toasts = self.toasts;
        let locked = self.locked;
        let browsing = self.browsing;
        // The host says whether the screen is locked wherever it has notifications. Until then it
        // may be.
        create_memo(
            move || match locked.get() == Some(false) && !browsing.get() {
                true => toasts.get(),
                false => Vec::new(),
            },
        )
    }

    pub(crate) fn browsing(&self) -> Signal<bool> {
        self.browsing
    }

    pub(crate) fn dismiss(&self, ids: &[u32]) {
        let shared = self.shared.value();
        {
            let mut center = shared.center.borrow_mut();
            for id in ids {
                center.dismiss(*id);
            }
        }
        shared.settle();
    }

    pub(crate) fn invoke(&self, id: u32, action: &str) {
        let shared = self.shared.value();
        shared.center.borrow_mut().invoke(id, action);
        shared.settle();
    }

    pub(crate) fn activate(&self, id: u32) {
        self.invoke(id, DEFAULT_ACTION);
    }
}

impl Shared {
    fn elapsed(&self) -> Duration {
        now().saturating_duration_since(self.started)
    }

    fn arrive(&self, inbox: NotificationInbox) {
        self.arrived.replace(inbox);
        self.settle();
    }

    fn receive(&self, elapsed: Duration) -> Option<u64> {
        let inbox = self.arrived.take();
        let handled = self.handled.get();
        let mut received = None;
        let mut center = self.center.borrow_mut();
        for (sequence, request) in inbox.requests {
            if sequence <= handled {
                continue;
            }
            received = Some(sequence);
            match request {
                NotificationRequest::Notify(incoming) => center.notify(
                    incoming.id,
                    Incoming::from_host(&incoming),
                    elapsed,
                    incoming.received,
                ),
                NotificationRequest::Close(id) => {
                    center.close(id, NotificationCloseReason::Closed);
                }
            }
        }
        if let Some(sequence) = received {
            self.handled.set(sequence);
        }
        received
    }

    fn settle(&self) {
        let wait = self.tick();
        if let Some(expiry) = self.expiry.borrow().as_ref() {
            match wait {
                Some(wait) => expiry.restart(wait),
                None => expiry.stop(),
            }
        }
    }

    fn tick(&self) -> Option<Duration> {
        let elapsed = self.elapsed();
        let received = self.receive(elapsed);
        let (wait, signals, kept, listed, unread, toasts) = {
            let mut center = self.center.borrow_mut();
            let wait = center.frame(elapsed);
            if self.browsing.get_untracked() {
                center.see();
            }
            (
                wait,
                center.take_signals(),
                center.kept_ids(),
                center.listed().map(Listed::of).collect(),
                center.unread(),
                center.toasts().map(toast).collect(),
            )
        };
        self.listed.set(listed);
        self.unread.set(unread);
        self.toasts.set(toasts);
        let moved = *self.reported.borrow() != kept;
        if received.is_some() || !signals.is_empty() || moved {
            self.reported.replace(kept.clone());
            Desktop::of(self.editor).report_notifications(NotificationReport {
                received,
                signals,
                kept,
            });
        }
        wait
    }
}

fn toast(kept: &Notification) -> Toast {
    Toast {
        id: TOAST_IDS + u64::from(kept.id),
        source: source(kept),
        title: kept.heading().to_owned(),
        message: kept.incoming.body.clone(),
        danger: kept.critical() && kept.incoming.image.is_none(),
        image: kept.incoming.image.clone(),
        actions: kept
            .incoming
            .actions
            .iter()
            .filter(|action| action.key != DEFAULT_ACTION)
            .map(|action| ToastAction {
                key: action.key.clone(),
                label: action.label.clone(),
            })
            .collect(),
        activates: kept.has_default_action(),
        sticky: true,
    }
}

fn notification(toast: u64) -> Option<u32> {
    toast
        .checked_sub(TOAST_IDS)
        .and_then(|id| u32::try_from(id).ok())
}
