//! What a program is opened with, as it starts and while it runs: a link, files, or a notification of
//! its own that was pressed. Whoever hears it first, the system's thread or the page, sends it
//! (`send`), and the platform hands it to the app as `Event::Opened` once it runs.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::{Mutex, MutexGuard, PoisonError};

use be_lib_ui_types::files::DroppedFile;
use be_lib_ui_types::window::WindowId;

use crate::app::Waker;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OpenedWith {
    /// An address of any scheme, which anyone may have written.
    Link(String),
    File(DroppedFile),
    /// What a notification of the program's own opens, as it gave it when it showed it.
    Notification(String),
}

/// The program was opened, as it starts or again while it runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Opened {
    /// The window it came to, if any: none for a program started a second time, which its platform
    /// raises the main window for.
    pub window: Option<WindowId>,
    /// Nothing where it was only started a second time.
    pub with: Vec<OpenedWith>,
}

struct Inbox {
    waiting: Vec<Opened>,
    waker: Option<Waker>,
}

static INBOX: Mutex<Inbox> = Mutex::new(Inbox {
    waiting: Vec::new(),
    waker: None,
});

fn inbox() -> MutexGuard<'static, Inbox> {
    INBOX.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the program this process runs, or is about to run, with `opened`, from any thread.
pub fn send(opened: Opened) {
    let waker = {
        let mut inbox = inbox();
        inbox.waiting.push(opened);
        inbox.waker.clone()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
}

/// What the process's program is opened with, for the platform that runs it.
pub struct Openings(());

impl Openings {
    /// Wakes `waker` at each, from now on, and at once if one waits.
    pub fn listen(waker: Waker) -> Self {
        let waits = {
            let mut inbox = inbox();
            inbox.waker = Some(waker.clone());
            !inbox.waiting.is_empty()
        };
        if waits {
            waker.wake();
        }
        Self(())
    }

    pub fn take(&self) -> Vec<Opened> {
        std::mem::take(&mut inbox().waiting)
    }
}

impl Drop for Openings {
    fn drop(&mut self) {
        inbox().waker = None;
    }
}

type Hears = dyn Fn(Opened);

thread_local! {
    static TOLD: RefCell<Told> = const { RefCell::new(Told { hear: Vec::new(), unheard: Vec::new() }) };
}

struct Told {
    hear: Vec<Weak<Hears>>,
    /// What nobody heard yet, for the first that will.
    unheard: Vec<Opened>,
}

/// Tells those of the program's view that hear it (`hear`), on this thread, or the first that will.
pub fn tell(opened: Opened) {
    let hear: Vec<Rc<Hears>> = TOLD.with_borrow_mut(|told| {
        told.hear.retain(|hears| hears.strong_count() > 0);
        told.hear.iter().filter_map(Weak::upgrade).collect()
    });
    if hear.is_empty() {
        return TOLD.with_borrow_mut(|told| told.unheard.push(opened));
    }
    for hears in hear {
        hears(opened.clone());
    }
}

/// Has `hears` hear what the program is opened with, on this thread, while what this answers lives,
/// and what nobody heard before.
#[must_use]
pub fn hear(hears: impl Fn(Opened) + 'static) -> Hearing {
    let hears: Rc<Hears> = Rc::new(hears);
    let unheard = TOLD.with_borrow_mut(|told| {
        told.hear.push(Rc::downgrade(&hears));
        std::mem::take(&mut told.unheard)
    });
    unheard.into_iter().for_each(&*hears);
    Hearing(hears)
}

pub struct Hearing(#[allow(dead_code)] Rc<Hears>);
